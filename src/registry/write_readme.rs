use reqwest::Client;

use crate::{
    errors::CrateResult,
    registry::{Registry, remote::Remote},
};

impl Registry {
    pub async fn write_and_push_readme(project_name: &str, client: &Client) -> CrateResult<()> {
        let list = Self::fetch_remote(client).await?;

        let mut readme = format!("{}'s asset library - XAssets", bold(project_name));
        let mut count = 0u16;

        for row in list {
            readme.push('\n');
            readme.push_str(&format!(
                "* {} : {} - [{}]({})",
                code(&row.asset.asset_type.to_string()),
                bold(&row.asset.name.as_str()),
                italic(&row.asset.remote_path()),
                &row.asset.remote_path()
            ));
            count += 1;
        }

        readme.push('\n');

        if count == 0 {
            readme.push_str("No asset yet. You can push one using `xassets push <asset> [--type TYPE] [--force]`");
        } else {
            readme.push_str(&format!("{} assets", count));
        }

        let remote = Remote::from_env()?;
        remote
            .upload_file(client, "README.md", readme.as_bytes())
            .await?;

        Ok(())
    }
}

fn bold(value: &str) -> String {
    format!("**{}**", value)
}

fn italic(value: &str) -> String {
    format!("_{}_", value)
}

fn code(value: &str) -> String {
    format!("`{}`", value)
}
