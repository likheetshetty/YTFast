//! Talking to YouTube Music's internal API: the one music.youtube.com itself
//! uses (`/youtubei/v1/...`). There is no official YouTube Music API.
//!
//! Requests carry the browser's YouTube cookies and the request signature,
//! the way the web page sends them (see `auth.rs` and `ytcfg.rs`). The
//! header set follows yt-dlp's `generate_api_headers`.

use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock, PoisonError, RwLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use serde_json::{Value, json};

use crate::cookies::CookieJar;
use crate::read::{self, Account, AccountFlags, Continuation, Page, PlayerInfo, Section, Track};
use crate::ytcfg::WebConfig;
use crate::{auth, redact};

pub const ORIGIN: &str = "https://music.youtube.com";
const HOST: &str = "music.youtube.com";
const CLIENT_NAME: &str = "WEB_REMIX";
/// `WEB_REMIX` as a number, for the `X-YouTube-Client-Name` header.
const CLIENT_NAME_ID: &str = "67";
/// Only used when the page gives no version (yt-dlp's value, July 2026).
const FALLBACK_CLIENT_VERSION: &str = "1.20260707.12.00";
/// The songs saved in the library: a long list, like a playlist.
pub(crate) const LIBRARY_SONGS: &str = "FEmusic_liked_videos";
/// The language YouTube answers in.
const LANGUAGE: &str = "en";
/// The most further batches of a queue asked for when a whole playlist or
/// album is queued (a few hundred songs in all). A listener's pace: one
/// click, a handful of requests.
const MAX_QUEUE_BATCHES: usize = 5;
/// The most further batches of one part of the library (its playlists,
/// albums or artists) read when it loads, a few dozen items each.
const MAX_LIBRARY_BATCHES: usize = 9;

#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("YouTube treated the request as signed out")]
    SignedOut,
    #[error("YouTube answered with HTTP {status}: {message}")]
    Http { status: u16, message: String },
    #[error("could not reach YouTube: {0}")]
    Network(String),
    #[error("YouTube sent something unexpected: {0}")]
    Unexpected(String),
}

fn network(error: reqwest::Error) -> ApiError {
    ApiError::Network(redact::urls(&error.to_string()))
}

/// The first page of a song list (Liked songs, History), with the account
/// flags the reply carried.
#[derive(Clone, Debug)]
pub struct TrackPage {
    pub tracks: Vec<Track>,
    /// More rows than this page holds.
    pub more: bool,
    pub flags: AccountFlags,
}

/// What plays after a song ([`Session::up_next`]): the songs, what they
/// play from ("Playing from"), and a radio's chips to tune it.
#[derive(Clone, Debug, Default)]
pub struct UpNext {
    pub tracks: Vec<Track>,
    pub title: Option<String>,
    pub chips: Vec<read::QueueChip>,
}

/// Reads the sign-in again from where it first came (the browser). `None`
/// when it cannot be read, or when the browser is signed out too.
pub type Renewer = Arc<dyn Fn() -> Renewing + Send + Sync>;

/// A [`Renewer`] at work.
pub type Renewing = Pin<Box<dyn Future<Output = Option<CookieJar>> + Send>>;

/// The shortest time between two readings of the browser's sign-in, so a
/// sign-in that is truly gone is not asked for again and again.
const RENEW_PAUSE: Duration = Duration::from_secs(60);

/// A signed-in YouTube Music session: the cookies and the page config.
///
/// A browser renews its sign-in cookies as it goes, and YouTube then stops
/// accepting the copy taken earlier. With a [`Renewer`] the session reads
/// the browser's sign-in again when that happens and sends the request
/// once more, so the user is not asked to sign in again.
pub struct Session {
    http: reqwest::Client,
    /// Replaced when the sign-in is renewed.
    cookies: RwLock<CookieJar>,
    config: WebConfig,
    renewer: OnceLock<Renewer>,
    /// How many times the sign-in has been renewed.
    renewals: AtomicU64,
    /// Held while renewing: when the browser's sign-in was last read.
    renewing: tokio::sync::Mutex<Option<Instant>>,
    /// YouTube's replies said that the account has no Premium, and that it
    /// has ([`Session::lacks_premium`]).
    without_premium: AtomicBool,
    with_premium: AtomicBool,
}

impl Session {
    /// Loads the YouTube Music page with the cookies, to learn which account
    /// is active and what the web client currently sends. `http` should be
    /// [`crate::net::api_client`].
    pub async fn start(http: reqwest::Client, cookies: &CookieJar) -> Result<Self, ApiError> {
        let cookies = cookies.youtube_only().with_consent();
        let mut request = http
            .get(format!("{ORIGIN}/"))
            .header("Accept-Language", "en-US,en;q=0.9")
            .header("Accept", "text/html,application/xhtml+xml");
        if let Some(header) = cookies.header_for(HOST) {
            request = request.header("Cookie", header);
        }
        let response = request.send().await.map_err(network)?;
        let status = response.status();
        let html = response.text().await.map_err(network)?;
        if !status.is_success() {
            return Err(ApiError::Http {
                status: status.as_u16(),
                message: "the YouTube Music page did not load".into(),
            });
        }
        let config = WebConfig::from_html(&html);
        Ok(Self::new(http, cookies, config))
    }

    fn new(http: reqwest::Client, cookies: CookieJar, config: WebConfig) -> Self {
        Self {
            http,
            cookies: RwLock::new(cookies),
            config,
            renewer: OnceLock::new(),
            renewals: AtomicU64::new(0),
            renewing: tokio::sync::Mutex::new(None),
            without_premium: AtomicBool::new(false),
            with_premium: AtomicBool::new(false),
        }
    }

    /// Whether the account has no YouTube Music Premium, by what YouTube's
    /// replies said. False while none has said so, and for good once one
    /// said that it has: an odd reply must not stop the music of somebody
    /// who pays.
    pub fn lacks_premium(&self) -> bool {
        self.without_premium.load(Ordering::Acquire) && !self.with_premium.load(Ordering::Acquire)
    }

    /// Takes from `reply` whether the account has Premium. Only replies to
    /// the web page's own requests (`own_client`) for a signed-in account
    /// tell.
    pub(crate) fn noted(
        &self,
        reply: Result<Value, ApiError>,
        own_client: bool,
    ) -> Result<Value, ApiError> {
        if own_client && let Ok(reply) = &reply {
            let flags = read::account_flags(reply);
            if flags.logged_in == Some(true) {
                match flags.premium {
                    Some(true) => self.with_premium.store(true, Ordering::Release),
                    Some(false) => self.without_premium.store(true, Ordering::Release),
                    None => {}
                }
            }
        }
        reply
    }

    pub fn config(&self) -> &WebConfig {
        &self.config
    }

    /// The sign-in in use now.
    pub fn cookies(&self) -> CookieJar {
        self.jar().clone()
    }

    fn jar(&self) -> std::sync::RwLockReadGuard<'_, CookieJar> {
        self.cookies.read().unwrap_or_else(PoisonError::into_inner)
    }

    /// Says how to read the sign-in again when YouTube stops accepting it.
    /// Set once, after signing in.
    pub fn renew_with(&self, renewer: Renewer) {
        let _ = self.renewer.set(renewer);
    }

    /// Which sign-in is in use: the number goes up each time it is read
    /// again. Noted before the sign-in is handed to something else
    /// (yt-dlp), for [`Session::renew_sign_in`].
    pub fn sign_in_number(&self) -> u64 {
        self.renewals.load(Ordering::Acquire)
    }

    /// Reads the sign-in again, after something else (yt-dlp) found the one
    /// numbered `used` ([`Session::sign_in_number`]) no longer accepted.
    /// True when a newer one is now in use: read now, or by another request
    /// since that one was handed out.
    pub async fn renew_sign_in(&self, used: u64) -> bool {
        self.renew(used).await
    }

    /// Reads the sign-in again after YouTube refused the one a request
    /// used (`used` is its number). True when there is a newer one to send
    /// the request with. Requests refused at the same moment share one
    /// reading.
    async fn renew(&self, used: u64) -> bool {
        let Some(renewer) = self.renewer.get() else {
            return false;
        };
        let mut last_read = self.renewing.lock().await;
        if self.renewals.load(Ordering::Acquire) != used {
            // Another request renewed it while this one waited.
            return true;
        }
        if last_read.is_some_and(|at| at.elapsed() < RENEW_PAUSE) {
            return false;
        }
        *last_read = Some(Instant::now());
        let Some(cookies) = renewer().await else {
            return false;
        };
        *self.cookies.write().unwrap_or_else(PoisonError::into_inner) =
            cookies.youtube_only().with_consent();
        self.renewals.fetch_add(1, Ordering::AcqRel);
        true
    }

    fn context(&self) -> Value {
        let mut context = self
            .config
            .innertube_context
            .clone()
            .filter(Value::is_object)
            .unwrap_or_else(|| json!({ "client": {}, "user": {} }));
        if !context.get("client").is_some_and(Value::is_object) {
            context["client"] = json!({});
        }
        let version = self
            .config
            .client_version
            .clone()
            .unwrap_or_else(|| FALLBACK_CLIENT_VERSION.to_string());
        let client = &mut context["client"];
        client["clientName"] = json!(CLIENT_NAME);
        client["clientVersion"] = json!(version);
        // Always English, whatever the account's language: YtFast's own
        // words are English, and the readers tell a song's artist from its
        // album and its play count by YouTube's English words ("Song •
        // Artist • Album • 1.2M plays").
        client["hl"] = json!(LANGUAGE);
        context
    }

    /// The context of another YouTube client: the page's, with the
    /// client's name and version replaced.
    fn context_as(&self, client_name: &str, client_version: &str) -> Value {
        let mut context = self.context();
        context["client"]["clientName"] = json!(client_name);
        context["client"]["clientVersion"] = json!(client_version);
        context
    }

    fn headers(&self) -> HeaderMap {
        let mut headers = HeaderMap::new();
        let mut put = |name: &'static str, value: &str| {
            if let Ok(value) = HeaderValue::from_str(value) {
                headers.insert(HeaderName::from_static(name), value);
            }
        };
        let version = self
            .config
            .client_version
            .as_deref()
            .unwrap_or(FALLBACK_CLIENT_VERSION);
        put("content-type", "application/json");
        put("origin", ORIGIN);
        put("x-origin", ORIGIN);
        put("referer", "https://music.youtube.com/");
        put("x-youtube-client-name", CLIENT_NAME_ID);
        put("x-youtube-client-version", version);
        put(
            "x-goog-authuser",
            &self.config.session_index.unwrap_or(0).to_string(),
        );
        if let Some(page_id) = &self.config.delegated_session_id {
            put("x-goog-pageid", page_id);
        }
        if let Some(visitor) = &self.config.visitor_data {
            put("x-goog-visitor-id", visitor);
        }
        if self.config.logged_in == Some(true) {
            put("x-youtube-bootstrap-logged-in", "true");
        }
        let cookies = self.jar();
        let sids = cookies.sid_cookies(HOST);
        if let Some(signature) = auth::authorization(
            &sids,
            ORIGIN,
            self.config.user_session_id.as_deref(),
            unix_now(),
        ) {
            put("authorization", &signature);
        }
        if let Some(cookie) = cookies.header_for(HOST) {
            put("cookie", &cookie);
        }
        headers
    }

    /// Calls one endpoint (`browse`, `player`, `account/account_menu`...).
    pub async fn call(&self, endpoint: &str, body: Value) -> Result<Value, ApiError> {
        self.call_with(endpoint, &[], body).await
    }

    /// [`Session::call`] as another YouTube client, with the same sign-in:
    /// the request says it comes from `client_name` at `client_version`
    /// (as ytmusicapi does to get timed lyrics, which YouTube sends to its
    /// Android app, `ANDROID_MUSIC`).
    pub async fn call_as(
        &self,
        endpoint: &str,
        body: Value,
        client_name: &str,
        client_version: &str,
    ) -> Result<Value, ApiError> {
        let context = self.context_as(client_name, client_version);
        self.send(endpoint, &[], body, context, false).await
    }

    /// [`Session::call`], with more in the address.
    pub(crate) async fn call_with(
        &self,
        endpoint: &str,
        query: &[(&str, &str)],
        body: Value,
    ) -> Result<Value, ApiError> {
        self.send(endpoint, query, body, self.context(), true).await
    }

    /// [`Session::call`] for a request YouTube also answers with "not signed
    /// in" (HTTP 401) when it only refuses it: joining a playlist the
    /// account is in already. The refusal is given back as it is; the
    /// sign-in is not read again and the request not repeated.
    pub(crate) async fn call_refusable(
        &self,
        endpoint: &str,
        mut body: Value,
    ) -> Result<Value, ApiError> {
        body["context"] = self.context();
        refusal(self.post(&self.address(endpoint), &[], &body).await)
    }

    fn address(&self, endpoint: &str) -> String {
        let mut url = format!("{ORIGIN}/youtubei/v1/{endpoint}?prettyPrint=false");
        if let Some(key) = &self.config.api_key {
            url.push_str("&key=");
            url.push_str(key);
        }
        url
    }

    /// Sends a request, and once more with the sign-in read again when
    /// YouTube did not accept it. `own_client` is a request as the web page
    /// itself, whose replies say whether YouTube saw a signed-in account.
    async fn send(
        &self,
        endpoint: &str,
        query: &[(&str, &str)],
        mut body: Value,
        context: Value,
        own_client: bool,
    ) -> Result<Value, ApiError> {
        if !body.is_object() {
            body = json!({});
        }
        body["context"] = context;
        let url = self.address(endpoint);
        let used = self.renewals.load(Ordering::Acquire);
        let reply = self.post(&url, query, &body).await;
        if !not_accepted(&reply, own_client) {
            return self.noted(reply, own_client);
        }
        let reply = if self.renew(used).await {
            self.post(&url, query, &body).await
        } else {
            reply
        };
        // Still answered as if nobody were signed in, though the browser's
        // sign-in was read again (or could not be): say so, rather than
        // show an empty, signed-out page as the account's.
        if not_accepted(&reply, own_client) {
            return Err(ApiError::SignedOut);
        }
        self.noted(reply, own_client)
    }

    async fn post(
        &self,
        url: &str,
        query: &[(&str, &str)],
        body: &Value,
    ) -> Result<Value, ApiError> {
        let response = self
            .http
            .post(url)
            .query(query)
            .headers(self.headers())
            .json(body)
            .send()
            .await
            .map_err(network)?;
        let status = response.status();
        let text = response.text().await.map_err(network)?;
        if status.as_u16() == 401 {
            return Err(ApiError::SignedOut);
        }
        if !status.is_success() {
            let message = serde_json::from_str::<Value>(&text)
                .ok()
                .and_then(|v| {
                    v.pointer("/error/message")
                        .and_then(Value::as_str)
                        .map(str::to_string)
                })
                .unwrap_or_else(|| "no details".into());
            return Err(ApiError::Http {
                status: status.as_u16(),
                message: redact::urls(&message),
            });
        }
        serde_json::from_str(&text)
            .map_err(|e| ApiError::Unexpected(format!("the reply was not JSON ({e})")))
    }

    /// The signed-in account's name, and the account flags.
    pub async fn account(&self) -> Result<(Option<Account>, AccountFlags), ApiError> {
        let reply = self.call("account/account_menu", json!({})).await?;
        Ok((read::account(&reply), read::account_flags(&reply)))
    }

    /// The raw reply for a browse page (`FEmusic_home`, `VLLM`...).
    pub async fn browse(&self, browse_id: &str) -> Result<Value, ApiError> {
        self.call("browse", json!({ "browseId": browse_id })).await
    }

    async fn track_page(&self, browse_id: &str) -> Result<TrackPage, ApiError> {
        let reply = self.browse(browse_id).await?;
        Ok(TrackPage {
            tracks: read::tracks(&reply),
            more: read::track_continuation(&reply).is_some(),
            flags: read::account_flags(&reply),
        })
    }

    /// The first page of Liked songs (the `LM` playlist).
    pub async fn liked_songs(&self) -> Result<TrackPage, ApiError> {
        self.track_page("VLLM").await
    }

    /// The first page of listening History, newest first.
    pub async fn history(&self) -> Result<TrackPage, ApiError> {
        self.track_page("FEmusic_history").await
    }

    /// Any page, as the app draws it: Home (`FEmusic_home`), an album
    /// (`MPREb_...`), a playlist (`VL...`), an artist (`UC...`), a mood
    /// (with its `params`).
    pub async fn page(&self, browse_id: &str, params: Option<&str>) -> Result<Page, ApiError> {
        Ok(self.long_page(browse_id, params).await?.0)
    }

    /// A page, and where the rest of its songs come from when it is a long
    /// list (a playlist, Liked Music); see [`Session::more_tracks`].
    pub async fn long_page(
        &self,
        browse_id: &str,
        params: Option<&str>,
    ) -> Result<(Page, Option<Continuation>), ApiError> {
        let mut body = json!({ "browseId": browse_id });
        if let Some(params) = params {
            body["params"] = json!(params);
        }
        let reply = self.call("browse", body).await?;
        let mut page = read::page(&reply);
        if browse_id.starts_with("MPRE") {
            page.fill_album_songs(browse_id);
        }
        // Only lists of songs go on (playlists, the library's songs); other
        // pages' tokens load more shelves.
        let more = if browse_id.starts_with("VL") || browse_id == LIBRARY_SONGS {
            read::track_continuation(&reply)
        } else {
            None
        };
        Ok((page, more))
    }

    /// The next songs of a long list, and where the ones after them come
    /// from (`None` at the end).
    pub async fn more_tracks(
        &self,
        from: &Continuation,
    ) -> Result<(Vec<Track>, Option<Continuation>), ApiError> {
        let reply = match from {
            Continuation::Body(token) => {
                self.call("browse", json!({ "continuation": token }))
                    .await?
            }
            Continuation::Address(token) => {
                // As ytmusicapi sends it.
                let query = [("ctoken", token.as_str()), ("continuation", token)];
                self.call_with("browse", &query, json!({})).await?
            }
        };
        Ok((read::tracks(&reply), read::track_continuation(&reply)))
    }

    pub async fn home(&self) -> Result<Page, ApiError> {
        self.page("FEmusic_home", None).await
    }

    /// A page of shelves (Home, Explore, a mood's Home), and where its
    /// next shelves come from: YouTube Music loads them as the page's end
    /// comes into view ([`Session::more_shelves`]).
    pub async fn shelves_page(
        &self,
        browse_id: &str,
        params: Option<&str>,
    ) -> Result<(Page, Option<Continuation>), ApiError> {
        let reply = self.call("browse", shelves_body(browse_id, params)).await?;
        Ok((read::page(&reply), read::shelf_continuation(&reply)))
    }

    /// The next shelves of a page of shelves, and where the ones after
    /// them come from (`None` at the end).
    pub async fn more_shelves(
        &self,
        browse_id: &str,
        params: Option<&str>,
        from: &Continuation,
    ) -> Result<(Vec<Section>, Option<Continuation>), ApiError> {
        let reply = match from {
            Continuation::Body(token) => {
                self.call("browse", json!({ "continuation": token }))
                    .await?
            }
            // As ytmusicapi asks for Home's: the page again, the token in
            // the address.
            Continuation::Address(token) => {
                let query = [("ctoken", token.as_str()), ("continuation", token)];
                self.call_with("browse", &query, shelves_body(browse_id, params))
                    .await?
            }
        };
        Ok((
            read::page(&reply).sections,
            read::shelf_continuation(&reply),
        ))
    }

    /// The playlists saved in the library, in the order `params` asks for
    /// (one of its sort button's, [`read::SortOrder`]), else YouTube's.
    pub async fn library_playlists(&self, params: Option<&str>) -> Result<Page, ApiError> {
        self.library_page("FEmusic_liked_playlists", params).await
    }

    /// One part of the library (`FEmusic_liked_playlists`...), with the
    /// rest of its list: YouTube sends a long one a few dozen items at a
    /// time, as ytmusicapi's `get_library_playlists` reads it. At most
    /// `MAX_LIBRARY_BATCHES` more are asked for; when one of them fails,
    /// the items already read are kept.
    pub(crate) async fn library_page(
        &self,
        browse_id: &str,
        params: Option<&str>,
    ) -> Result<Page, ApiError> {
        let mut body = json!({ "browseId": browse_id });
        if let Some(params) = params {
            body["params"] = json!(params);
        }
        let reply = self.call("browse", body.clone()).await?;
        let mut page = read::page(&reply);
        let mut next = read::item_continuation(&reply);
        for _ in 0..MAX_LIBRARY_BATCHES {
            let Some(from) = next.take() else { break };
            let reply = match &from {
                Continuation::Body(token) => {
                    self.call("browse", json!({ "continuation": token })).await
                }
                Continuation::Address(token) => {
                    let query = [("ctoken", token.as_str()), ("continuation", token)];
                    self.call_with("browse", &query, body.clone()).await
                }
            };
            let reply = match reply {
                Ok(reply) => reply,
                Err(e) => {
                    log::warn!("the rest of the library's {browse_id} did not load: {e}");
                    break;
                }
            };
            let items = read::more_items(&reply);
            if items.is_empty() {
                break;
            }
            page.extend_list(items);
            next = read::item_continuation(&reply);
        }
        Ok(page)
    }

    /// Search results, grouped the way YouTube Music groups them (top
    /// result, songs, albums, artists, playlists...).
    pub async fn search(&self, query: &str) -> Result<Page, ApiError> {
        Ok(read::page(
            &self.call("search", json!({ "query": query })).await?,
        ))
    }

    /// What plays after a song: the playlist or album it came from, or a
    /// radio of similar songs when `playlist_id` is `None` (YouTube
    /// Music's own "Up next"). The body follows ytmusicapi's
    /// `get_watch_playlist`. `songs_first`: see [`read::up_next`].
    pub async fn up_next(
        &self,
        video_id: &str,
        playlist_id: Option<&str>,
        songs_first: bool,
    ) -> Result<UpNext, ApiError> {
        let body = next_body(video_id, playlist_id);
        let reply = self.call("next", body).await?;
        Ok(UpNext {
            tracks: read::up_next(&reply, songs_first),
            title: read::queue_title(&reply),
            chips: read::queue_chips(&reply),
        })
    }

    /// A radio tuned by one of its chips ([`read::QueueChip`]): its list
    /// from the song playing (which comes first), as YouTube Music asks
    /// for it when a chip is chosen.
    pub async fn tuned_radio(
        &self,
        video_id: &str,
        playlist_id: &str,
        params: Option<&str>,
        songs_first: bool,
    ) -> Result<Vec<Track>, ApiError> {
        let mut body = next_body(video_id, Some(playlist_id));
        if let Some(params) = params {
            body["params"] = json!(params);
        }
        Ok(read::up_next(&self.call("next", body).await?, songs_first))
    }

    /// A song's radio as Radar takes it: the same request as its Up next,
    /// songs only ([`read::radio_songs`]).
    pub async fn radio_songs(&self, video_id: &str) -> Result<Vec<Track>, ApiError> {
        let reply = self.call("next", next_body(video_id, None)).await?;
        Ok(read::radio_songs(&reply))
    }

    /// The first songs of the account's My Supermix (about fifty, others
    /// from day to day): YouTube Music puts songs in it that the listener
    /// played often and has not for months. One request, songs only. The mix
    /// is each account's own under the same ID (read on the owner's account,
    /// 24 December 2026: most of its songs liked, none in History).
    pub async fn supermix_songs(&self) -> Result<Vec<Track>, ApiError> {
        const SUPERMIX: &str = "RDTMAK5uy_kset8DisdE7LSD4TNjEVvrKRTmG7a56sY";
        let body = json!({
            "enablePersistentPlaylistPanel": true,
            "isAudioOnly": true,
            "tunerSettingValue": "AUTOMIX_SETTING_NORMAL",
            "playlistId": SUPERMIX,
        });
        Ok(read::radio_songs(&self.call("next", body).await?))
    }

    /// The songs of a playlist or album to play, by its playlist ID
    /// (`OLAK5uy_...`, `PL...`, `RDCLAK...`). YouTube sends a long one in
    /// batches; up to `MAX_QUEUE_BATCHES` more are asked for, as
    /// ytmusicapi's `get_watch_playlist` does. When one of them fails, the
    /// songs already read are kept. With `songs_first`, an album that still
    /// names music videos then has its own playlist read once, which names
    /// its songs ([`Session::album_songs`]).
    pub async fn playlist_queue(
        &self,
        playlist_id: &str,
        songs_first: bool,
    ) -> Result<Vec<Track>, ApiError> {
        let body = json!({
            "enablePersistentPlaylistPanel": true,
            "isAudioOnly": true,
            "tunerSettingValue": "AUTOMIX_SETTING_NORMAL",
            "playlistId": playlist_id,
        });
        let reply = self.call("next", body.clone()).await?;
        let mut tracks = read::up_next(&reply, songs_first);
        let mut next = read::queue_continuation(&reply);
        for _ in 0..MAX_QUEUE_BATCHES {
            let Some(token) = next.take() else { break };
            let query = [("ctoken", token.as_str()), ("continuation", token.as_str())];
            let reply = match self.call_with("next", &query, body.clone()).await {
                Ok(reply) => reply,
                Err(e) => {
                    log::warn!("the rest of a playlist to queue did not load: {e}");
                    break;
                }
            };
            let more = read::up_next(&reply, songs_first);
            if more.is_empty() {
                break;
            }
            tracks.extend(more);
            next = read::queue_continuation(&reply);
        }
        if songs_first && names_videos(playlist_id, &tracks) {
            match self.album_songs(playlist_id, &tracks).await {
                Ok(songs) => {
                    for track in &mut tracks {
                        if let Some((_, song)) = songs.iter().find(|(video, song)| {
                            *video == track.video_id && song.set_video_id == track.set_video_id
                        }) {
                            *track = song.clone();
                        }
                    }
                }
                Err(e) => log::warn!("an album's songs did not load: {e}"),
            }
        }
        Ok(tracks)
    }

    /// The songs of an album whose `rows` are music videos: one request,
    /// for the album's own playlist (`OLAK5uy_...`), which names the songs.
    /// Each with the ID of the video it takes the place of
    /// ([`read::album_songs`]).
    pub async fn album_songs(
        &self,
        playlist_id: &str,
        rows: &[Track],
    ) -> Result<Vec<(String, Track)>, ApiError> {
        let list = self.track_page(&format!("VL{playlist_id}")).await?.tracks;
        let songs = read::album_songs(rows, &list);
        // Counts only, no names: how an account's albums come.
        log::info!(
            "an album's playlist: {} rows, {} videos, {} songs found",
            rows.len(),
            rows.iter().filter(|t| t.is_video()).count(),
            songs.len()
        );
        Ok(songs)
    }

    /// What YouTube says about one song: whether it plays for this account,
    /// its loudness, and where to report listening.
    pub async fn player(&self, video_id: &str) -> Result<PlayerInfo, ApiError> {
        Ok(read::player_info(&self.player_reply(video_id, None).await?))
    }

    /// The whole `player` reply. `sts` is the player code's signature
    /// timestamp ([`crate::direct::signature_timestamp`]); stream addresses
    /// only unlock with the player whose timestamp was sent. Without one,
    /// the placeholder ytmusicapi sends.
    pub async fn player_reply(&self, video_id: &str, sts: Option<u64>) -> Result<Value, ApiError> {
        let sts = sts.unwrap_or_else(|| (unix_now() / 86_400).saturating_sub(1));
        self.call(
            "player",
            json!({
                "videoId": video_id,
                "playbackContext": {
                    "contentPlaybackContext": {
                        "html5Preference": "HTML5_PREF_WANTS",
                        "signatureTimestamp": sts
                    }
                },
                "contentCheckOk": true,
                "racyCheckOk": true,
            }),
        )
        .await
    }

    /// Where YouTube Music's player code is, from the page.
    pub fn player_js_url(&self) -> Option<String> {
        let path = self.config.player_js_url.as_deref()?;
        Some(if path.starts_with("http") {
            path.to_string()
        } else {
            format!("{ORIGIN}{path}")
        })
    }

    /// A public YouTube file as text (the player code). No sign-in is sent.
    pub async fn fetch_text(&self, url: &str) -> Result<String, ApiError> {
        let response = self
            .http
            .get(url)
            .header("Referer", format!("{ORIGIN}/"))
            .send()
            .await
            .map_err(network)?;
        let status = response.status().as_u16();
        if !response.status().is_success() {
            return Err(ApiError::Http {
                status,
                message: "the file could not be fetched".into(),
            });
        }
        response.text().await.map_err(network)
    }

    /// Sends one listening report (see `playreport.rs`). Returns the HTTP
    /// status; YouTube answers 204 when it accepted the report.
    pub async fn send_report(&self, url: &str) -> Result<u16, ApiError> {
        let host = reqwest::Url::parse(url)
            .ok()
            .and_then(|u| u.host_str().map(str::to_string))
            .unwrap_or_default();
        if !(host == "youtube.com" || host.ends_with(".youtube.com")) {
            return Err(ApiError::Unexpected(
                "a report address outside youtube.com".into(),
            ));
        }
        let mut request = self
            .http
            .get(url)
            .header("Referer", "https://music.youtube.com/");
        if let Some(cookie) = self.jar().header_for(&host) {
            request = request.header("Cookie", cookie);
        }
        let response = request.send().await.map_err(network)?;
        Ok(response.status().as_u16())
    }
}

/// Whether the album `playlist_id` (`OLAK5uy_...`) came with music videos
/// among its `rows`, so its own playlist is worth asking for its songs.
pub fn names_videos(playlist_id: &str, rows: &[Track]) -> bool {
    playlist_id.starts_with("OLAK5uy_") && rows.iter().any(Track::is_video)
}

/// Whether YouTube answered as it does when the sign-in sent is no longer
/// accepted: it refused the request, or (to the web page's own requests)
/// replied as if nobody were signed in.
fn not_accepted(reply: &Result<Value, ApiError>, own_client: bool) -> bool {
    match reply {
        Err(ApiError::SignedOut) => true,
        Ok(reply) => own_client && read::account_flags(reply).logged_in == Some(false),
        Err(_) => false,
    }
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// The body of a `next` request for a song: what plays after it (the
/// playlist or album it came from, or a radio of similar songs when
/// `playlist_id` is `None`), and what YouTube says about it. Follows
/// ytmusicapi's `get_watch_playlist`.
pub(crate) fn next_body(video_id: &str, playlist_id: Option<&str>) -> Value {
    let radio = format!("RDAMVM{video_id}");
    json!({
        "enablePersistentPlaylistPanel": true,
        "isAudioOnly": true,
        "tunerSettingValue": "AUTOMIX_SETTING_NORMAL",
        "videoId": video_id,
        "playlistId": playlist_id.unwrap_or(&radio),
        "watchEndpointMusicSupportedConfigs": {
            "watchEndpointMusicConfig": {
                "hasPersistentPlaylistPanel": true,
                "musicVideoType": "MUSIC_VIDEO_TYPE_ATV"
            }
        }
    })
}

/// What [`Session::call_refusable`] makes of an answer: a refused sign-in is
/// a plain refusal.
fn refusal(reply: Result<Value, ApiError>) -> Result<Value, ApiError> {
    if not_accepted(&reply, true) {
        return Err(ApiError::Http {
            status: 401,
            message: "refused".into(),
        });
    }
    reply
}

/// A page's `browse` body: its ID, and its `params` when it has some (a
/// mood's Home).
fn shelves_body(browse_id: &str, params: Option<&str>) -> Value {
    let mut body = json!({ "browseId": browse_id });
    if let Some(params) = params {
        body["params"] = json!(params);
    }
    body
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn session(config: WebConfig) -> Session {
        let cookies = CookieJar::parse_netscape(
            ".youtube.com\tTRUE\t/\tTRUE\t4102444800\tSAPISID\tsap\n\
             #HttpOnly_.youtube.com\tTRUE\t/\tTRUE\t4102444800\tLOGIN_INFO\tlogin\n",
        );
        Session::new(reqwest::Client::new(), cookies, config)
    }

    /// Only an album that came with music videos is asked for its songs.
    #[test]
    fn only_an_album_of_videos_asks_for_its_songs() {
        let row = |kind| Track {
            kind,
            ..Track::default()
        };
        let song = row(read::TrackKind::Song);
        let video = row(read::TrackKind::MusicVideo);
        assert!(names_videos("OLAK5uy_x", &[song.clone(), video.clone()]));
        assert!(!names_videos("OLAK5uy_x", &[song]));
        for playlist in ["PLx", "LM", "RDCLAK5uy_x", "RDAMVMx"] {
            assert!(!names_videos(playlist, std::slice::from_ref(&video)));
        }
    }

    /// A renewer that hands out a sign-in with another `SAPISID`, and
    /// counts how often it was asked.
    fn renewer(asked: Arc<AtomicU64>, answer: bool) -> Renewer {
        Arc::new(move || -> Renewing {
            asked.fetch_add(1, Ordering::AcqRel);
            Box::pin(async move {
                answer.then(|| {
                    CookieJar::parse_netscape(
                        ".youtube.com\tTRUE\t/\tTRUE\t4102444800\tSAPISID\trenewed\n\
                         .bank.example\tTRUE\t/\tTRUE\t4102444800\tsession\tsecret\n",
                    )
                })
            })
        })
    }

    #[tokio::test]
    async fn a_refused_sign_in_is_read_again_once() {
        let s = session(WebConfig::default());
        // Without a way to read it again, nothing changes.
        assert!(!s.renew_sign_in(s.sign_in_number()).await);

        let asked = Arc::new(AtomicU64::new(0));
        s.renew_with(renewer(Arc::clone(&asked), true));
        assert!(s.renew(0).await);
        let cookie = s.headers()["cookie"].to_str().unwrap().to_string();
        assert!(cookie.contains("SAPISID=renewed"));
        // Only YouTube's cookies are kept from what was read.
        assert!(!cookie.contains("secret"));
        // A request refused before the renewal goes again without another
        // reading; one refused with the renewed sign-in waits its turn.
        assert!(s.renew(0).await);
        assert!(!s.renew(1).await);
        assert_eq!(asked.load(Ordering::Acquire), 1);
    }

    #[tokio::test]
    async fn a_sign_in_that_cannot_be_read_again_stays() {
        let s = session(WebConfig::default());
        let asked = Arc::new(AtomicU64::new(0));
        s.renew_with(renewer(Arc::clone(&asked), false));
        assert!(!s.renew_sign_in(s.sign_in_number()).await);
        assert!(!s.renew_sign_in(s.sign_in_number()).await);
        assert_eq!(asked.load(Ordering::Acquire), 1);
        assert!(
            s.headers()["cookie"]
                .to_str()
                .unwrap()
                .contains("SAPISID=sap")
        );
    }

    #[tokio::test]
    async fn yt_dlp_refused_after_a_renewal_tries_the_newer_sign_in() {
        let s = session(WebConfig::default());
        let asked = Arc::new(AtomicU64::new(0));
        s.renew_with(renewer(Arc::clone(&asked), true));
        // yt-dlp is handed the sign-in, then another request renews it.
        let handed = s.sign_in_number();
        assert!(s.renew(handed).await);
        // yt-dlp's refusal of the older one needs no reading of its own
        // (which the once-a-minute pause would refuse): the newer one is
        // there to try.
        assert!(s.renew_sign_in(handed).await);
        assert_eq!(asked.load(Ordering::Acquire), 1);
    }

    #[test]
    fn knows_a_reply_to_a_stale_sign_in() {
        let signed_out = json!({ "responseContext": { "serviceTrackingParams": [
            { "service": "GFEEDBACK", "params": [{ "key": "logged_in", "value": "0" }] }
        ] } });
        let signed_in = json!({ "responseContext": { "serviceTrackingParams": [
            { "service": "GFEEDBACK", "params": [{ "key": "logged_in", "value": "1" }] }
        ] } });
        assert!(not_accepted(&Err(ApiError::SignedOut), false));
        assert!(not_accepted(&Ok(signed_out.clone()), true));
        // Another client's replies are not read for this.
        assert!(!not_accepted(&Ok(signed_out), false));
        assert!(!not_accepted(&Ok(signed_in), true));
        assert!(!not_accepted(&Ok(json!({})), true));
        assert!(!not_accepted(&Err(ApiError::Network("x".into())), true));
    }

    /// A reply to the web page's own request, with YouTube's two flags.
    pub(crate) fn flagged(logged_in: &str, premium: &str) -> Result<Value, ApiError> {
        Ok(json!({ "responseContext": { "serviceTrackingParams": [
                { "service": "GFEEDBACK", "params": [
                    { "key": "logged_in", "value": logged_in },
                    { "key": "has_unlimited_entitlement", "value": premium }
                ] }
            ] } }))
    }

    #[test]
    fn a_reply_says_when_the_account_has_no_premium() {
        let s = session(WebConfig::default());
        assert!(!s.lacks_premium(), "not known yet");
        let _ = s.noted(Ok(json!({})), true);
        let _ = s.noted(flagged("0", "False"), true);
        let _ = s.noted(flagged("1", "False"), false);
        assert!(!s.lacks_premium(), "none of these is about the account");
        assert!(s.noted(flagged("1", "False"), true).is_ok());
        assert!(s.lacks_premium());
    }

    /// One odd reply must never take the music from somebody who pays.
    #[test]
    fn an_account_seen_with_premium_keeps_it() {
        let s = session(WebConfig::default());
        let _ = s.noted(flagged("1", "False"), true);
        let _ = s.noted(flagged("1", "True"), true);
        assert!(!s.lacks_premium(), "Premium bought meanwhile");
        let _ = s.noted(flagged("1", "False"), true);
        assert!(!s.lacks_premium());
    }

    #[test]
    fn a_refused_join_does_not_sign_out() {
        for refused in [
            refusal(Err(ApiError::SignedOut)),
            refusal(Ok(json!({ "responseContext": { "serviceTrackingParams": [
                { "service": "GFEEDBACK", "params": [{ "key": "logged_in", "value": "0" }] }
            ] } }))),
        ] {
            assert!(matches!(refused, Err(ApiError::Http { status: 401, .. })));
        }
        assert!(refusal(Ok(json!({ "status": "STATUS_SUCCEEDED" }))).is_ok());
    }

    #[test]
    fn headers_follow_the_page_config() {
        let s = session(WebConfig {
            client_version: Some("1.20261001.01.00".into()),
            session_index: Some(2),
            delegated_session_id: Some("brand".into()),
            visitor_data: Some("visitor".into()),
            logged_in: Some(true),
            user_session_id: Some("user".into()),
            ..WebConfig::default()
        });
        let h = s.headers();
        assert_eq!(h["x-goog-authuser"], "2");
        assert_eq!(h["x-goog-pageid"], "brand");
        assert_eq!(h["x-goog-visitor-id"], "visitor");
        assert_eq!(h["x-youtube-client-version"], "1.20261001.01.00");
        assert_eq!(h["x-youtube-bootstrap-logged-in"], "true");
        let auth = h["authorization"].to_str().unwrap();
        assert!(auth.starts_with("SAPISIDHASH ") && auth.ends_with("_u"));
        assert!(h["cookie"].to_str().unwrap().contains("LOGIN_INFO=login"));
    }

    #[test]
    fn defaults_without_a_page_config() {
        let s = session(WebConfig::default());
        let h = s.headers();
        assert_eq!(h["x-goog-authuser"], "0");
        assert!(h.get("x-goog-pageid").is_none());
        let context = s.context();
        assert_eq!(context["client"]["clientName"], "WEB_REMIX");
        assert_eq!(context["client"]["clientVersion"], FALLBACK_CLIENT_VERSION);
        assert_eq!(context["client"]["hl"], "en");
    }

    #[test]
    fn context_keeps_the_page_context() {
        let s = session(WebConfig {
            client_version: Some("1.2".into()),
            innertube_context: Some(json!({
                "client": { "clientName": "WEB_REMIX", "hl": "de", "gl": "AU", "visitorData": "v" },
                "user": { "lockedSafetyMode": false }
            })),
            ..WebConfig::default()
        });
        let context = s.context();
        // The account's country stays; the language is always English,
        // which the readers understand.
        assert_eq!(context["client"]["hl"], "en");
        assert_eq!(context["client"]["gl"], "AU");
        assert_eq!(context["client"]["clientVersion"], "1.2");
        assert_eq!(context["user"]["lockedSafetyMode"], false);
    }

    #[test]
    fn another_client_keeps_the_rest_of_the_context() {
        let s = session(WebConfig {
            client_version: Some("1.2".into()),
            innertube_context: Some(json!({
                "client": { "clientName": "WEB_REMIX", "hl": "de", "visitorData": "v" },
                "user": { "lockedSafetyMode": false }
            })),
            ..WebConfig::default()
        });
        let context = s.context_as("ANDROID_MUSIC", "7.21.50");
        assert_eq!(context["client"]["clientName"], "ANDROID_MUSIC");
        assert_eq!(context["client"]["clientVersion"], "7.21.50");
        assert_eq!(context["client"]["hl"], "en");
        assert_eq!(context["client"]["visitorData"], "v");
        assert_eq!(context["user"]["lockedSafetyMode"], false);
        // The usual calls are unchanged.
        assert_eq!(s.context()["client"]["clientName"], "WEB_REMIX");
        // Without a page config too.
        let bare = session(WebConfig::default()).context_as("ANDROID_MUSIC", "7.21.50");
        assert_eq!(bare["client"]["clientName"], "ANDROID_MUSIC");
    }

    #[test]
    fn next_bodies() {
        let radio = next_body("abcdefghijk", None);
        assert_eq!(radio["videoId"], "abcdefghijk");
        assert_eq!(radio["playlistId"], "RDAMVMabcdefghijk");
        assert_eq!(radio["isAudioOnly"], true);
        assert_eq!(
            radio["watchEndpointMusicSupportedConfigs"]["watchEndpointMusicConfig"]["musicVideoType"],
            "MUSIC_VIDEO_TYPE_ATV"
        );
        let album = next_body("abcdefghijk", Some("OLAK5uy_x"));
        assert_eq!(album["playlistId"], "OLAK5uy_x");
    }
}
