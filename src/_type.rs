//! Asset categories and extension-based type inference.

use std::fmt;

use crate::{
    asset_name::ALLOWED_EXTENSIONS,
    errors::{CrateResult, crate_error, crate_error_with_help},
};

/// All asset categories supported by XAssets, in stable display order.
pub const ASSET_TYPES: [AssetType; 5] = [
    AssetType::Model,
    AssetType::Texture,
    AssetType::Icon,
    AssetType::Script,
    AssetType::Font,
];

/// The category of an asset. It determines both the remote folder and the
/// local destination directory.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AssetType {
    /// 3D models and Blender sources (`.glb`, `.blend`).
    Model,
    /// Raster textures and sprites (`.png`, image formats).
    Texture,
    /// Vector icons (`.svg`, or explicit icon images).
    Icon,
    /// Python/shell generation or helper scripts.
    Script,
    /// Fonts (`.ttf`).
    Font,
}

impl AssetType {
    /// Folder name used in the remote repository and under the project root.
    pub fn url_ref(&self) -> &'static str {
        match self {
            Self::Font => "fonts",
            Self::Icon => "icons",
            Self::Model => "models",
            Self::Script => "scripts",
            Self::Texture => "textures",
        }
    }

    /// Local directory name under the repository root for this category.
    ///
    /// Kept in this one method so the project can later remap categories to
    /// directories such as `game/assets/models` or `art/` without touching
    /// command implementations.
    pub fn local_dir(&self) -> &'static str {
        self.url_ref()
    }

    /// Parse an explicit `--type` value, or infer the type from the extension.
    pub fn parse(value: &Option<String>, extension: &str) -> CrateResult<Self> {
        match value {
            Some(value) => Self::from_str(value),
            None => Self::from_ext(extension),
        }
    }

    /// Infer an asset category from a file extension.
    pub fn from_ext(ext: &str) -> CrateResult<Self> {
        let ext = ext.to_ascii_lowercase();
        if !ALLOWED_EXTENSIONS.contains(&ext.as_str()) {
            return Err(crate_error(
                "parse::incorrect_asset_extension",
                format!("The extension `{ext}` of the asset is not allowed."),
            ));
        }

        match ext.as_str() {
            "blend" | "glb" => Ok(Self::Model),
            "py" | "sh" => Ok(Self::Script),
            "ttf" => Ok(Self::Font),
            "png" | "jpeg" | "jpg" | "webp" => Ok(Self::Texture),
            "svg" => Ok(Self::Icon),
            _ => Err(crate_error_with_help(
                "parse::no_asset_type_inferred",
                format!("Could not infer an asset type from extension `{ext}`."),
                "Specify a type explicitly with `--type <TYPE>`.",
            )),
        }
    }

    /// Parse a category name or alias supplied on the command line.
    pub fn from_str(value: &str) -> CrateResult<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "font" | "fonts" => Ok(Self::Font),
            "texture" | "textures" | "sprite" | "sprites" => Ok(Self::Texture),
            "icon" | "icons" => Ok(Self::Icon),
            "script" | "scripts" | "python" | "bash" | "sh" => Ok(Self::Script),
            "model" | "models" | "blender" | "3d" => Ok(Self::Model),
            _ => Err(crate_error_with_help(
                "parse::incorrect_asset_type",
                format!("The asset type `{value}` is invalid."),
                "Use one of: models, textures, icons, scripts, fonts.",
            )),
        }
    }
}

impl fmt::Display for AssetType {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.url_ref())
    }
}
