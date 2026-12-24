use std::{env, time::Duration};

use anyhow::{Context, anyhow};
use log::warn;
use reqwest::{Client, RequestBuilder, StatusCode};
use tokio_retry::{
    RetryIf,
    strategy::{ExponentialBackoff, jitter},
};

use crate::location::Location;

const WEBSITE_URL: &str = "sunn.cloudsftp.de";
const EMAIL: &str = "me@cloudsftp.de";

#[derive(Clone)]
pub struct OverpassProvider {
    client: Client,
    kind: ProviderKind,
}

#[derive(Clone)]
pub enum ProviderKind {
    FOSSGIS,
    Kumi,
    OverpassCH { key: String },
}

fn get_api_key() -> anyhow::Result<String> {
    env::var("OVERPASS_API_KEY").context("could not get overpass API key")
}

impl ProviderKind {
    fn new() -> anyhow::Result<Self> {
        let identifier = env::var("OVERPASS_PROVIDER").unwrap_or_else(|_| String::from("FOSSGIS"));

        Ok(match identifier.as_str() {
            "FOSSGIS" => Self::FOSSGIS,
            "Kumi" => Self::Kumi,
            "OverpassCH" => {
                let key = get_api_key()?;
                Self::OverpassCH { key }
            }
            unknown => return Err(anyhow!("unknown overpass provider: {unknown}")),
        })
    }

    fn url(&self) -> String {
        String::from(match self {
            Self::FOSSGIS => "https://overpass-api.de/api/interpreter",
            Self::Kumi => "https://overpass.private.coffee/api/interpreter",
            Self::OverpassCH { .. } => "https://api.overpass.ch/v1/interpreter",
        })
    }
}

impl OverpassProvider {
    pub fn new() -> anyhow::Result<Self> {
        Ok(Self {
            client: Client::builder()
                .connect_timeout(Duration::from_secs(5))
                .timeout(Duration::from_secs(200))
                .build()
                .context("could not build client")?,
            kind: ProviderKind::new().context("could not get overpass provider kind")?,
        })
    }

    fn build_request(&self, lower_left: &Location, upper_right: &Location) -> RequestBuilder {
        let body = format!(
            "nwr({},{},{},{})->.all;
        (
            node.all[amenity=bench];
            node.all[bench=yes];
        );
        out meta;",
            lower_left.lat, lower_left.lon, upper_right.lat, upper_right.lon,
        );

        let request = self.client.post(self.kind.url()).body(body);
        let request = match self.kind {
            ProviderKind::FOSSGIS | ProviderKind::OverpassCH { .. } => {
                request.header("Referer", WEBSITE_URL)
            }
            ProviderKind::Kumi => request.header("User-Agent", format!("{WEBSITE_URL} ({EMAIL})")),
        };
        match self.kind {
            ProviderKind::OverpassCH { ref key } => {
                request.header("Authorization", format!("Bearer {key}"))
            }
            _ => request,
        }
    }

    pub async fn fetch_benches(
        &self,
        lower_left: &Location,
        upper_right: &Location,
    ) -> anyhow::Result<String> {
        RetryIf::start(
            retry_strategy(),
            || async {
                self.fetch_benches_once(lower_left, upper_right)
                    .await
                    .inspect_err(|err| warn!("overpass attempt failed: {err}"))
            },
            |err: &FetchError| err.is_transient(),
        )
        .await
        .map_err(|err| anyhow!("overpass failed: {}", err.short_description()))
    }

    async fn fetch_benches_once(
        &self,
        lower_left: &Location,
        upper_right: &Location,
    ) -> Result<String, FetchError> {
        let request = self.build_request(lower_left, upper_right);
        let response = request.send().await.map_err(FetchError::from)?;

        let status = response.status();
        let body = response.text().await.map_err(FetchError::from)?;

        if status == StatusCode::OK {
            Ok(body)
        } else {
            Err(FetchError::HTTPError { status, body })
        }
    }
}

fn retry_strategy() -> impl Iterator<Item = Duration> {
    ExponentialBackoff::from_millis(2)
        .factor(1_000)
        .map(jitter)
        .take(5)
}

#[derive(thiserror::Error, Debug)]
#[error(
    "{} error: {}",
    if self.is_transient() { "transient" } else { "permanent" },
    self.error_string(),
)]
enum FetchError {
    HTTPError { status: StatusCode, body: String },
    ReqwestError(reqwest::Error),
}

impl FetchError {
    fn is_transient(&self) -> bool {
        match self {
            FetchError::HTTPError { status, .. } => {
                *status == StatusCode::TOO_MANY_REQUESTS
                    || *status == StatusCode::REQUEST_TIMEOUT
                    || status.is_server_error()
            }
            FetchError::ReqwestError(error) => {
                error.is_timeout() || error.is_connect() || error.is_body() || error.is_decode()
            }
        }
    }

    fn error_string(&self) -> String {
        match self {
            Self::HTTPError { status, body } => format!(
                "{} ({})\n{}",
                status.canonical_reason().unwrap_or("-"),
                status,
                body,
            ),
            Self::ReqwestError(error) => error.to_string(),
        }
    }

    fn short_description(&self) -> String {
        match self {
            FetchError::HTTPError { status, .. } => {
                format!("{} ({})", status.canonical_reason().unwrap_or("-"), status)
            }
            FetchError::ReqwestError(error) => error.to_string(),
        }
    }
}

impl From<reqwest::Error> for FetchError {
    fn from(value: reqwest::Error) -> Self {
        Self::ReqwestError(value)
    }
}
