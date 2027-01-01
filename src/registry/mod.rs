//! Local registry, paths, checksum indexes, and command implementations.

pub mod add_asset;
pub mod index;
pub mod list;
pub mod push;
pub mod remote;
pub mod remove_asset;
pub mod write_readme;

use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::{
    _type::{ASSET_TYPES, AssetType},
    asset::Asset,
    asset_name::AssetName as Name,
    directory::tmp_dir_path,
    errors::{CrateResult, crate_error, crate_error_with_help},
};

/// Number of download retry attempts per asset.
pub const RETRIES: u8 = 5;

/// One asset described by a local checksum index.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IndexedAsset {
    /// Asset identity derived from the index path.
    pub asset: Asset,
    /// Stored lowercase SHA-256 checksum.
    pub checksum: String,
}

/// Resolved paths used by registry operations.
#[derive(Clone, Debug)]
pub(crate) struct Paths {
    pub game_dir: PathBuf,
    pub index_dir: PathBuf,
    pub tmp_dir: PathBuf,
}

impl Paths {
    pub(crate) fn discover() -> CrateResult<Self> {
        let game_dir = Registry::game_dir()?;
        let index_dir = game_dir.join("indexes");
        let tmp_dir = tmp_dir_path()?;
        Ok(Self {
            game_dir,
            index_dir,
            tmp_dir,
        })
    }
}

/// Namespace for registry commands and local state helpers.
pub struct Registry;

impl Registry {
    /// Locate the repository root by walking upward for a `.git` entry.
    pub fn game_dir() -> CrateResult<PathBuf> {
        let start = std::env::current_dir().map_err(|error| {
            crate_error(
                "registry::current_dir_unavailable",
                format!("Could not determine the current directory: {error}"),
            )
        })?;
        for dir in start.ancestors() {
            if dir.join(".git").exists() {
                return Ok(dir.to_path_buf());
            }
        }
        Err(crate_error_with_help(
            "registry::not_in_repository",
            format!(
                "xassets was run outside a repository: no `.git` entry was found from `{}` upward.",
                start.display()
            ),
            "Run xassets from the game repository root or one of its subdirectories.",
        ))
    }

    /// Create the checksum-index and temporary directories.
    pub fn init() -> CrateResult<()> {
        let paths = Paths::discover()?;
        fs::create_dir_all(&paths.index_dir).map_err(|error| {
            crate_error_with_help(
                "io::directory_not_found",
                format!(
                    "Could not create the index directory `{}`: {error}",
                    paths.index_dir.display()
                ),
                "Check that the project directory is writable.",
            )
        })?;
        fs::create_dir_all(&paths.tmp_dir).map_err(|error| {
            crate_error_with_help(
                "io::directory_not_found",
                format!(
                    "Could not create the temporary directory `{}`: {error}",
                    paths.tmp_dir.display()
                ),
                "Check that the user data directory is writable.",
            )
        })?;
        Ok(())
    }

    pub(crate) fn paths() -> CrateResult<Paths> {
        Paths::discover()
    }

    pub(crate) fn load_asset_sha(paths: &Paths, asset: &Asset) -> CrateResult<Option<String>> {
        let path = asset.index_sha_path(&paths.index_dir);
        match fs::read_to_string(&path) {
            Ok(checksum) => Ok(Some(checksum.trim().to_ascii_lowercase())),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(crate_error_with_help(
                "io::io_error",
                format!(
                    "Could not read checksum index `{}`: {error}",
                    path.display()
                ),
                "Check that the index file is readable.",
            )),
        }
    }

    pub(crate) fn write_index_sha(paths: &Paths, asset: &Asset, checksum: &str) -> CrateResult<()> {
        let path = asset.index_sha_path(&paths.index_dir);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|error| {
                crate_error_with_help(
                    "io::io_error",
                    format!(
                        "Could not create index directory `{}`: {error}",
                        parent.display()
                    ),
                    "Check that the project directory is writable.",
                )
            })?;
        }
        fs::write(&path, checksum.trim().to_ascii_lowercase()).map_err(|error| {
            crate_error_with_help(
                "io::io_error",
                format!(
                    "Could not write checksum index `{}`: {error}",
                    path.display()
                ),
                "Check that the project directory is writable.",
            )
        })
    }

    pub(crate) fn remove_index_sha(paths: &Paths, asset: &Asset) -> CrateResult<()> {
        let path = asset.index_sha_path(&paths.index_dir);
        match fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(crate_error_with_help(
                "io::io_error",
                format!(
                    "Could not remove checksum index `{}`: {error}",
                    path.display()
                ),
                "Check that the project directory is writable.",
            )),
        }
    }

    /// List local managed assets, optionally restricted to one category.
    pub(crate) fn local_assets(
        paths: &Paths,
        filter: Option<AssetType>,
    ) -> CrateResult<Vec<Asset>> {
        let mut assets = Vec::new();
        for asset_type in ASSET_TYPES {
            if filter.is_some_and(|wanted| wanted != asset_type) {
                continue;
            }
            let dir = paths.game_dir.join(asset_type.local_dir());
            let entries = match fs::read_dir(&dir) {
                Ok(entries) => entries,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(error) => {
                    return Err(crate_error(
                        "io::io_error",
                        format!(
                            "Could not read asset directory `{}`: {error}",
                            dir.display()
                        ),
                    ));
                }
            };
            let mut names = Vec::new();
            for entry in entries {
                let entry = entry.map_err(|error| {
                    crate_error(
                        "io::io_error",
                        format!("Could not read `{}`: {error}", dir.display()),
                    )
                })?;
                let path = entry.path();
                if !path.is_file() {
                    continue;
                }
                let Some(filename) = path.file_name().and_then(|name| name.to_str()) else {
                    continue;
                };
                if let Ok(name) = Name::parse(filename) {
                    names.push(name);
                }
            }
            names.sort_by_key(|name| name.as_str());
            for name in names {
                assets.push(Asset::new(name, asset_type));
            }
        }
        Ok(assets)
    }

    /// Walk `indexes/` and return every indexed asset with its checksum.
    pub(crate) fn indexed_assets(paths: &Paths) -> CrateResult<Vec<IndexedAsset>> {
        let mut indexed = Vec::new();
        if !paths.index_dir.exists() {
            return Ok(indexed);
        }
        collect_index_files(paths, &paths.index_dir, &mut indexed)?;
        indexed.sort_by(|a, b| {
            type_order(a.asset.asset_type)
                .cmp(&type_order(b.asset.asset_type))
                .then_with(|| a.asset.name.as_str().cmp(&b.asset.name.as_str()))
        });
        Ok(indexed)
    }
}

fn type_order(asset_type: AssetType) -> usize {
    ASSET_TYPES
        .iter()
        .position(|candidate| *candidate == asset_type)
        .unwrap_or(usize::MAX)
}

fn collect_index_files(paths: &Paths, dir: &Path, out: &mut Vec<IndexedAsset>) -> CrateResult<()> {
    let entries = fs::read_dir(dir).map_err(|error| {
        crate_error(
            "io::io_error",
            format!(
                "Could not read index directory `{}`: {error}",
                dir.display()
            ),
        )
    })?;
    for entry in entries {
        let entry = entry.map_err(|error| {
            crate_error(
                "io::io_error",
                format!("Could not read index directory entry: {error}"),
            )
        })?;
        let path = entry.path();
        if path.is_dir() {
            collect_index_files(paths, &path, out)?;
            continue;
        }
        if path.extension().and_then(|ext| ext.to_str()) != Some("cks") {
            continue;
        }
        let Ok(relative) = path.strip_prefix(&paths.index_dir) else {
            continue;
        };
        let components: Vec<String> = relative
            .components()
            .map(|component| component.as_os_str().to_string_lossy().to_string())
            .collect();
        if components.len() < 2 {
            return Err(crate_error(
                "index::invalid_index_path",
                format!("Malformed checksum index path `{}`.", path.display()),
            ));
        }
        let asset_type = AssetType::from_str(&components[0])?;
        let Some(cks_name) = components.last() else {
            continue;
        };
        let Some(filename) = cks_name.strip_suffix(".cks") else {
            continue;
        };
        let asset_name = Name::parse(filename)?;
        let checksum = fs::read_to_string(&path)
            .map_err(|error| {
                crate_error(
                    "io::io_error",
                    format!(
                        "Could not read checksum index `{}`: {error}",
                        path.display()
                    ),
                )
            })?
            .trim()
            .to_ascii_lowercase();
        if checksum.len() != 64 || !checksum.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(crate_error(
                "index::invalid_checksum",
                format!(
                    "Checksum index `{}` does not contain a SHA-256 digest.",
                    path.display()
                ),
            ));
        }
        out.push(IndexedAsset {
            asset: Asset::new(asset_name, asset_type),
            checksum,
        });
    }
    Ok(())
}
