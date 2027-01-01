//! **XAssets** is an asset manager I made for a personal project.
//!
//! It keeps heavy model/texture/font/icon/script assets in a Forgejo
//! repository, downloads them on demand under the project root, and stores
//! per-asset SHA-256 checksum indexes inside `indexes/`.

use clap::Parser;
use reqwest::Client;

use crate::{
    _type::AssetType,
    asset::Asset,
    cli::{Cli, commands::Commands, table::print_table},
    errors::{CrateResult, crate_error, crate_error_with_help},
    registry::Registry,
};

mod _type;
mod asset;
mod asset_name;
mod base64;
mod cli;
#[allow(dead_code)]
mod diagnostic;
mod directory;
mod errors;
mod registry;
mod user_agent;

#[tokio::main]
async fn main() {
    let cli = Cli::parse();
    if let Err(error) = run(cli).await {
        error.display();
        std::process::exit(1);
    }
}

async fn run(cli: Cli) -> CrateResult<()> {
    let client = Client::builder().build().map_err(|error| {
        crate_error_with_help(
            "http::reqwest_error",
            format!("Failed to build the HTTP client: {error}"),
            "Report this error: it should not depend on user input.",
        )
    })?;

    match cli.command {
        Commands::Init => {
            Registry::init()?;
            println!("XAssets initialized: checksum index and temporary directories are ready.");
        }

        Commands::Readme { name } => {
            Registry::write_and_push_readme(&name, &client).await?;
            println!("Wrote and pushed `README.md`.")
        }

        Commands::Add {
            asset,
            r#type,
            force,
        } => {
            let asset = Asset::parse(&asset, &r#type)?;
            let checksum = Registry::add_asset(&asset, &client, force).await?;
            println!(
                "Added {} ({}) [{}]",
                asset.name,
                asset.asset_type,
                short_checksum(&checksum)
            );
        }

        Commands::Push {
            asset,
            r#type,
            all,
            force,
        } => {
            if all {
                let pushed = Registry::push_all(&client, force).await?;
                println!("Pushed {} local asset(s).", pushed.len());
            } else {
                let Some(asset) = asset else {
                    return Err(crate_error("cli::missing_asset", "No asset was provided."));
                };
                let asset = Asset::parse(&asset, &r#type)?;
                let checksum = Registry::push_asset(&asset, &client, force).await?;
                println!(
                    "Pushed {} ({}) [{}]",
                    asset.name,
                    asset.asset_type,
                    short_checksum(&checksum)
                );
            }
        }

        Commands::Pull { force } => {
            let downloaded = Registry::pull(&client, force).await?;
            if downloaded.is_empty() {
                println!("All indexed assets are already local.");
            } else {
                println!("Pulled {} asset(s).", downloaded.len());
            }
        }

        Commands::Restore { force } => {
            let downloaded = Registry::restore(&client, force).await?;
            println!("Restored {} asset(s).", downloaded.len());
        }

        Commands::Remove { asset, r#type, all } => {
            if all {
                let filter: Option<AssetType> =
                    r#type.as_deref().map(AssetType::from_str).transpose()?;
                let removed = Registry::remove_all(filter)?;
                println!("Removed {removed} local asset(s); checksum indexes were kept.");
            } else {
                let Some(asset) = asset else {
                    return Err(crate_error("cli::missing_asset", "No asset was provided."));
                };
                let asset = Asset::parse(&asset, &r#type)?;
                Registry::remove_asset(&asset)?;
                println!("Removed local file {}; checksum index kept.", asset.name);
            }
        }

        Commands::Delete { asset, r#type } => {
            let asset = Asset::parse(&asset, &r#type)?;
            Registry::delete_asset(&asset)?;
            println!("Deleted local file and checksum index for {}.", asset.name);
        }

        Commands::Clear { yes } => {
            if !yes {
                println!(
                    "\nClear every local asset and checksum index? This removes all local copies and all indexes. [y/N]"
                );

                let mut answer = String::new();
                std::io::stdin().read_line(&mut answer).map_err(|error| {
                    crate_error(
                        "io::io_error",
                        format!("Could not read confirmation: {error}"),
                    )
                })?;
                if !answer.trim().eq_ignore_ascii_case("y") {
                    println!("Clear aborted.");
                    return Ok(());
                }
            }

            let removed = Registry::clear()?;
            println!("Cleared {removed} local asset(s) and all checksum indexes.");
        }

        Commands::List => {
            let rows = Registry::list_local()?;
            print_table(&rows);
        }

        Commands::Fetch => {
            let rows = Registry::fetch_remote(&client).await?;
            print_table(&rows);
        }
    }

    Ok(())
}

fn short_checksum(checksum: &str) -> String {
    checksum.chars().take(12).collect()
}
