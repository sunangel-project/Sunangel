use std::{env, time::Duration};

use anyhow::{Context, anyhow};
use log::{debug, warn};
use reqwest::{RequestBuilder, StatusCode};

use crate::location::Location;

const API_URL: &str = "sunn.cloudsftp.de";
const EMAIL: &str = "me@cloudsftp.de";

#[derive(Debug, Clone)]
pub enum OverpassProvider {
    FOSSGIS,
    Kumi,
    OverpassCH { key: String },
}

fn get_api_key() -> anyhow::Result<String> {
    env::var("OVERPASS_API_KEY").context("could not get overpass API key")
}

impl OverpassProvider {
    pub fn new() -> anyhow::Result<Self> {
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
        let base = match self {
            OverpassProvider::FOSSGIS => "https://overpass-api.de/api".to_owned(),
            OverpassProvider::Kumi => "https://overpass.private.coffee/api".to_owned(),
            OverpassProvider::OverpassCH { key } => format!("https://api.overpass.ch/v1/{key}"),
        };

        base + "/interpreter"
    }

    fn build_request(&self, lower_left: &Location, upper_right: &Location) -> RequestBuilder {
        let client = reqwest::Client::new(); // TODO: build this client once?

        let body = format!(
            "nwr({},{},{},{})->.all;
        (
            node.all[amenity=bench];
            node.all[bench=yes];
        );
        out meta;",
            lower_left.lat, lower_left.lon, upper_right.lat, upper_right.lon,
        );

        let request = client.post(self.url()).body(body);
        match self {
            OverpassProvider::FOSSGIS | OverpassProvider::OverpassCH { .. } => {
                request.header("Referer", API_URL)
            }
            OverpassProvider::Kumi => request.header("User-Agent", format!("{API_URL} ({EMAIL})")),
        }
    }

    pub async fn fetch_benches(
        &self,
        lower_left: &Location,
        upper_right: &Location,
    ) -> Result<String, anyhow::Error> {
        let request = self.build_request(lower_left, upper_right);

        let response = request
            .send()
            .await
            .context("problem sending overpass request")?;

        let status = response.status();
        let body = response
            .text()
            .await
            .context("could not read response text");

        if status == StatusCode::OK {
            Ok(body?)
        } else {
            warn!(
                "overpass response ({}):\n{}",
                status,
                body.unwrap_or(String::from("unreadable body")),
            );
            Err(anyhow!("overpass returned {}", status))
        }
    }
}
