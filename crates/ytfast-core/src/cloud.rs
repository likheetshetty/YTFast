//! The listener's records kept where all their computers reach them: a
//! database of their own at Turso (free), one row for each computer.
//!
//! A record is shrunk and locked (AES-256-GCM) before it leaves the
//! computer, with a key only the listener's computers have, so the database
//! holds nothing that can be read. A computer writes only its own row and
//! reads the others' ([`crate::together`]).
//!
//! The database's key, the lock's and the address ([`Link`]) are secrets:
//! never in a message, a log or a setting.

use std::io::{Read, Write};

use base64::Engine;
use base64::engine::general_purpose::{STANDARD_NO_PAD, URL_SAFE_NO_PAD};
use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use rand::TryRngCore;
use ring::aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::radar::Listening;

/// How a link code begins, so another text is not taken for one.
const CODE: &str = "ytfast-link-";
/// A row's shape: another one is left alone.
const SHAPE: u8 = 1;
/// No record is anywhere near this large, opened up.
const MOST: u64 = 64 * 1024 * 1024;

const TABLE: &str = "CREATE TABLE IF NOT EXISTS ytfast_records \
    (computer TEXT PRIMARY KEY, version INTEGER NOT NULL, record BLOB NOT NULL)";

/// What reaches the listener's records, and opens them.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Link {
    #[serde(rename = "a")]
    address: String,
    #[serde(rename = "t")]
    token: String,
    #[serde(rename = "k")]
    key: String,
}

impl std::fmt::Debug for Link {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Link(hidden)")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CloudError {
    #[error("That is not a Turso address. It looks like libsql://name-you.turso.io")]
    Address,
    #[error("That is not a link code of YTFast.")]
    Code,
    #[error("Turso did not accept the key.")]
    Refused,
    #[error("Turso could not be reached.")]
    Unreachable,
    #[error("Turso answered with a problem ({0}).")]
    Answer(String),
    #[error(
        "The records there are locked with another key. Use the link code of your other computer."
    )]
    Locked,
}

impl Link {
    /// The first computer's: the database as Turso shows it, and a new lock.
    pub fn new(address: &str, token: &str) -> Result<Self, CloudError> {
        let mut key = [0u8; 32];
        rand::rngs::OsRng
            .try_fill_bytes(&mut key)
            .map_err(|_| CloudError::Answer("no random numbers".into()))?;
        Self {
            address: host(address)?,
            token: token.trim().into(),
            key: URL_SAFE_NO_PAD.encode(key),
        }
        .checked()
    }

    /// Another computer's, from the first one's code.
    pub fn from_code(code: &str) -> Result<Self, CloudError> {
        let code: String = code.split_whitespace().collect();
        let body = code.strip_prefix(CODE).ok_or(CloudError::Code)?;
        let bytes = URL_SAFE_NO_PAD.decode(body).map_err(|_| CloudError::Code)?;
        let link: Self = serde_json::from_slice(&bytes).map_err(|_| CloudError::Code)?;
        // (The key must go nowhere but to Turso, whatever the code says.)
        let address = host(&link.address).map_err(|_| CloudError::Code)?;
        Self { address, ..link }.checked()
    }

    pub fn code(&self) -> String {
        let bytes = serde_json::to_vec(self).unwrap_or_default();
        format!("{CODE}{}", URL_SAFE_NO_PAD.encode(bytes))
    }

    fn checked(self) -> Result<Self, CloudError> {
        let plain = |c: char| c.is_ascii_alphanumeric() || "-_.".contains(c);
        if self.token.is_empty() || !self.token.chars().all(plain) {
            return Err(CloudError::Refused);
        }
        self.lock().map(|_| self)
    }

    fn lock(&self) -> Result<LessSafeKey, CloudError> {
        let key = URL_SAFE_NO_PAD
            .decode(&self.key)
            .map_err(|_| CloudError::Code)?;
        let key = UnboundKey::new(&AES_256_GCM, &key).map_err(|_| CloudError::Code)?;
        Ok(LessSafeKey::new(key))
    }

    fn seal(&self, computer: &str, record: &Listening) -> Result<Vec<u8>, CloudError> {
        let wrong = |_| CloudError::Answer("the record could not be locked".into());
        let mut small = GzEncoder::new(Vec::new(), Compression::default());
        let json = serde_json::to_vec(record).map_err(|e| wrong(e.into()))?;
        small.write_all(&json).map_err(wrong)?;
        let mut bytes = small.finish().map_err(wrong)?;
        let mut nonce = [0u8; NONCE_LEN];
        rand::rngs::OsRng
            .try_fill_bytes(&mut nonce)
            .map_err(|_| CloudError::Answer("no random numbers".into()))?;
        self.lock()?
            .seal_in_place_append_tag(
                Nonce::assume_unique_for_key(nonce),
                Aad::from(computer.as_bytes()),
                &mut bytes,
            )
            .map_err(|_| CloudError::Answer("the record could not be locked".into()))?;
        let mut sealed = vec![SHAPE];
        sealed.extend(nonce);
        sealed.extend(bytes);
        Ok(sealed)
    }

    /// `None`: a newer YTFast's, which this one cannot read.
    fn open(&self, computer: &str, sealed: &[u8]) -> Result<Option<Listening>, CloudError> {
        let Some((&SHAPE, rest)) = sealed.split_first() else {
            return Ok(None);
        };
        let (nonce, bytes) = rest.split_at_checked(NONCE_LEN).ok_or(CloudError::Locked)?;
        let nonce = Nonce::try_assume_unique_for_key(nonce).map_err(|_| CloudError::Locked)?;
        let mut bytes = bytes.to_vec();
        let small = self
            .lock()?
            .open_in_place(nonce, Aad::from(computer.as_bytes()), &mut bytes)
            .map_err(|_| CloudError::Locked)?;
        let mut json = Vec::new();
        let read = GzDecoder::new(&*small).take(MOST).read_to_end(&mut json);
        Ok(read.ok().and_then(|_| serde_json::from_slice(&json).ok()))
    }
}

/// The host of a Turso database, as its page shows it.
fn host(address: &str) -> Result<String, CloudError> {
    let address = address.trim().trim_end_matches('/');
    let name = ["libsql://", "turso://", "https://"]
        .iter()
        .find_map(|scheme| address.strip_prefix(scheme))
        .unwrap_or(address)
        .to_ascii_lowercase();
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '.';
    let good = name.ends_with(".turso.io") && name.len() > 9 && name.chars().all(plain);
    good.then_some(name).ok_or(CloudError::Address)
}

/// One computer's row, as last read or written.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub computer: String,
    pub version: i64,
    pub record: Listening,
}

pub struct Cloud {
    http: reqwest::Client,
    link: Link,
    base: String,
}

impl Cloud {
    pub fn new(http: reqwest::Client, link: Link) -> Self {
        let base = format!("https://{}", link.address);
        Self { http, link, base }
    }

    /// Writes this computer's record.
    pub async fn write(&self, computer: &str, record: &Listening) -> Result<(), CloudError> {
        let sealed = self.link.seal(computer, record)?;
        let sql = "INSERT INTO ytfast_records VALUES (?, CAST(strftime('%s', 'now') AS INTEGER), ?) ON CONFLICT(computer) \
            DO UPDATE SET version = version + 1, record = excluded.record";
        let blob = json!({"type": "blob", "base64": STANDARD_NO_PAD.encode(sealed)});
        self.run(vec![(TABLE, vec![]), (sql, vec![text(computer), blob])])
            .await
            .map(|_| ())
    }

    /// The other computers' records: of `known`, only those changed since
    /// are fetched again. One gone there is gone here.
    pub async fn others(&self, computer: &str, known: &[Row]) -> Result<Vec<Row>, CloudError> {
        let list = "SELECT computer, version FROM ytfast_records WHERE computer <> ?";
        let rows = self
            .run(vec![(TABLE, vec![]), (list, vec![text(computer)])])
            .await?;
        let mut others = Vec::new();
        for row in &rows {
            let (Some(name), Some(version)) = (row[0]["value"].as_str(), integer(&row[1])) else {
                continue;
            };
            if let Some(same) = known
                .iter()
                .find(|k| k.computer == name && k.version == version)
            {
                others.push(same.clone());
                continue;
            }
            let one = "SELECT version, record FROM ytfast_records WHERE computer = ?";
            let found = self.run(vec![(one, vec![text(name)])]).await?;
            let Some(row) = found.first() else { continue };
            let sealed = row[1]["base64"].as_str().unwrap_or_default();
            let sealed = STANDARD_NO_PAD
                .decode(sealed.trim_end_matches('='))
                .map_err(|_| CloudError::Answer("a record could not be read".into()))?;
            if let Some(record) = self.link.open(name, &sealed)? {
                others.push(Row {
                    computer: name.into(),
                    version: integer(&row[0]).unwrap_or(version),
                    record,
                });
            }
        }
        Ok(others)
    }

    /// This computer's record gone from there.
    pub async fn remove(&self, computer: &str) -> Result<(), CloudError> {
        let sql = "DELETE FROM ytfast_records WHERE computer = ?";
        self.run(vec![(TABLE, vec![]), (sql, vec![text(computer)])])
            .await
            .map(|_| ())
    }

    /// Runs these, and gives the last one's rows.
    async fn run(&self, statements: Vec<(&str, Vec<Value>)>) -> Result<Vec<Value>, CloudError> {
        let count = statements.len();
        let mut requests: Vec<Value> = statements
            .into_iter()
            .map(|(sql, args)| json!({"type": "execute", "stmt": {"sql": sql, "args": args}}))
            .collect();
        requests.push(json!({"type": "close"}));
        let answer = self
            .http
            .post(format!("{}/v2/pipeline", self.base))
            .bearer_auth(&self.link.token)
            .json(&json!({"requests": requests}))
            .send()
            .await
            .map_err(|_| CloudError::Unreachable)?;
        match answer.status().as_u16() {
            200 => {}
            401 | 403 => return Err(CloudError::Refused),
            status => return Err(CloudError::Answer(status.to_string())),
        }
        let answer: Value = answer.json().await.map_err(|_| CloudError::Unreachable)?;
        let mut rows = Vec::new();
        for n in 0..count {
            let result = &answer["results"][n];
            if result["type"] != "ok" {
                let code = result["error"]["code"].as_str().unwrap_or("no answer");
                return Err(CloudError::Answer(code.chars().take(40).collect()));
            }
            rows = result["response"]["result"]["rows"]
                .as_array()
                .cloned()
                .unwrap_or_default();
        }
        Ok(rows)
    }
}

fn text(value: &str) -> Value {
    json!({"type": "text", "value": value})
}

fn integer(value: &Value) -> Option<i64> {
    let value = &value["value"];
    value.as_i64().or_else(|| value.as_str()?.parse().ok())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::{Arc, Mutex};

    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    use super::*;
    use crate::radar::Ending;
    use crate::read::Track;

    type Rows = Arc<Mutex<BTreeMap<String, (i64, String)>>>;

    fn link() -> Link {
        Link::new("libsql://radar-me.turso.io", "eyJ.a-b_c").unwrap()
    }

    fn record(id: &str) -> Listening {
        let mut record = Listening::default();
        let track = Track {
            video_id: id.into(),
            title: format!("A quiet title {id}"),
            ..Track::default()
        };
        record.played(&track, 200., 200., Ending::Finished, 1_798_000_000);
        record
    }

    /// A made-up Turso: the four statements used here, over its web format.
    async fn turso(rows: Rows, token: &'static str) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let mut got = Vec::new();
                let body = loop {
                    let mut buf = [0; 8192];
                    let n = socket.read(&mut buf).await.unwrap();
                    got.extend(&buf[..n]);
                    let words = String::from_utf8_lossy(&got).to_string();
                    let Some((head, body)) = words.split_once("\r\n\r\n") else {
                        continue;
                    };
                    let head = head.to_lowercase();
                    let length = head
                        .lines()
                        .find_map(|l| l.strip_prefix("content-length: "))
                        .unwrap();
                    if body.len() >= length.parse().unwrap() {
                        let key = format!("bearer {}", token.to_lowercase());
                        break head.contains(&key).then(|| body.to_string());
                    }
                };
                let (status, reply) = match body {
                    None => ("401 Unauthorized", json!({})),
                    Some(body) => {
                        let asked: Value = serde_json::from_str(&body).unwrap();
                        let asked = asked["requests"].as_array().unwrap();
                        let results: Vec<Value> = asked.iter().map(|r| answer(&rows, r)).collect();
                        ("200 OK", json!({"results": results}))
                    }
                };
                let reply = reply.to_string();
                let head = format!(
                    "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                    reply.len()
                );
                socket.write_all((head + &reply).as_bytes()).await.unwrap();
            }
        });
        base
    }

    fn answer(rows: &Rows, request: &Value) -> Value {
        let mut rows = rows.lock().unwrap();
        let sql = request["stmt"]["sql"].as_str().unwrap_or("");
        let args = &request["stmt"]["args"];
        let name = args[0]["value"].as_str().unwrap_or("").to_string();
        let number = |n: &i64| json!({"type": "integer", "value": n.to_string()});
        let out: Vec<Value> = if sql.starts_with("INSERT") {
            let version = rows.get(&name).map_or(1, |(v, _)| v + 1);
            let blob = args[1]["base64"].as_str().unwrap().to_string();
            rows.insert(name, (version, blob));
            vec![]
        } else if sql.starts_with("DELETE") {
            rows.remove(&name);
            vec![]
        } else if sql.starts_with("SELECT computer") {
            rows.iter()
                .filter(|(n, _)| **n != name)
                .map(|(n, (v, _))| json!([text(n), number(v)]))
                .collect()
        } else if sql.starts_with("SELECT version") {
            rows.get(&name)
                .map(|(v, b)| json!([number(v), {"type": "blob", "base64": b}]))
                .into_iter()
                .collect()
        } else {
            vec![]
        };
        json!({"type": "ok", "response": {"type": "execute", "result": {"rows": out}}})
    }

    fn cloud(base: &str, link: &Link) -> Cloud {
        Cloud {
            base: base.into(),
            ..Cloud::new(crate::net::api_client(), link.clone())
        }
    }

    #[tokio::test]
    async fn each_computer_reads_the_others() {
        let rows = Rows::default();
        let base = turso(rows.clone(), "eyJ.a-b_c").await;
        let link = link();
        let (one, two) = (cloud(&base, &link), cloud(&base, &link));
        one.write("windows", &record("w")).await.unwrap();
        assert!(one.others("windows", &[]).await.unwrap().is_empty());
        let seen = two.others("mac", &[]).await.unwrap();
        assert_eq!((seen.len(), &seen[0].record), (1, &record("w")));
        // Unchanged, it is not fetched again (its row could not be opened).
        rows.lock().unwrap().get_mut("windows").unwrap().1 = "AA".into();
        assert_eq!(two.others("mac", &seen).await.unwrap(), seen);
        one.write("windows", &record("w2")).await.unwrap();
        let again = two.others("mac", &seen).await.unwrap();
        assert_eq!(again[0].record, record("w2"));
        // Nothing there can be read, nor passed off as another computer's.
        let sealed = rows.lock().unwrap()["windows"].1.clone();
        let bytes = STANDARD_NO_PAD.decode(&sealed).unwrap();
        assert!(!String::from_utf8_lossy(&bytes).contains("quiet"));
        rows.lock().unwrap().insert("x".into(), (1, sealed));
        assert_eq!(two.others("mac", &[]).await, Err(CloudError::Locked));
        rows.lock().unwrap().remove("x");
        one.remove("windows").await.unwrap();
        assert!(two.others("mac", &again).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn problems_are_told_apart_and_say_no_secret() {
        let base = turso(Rows::default(), "another").await;
        let refused = cloud(&base, &link()).write("a", &record("a")).await;
        assert_eq!(refused, Err(CloudError::Refused));
        let gone = cloud("http://127.0.0.1:9", &link());
        assert_eq!(gone.others("a", &[]).await, Err(CloudError::Unreachable));
        assert!(!format!("{:?}", link()).contains("eyJ"));
    }

    #[test]
    fn a_link_code_makes_the_same_link_and_only_to_turso() {
        let link = link();
        let code = link.code();
        let (a, b) = code.split_at(30);
        assert_eq!(Link::from_code(&format!(" {a}\n{b} ")).unwrap(), link);
        assert_eq!(Link::from_code("hello"), Err(CloudError::Code));
        let elsewhere = Link {
            address: "evil.example".into(),
            ..link
        };
        assert_eq!(Link::from_code(&elsewhere.code()), Err(CloudError::Code));
        for bad in [
            "",
            "x.example",
            ".turso.io",
            "https://a.turso.io/x",
            "u@a.turso.io",
        ] {
            assert_eq!(Link::new(bad, "t"), Err(CloudError::Address), "{bad}");
        }
    }
}
