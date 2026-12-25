use std::{fmt, str::FromStr};

/// A position in the tree, written like `head[0]/hair[0]`. Empty for the root.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodePath(pub(crate) Vec<(String, usize)>);

impl NodePath {
    pub fn root() -> Self {
        NodePath::default()
    }

    pub fn child(&self, slot: &str, index: usize) -> Self {
        let mut steps = self.0.clone();
        steps.push((slot.to_owned(), index));
        NodePath(steps)
    }

    /// The parent's position, and the slot and index in it. `None` for the root.
    pub fn split_last(&self) -> Option<(NodePath, &str, usize)> {
        let ((slot, index), parent) = self.0.split_last()?;
        Some((NodePath(parent.to_vec()), slot, *index))
    }
}

impl fmt::Display for NodePath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0.is_empty() {
            return f.write_str("root");
        }
        for (i, (slot, index)) in self.0.iter().enumerate() {
            let separator = if i == 0 { "" } else { "/" };
            write!(f, "{separator}{slot}[{index}]")?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("`{0}` is not in the form `head[0]/hair[0]`")]
pub struct PathError(String);

impl FromStr for NodePath {
    type Err = PathError;
    fn from_str(text: &str) -> Result<Self, PathError> {
        if text.is_empty() || text == "root" {
            return Ok(NodePath::root());
        }
        text.split('/')
            .map(|step| {
                let (slot, index) = step.strip_suffix(']')?.split_once('[')?;
                Some((slot.to_owned(), index.parse().ok()?))
            })
            .collect::<Option<_>>()
            .map(NodePath)
            .ok_or_else(|| PathError(text.to_owned()))
    }
}
