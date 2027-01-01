//! Command-line subcommands and their arguments.

use clap::Subcommand;

/// Manage local and remote game assets with checksum indexes.
#[derive(Subcommand)]
pub enum Commands {
    /// Initialize the index and temporary directories.
    Init,

    /// Download one asset from the remote, verify its checksum, and install it locally.
    Add {
        /// Asset filename, for example `trade_office.glb`.
        #[arg(value_name = "ASSET")]
        asset: String,
        /// Asset type (`models`, `textures`, `icons`, `scripts`, `fonts`). Inferred when unambiguous.
        #[arg(long, short = 't', value_name = "TYPE")]
        r#type: Option<String>,
        /// Accept a remote checksum that differs from the local index and update it.
        #[arg(long)]
        force: bool,
    },

    /// Upload one local asset (or every local asset) to the remote and update its `.cks`.
    Push {
        /// Asset filename; omitted when `--all` is used.
        #[arg(value_name = "ASSET", required_unless_present = "all")]
        asset: Option<String>,
        /// Asset type override.
        #[arg(long, short = 't', value_name = "TYPE")]
        r#type: Option<String>,
        /// Push every local managed asset.
        #[arg(long = "all", action = clap::ArgAction::SetTrue, conflicts_with = "asset")]
        all: bool,
        /// Allow publishing local files whose checksum differs from the existing index.
        #[arg(long)]
        force: bool,
    },

    /// Download every indexed asset that is missing locally.
    Pull {
        /// Accept remote checksums that differ from the index and update them.
        #[arg(long)]
        force: bool,
    },

    /// Re-download every indexed asset, overwriting local copies.
    Restore {
        /// Accept remote checksums that differ from the index and update them.
        #[arg(long)]
        force: bool,
    },

    /// Remove one local asset, or every local asset with `--all`, keeping checksum indexes.
    #[command(alias = "rm")]
    Remove {
        /// Asset filename; omitted when `--all` is used.
        #[arg(value_name = "ASSET", required_unless_present = "all")]
        asset: Option<String>,
        /// Asset type override (with `--all`, limits removal to one type).
        #[arg(long, short = 't', value_name = "TYPE")]
        r#type: Option<String>,
        /// Remove every local managed asset while keeping project checksums.
        #[arg(long = "all", action = clap::ArgAction::SetTrue, conflicts_with = "asset")]
        all: bool,
    },

    /// Remove one local asset and its checksum index.
    #[command(alias = "del")]
    Delete {
        /// Asset filename.
        #[arg(value_name = "ASSET")]
        asset: String,
        /// Asset type override.
        #[arg(long, short = 't', value_name = "TYPE")]
        r#type: Option<String>,
    },

    /// Delete every local managed asset and every checksum index, after confirmation.
    Clear {
        /// Skip the interactive confirmation prompt.
        #[arg(long, short = 'y')]
        yes: bool,
    },

    /// List local managed assets with their checksum-index status.
    List,

    /// Query the remote repository and list its assets with local/index status.
    Fetch,

    #[command(alias = "rd")]
    /// Fetches the remote repository, lists the assets, and then creates `README.md` in the repo.
    Readme {
        /// The project's name
        #[arg(long, short = 'n')]
        name: String,
    },
}
