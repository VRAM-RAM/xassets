//! `push` and `push --all`: uploading local assets to Forgejo and updating indexes.

use reqwest::Client;

use crate::{
    asset::{Asset, sha256_hex},
    errors::{CrateResult, crate_error_with_help},
    registry::{Paths, Registry, remote::Remote},
};

impl Registry {
    /// Upload one local asset and create/update its checksum index.
    ///
    /// A local checksum differing from the existing index is rejected unless
    /// `force` is set; the index is then refreshed to the local checksum.
    pub async fn push_asset(asset: &Asset, client: &Client, force: bool) -> CrateResult<String> {
        let paths = Self::paths()?;
        let remote = Remote::from_env()?;
        let (checksum, bytes) = Self::prepare_push(asset, &paths, force)?;
        remote
            .upload_file(client, &asset.remote_path(), &bytes)
            .await?;
        Self::write_index_sha(&paths, asset, &checksum)?;
        Ok(checksum)
    }

    /// Push every local managed asset. Checksum mismatches are rejected before
    /// any upload unless `force` is set.
    pub async fn push_all(client: &Client, force: bool) -> CrateResult<Vec<Asset>> {
        let paths = Self::paths()?;
        let assets = Self::local_assets(&paths, None)?;

        if assets.is_empty() {
            return Ok(Vec::new());
        }

        // Preflight every asset so a predictable checksum failure aborts before
        // partially publishing the repository.
        let mut prepared = Vec::with_capacity(assets.len());
        for asset in &assets {
            let (checksum, bytes) = Self::prepare_push(asset, &paths, force)?;

            prepared.push((asset.clone(), checksum, bytes));
        }

        let remote = Remote::from_env()?;

        for (asset, checksum, bytes) in prepared {
            remote
                .upload_file(client, &asset.remote_path(), &bytes)
                .await?;

            Self::write_index_sha(&paths, &asset, &checksum)?;
        }
        Ok(assets)
    }

    fn prepare_push(asset: &Asset, paths: &Paths, force: bool) -> CrateResult<(String, Vec<u8>)> {
        let bytes = asset.read_local(&paths.game_dir)?;
        let checksum = sha256_hex(&bytes);

        if let Some(indexed) = Self::load_asset_sha(paths, asset)?
            && indexed != checksum
            && !force
        {
            return Err(crate_error_with_help(
                "push::checksum_mismatch",
                format!(
                    "Checksum mismatch for `{}`: index has `{indexed}`, local file has `{checksum}`.",
                    asset.name
                ),
                "Use `--force` to publish the local file and update the index.",
            ));
        }
        Ok((checksum, bytes))
    }
}
