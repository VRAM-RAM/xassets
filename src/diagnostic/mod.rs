mod utils;

use std::fmt;

use crate::errors::XError;

pub mod graphical;
pub mod theme;

impl From<std::io::Error> for Box<Diagnostic> {
    fn from(value: std::io::Error) -> Self {
        Box::new(
            Diagnostic::new(format!("IO Error : {}", value))
                .with_code(XError::io_error_code(&value)),
        )
    }
}

impl From<XError> for Box<Diagnostic> {
    fn from(value: XError) -> Self {
        let code = value.code();
        Box::new(Diagnostic::new(value.to_string()).with_code(code))
    }
}

pub use crate::diagnostic::graphical::GraphicalReportHandler;
#[allow(unused_imports)]
pub use crate::diagnostic::theme::{GraphicalTheme, ThemeStyles, should_colorize};
#[allow(unused_imports)]
pub use crate::diagnostic::utils::{LabeledSpan, NamedSource, NamedSpan, Snippet, SourceSpan};

/// Severity of a [`Diagnostic`], mimicking miette's `Severity`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    /// Hard error — rendered with the `✖` glyph.
    Error,
    /// Warning — rendered with the `⚠` glyph.
    Warning,
    /// Advice — rendered with the `☞` glyph.
    Advice,
    /// No severity; rendered without a glyph.
    NonError,
}

/// A fully-described error, ready to be rendered.
///
/// Replacement for `miette::Diagnostic`: it bundles a message, an optional
/// error code, help text, a URL, a severity, and the source snippets with
/// labels needed to draw the `╭─[…] │ · ─┬─ ╰──` frame.
#[derive(Debug)]
pub struct Diagnostic {
    message: String,
    code: String,
    help: Option<String>,
    url: String,
    severity: Severity,
    source: Option<NamedSource>,
    labels: Vec<LabeledSpan>,
}

impl Diagnostic {
    /// Creates a plain error diagnostic with the given `message`.
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            code: String::new(),
            help: None,
            url: String::new(),
            severity: Severity::Error,
            source: None,
            labels: Vec::new(),
        }
    }

    pub fn display(&self) {
        let mut out = String::new();
        GraphicalReportHandler::new_themed(theme())
            .colorize_for(&std::io::stderr())
            .render_report(&mut out, self)
            .expect("rendering a Diagnostic into String shouldn't fail");
        eprint!("{out}");
    }

    /// Sets the miette-style error code rendered in the link/title block.
    pub fn with_code(mut self, code: impl Into<String>) -> Self {
        self.code = code.into();
        self
    }

    /// Sets the `help:` footer text.
    pub fn with_help(mut self, help: impl Into<String>) -> Self {
        self.help = Some(help.into());
        self
    }

    /// Sets the documentation URL (currently informational only).
    pub fn with_url(mut self, url: impl Into<String>) -> Self {
        self.url = url.into();
        self
    }

    /// Sets the severity that selects the header glyph and color.
    pub fn with_severity(mut self, severity: Severity) -> Self {
        self.severity = severity;
        self
    }

    /// Attaches a [`NamedSource`] whose contents back the labelled spans.
    pub fn with_source(mut self, source: NamedSource) -> Self {
        self.source = Some(source);
        self
    }

    /// Pushes one labelled span drawn over `source` (see [`Self::with_source`]).
    pub fn with_label(mut self, label: LabeledSpan) -> Self {
        self.labels.push(label);
        self
    }

    /// Convenience: build the [`NamedSource`] + primary [`LabeledSpan`] from a
    /// [`Snippet`], mirroring `render_error`'s fallback-to-location label.
    pub fn with_snippet(mut self, snippet: &Snippet, label: Option<String>) -> Self {
        let source = NamedSource::new(snippet.source_name.clone(), snippet.source.clone());
        let span = LabeledSpan::new_with_span(label, SourceSpan::from(snippet.span));
        self.source = Some(source);
        self.labels.push(span);
        self
    }

    /// The human-readable message.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// The error code, if any.
    pub fn code(&self) -> &str {
        &self.code
    }

    /// Help text shown as the footer, if any.
    pub fn help(&self) -> Option<&str> {
        self.help.as_deref()
    }

    /// Documentation URL, currently informational.
    pub fn url(&self) -> &str {
        &self.url
    }

    /// Severity selecting the glyph and colors.
    pub fn severity(&self) -> Severity {
        self.severity
    }

    /// The source backing the labels, if any.
    pub fn source(&self) -> Option<&NamedSource> {
        self.source.as_ref()
    }

    /// All labelled spans to draw over [`Self::source`].
    pub fn labels(&self) -> &[LabeledSpan] {
        &self.labels
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

/// The default report theme: Unicode glyphs + RGB styles.
pub fn theme() -> GraphicalTheme {
    GraphicalTheme::unicode()
}

/// Renders an error report into a plain `String`.
///
/// Pure function so the layout can be unit-tested without touching stdout.
/// If no [`Snippet`] is provided, the report degrades gracefully to the
/// compact `✖ message` + `help:` form (no code frame). Colorization follows
/// `stdout`, `NO_COLOR`, and TTY detection.
pub fn render_error(
    msg: &str,
    error: &XError,
    location: &Option<String>,
    help: &Option<String>,
    snippet: &Option<Snippet>,
) -> String {
    // When a snippet is drawn, the location already appears as the curved
    // label; only fold it into the help text otherwise.
    let help_msg = if snippet.is_some() {
        help.as_ref().map(|h| h.to_string())
    } else {
        match (location, help) {
            (Some(location), Some(help)) => Some(format!("{help} (at {location})")),
            (Some(location), None) => Some(format!("Error occurred at {location}")),
            (None, Some(help)) => Some(help.to_string()),
            (None, None) => None,
        }
    };

    let mut diagnostic = Diagnostic::new(msg)
        .with_code(error.code())
        .with_url("No url for now")
        .with_severity(Severity::Error);

    if let Some(help) = help_msg {
        diagnostic = diagnostic.with_help(help);
    }

    if let Some(snippet) = snippet {
        let label = snippet.label.clone().or_else(|| location.clone());
        diagnostic = diagnostic.with_snippet(snippet, label);
    }

    let mut handler = GraphicalReportHandler::new_themed(theme())
        .with_urls(true)
        .with_links(true)
        .with_context_lines(1)
        .colorize_for(&std::io::stdout());

    let mut output = String::new();
    handler
        .render_report(&mut output, &diagnostic)
        .expect("rendering a Diagnostic into String shouldn't fail");
    output
}
