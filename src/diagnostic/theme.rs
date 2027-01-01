use std::io::IsTerminal;

/// ANSI SGR foreground/background color classes.
///
/// Kept deliberately small: the graphical theme only needs a handful of hues.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Color {
    /// SGR 31 — used for errors.
    Red,

    /// SGR 91 — bright/prominent errors.
    BrightRed,

    /// SGR 33 — warning text.
    Yellow,

    /// SGR 36 — advice/hints.
    Cyan,

    /// SGR 96 — bright advice.
    BrightCyan,

    /// SGR 35 — rarely used accents.
    Magenta,

    /// SGR 92 — bright successful states.
    BrightGreen,
}

impl Color {
    fn sgr(self) -> u8 {
        match self {
            Color::Red => 31,
            Color::BrightRed => 91,
            Color::Yellow => 33,
            Color::Cyan => 36,
            Color::BrightCyan => 96,
            Color::Magenta => 35,
            Color::BrightGreen => 92,
        }
    }
}

/// A composable ANSI text style (foreground + bold + dim).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Style {
    fg: Option<Color>,
    bold: bool,
    dim: bool,
}

impl Style {
    /// An unstyled style: renders text verbatim.
    pub const fn new() -> Self {
        Self {
            fg: None,
            bold: false,
            dim: false,
        }
    }

    /// Marks the text bold (SGR 1).
    pub const fn bold(mut self) -> Self {
        self.bold = true;
        self
    }

    /// Marks the text dim, i.e. faded out (SGR 2) — used for frame borders
    /// and gutter line numbers.
    pub const fn dim(mut self) -> Self {
        self.dim = true;
        self
    }

    /// Sets the foreground color.
    pub const fn fg(mut self, color: Color) -> Self {
        self.fg = Some(color);
        self
    }

    /// Wraps `text` in the matching SGR escape sequence.
    ///
    /// When `colorize` is `false` (no TTY, `NO_COLOR`, or under test) the text
    /// is returned verbatim with no escapes emitted.
    pub fn paint(self, text: &str, colorize: bool) -> String {
        if !colorize || (self.fg.is_none() && !self.bold && !self.dim) {
            return text.to_string();
        }

        let mut params = Vec::new();

        if self.bold {
            params.push("1".to_string());
        }

        if self.dim {
            params.push("2".to_string());
        }

        if let Some(fg) = self.fg {
            params.push(fg.sgr().to_string());
        }

        format!("\x1b[{}m{text}\x1b[0m", params.join(";"))
    }
}

impl Default for Style {
    fn default() -> Self {
        Self::new()
    }
}

/// Per-severity and per-role text styles used by the graphical handler.
#[derive(Debug, Clone, Copy)]
pub struct ThemeStyles {
    /// Style of the error glyph + message.
    pub error: Style,

    /// Style of the warning glyph + message.
    pub warning: Style,

    /// Style of the advice glyph + message.
    pub advice: Style,

    /// Style of the underline / pointer accents.
    pub highlight: Style,

    /// Style of the frame borders and footer.
    pub footer: Style,

    /// Style of hyperlink-ish elements: the `code (link)` title, the
    /// `╭─[name:line:col]` header, and the `help:` footer.
    pub link: Style,

    /// Style of the gutter (line numbers and `│` / `·` markers).
    pub gutter: Style,
}

impl ThemeStyles {
    /// A neutral theme with no colors.
    pub const fn plain() -> Self {
        Self {
            error: Style::new(),
            warning: Style::new(),
            advice: Style::new(),
            highlight: Style::new(),
            footer: Style::new(),
            link: Style::new(),
            gutter: Style::new(),
        }
    }

    /// The default RGB theme: bright-red bold errors, yellow bold warnings,
    /// cyan advice, red highlight accents, cyan links, and a dimmed gutter.
    pub const fn rgb() -> Self {
        Self {
            error: Style::new().fg(Color::BrightRed).bold(),
            warning: Style::new().fg(Color::Yellow).bold(),
            advice: Style::new().fg(Color::Cyan),
            highlight: Style::new().fg(Color::BrightRed).bold(),
            footer: Style::new(),
            link: Style::new().fg(Color::BrightCyan),
            gutter: Style::new().dim(),
        }
    }
}

/// The set of glyphs used to draw reports.
///
/// Unicode builds (`╭ ─ ┬ ╰ │ · ✖`) match miette's graphical output; the
/// `ascii()` variant degrades gracefully for terminals without glyph support.
#[derive(Debug, Clone)]
pub struct Characters {
    /// Glyph rendered before error messages.
    pub error: &'static str,

    /// Glyph rendered before warning messages.
    pub warning: &'static str,

    /// Glyph rendered before advice messages.
    pub advice: &'static str,

    /// Top-left frame corner: `╭`.
    pub top_border: &'static str,

    /// Bottom-left frame corner: `╰`.
    pub bottom_border: &'static str,

    /// Vertical frame border outside a label frame: `╰` (the label pointer).
    pub sidebar_v: &'static str,

    /// Empty frame border (no gutter digits): `·`.
    pub sidebar_c: &'static str,

    /// Horizontal frame dash: `─`.
    pub hborder: &'static str,

    /// Horizontal underline dash: `─`.
    pub underbar: &'static str,

    /// The `┬` junction left at the middle of an underline.
    pub link: &'static str,

    /// Curved label pointer: `╰`.
    pub pointer: &'static str,
}

impl Characters {
    /// Unicode drawing characters, mirroring miette's `GraphicalTheme::unicode`.
    pub const fn unicode() -> Self {
        Self {
            error: "✖",
            warning: "⚠",
            advice: "☞",
            top_border: "╭",
            bottom_border: "╰",
            sidebar_v: "│",
            sidebar_c: "·",
            hborder: "─",
            underbar: "─",
            link: "┬",
            pointer: "╰",
        }
    }

    /// Plain-ASCII fallback when Unicode support is unavailable.
    pub const fn ascii() -> Self {
        Self {
            error: "x",
            warning: "!",
            advice: ">",
            top_border: "<",
            bottom_border: "v",
            sidebar_v: "|",
            sidebar_c: "|",
            hborder: "-",
            underbar: "-",
            link: "^",
            pointer: "`",
        }
    }
}

/// A complete graphical theme: styles + glyphs.
#[derive(Debug, Clone)]
pub struct GraphicalTheme {
    pub styles: ThemeStyles,
    pub characters: Characters,
}

impl GraphicalTheme {
    /// The default Unicode theme with RGB styles.
    pub fn unicode() -> Self {
        Self {
            styles: ThemeStyles::rgb(),
            characters: Characters::unicode(),
        }
    }

    /// An ASCII theme with no colors (used for tests and non-Unicode terminals).
    pub fn ascii() -> Self {
        Self {
            styles: ThemeStyles::plain(),
            characters: Characters::ascii(),
        }
    }
}

/// Whether ANSI escapes should be emitted for `stream`.
///
/// Color is enabled when the stream is an interactive terminal **unless**
/// `NO_COLOR` is set to a non-empty value (see <https://no-color.org>).
/// `FORCE_COLOR` or a non-zero `CLICOLOR_FORCE` force color regardless of
/// whether the stream is a terminal (so piped output can stay colored).
pub fn should_colorize(stream: &impl IsTerminal) -> bool {
    if std::env::var("NO_COLOR").is_ok_and(|v| !v.is_empty()) {
        return false;
    }
    let forced = std::env::var("FORCE_COLOR").is_ok_and(|v| !v.is_empty() && v != "0")
        || std::env::var("CLICOLOR_FORCE").is_ok_and(|v| !v.is_empty() && v != "0");
    forced || stream.is_terminal()
}
