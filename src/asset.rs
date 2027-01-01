//! Asset identity, local paths, checksum calculation, and HTTP download.

use std::path::{Path, PathBuf};

use reqwest::Client;
use sha2::{Digest, Sha256};
use tokio::{fs::File, io::AsyncWriteExt};

use crate::{
    _type::AssetType,
    asset_name::AssetName,
    errors::{CrateResult, crate_error, crate_error_with_help},
    registry::{index::config::Config, remote::Remote},
};

/// Compute the lowercase SHA-256 hex digest of a byte slice.
pub fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// Shared inputs for downloading assets.
#[derive(Clone, Copy)]
pub struct DownloadContext<'a> {
    /// HTTP client used for the request.
    pub client: &'a Client,
    /// Remote repository connection and auth headers.
    pub remote: &'a Remote,
    /// Registry download URL template.
    pub config: &'a Config,
    /// Repository root where assets are installed.
    pub game_dir: &'a Path,
    /// User temporary directory for `.part` files.
    pub tmp_dir: &'a Path,
}

/// One managed asset: a validated filename plus its category.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asset {
    /// Validated asset filename including extension.
    pub name: AssetName,
    /// Asset category determining remote/local directories.
    pub asset_type: AssetType,
}

impl Asset {
    /// Create an asset from already-validated parts.
    pub fn new(name: AssetName, asset_type: AssetType) -> Self {
        Self { name, asset_type }
    }

    /// Parse a CLI asset name and optional `--type` override.
    pub fn parse(name: &str, r#type: &Option<String>) -> CrateResult<Self> {
        let name = AssetName::parse(name)?;
        let asset_type = AssetType::parse(r#type, name.ext_as_str())?;
        Ok(Self { name, asset_type })
    }

    /// Local destination path under the repository root.
    pub fn file_path(&self, game_dir: &Path) -> PathBuf {
        game_dir
            .join(self.asset_type.local_dir())
            .join(self.name.as_str())
    }

    /// Checksum index path under `indexes/`.
    pub fn index_sha_path(&self, index_dir: &Path) -> PathBuf {
        self.name.index_sha_path(index_dir, self.asset_type)
    }

    /// Remote repository path (`<type>/<filename>`) used by the Forgejo API.
    pub fn remote_path(&self) -> String {
        format!("{}/{}", self.asset_type.url_ref(), self.name.as_str())
    }

    /// Temporary `.part` filename used while downloading.
    pub fn temp_file_name(&self) -> String {
        format!("{}.part", self.name.as_str())
    }

    /// Temporary `.part` path under the XAssets user temp directory.
    pub fn temp_file_path(&self, tmp_dir: &Path) -> PathBuf {
        tmp_dir
            .join(self.asset_type.url_ref())
            .join(self.temp_file_name())
    }

    /// Read the local asset bytes, with a diagnostic explaining missing files.
    pub fn read_local(&self, game_dir: &Path) -> CrateResult<Vec<u8>> {
        let path = self.file_path(game_dir);
        std::fs::read(&path).map_err(|error| {
            crate_error_with_help(
                "io::asset_not_found",
                format!(
                    "Could not read local asset `{}` at `{}`: {error}",
                    self.name,
                    path.display()
                ),
                "Download it first with `xassets add` or `xassets pull`.",
            )
        })
    }

    /// Delete the local copy only. Returns an error when it is missing.
    pub fn delete_local(&self, game_dir: &Path) -> CrateResult<()> {
        let path = self.file_path(game_dir);
        std::fs::remove_file(&path).map_err(|error| {
            crate_error_with_help(
                "io::asset_not_found",
                format!("Could not delete local asset `{}`: {error}", self.name),
                format!("Check that `{}` exists.", path.display()),
            )
        })?;
        Ok(())
    }

    /// Download the asset from the remote, verify its checksum, and atomically
    /// install it locally.
    ///
    /// When an indexed checksum exists it must match unless `force` is set.
    /// Returns the checksum of the downloaded file.
    pub async fn download(
        &self,
        context: &DownloadContext<'_>,
        checksum: Option<&str>,
        force: bool,
    ) -> CrateResult<String> {
        let url = context.remote.asset_url(context.config, self);
        let mut response = context
            .remote
            .authorize(context.client.get(&url))
            .send()
            .await
            .map_err(|error| {
            crate_error_with_help(
                "http::reqwest_error",
                format!("Error while downloading `{}` from `{url}`: {error}", self.name),
                "Check that the registry URL is reachable and that network access is available.",
            )
        })?;
        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(crate_error(
                "http::not_found",
                format!("`{url}` returned {status} for `{}`: {body}", self.name),
            ));
        }

        let temp_path = self.temp_file_path(context.tmp_dir);
        if let Some(parent) = temp_path.parent() {
            tokio::fs::create_dir_all(parent).await.map_err(|error| {
                crate_error_with_help(
                    "io::io_error",
                    format!(
                        "Could not create temporary directory `{}`: {error}",
                        parent.display()
                    ),
                    "Check that the destination is writable.",
                )
            })?;
        }
        let mut file = File::create(&temp_path).await.map_err(|error| {
            crate_error_with_help(
                "io::io_error",
                format!(
                    "Could not create temporary file `{}`: {error}",
                    temp_path.display()
                ),
                "Check that the temporary directory is writable.",
            )
        })?;
        let mut hasher = Sha256::new();
        loop {
            match response.chunk().await {
                Ok(Some(chunk)) => {
                    hasher.update(&chunk);
                    if let Err(error) = file.write_all(&chunk).await {
                        let _ = tokio::fs::remove_file(&temp_path).await;
                        return Err(crate_error_with_help(
                            "io::io_error",
                            format!(
                                "Could not write temporary file `{}`: {error}",
                                temp_path.display()
                            ),
                            "Check that the temporary directory is writable.",
                        ));
                    }
                }
                Ok(None) => break,
                Err(error) => {
                    let _ = tokio::fs::remove_file(&temp_path).await;
                    return Err(crate_error_with_help(
                        "http::reqwest_error",
                        format!("Error while streaming `{}`: {error}", self.name),
                        "Check that the registry URL is reachable and that network access is available.",
                    ));
                }
            }
        }
        if let Err(error) = file.flush().await {
            let _ = tokio::fs::remove_file(&temp_path).await;
            return Err(crate_error(
                "io::io_error",
                format!(
                    "Could not flush temporary file `{}`: {error}",
                    temp_path.display()
                ),
            ));
        }
        drop(file);

        let downloaded = format!("{:x}", hasher.finalize());
        if let Some(expected) = checksum
            && expected != downloaded
            && !force
        {
            let _ = tokio::fs::remove_file(&temp_path).await;
            return Err(crate_error_with_help(
                "download::bad_cksum",
                format!(
                    "Checksum mismatch for `{}`: index has `{expected}`, remote has `{downloaded}`.",
                    self.name
                ),
                "Use `--force` to accept the remote checksum and update the index.",
            ));
        }

        let destination = self.file_path(context.game_dir);
        if let Some(parent) = destination.parent() {
            tokio::fs::create_dir_all(parent).await.map_err(|error| {
                crate_error_with_help(
                    "io::io_error",
                    format!(
                        "Could not create asset directory `{}`: {error}",
                        parent.display()
                    ),
                    "Check that the project directory is writable.",
                )
            })?;
        }
        if let Err(error) = tokio::fs::rename(&temp_path, &destination).await {
            let _ = tokio::fs::remove_file(&temp_path).await;
            return Err(crate_error_with_help(
                "io::io_error",
                format!(
                    "Could not install `{}` at `{}`: {error}",
                    self.name,
                    destination.display()
                ),
                "Check that the destination is writable.",
            ));
        }
        Ok(downloaded)
    }
}
