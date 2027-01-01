//! Local `list` and remote `fetch` row builders.

use reqwest::Client;

use crate::{
    _type::ASSET_TYPES,
    asset::Asset,
    asset_name::AssetName,
    errors::CrateResult,
    registry::{Registry, remote::Remote},
};

/// One row shown by `list` or `fetch`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssetRow {
    /// Asset identity (type and filename).
    pub asset: Asset,
    /// Whether the asset currently exists locally.
    pub local: bool,
    /// Whether a local checksum index exists.
    pub indexed: bool,
    /// Full lowercase checksum from the local index, when present.
    pub checksum: Option<String>,
}

impl AssetRow {
    /// Short checksum label for tables (`----` when unindexed).
    pub fn short_checksum(&self) -> String {
        self.checksum
            .as_deref()
            .map(|checksum| checksum.chars().take(12).collect())
            .unwrap_or_else(|| String::from("------------"))
    }
}

impl Registry {
    /// Build rows for local managed assets under the repository.
    pub fn list_local() -> CrateResult<Vec<AssetRow>> {
        let paths = Self::paths()?;
        let indexed = Self::indexed_assets(&paths)?;
        let local = Self::local_assets(&paths, None)?;
        let rows = local
            .into_iter()
            .map(|asset| {
                let checksum = indexed
                    .iter()
                    .find(|entry| entry.asset == asset)
                    .map(|entry| entry.checksum.clone());
                AssetRow {
                    local: true,
                    indexed: checksum.is_some(),
                    checksum,
                    asset,
                }
            })
            .collect();
        Ok(rows)
    }

    /// Query the remote Forgejo repository for managed assets and compare them
    /// with the local files and checksum indexes.
    pub async fn fetch_remote(client: &Client) -> CrateResult<Vec<AssetRow>> {
        let paths = Self::paths()?;
        let indexed = Self::indexed_assets(&paths)?;
        let remote = Remote::from_env()?;
        let mut rows = Vec::new();
        for asset_type in ASSET_TYPES {
            let mut files = remote
                .list_remote_files(client, asset_type.url_ref())
                .await?;

            files.sort();
            files.dedup();

            for filename in files {
                let Ok(name) = AssetName::parse(&filename) else {
                    continue;
                };
                let asset = Asset::new(name, asset_type);
                let local = asset.file_path(&paths.game_dir).exists();
                let checksum = indexed
                    .iter()
                    .find(|entry| entry.asset == asset)
                    .map(|entry| entry.checksum.clone());
                rows.push(AssetRow {
                    local,
                    indexed: checksum.is_some(),
                    checksum,
                    asset,
                });
            }
        }
        Ok(rows)
    }
}
