//! Asset file names, validation, and checksum-index paths.

use std::fmt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::_type::AssetType;
use crate::errors::{CrateResult, crate_error};

/// Reserved Windows device names (case-insensitive).
pub const RESERVED_NAMES: [&str; 22] = [
    "nul", "con", "aux", "prn", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// Extensions accepted by the asset manager.
pub const ALLOWED_EXTENSIONS: [&str; 13] = [
    "png", "jpeg", "jpg", "py", "blend", "glb", "ttf", "svg", "webp", "mp4", "mp3", "raw", "sh",
];

/// A validated `<name>.<ext>` asset filename.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AssetName {
    name: String,
    ext: String,
}

impl AssetName {
    /// Parse a filename such as `trade_office.glb`.
    ///
    /// The result is safe to use as a single path component: path separators,
    /// traversal characters, control characters, and reserved Windows device
    /// names are rejected.
    pub fn parse(value: &str) -> CrateResult<Self> {
        let Some((raw_name, raw_ext)) = value.split_once('.') else {
            return Err(crate_error(
                "parse::incorrect_asset_format",
                "The asset name is invalid: expected `<name>.<ext>`.",
            ));
        };
        if raw_name.is_empty() || raw_ext.is_empty() || raw_ext.contains('.') {
            return Err(crate_error(
                "parse::incorrect_asset_format",
                format!("The asset name `{value}` is invalid: expected exactly `<name>.<ext>`."),
            ));
        }
        if raw_name.len() > 64 {
            return Err(crate_error(
                "parse::incorrect_asset_name",
                format!("The asset name `{value}` is longer than 64 characters."),
            ));
        }
        if !raw_name.is_ascii() || !raw_ext.is_ascii() {
            return Err(crate_error(
                "parse::incorrect_asset_name",
                format!("The asset name `{value}` must be ASCII."),
            ));
        }
        if raw_name.starts_with('-') || raw_name.starts_with('_') {
            return Err(crate_error(
                "parse::incorrect_asset_name",
                format!("The asset name `{value}` must not start with `-` or `_`."),
            ));
        }
        if !raw_name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
        {
            return Err(crate_error(
                "parse::incorrect_asset_name",
                format!(
                    "The asset name `{value}` contains unsupported characters: use ASCII letters, digits, `-`, and `_` only."
                ),
            ));
        }
        let lower_name = raw_name.to_ascii_lowercase();
        if RESERVED_NAMES.contains(&lower_name.as_str()) {
            return Err(crate_error(
                "parse::incorrect_asset_name",
                format!("The asset name `{value}` is a reserved system name."),
            ));
        }

        let ext = raw_ext.to_ascii_lowercase();
        if !ALLOWED_EXTENSIONS.contains(&ext.as_str()) {
            return Err(crate_error(
                "parse::incorrect_asset_extension",
                format!("The extension `{raw_ext}` of `{value}` is not allowed."),
            ));
        }

        Ok(Self {
            name: raw_name.to_string(),
            ext,
        })
    }

    /// Full filename including extension, for example `dune.png`.
    pub fn as_str(&self) -> String {
        format!("{}.{}", self.name, self.ext)
    }

    /// Filename stem without extension.
    pub fn name_as_str(&self) -> &str {
        &self.name
    }

    /// Extension without the leading dot.
    pub fn ext_as_str(&self) -> &str {
        &self.ext
    }

    /// Checksum index filename, for example `dune.png.cks`.
    pub fn cks_file_name(&self) -> String {
        format!("{}.{}.cks", self.name_as_str(), self.ext_as_str())
    }

    /// Return the relative sharded checksum path under `index_dir/<type>/`.
    ///
    /// The shard still uses the filename stem, but the final file keeps the
    /// extension so `image.png.cks` and `image.svg.cks` cannot collide.
    pub fn index_sha_path(&self, index_dir: &Path, asset_type: AssetType) -> PathBuf {
        let file = self.cks_file_name();
        let shard = match self.name.len() {
            0 => unreachable!("AssetName cannot be empty"),
            1 => PathBuf::from("1").join(file),
            2 => PathBuf::from("2").join(file),
            3 => PathBuf::from("3").join(&self.name[..1]).join(file),
            _ => PathBuf::from(&self.name[..2])
                .join(&self.name[2..4])
                .join(file),
        };
        index_dir.join(asset_type.url_ref()).join(shard)
    }
}

impl fmt::Display for AssetName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}.{}", self.name, self.ext)
    }
}

#[cfg(test)]
mod tests {
    use super::AssetName;
    use crate::_type::AssetType;
    use std::path::Path;

    #[test]
    fn rejects_path_traversal_and_bad_shape() {
        for bad in [
            "../image.png",
            "dir/image.png",
            "image",
            "image.png.cks",
            "image.PNG.extra",
            "_image.png",
            "-image.png",
            "con.png",
            "image space.png",
            ".png",
            "image.",
        ] {
            assert!(AssetName::parse(bad).is_err(), "expected rejection: {bad}");
        }
    }

    #[test]
    fn accepts_valid_names_and_shards_with_extension() {
        let name = AssetName::parse("dune_sand_golden.png").unwrap();
        assert_eq!(name.as_str(), "dune_sand_golden.png");
        assert_eq!(name.cks_file_name(), "dune_sand_golden.png.cks");
        assert_eq!(
            name.index_sha_path(Path::new("indexes"), AssetType::Texture),
            Path::new("indexes/textures/du/ne/dune_sand_golden.png.cks")
        );

        let short = AssetName::parse("a.ttf").unwrap();
        assert_eq!(
            short.index_sha_path(Path::new("indexes"), AssetType::Font),
            Path::new("indexes/fonts/1/a.ttf.cks")
        );

        let upper = AssetName::parse("Icon.SVG").unwrap();
        assert_eq!(upper.as_str(), "Icon.svg");
    }
}
