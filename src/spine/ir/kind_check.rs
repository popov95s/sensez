//! Comparisons that tell kinds apart, as a language profile sees them.

/// A named value compared with one or more literal kinds.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct KindCheck {
    pub line: usize,
    /// Last segment of the compared path (`kind` in `order.kind`).
    pub subject: String,
    /// String values, or enum members as `Kind.Card`.
    pub kinds: Vec<String>,
}
