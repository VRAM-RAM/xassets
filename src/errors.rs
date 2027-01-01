use crate::diagnostic::Diagnostic;

#[derive(Debug)]
pub enum XError {
    IoError(std::io::Error),
    /// The wire bytes could not be interpreted as an HTTP request.
    HttpParse(String),
    /// A request target could not be resolved inside the served directory.
    HttpRoute(String),
    /// Config error : unable to retrieve config directory
    ConfigError,
    /// Serde error
    SerdeError(serde_json::Error),
    /// Error while parsing the address
    AddrParseError,
    /// Error while parsing something (int, string...) from std
    StdParsingError,
    /// Reqwest error
    ReqwestError(String),
}

impl XError {
    /// Returns the namespaced error code corresponding to the **kind** of a [`std::io::Error`].
    ///
    /// | **Error kind** | **Code** |
    /// |---|---|
    /// | [`std::io::ErrorKind::NotFound`] | `io::not_found` |
    /// | [`std::io::ErrorKind::PermissionDenied`] | `io::permission_denied` |
    /// | [`std::io::ErrorKind::NotADirectory`] | `io::not_a_directory` |
    /// | *other* | `io::io_error` |
    pub fn io_error_code(err: &std::io::Error) -> &'static str {
        use std::io::ErrorKind;

        match err.kind() {
            ErrorKind::NotFound => "io::not_found",
            ErrorKind::PermissionDenied => "io::permission_denied",
            ErrorKind::NotADirectory => "io::not_a_directory",
            _ => "io::io_error",
        }
    }

    /// Miette-style error code used in the rendered link/title block.
    ///
    /// The [`XError::IoError`] code is **derived** from the kind of the
    /// underlying [`std::io::Error`], so that e.g. a missing file yields the
    /// stable `io::not_found` code instead of a hard-coded fallback.
    pub fn code(&self) -> &'static str {
        match self {
            Self::IoError(err) => Self::io_error_code(err),
            Self::HttpParse(_) => "http::parse",
            Self::HttpRoute(_) => "http::route",
            Self::ConfigError => "misc::config_error",
            Self::SerdeError(_) => "misc::serde_error",
            Self::AddrParseError => "misc::parse_addr_error",
            Self::StdParsingError => "misc::std_parsing_error",
            Self::ReqwestError(_) => "http::reqwest_error",
        }
    }
}

impl std::fmt::Display for XError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ConfigError => write!(f, "error while retrieving the configuration path"),
            Self::IoError(err) => write!(f, "{err}"),
            Self::HttpParse(message) => write!(f, "malformed HTTP request: {message}"),
            Self::HttpRoute(message) => write!(f, "HTTP route error: {message}"),
            Self::SerdeError(err) => write!(f, "{err}"),
            Self::AddrParseError => write!(f, "error while parsing the Ip address"),
            Self::StdParsingError => write!(f, "error while parsing"),
            Self::ReqwestError(err) => write!(f, "{err}"),
        }
    }
}

impl std::error::Error for XError {}

impl From<std::io::Error> for XError {
    fn from(value: std::io::Error) -> Self {
        Self::IoError(value)
    }
}

impl From<XError> for String {
    fn from(error: XError) -> Self {
        format!("{}", error)
    }
}

pub fn crate_error(code: &str, message: impl Into<String>) -> Box<Diagnostic> {
    Box::new(Diagnostic::new(message).with_code(code))
}

/// Builds a boxed [`Diagnostic`] with a namespaced `code`, a human-readable
/// `message`, and an actionable `help` text (rendered as the `help:` footer).
///
/// Use this for errors that need guidance for the user (missing directory,
/// unreachable registry, …) on top of the stable `code`.
pub fn crate_error_with_help(
    code: &str,
    message: impl Into<String>,
    help: impl Into<String>,
) -> Box<Diagnostic> {
    Box::new(Diagnostic::new(message).with_code(code).with_help(help))
}

/// Shortens a [`std::path::Path`] for display, by stripping the `base` prefix.
/// \
/// The returned string is the path **relative to `base`**, with each path
/// component separated by a `/` (for example `indexes/sy/ns/syn`).
/// \
/// If `path` is not under `base`, the absolute/original path is returned
/// unchanged.
#[allow(dead_code)]
pub fn shorten_path(path: &std::path::Path, base: &std::path::Path) -> String {
    path.strip_prefix(base)
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|_| path.to_string_lossy().to_string())
}

pub type CrateResult<T> = Result<T, Box<Diagnostic>>;
