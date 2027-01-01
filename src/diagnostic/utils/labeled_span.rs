use crate::diagnostic::utils::SourceSpan;

/// A [`SourceSpan`] annotated with an optional label, mimicking miette's
/// `LabeledSpan`.
///
/// Primary labels are drawn first and anchor the `╭─[name:line:col]` frame
/// header location; each label is rendered as its own curved `╰── label`
/// frame over the diagnostic's source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LabeledSpan {
    label: Option<String>,
    span: SourceSpan,
    primary: bool,
}

impl LabeledSpan {
    /// Creates a *primary* label. The first primary label anchors the frame
    /// header shown in the rendered report.
    pub fn new_with_span(label: Option<String>, span: SourceSpan) -> Self {
        Self {
            label,
            span,
            primary: true,
        }
    }

    /// Creates a secondary (non-primary) label; rendered as an underline
    /// annotation but never used for the frame header location.
    pub fn new_non_primary(label: Option<String>, span: SourceSpan) -> Self {
        Self {
            label,
            span,
            primary: false,
        }
    }

    /// Text drawn next to the curved `╰──` pointer, if any.
    pub fn label(&self) -> Option<&str> {
        self.label.as_deref()
    }

    /// Byte range this label annotates.
    pub fn span(&self) -> SourceSpan {
        self.span
    }

    /// Whether this label anchors the frame header location.
    pub fn is_primary(&self) -> bool {
        self.primary
    }
}
