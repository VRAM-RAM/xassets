//! Forgejo repository access: raw downloads and contents API uploads/listings.

use std::env;

use reqwest::{
    Client, RequestBuilder,
    header::{AUTHORIZATION, CONTENT_TYPE, USER_AGENT},
};
use serde_json::{Value, json};

use crate::{
    asset::Asset,
    base64,
    errors::{CrateResult, crate_error, crate_error_with_help},
    registry::index::config::Config,
    user_agent::default_user_agent,
};

/// Authenticated Forgejo repository connection shared by all network commands.
#[derive(Clone, Debug)]
pub struct Remote {
    raw_source_repo: String,
    api_base: String,
    user_agent: reqwest::header::HeaderValue,
    auth: Option<reqwest::header::HeaderValue>,
}

impl Remote {
    /// Build a remote from `XASSETS_RAW_SOURCE_REPO` and optional `TOKEN`.
    pub fn from_env() -> CrateResult<Self> {
        let raw_source_repo = match env::var("XASSETS_RAW_SOURCE_REPO") {
            Ok(repo) if !repo.trim().is_empty() => repo.trim().trim_end_matches('/').to_string(),

            Ok(_) => {
                return Err(crate_error_with_help(
                    "config::repo_not_configured",
                    "The `XASSETS_RAW_SOURCE_REPO` environment variable is empty.",
                    "Set it to your Forgejo repository URL, for example `http://192.168.1.80:3000/vram/da_assets`.",
                ));
            }

            Err(env::VarError::NotPresent) => {
                return Err(crate_error_with_help(
                    "config::repo_not_configured",
                    "The `XASSETS_RAW_SOURCE_REPO` environment variable is not configured.",
                    "Set it to your Forgejo repository URL, for example `http://192.168.1.80:3000/vram/da_assets`.",
                ));
            }
            Err(env::VarError::NotUnicode(_)) => {
                return Err(crate_error(
                    "config::incorrect_repo_url",
                    "The `XASSETS_RAW_SOURCE_REPO` environment variable is not valid UTF-8.",
                ));
            }
        };

        let token = env::var("TOKEN")
            .ok()
            .map(|token| token.trim().to_string())
            .filter(|token| !token.is_empty());

        Self::new(raw_source_repo, token)
    }

    /// Build a remote from explicit values (used by tests or embedders).
    pub fn new(raw_source_repo: String, token: Option<String>) -> CrateResult<Self> {
        let raw_source_repo = raw_source_repo.trim().trim_end_matches('/').to_string();

        let api_base = forgejo_api_base(&raw_source_repo)?;

        let user_agent = default_user_agent()?;

        let auth = match token {
            Some(token) if !token.trim().is_empty() => {
                let header =
                    reqwest::header::HeaderValue::from_str(&format!("token {}", token.trim()))
                        .map_err(|error| {
                            crate_error(
                                "http::invalid_token",
                                format!("The `TOKEN` environment variable is invalid: {error}"),
                            )
                        })?;
                Some(header)
            }

            _ => None,
        };

        Ok(Self {
            raw_source_repo,
            api_base,
            user_agent,
            auth,
        })
    }

    /// Repository URL provided in `XASSETS_RAW_SOURCE_REPO`.
    pub fn raw_source_repo(&self) -> &str {
        &self.raw_source_repo
    }

    /// URL of the repository's raw `config.json`.
    pub fn config_url(&self) -> String {
        format!("{}/raw/config.json", self.raw_source_repo)
    }

    /// Apply user-agent and optional authorization headers to a request.
    pub fn authorize(&self, request: RequestBuilder) -> RequestBuilder {
        let request = request.header(USER_AGENT, self.user_agent.clone());

        match &self.auth {
            Some(auth) => request.header(AUTHORIZATION, auth.clone()),
            None => request,
        }
    }

    /// Download URL for one asset using the `dl` template from `config.json`.
    pub fn asset_url(&self, config: &Config, asset: &Asset) -> String {
        config.asset_url(asset)
    }

    /// Retrieve and deserialize `<repo>/raw/config.json`.
    pub async fn get_config(&self, client: &Client) -> CrateResult<Config> {
        Config::retrieve(client, self).await
    }

    fn contents_url(&self, path: &str) -> String {
        format!(
            "{}/contents/{}",
            self.api_base,
            path.trim_matches('/').replace(' ', "%20")
        )
    }

    async fn get_value(
        &self,
        client: &Client,
        url: &str,
        allow_not_found: bool,
    ) -> CrateResult<Option<Value>> {
        let response = self
            .authorize(client.get(url))
            .send()
            .await
            .map_err(|error| {
                crate_error_with_help(
                    "http::reqwest_error",
                    format!("Error while requesting `{url}`: {error}"),
                    "Check that the registry URL is reachable and that network access is available.",
                )
            })?;

        let status = response.status();

        if allow_not_found && status == reqwest::StatusCode::NOT_FOUND {
            return Ok(None);
        }

        let text = response.text().await.map_err(|error| {
            crate_error_with_help(
                "http::reqwest_error",
                format!("Error while reading the response from `{url}`: {error}"),
                "Check that the registry URL is reachable and that network access is available.",
            )
        })?;

        if !status.is_success() {
            return Err(crate_error(
                "http::unexpected_status",
                format!("`{url}` returned {status}: {text}"),
            ));
        }

        let value: Value = serde_json::from_str(&text).map_err(|error| {
            crate_error(
                "http::invalid_json",
                format!("`{url}` did not return valid JSON: {error}"),
            )
        })?;

        Ok(Some(value))
    }

    /// List file names in one remote asset directory. A missing directory is empty.
    pub async fn list_remote_files(
        &self,
        client: &Client,
        directory: &str,
    ) -> CrateResult<Vec<String>> {
        let url = self.contents_url(directory);

        let Some(value) = self.get_value(client, &url, true).await? else {
            return Ok(Vec::new());
        };

        let mut files = Vec::new();
        let entries = value.as_array().cloned().or_else(|| {
            value
                .as_object()
                .filter(|object| object.get("type").and_then(Value::as_str) == Some("file"))
                .map(|_| vec![value.clone()])
        });
        let Some(entries) = entries else {
            return Ok(files);
        };
        for entry in entries {
            let Some(object) = entry.as_object() else {
                continue;
            };
            if object.get("type").and_then(Value::as_str) != Some("file") {
                continue;
            }
            if let Some(name) = object.get("name").and_then(Value::as_str) {
                files.push(name.to_string());
            }
        }
        files.sort();
        files.dedup();
        Ok(files)
    }

    async fn remote_file_sha(&self, client: &Client, path: &str) -> CrateResult<Option<String>> {
        let url = self.contents_url(path);

        let Some(value) = self.get_value(client, &url, true).await? else {
            return Ok(None);
        };

        let Some(object) = value.as_object() else {
            return Err(crate_error(
                "http::unexpected_contents",
                format!("The contents response for `{path}` was not a file object."),
            ));
        };

        Ok(object
            .get("sha")
            .and_then(Value::as_str)
            .map(str::to_string))
    }

    /// Upload bytes to `path` in the repository, creating or updating the file.
    pub async fn upload_file(&self, client: &Client, path: &str, bytes: &[u8]) -> CrateResult<()> {
        let path = path.trim_matches('/');
        let existing_sha = self.remote_file_sha(client, path).await?;
        let url = self.contents_url(path);

        let mut payload = json!({
            "message": format!("xassets: upload {path}"),
            "content": base64::encode(bytes),
        });

        if let Some(sha) = &existing_sha {
            payload["sha"] = json!(sha);
        }

        let request = if existing_sha.is_some() {
            self.authorize(client.put(&url))
        } else {
            self.authorize(client.post(&url))
        };

        let response = request
            .header(CONTENT_TYPE, "application/json")
            .body(payload.to_string())
            .send()
            .await
            .map_err(|error| {
                crate_error_with_help(
                    "http::reqwest_error",
                    format!("Error while uploading `{path}`: {error}"),
                    "Check that the registry URL is reachable and that network access is available.",
                )
            })?;

        let status = response.status();

        let text = response.text().await.unwrap_or_default();

        if !status.is_success() {
            let help = if matches!(
                status,
                reqwest::StatusCode::UNAUTHORIZED | reqwest::StatusCode::FORBIDDEN
            ) {
                "Check the `TOKEN` environment variable and your write permission on the repository."
            } else {
                "Check that the registry server supports the Forgejo contents API."
            };

            return Err(crate_error_with_help(
                "http::upload_failed",
                format!("Uploading `{path}` returned {status}: {text}"),
                help,
            ));
        }

        Ok(())
    }
}

/// Derive the Forgejo contents API base from a repository URL.
///
/// `http://host:3000/owner/repo` becomes
/// `http://host:3000/api/v1/repos/owner/repo`.
pub fn forgejo_api_base(repo_url: &str) -> CrateResult<String> {
    let trimmed = repo_url.trim().trim_end_matches('/');
    let Some((scheme, rest)) = trimmed.split_once("://") else {
        return Err(crate_error(
            "config::incorrect_repo_url",
            format!("The repository URL `{repo_url}` is missing a scheme."),
        ));
    };

    if scheme.is_empty() {
        return Err(crate_error(
            "config::incorrect_repo_url",
            format!("The repository URL `{repo_url}` has an empty scheme."),
        ));
    }

    let Some((authority, path)) = rest.split_once('/') else {
        return Err(crate_error(
            "config::incorrect_repo_url",
            format!("The repository URL `{repo_url}` is missing owner/repository."),
        ));
    };

    if authority.is_empty() {
        return Err(crate_error(
            "config::incorrect_repo_url",
            format!("The repository URL `{repo_url}` has no host."),
        ));
    }

    let segments: Vec<&str> = path
        .split('/')
        .filter(|segment| !segment.is_empty())
        .collect();

    if segments.len() != 2 {
        return Err(crate_error_with_help(
            "config::incorrect_repo_url",
            format!("The repository URL `{repo_url}` must be `<host>/<owner>/<repository>`."),
            "Example: `http://192.168.1.80:3000/vram/da_assets`.",
        ));
    }

    Ok(format!(
        "{scheme}://{authority}/api/v1/repos/{}/{}",
        segments[0], segments[1]
    ))
}

#[cfg(test)]
mod tests {
    use super::forgejo_api_base;

    #[test]
    fn parses_forgejo_repository_urls() {
        assert_eq!(
            forgejo_api_base("http://192.168.1.80:3000/vram/da_assets/").unwrap(),
            "http://192.168.1.80:3000/api/v1/repos/vram/da_assets"
        );
        assert!(forgejo_api_base("http://192.168.1.80:3000/vram").is_err());
        assert!(forgejo_api_base("vram/da_assets").is_err());
    }
}
