//! Remote `config.json` schema and asset URL template resolution.

use reqwest::Client;
use serde::{Deserialize, Serialize};

use crate::{
    asset::Asset,
    errors::{CrateResult, crate_error, crate_error_with_help},
    registry::remote::Remote,
};

/// Remote registry configuration stored at `<repo>/raw/config.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    /// Registry format version.
    pub version: u16,
    /// Download URL template using `{type}` and `{name}` placeholders.
    pub dl: String,
}

impl Config {
    /// Fetch and parse the remote configuration.
    pub async fn retrieve(client: &Client, remote: &Remote) -> CrateResult<Self> {
        let url = remote.config_url();
        let response = remote.authorize(client.get(&url)).send().await.map_err(|error| {
            crate_error_with_help(
                "http::reqwest_error",
                format!("Error while retrieving `config.json` from {}: {error}", remote.raw_source_repo()),
                "Check that the registry URL is reachable and that network access is available.",
            )
        })?;
        let status = response.status();
        let text = response.text().await.map_err(|error| {
            crate_error_with_help(
                "http::reqwest_error",
                format!(
                    "Error while reading `config.json` from {}: {error}",
                    remote.raw_source_repo()
                ),
                "Check that the registry URL is reachable and that network access is available.",
            )
        })?;
        if !status.is_success() {
            return Err(crate_error(
                "http::not_found",
                format!("`{url}` returned {status} instead of the registry configuration: {text}"),
            ));
        }
        let mut config: Self = serde_json::from_str(&text).map_err(|error| {
            crate_error(
                "http::invalid_json",
                format!("`{url}` did not return a valid configuration: {error}"),
            )
        })?;
        if config.dl.trim().is_empty() {
            return Err(crate_error(
                "config::empty_download_template",
                "The registry configuration has an empty `dl` template.",
            ));
        }
        if config.dl_doesnt_contain_enough_markers() {
            config.dl = format!("{}/{{type}}/{{name}}/", config.dl.trim_end_matches('/'));
        }
        Ok(config)
    }

    /// Build the download URL for one asset from the `dl` template.
    pub fn asset_url(&self, asset: &Asset) -> String {
        self.dl
            .replace("{type}", asset.asset_type.url_ref())
            .replace("{name}", &asset.name.as_str())
    }

    fn dl_doesnt_contain_enough_markers(&self) -> bool {
        !self.dl.contains("{type}") || !self.dl.contains("{name}")
    }
}
