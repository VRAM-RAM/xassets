//! `remove`, `delete`, and `clear`: local cleanup and index management.

use std::fs;

use crate::{
    _type::AssetType,
    asset::Asset,
    errors::{CrateResult, crate_error_with_help},
    registry::{Paths, Registry},
};

impl Registry {
    /// Delete one local asset only; keep its checksum index for restore/pull.
    pub fn remove_asset(asset: &Asset) -> CrateResult<()> {
        let paths = Self::paths()?;
        asset.delete_local(&paths.game_dir)
    }

    /// Delete every local managed asset (optionally one type), keeping indexes.
    pub fn remove_all(filter: Option<AssetType>) -> CrateResult<usize> {
        let paths = Self::paths()?;
        let assets = Self::local_assets(&paths, filter)?;
        let mut removed = 0;
        for asset in assets {
            let path = asset.file_path(&paths.game_dir);
            match fs::remove_file(&path) {
                Ok(()) => removed += 1,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => {
                    return Err(crate_error_with_help(
                        "io::io_error",
                        format!("Could not remove `{}`: {error}", path.display()),
                        "Check that the project directory is writable.",
                    ));
                }
            }
        }
        Ok(removed)
    }

    /// Delete one local asset and its checksum index.
    pub fn delete_asset(asset: &Asset) -> CrateResult<()> {
        let paths = Self::paths()?;
        let path = asset.file_path(&paths.game_dir);

        match fs::remove_file(&path) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(crate_error_with_help(
                    "io::io_error",
                    format!("Could not remove `{}`: {error}", path.display()),
                    "Check that the project directory is writable.",
                ));
            }
        }

        Self::remove_index_sha(&paths, asset)
    }

    /// Delete every local managed asset and every checksum index in the project.
    pub fn clear() -> CrateResult<usize> {
        let paths: Paths = Self::paths()?;
        let removed = Self::remove_all(None)?;
        match fs::remove_dir_all(&paths.index_dir) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(crate_error_with_help(
                    "io::io_error",
                    format!(
                        "Could not remove index directory `{}`: {error}",
                        paths.index_dir.display()
                    ),
                    "Check that the project directory is writable.",
                ));
            }
        }
        Ok(removed)
    }
}
