use crate::errors::{CrateResult, crate_error};
use reqwest::header::HeaderValue;

pub fn default_user_agent() -> CrateResult<HeaderValue> {
    match HeaderValue::from_str(&format!("xassets/{}", env!("CARGO_PKG_VERSION"))) {
        Ok(header) => Ok(header),
        Err(e) => Err(crate_error(
            "http::invalid_user_agent",
            format!(
                "The name of the package contains invalid characters : {}",
                e
            ),
        )),
    }
}
