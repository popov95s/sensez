//! Shared reading of `kind == "card"` style comparisons.

use super::node_names::NodeNames;
use super::walk::node_text;
use crate::spine::ir::KindCheck;
use tree_sitter::Node;

/// Grammar names behind a compared value and its kinds.
pub(crate) struct KindSyntax {
    /// Node kinds of a plain name or a dotted path.
    pub names: &'static [&'static str],
    pub string_text: fn(Node, &[u8]) -> Option<String>,
}

impl KindSyntax {
    /// `left == right`, with the kind on either side.
    pub fn equality(&self, left: Node, right: Node, src: &[u8]) -> Option<KindCheck> {
        self.check(left, &[right], src)
            .or_else(|| self.check(right, &[left], src))
    }

    /// `subject` tested against `values`; values that name no kind are ignored.
    pub fn check(&self, subject: Node, values: &[Node], src: &[u8]) -> Option<KindCheck> {
        let kinds: Vec<String> = values
            .iter()
            .filter_map(|value| self.kind(*value, src))
            .collect();
        if kinds.is_empty() {
            return None;
        }
        Some(KindCheck {
            line: subject.start_position().row + 1,
            subject: self.subject(subject, src)?,
            kinds,
        })
    }

    fn subject(&self, node: Node, src: &[u8]) -> Option<String> {
        let path = self.path(node, src)?;
        if enum_member(path).is_some() {
            return None;
        }
        path.rsplit('.').next().map(|name| name.trim().to_string())
    }

    fn kind(&self, node: Node, src: &[u8]) -> Option<String> {
        if let Some(path) = self.path(node, src) {
            return enum_member(path);
        }
        (self.string_text)(node, src).filter(|text| !text.is_empty())
    }

    fn path<'s>(&self, node: Node, src: &'s [u8]) -> Option<&'s str> {
        self.names
            .contains(&node.kind_name())
            .then(|| node_text(node, src))
            .flatten()
    }
}

/// `payments.Kind.CARD` → `Kind.CARD`.
fn enum_member(path: &str) -> Option<String> {
    let mut segments = path.rsplit('.');
    let member = segments.next().filter(|name| is_capitalized(name))?;
    let owner = segments.next().filter(|name| is_capitalized(name))?;
    Some(format!("{owner}.{member}"))
}

fn is_capitalized(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_uppercase())
}
