//! Command-line parser definitions and terminal styling.

pub mod commands;
pub mod table;
mod theme;

use clap::Parser;

use crate::cli::{commands::Commands, theme::silver_black_styles};

/// Top-level XAssets command-line parser.
#[derive(Parser)]
#[command(name = "xassets", display_name = "XAssets")]
#[command(infer_subcommands = true, infer_long_args = true)]
#[command(author = "Olruix")]
#[command(version = "0.0.1")]
#[command(about = "Manage game assets outside the repository with checksum indexes")]
#[command(styles = silver_black_styles())]
pub struct Cli {
    /// Selected subcommand.
    #[command(subcommand)]
    pub command: Commands,
}
