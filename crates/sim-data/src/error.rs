//! Content errors: which file, and a message a content author can act on.

/// One problem found while loading or validating content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentError {
    /// Path under `data/`, with `/` separators.
    pub file: String,
    pub message: String,
}

impl ContentError {
    /// An error in `file`.
    pub fn new(file: &str, message: impl Into<String>) -> Self {
        Self {
            file: file.to_owned(),
            message: message.into(),
        }
    }
}

impl std::fmt::Display for ContentError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "data/{}: {}", self.file, self.message)
    }
}

impl std::error::Error for ContentError {}

/// Collects errors so the lint reports all of them, not just the first.
#[derive(Debug, Default)]
pub struct Errors {
    list: Vec<ContentError>,
}

impl Errors {
    /// Records one error.
    pub fn push(&mut self, file: &str, message: impl Into<String>) {
        self.list.push(ContentError::new(file, message));
    }

    /// Whether nothing was recorded.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// Every error recorded so far.
    #[must_use]
    pub fn into_vec(self) -> Vec<ContentError> {
        self.list
    }

    /// `Ok(value)` if nothing was recorded, else every error.
    pub fn finish<T>(self, value: T) -> Result<T, Vec<ContentError>> {
        if self.list.is_empty() {
            Ok(value)
        } else {
            Err(self.list)
        }
    }
}
