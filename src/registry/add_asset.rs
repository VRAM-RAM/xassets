//! `add`, `pull`, and `restore`: downloading assets and updating indexes.

use reqwest::Client;

use crate::{
    asset::{Asset, DownloadContext},
    errors::CrateResult,
    registry::{IndexedAsset, Paths, RETRIES, Registry, remote::Remote},
};

impl Registry {
    /// Download one asset, install it locally, and create/update its `.cks`.
    ///
    /// Existing indexes are verified; a differing remote checksum is rejected
    /// unless `force` is set, in which case the index is updated.
    pub async fn add_asset(asset: &Asset, client: &Client, force: bool) -> CrateResult<String> {
        let paths = Self::paths()?;
        let remote = Remote::from_env()?;
        let config = remote.get_config(client).await?;
        let expected = Self::load_asset_sha(&paths, asset)?;
        let checksum = Self::download_with_retry(
            asset,
            client,
            &remote,
            &config,
            &paths,
            expected.as_deref(),
            force,
        )
        .await?;
        if expected.as_deref() != Some(checksum.as_str()) {
            Self::write_index_sha(&paths, asset, &checksum)?;
        }
        Ok(checksum)
    }

    /// Download every indexed asset that is missing locally.
    pub async fn pull(client: &Client, force: bool) -> CrateResult<Vec<Asset>> {
        let paths = Self::paths()?;
        let indexed = Self::indexed_assets(&paths)?;
        let missing: Vec<IndexedAsset> = indexed
            .into_iter()
            .filter(|entry| !entry.asset.file_path(&paths.game_dir).exists())
            .collect();
        Self::download_indexed(missing, client, &paths, force).await
    }

    /// Re-download every indexed asset and overwrite existing local copies.
    pub async fn restore(client: &Client, force: bool) -> CrateResult<Vec<Asset>> {
        let paths = Self::paths()?;
        let indexed = Self::indexed_assets(&paths)?;
        Self::download_indexed(indexed, client, &paths, force).await
    }

    async fn download_indexed(
        entries: Vec<IndexedAsset>,
        client: &Client,
        paths: &Paths,
        force: bool,
    ) -> CrateResult<Vec<Asset>> {
        if entries.is_empty() {
            return Ok(Vec::new());
        }
        let remote = Remote::from_env()?;
        let config = remote.get_config(client).await?;
        let mut downloaded = Vec::with_capacity(entries.len());
        for entry in entries {
            let checksum = Self::download_with_retry(
                &entry.asset,
                client,
                &remote,
                &config,
                paths,
                Some(entry.checksum.as_str()),
                force,
            )
            .await?;
            if checksum != entry.checksum {
                Self::write_index_sha(paths, &entry.asset, &checksum)?;
            }
            downloaded.push(entry.asset);
        }
        Ok(downloaded)
    }

    async fn download_with_retry(
        asset: &Asset,
        client: &Client,
        remote: &Remote,
        config: &crate::registry::index::config::Config,
        paths: &Paths,
        expected: Option<&str>,
        force: bool,
    ) -> CrateResult<String> {
        let context = DownloadContext {
            client,
            remote,
            config,
            game_dir: &paths.game_dir,
            tmp_dir: &paths.tmp_dir,
        };

        let mut remaining = RETRIES;
        loop {
            match asset.download(&context, expected, force).await {
                Ok(checksum) => return Ok(checksum),
                Err(error) => {
                    let retryable = matches!(
                        error.code(),
                        "http::reqwest_error" | "io::io_error" | "io::directory_not_found"
                    );

                    if !retryable || remaining == 0 {
                        return Err(error);
                    }

                    remaining -= 1;
                }
            }
        }
    }
}
