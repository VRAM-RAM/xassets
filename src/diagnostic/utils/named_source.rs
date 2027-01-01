/// A named chunk of source text, mimicking miette's `NamedSource`.
///
/// `contents` is the full text the renderer scans to compute line numbers and
/// columns for the labelled spans it draws.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedSource {
    name: String,
    contents: String,
}

impl NamedSource {
    /// Creates a source from a display `name` (e.g. `eck inspect`) and the
    /// underlying `contents`.
    pub fn new(name: impl Into<String>, contents: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            contents: contents.into(),
        }
    }

    /// Display name shown in the `╭─[name:line:col]` frame header.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Full source text used for line/column computation.
    pub fn contents(&self) -> &str {
        &self.contents
    }
}
