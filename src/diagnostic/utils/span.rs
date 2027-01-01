use std::fmt;

/// A byte offset and length into the contents of a [`NamedSource`].
///
/// Drop-in substitute for miette's `SourceSpan`. Offsets are *byte* offsets
/// into the source text, matching miette's convention; `(usize, usize)` is
/// `(byte_offset, byte_len)`.
///
/// [`NamedSource`]: crate::diagnostic::utils::NamedSource
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SourceSpan {
    offset: usize,
    length: usize,
}

impl SourceSpan {
    /// Creates a span covering `length` bytes starting at byte `offset`.
    pub const fn new(offset: usize, length: usize) -> Self {
        Self { offset, length }
    }

    /// First byte covered by this span.
    pub const fn offset(&self) -> usize {
        self.offset
    }

    /// Number of bytes covered by this span.
    pub const fn len(&self) -> usize {
        self.length
    }

    /// One past the last byte covered by this span.
    pub const fn end(&self) -> usize {
        self.offset + self.length
    }

    /// Whether the span covers no bytes at all.
    pub const fn is_empty(&self) -> bool {
        self.length == 0
    }
}

impl From<(usize, usize)> for SourceSpan {
    fn from((offset, length): (usize, usize)) -> Self {
        Self::new(offset, length)
    }
}

impl From<SourceSpan> for (usize, usize) {
    fn from(span: SourceSpan) -> Self {
        (span.offset, span.length)
    }
}

impl fmt::Display for SourceSpan {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.offset, self.len())
    }
}

/// A [`SourceSpan`] tagged with a piece of text, mimicking miette's `NamedSpan`.
///
/// Used when a diagnostic wants to point at a span *and* carry a secondary
/// annotation for it that isn't rendered through the label machinery.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedSpan {
    label: String,
    span: SourceSpan,
}

impl NamedSpan {
    /// Creates a named span from a human-readable `label` and a byte `span`.
    pub fn new(label: impl Into<String>, span: SourceSpan) -> Self {
        Self {
            label: label.into(),
            span,
        }
    }

    /// The annotation text carried alongside the span.
    pub fn label(&self) -> &str {
        &self.label
    }

    /// The referenced byte range.
    pub fn span(&self) -> SourceSpan {
        self.span
    }
}
