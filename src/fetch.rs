use std::{future::Future, time::Duration};

use reqwest::header::{ACCEPT, USER_AGENT};

use crate::Error;

pub(crate) const JSON: &str = "application/json";
pub(crate) const HTML: &str = "text/html";

const TIMEOUT: Duration = Duration::from_secs(15);

const USER_AGENTS: [&str; 2] = [
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36",
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36",
];

/// The one network call the server makes. Tests swap in a scripted fake.
pub trait Fetch: Send + Sync + 'static {
    /// GETs `url` and returns the body of a 2xx response.
    fn get(&self, url: &str, accept: &'static str) -> impl Future<Output = Result<String, Error>> + Send;
}

/// [`Fetch`] over HTTPS, with an explicit timeout and no retries.
pub struct Http {
    client: reqwest::Client,
}

impl Http {
    pub fn new() -> Result<Self, Error> {
        let client =
            reqwest::Client::builder().timeout(TIMEOUT).build().map_err(|e| Error::Transport(e.to_string()))?;
        Ok(Self { client })
    }
}

impl Fetch for Http {
    async fn get(&self, url: &str, accept: &'static str) -> Result<String, Error> {
        let response = self
            .client
            .get(url)
            .header(USER_AGENT, USER_AGENTS[fastrand::usize(..USER_AGENTS.len())])
            .header(ACCEPT, accept)
            .send()
            .await
            .map_err(|e| Error::Transport(e.to_string()))?;
        let status = response.status();
        if !status.is_success() {
            return Err(Error::Status(status.as_u16()));
        }
        response.text().await.map_err(|e| Error::Transport(e.to_string()))
    }
}
