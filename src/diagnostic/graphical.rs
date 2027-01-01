//! Graphical engine for Diagnostics.

use std::fmt;
use std::io::IsTerminal;

use crate::diagnostic::theme::{GraphicalTheme, Style, should_colorize};
use crate::diagnostic::utils::{LabeledSpan, NamedSource};
use crate::diagnostic::{Diagnostic, Severity};

/// Visual width used when expanding tab characters while computing columns.
const TAB_WIDTH: usize = 4;

/// Maximum line width the renderer wraps text to.
const MAX_WIDTH: usize = 80;

/// Renders [`Diagnostic`]s as beautiful miette-style reports.
///
/// Pure string rendering: it never touches stdout. Whether escapes are
/// emitted is controlled by [`GraphicalReportHandler::with_colorize`], so the
/// same handler can draw into a terminal (colored) or into a test harness
/// (plain).
pub struct GraphicalReportHandler {
    theme: GraphicalTheme,
    with_urls: bool,
    with_links: bool,
    context_lines: usize,
    colorize: bool,
}

impl Default for GraphicalReportHandler {
    fn default() -> Self {
        Self::new()
    }
}

impl GraphicalReportHandler {
    /// A plain handler using the Unicode theme with no colorization.
    pub fn new() -> Self {
        Self::new_themed(GraphicalTheme::unicode())
    }

    /// A handler using `theme` for glyphs and colors.
    pub fn new_themed(theme: GraphicalTheme) -> Self {
        Self {
            theme,
            with_urls: false,
            with_links: false,
            context_lines: 1,
            colorize: false,
        }
    }

    /// Whether the code title should be rendered as a link block.
    pub const fn with_urls(mut self, yes: bool) -> Self {
        self.with_urls = yes;
        self
    }

    /// Alias of [`Self::with_urls`] kept for miette parity.
    pub const fn with_links(mut self, yes: bool) -> Self {
        self.with_links = yes;
        self
    }

    /// Number of surrounding context lines to show around labelled code.
    pub const fn with_context_lines(mut self, n: usize) -> Self {
        self.context_lines = n;
        self
    }

    /// Whether ANSI SGR escapes should be emitted.
    ///
    /// Callers can derive this from [`should_colorize`] or force a value;
    /// tests typically use `false` so output stays deterministic.
    pub const fn with_colorize(mut self, colorize: bool) -> Self {
        self.colorize = colorize;
        self
    }

    /// Whether ANSI escapes are currently enabled.
    pub const fn is_colorized(&self) -> bool {
        self.colorize
    }

    /// Renders `diagnostic` into `out`, appending to any existing content.
    pub fn render_report(&mut self, out: &mut String, d: &Diagnostic) -> fmt::Result {
        // Link/title block
        if !d.code().is_empty() && (self.with_urls || self.with_links) {
            let title = format!("{} (link)", d.code());
            out.push_str(&self.theme.styles.link.paint(&title, self.colorize));
            out.push_str("\n\n");
        }

        // Header
        let (glyph, style) = self.severity_glyph_and_style(d.severity());
        let prefix = format!(" {glyph} ");
        let header = assemble_wrapped(d.message(), &prefix, MAX_WIDTH);
        out.push_str(&style.paint(&header, self.colorize));
        out.push('\n');

        //  Source frame(s)
        // One miette-style frame per label: primary labels first (in the order
        // they were pushed), then secondary ones. Single-label diagnostics are
        // unchanged — they simply produce a single frame.
        if let Some(source) = d.source() {
            for label in d.labels().iter().filter(|label| label.is_primary()) {
                self.render_frame(out, source, label);
            }
            for label in d.labels().iter().filter(|label| !label.is_primary()) {
                self.render_frame(out, source, label);
            }
        }

        // Help
        if let Some(help) = d.help() {
            let prefix = " help: ";
            let help_out = assemble_wrapped(help, prefix, MAX_WIDTH);
            out.push_str(&self.theme.styles.link.paint(&help_out, self.colorize));
            out.push('\n');
        }

        Ok(())
    }

    /// Glyph + style for a severity, mirroring miette's glyph/color mapping.
    fn severity_glyph_and_style(&self, severity: Severity) -> (&'static str, Style) {
        use Severity::{Advice, Error, Warning};
        let chars = &self.theme.characters;
        let styles = self.theme.styles;
        match severity {
            Error => (chars.error, styles.error),
            Warning => (chars.warning, styles.warning),
            Advice => (chars.advice, styles.advice),
            // Rendering an error-report without a severity: no glyph.
            _ => ("", styles.footer),
        }
    }

    /// Draws the `╭─[name:line:col]` frame around a single-line label.
    ///
    /// Only single-line spans are supported here; spans that would cross a
    /// newline are clipped to their starting line.
    fn render_frame(&self, out: &mut String, source: &NamedSource, label: &LabeledSpan) {
        let contents = source.contents();
        let span = label.span();
        let line_starts = line_starts(contents);
        let line_idx = line_starts
            .partition_point(|&start| start <= span.offset())
            .saturating_sub(1);
        let line_no = line_idx + 1;

        let line_abs_start = line_starts[line_idx];
        let line_abs_end = strip_eol(
            contents,
            line_starts
                .get(line_idx + 1)
                .copied()
                .unwrap_or(contents.len()),
        );

        // Visual columns, tab-expanded to TAB_WIDTH.
        let start_col = visual_col(contents, line_abs_start, span.offset().min(line_abs_end));
        let clipped_end = span.end().min(line_abs_end).max(span.offset());
        let span_width = visual_col(contents, span.offset(), clipped_end).max(1);

        let first = line_idx.saturating_sub(self.context_lines);
        let last = (line_idx + self.context_lines).min(line_starts.len() - 1);
        let digits = (last + 1).to_string().len();
        let bar = digits + 1;

        // Frame header:  ╭─[name:line:col]
        let header = format!(
            "{}{}[{}:{}:{}]",
            self.theme.characters.top_border,
            self.theme.characters.hborder,
            source.name(),
            line_no,
            start_col + 1,
        );
        push_bar(
            out,
            bar,
            &self.theme.styles.link.paint(&header, self.colorize),
        );
        out.push('\n');

        for idx in first..line_idx {
            self.render_gutter_line(out, digits, idx, contents, &line_starts);
        }

        // Label line + underline + pointer.
        self.render_gutter_line(out, digits, line_idx, contents, &line_starts);

        let chars = &self.theme.characters;
        let center = span_width / 2;
        let underline = format!(
            "{}{}{}",
            chars.underbar.repeat(center),
            chars.link,
            chars.underbar.repeat(span_width - center - 1),
        );
        let marker = self
            .theme
            .styles
            .gutter
            .paint(chars.sidebar_c, self.colorize);
        push_bar(out, bar, &marker);
        out.push_str(&" ".repeat(start_col + 1));
        out.push_str(&self.theme.styles.highlight.paint(&underline, self.colorize));
        out.push('\n');

        if let Some(text) = label.label() {
            let indent = start_col + center + 1;
            push_bar(out, bar, &marker);
            out.push_str(&" ".repeat(indent));
            let pointer = format!("{}{}{} {text}", chars.pointer, chars.hborder, chars.hborder);
            out.push_str(&self.theme.styles.highlight.paint(&pointer, self.colorize));
            out.push('\n');
        }

        for idx in line_idx + 1..=last {
            self.render_gutter_line(out, digits, idx, contents, &line_starts);
        }

        // Frame footer:  ╰────
        let footer = format!("{}{}", chars.bottom_border, chars.hborder.repeat(4));
        push_bar(
            out,
            bar,
            &self.theme.styles.gutter.paint(&footer, self.colorize),
        );
        out.push('\n');
    }

    /// A single gutter row: `{line_no} │ {text}`. The gutter prefix is rendered
    /// in the `gutter` style (dimmed); the code text stays plain.
    fn render_gutter_line(
        &self,
        out: &mut String,
        digits: usize,
        idx: usize,
        contents: &str,
        line_starts: &[usize],
    ) {
        let start = line_starts[idx];
        let end = line_starts.get(idx + 1).copied().unwrap_or(contents.len());
        let end = strip_eol(contents, end);
        let text = &contents[start..end];
        let idx_pad = format!("{num:>digits$}", num = idx + 1);
        let num = format!("{idx_pad} │ ");
        out.push_str(&self.theme.styles.gutter.paint(&num, self.colorize));
        out.push_str(text);
        out.push('\n');
    }
}

/// Writes a line to `out` whose vertical bar column is at `bar`.
///
/// Rows produced look like `  ╭─…`, `  ·`, `  ╰────`: the prefix is
/// `bar` spaces, then `content` starts exactly where `│` sits on gutter rows.
fn push_bar(out: &mut String, bar: usize, content: &str) {
    out.push_str(&" ".repeat(bar));
    out.push_str(content);
}

/// Strips a trailing `\r\n`, `\n`, or `\r` before a line boundary.
fn strip_eol(contents: &str, end: usize) -> usize {
    let end = if end > 0 && contents.as_bytes()[end - 1] == b'\n' {
        end - 1
    } else {
        end
    };
    if end > 0 && contents.as_bytes()[end - 1] == b'\r' {
        end - 1
    } else {
        end
    }
}

/// Byte offsets where every line in `contents` begins.
fn line_starts(contents: &str) -> Vec<usize> {
    let mut starts = vec![0usize];
    for (i, b) in contents.bytes().enumerate() {
        if b == b'\n' {
            starts.push(i + 1);
        }
    }
    // A trailing newline would otherwise add a phantom empty final line whose
    // stripped end would sit *before* its start.
    if starts.last() == Some(&contents.len()) {
        starts.pop();
    }
    starts
}

/// Visual width of `contents[start..end]`, expanding tabs to [`TAB_WIDTH`].
fn visual_col(contents: &str, start: usize, end: usize) -> usize {
    let mut col = 0;
    for ch in contents[start..end].chars() {
        match ch {
            '\t' => col += TAB_WIDTH - (col % TAB_WIDTH),
            _ => col += 1,
        }
    }
    col
}

/// Wraps `text` so that, once prefixed with `prefix` on the first line and
/// `prefix.len()` spaces on continuations, every line stays within `width`.
fn assemble_wrapped(text: &str, prefix: &str, width: usize) -> String {
    let lines = wrap_to_lines(text, width.saturating_sub(prefix.len()));
    let mut out = String::new();
    for (i, line) in lines.iter().enumerate() {
        if i == 0 {
            out.push_str(prefix);
            out.push_str(line);
        } else {
            out.push('\n');
            out.push_str(&" ".repeat(prefix.len()));
            out.push_str(line);
        }
    }
    out
}

/// Greedy word-wrap: each returned line is at most `width` bytes.
fn wrap_to_lines(text: &str, width: usize) -> Vec<String> {
    if text.len() <= width {
        return vec![text.to_string()];
    }
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    for word in text.split(' ') {
        if word.is_empty() {
            if !current.is_empty() && !current.ends_with(' ') {
                current.push(' ');
            }
            continue;
        }
        let candidate = if current.is_empty() {
            word.to_string()
        } else {
            format!("{current} {word}")
        };
        if candidate.len() > width && !current.is_empty() {
            lines.push(current);
            current = word.to_string();
        } else {
            current = candidate;
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

/// Convenience: enable color for a real TTY, plain otherwise.
impl GraphicalReportHandler {
    /// Applies [`should_colorize`] for `stream` (e.g. `std::io::stdout`).
    pub fn colorize_for(mut self, stream: &impl IsTerminal) -> Self {
        self.colorize = should_colorize(stream);
        self
    }
}
