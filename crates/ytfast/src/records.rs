//! The backend's side of one Radar on the listener's computers
//! ([`ytfast_core::cloud`]): the link, kept in the computer's own password
//! store, and the records read and written through it. (The window's side:
//! `app/linked.rs`.)

use tokio::sync::Mutex;
use ytfast_core::cloud::{Cloud, CloudError, Link, Row};
use ytfast_core::radar::Listening;

/// How a computer is linked.
pub enum How {
    /// The first: the database's address and its key.
    Database { address: String, token: String },
    /// Another, by the first one's code.
    Code(String),
}

pub enum Ask {
    /// Links this computer, writes its record and reads the others'.
    Link { how: How, record: Box<Listening> },
    /// Writes the record, when it changed, and reads the others'.
    Sync { record: Option<Box<Listening>> },
    /// Takes this computer's record away, and forgets the link.
    Unlink,
    /// The code for another computer.
    Code,
}

pub enum Told {
    /// The others' records, as they now are; `wrote` when this computer's
    /// is there as given.
    Records {
        others: Vec<Listening>,
        wrote: bool,
    },
    Failed(String),
    /// The link was not taken away, or its code not read.
    NotDone(String),
    /// `removed`: this computer's record is gone from there too.
    Unlinked {
        removed: bool,
    },
    Code(String),
}

#[derive(Default)]
pub struct Records {
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    link: Option<Link>,
    known: Vec<Row>,
}

impl Records {
    /// Does what is asked, one thing at a time.
    pub async fn answer(&self, computer: &str, ask: Ask) -> Told {
        let mut state = self.state.lock().await;
        let syncs = matches!(ask, Ask::Link { .. } | Ask::Sync { .. });
        match state.answer(computer, ask).await {
            Ok(told) => told,
            Err(e) => {
                log::warn!("the shared Radar: {e}");
                if syncs {
                    Told::Failed(e)
                } else {
                    Told::NotDone(e)
                }
            }
        }
    }
}

impl State {
    async fn answer(&mut self, computer: &str, ask: Ask) -> Result<Told, String> {
        match ask {
            Ask::Link { how, mut record } => {
                let link = match how {
                    How::Database { address, token } => Link::new(&address, &token),
                    How::Code(code) => Link::from_code(&code),
                }
                .map_err(says)?;
                let cloud = Cloud::new(ytfast_core::net::api_client(), link.clone());
                // (Read first: with another lock's records there, nothing of
                // this computer's is written.)
                let known = cloud.others(computer, &[]).await.map_err(says)?;
                let forgotten = known.iter().map(|row| row.record.forgotten()).max();
                record.joins_at(forgotten.unwrap_or(0));
                cloud.write(computer, &record).await.map_err(says)?;
                let code = link.code();
                store(move |entry| entry.set_password(&code)).await?;
                self.link = Some(link);
                self.known = known;
                Ok(self.records(true))
            }
            Ask::Sync { record } => {
                let cloud = Cloud::new(ytfast_core::net::api_client(), self.link().await?);
                let wrote = record.is_some();
                if let Some(record) = record {
                    cloud.write(computer, &record).await.map_err(says)?;
                }
                self.known = cloud.others(computer, &self.known).await.map_err(says)?;
                Ok(self.records(wrote))
            }
            Ask::Unlink => {
                // (With Turso gone too, the link goes all the same.)
                let mut removed = false;
                if let Ok(link) = self.link().await {
                    let cloud = Cloud::new(ytfast_core::net::api_client(), link);
                    match cloud.remove(computer).await {
                        Ok(()) => removed = true,
                        Err(e) => log::warn!("this computer's record stays at Turso: {e}"),
                    }
                }
                store(|entry| match entry.delete_credential() {
                    Err(keyring::Error::NoEntry) => Ok(()),
                    result => result,
                })
                .await?;
                *self = Self::default();
                Ok(Told::Unlinked { removed })
            }
            Ask::Code => Ok(Told::Code(self.link().await?.code())),
        }
    }

    fn records(&self, wrote: bool) -> Told {
        Told::Records {
            others: self.known.iter().map(|row| row.record.clone()).collect(),
            wrote,
        }
    }

    async fn link(&mut self) -> Result<Link, String> {
        if let Some(link) = &self.link {
            return Ok(link.clone());
        }
        let code = store(|entry| entry.get_password()).await?;
        let link = Link::from_code(&code).map_err(says)?;
        self.link = Some(link.clone());
        Ok(link)
    }
}

fn says(e: CloudError) -> String {
    e.to_string()
}

/// The link's place in the computer's password store (Windows' Credential
/// Manager, a Mac's Keychain), off the network's threads: it may wait.
async fn store<T: Send + 'static>(
    act: impl FnOnce(&keyring::Entry) -> keyring::Result<T> + Send + 'static,
) -> Result<T, String> {
    tokio::task::spawn_blocking(move || {
        let entry = keyring::Entry::new("YTFast", "shared-radar")?;
        act(&entry)
    })
    .await
    .map_err(|_| "The password store did not answer.".to_string())?
    // (Its own words may say more than they should.)
    .map_err(|_| "This computer\u{2019}s password store could not be used.".to_string())
}

#[cfg(test)]
mod tests {
    /// The computer's real password store, with an entry of the test's own
    /// that it takes away again; only when `YTFAST_TEST_STORE` is set. As
    /// long as a link's code may be.
    #[test]
    fn the_password_store_itself() {
        if std::env::var_os("YTFAST_TEST_STORE").is_none() {
            return;
        }
        let entry = keyring::Entry::new("YTFast test", "shared-radar").unwrap();
        let words = "x".repeat(900);
        entry.set_password(&words).unwrap();
        let kept = entry.get_password();
        entry.delete_credential().unwrap();
        assert_eq!(kept.unwrap(), words);
        assert!(matches!(entry.get_password(), Err(keyring::Error::NoEntry)));
    }
}
