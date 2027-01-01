//! Per-user XAssets application directories.

use std::path::PathBuf;

use directories::ProjectDirs;

use crate::errors::XError;

/// Return the platform application directories for XAssets.
pub fn project_dir() -> Result<ProjectDirs, XError> {
    ProjectDirs::from("", "", "xassets").ok_or(XError::ConfigError)
}

/// Return the per-user data directory:
/// `$XDG_DATA_HOME/xassets/` or `$HOME/.local/share/xassets`.
pub fn data_dir_path() -> Result<PathBuf, XError> {
    Ok(project_dir()?.data_dir().to_path_buf())
}

/// Return the per-user configuration directory.
#[allow(dead_code)]
pub fn config_path() -> Result<PathBuf, XError> {
    Ok(project_dir()?.config_dir().to_path_buf())
}

/// Return the temporary directory used for `.part` downloads.
pub fn tmp_dir_path() -> Result<PathBuf, XError> {
    Ok(data_dir_path()?.join("tmp"))
}
