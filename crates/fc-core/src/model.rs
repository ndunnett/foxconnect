use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// A block is identified by its (compound, name) pair across dumps and updates.
pub type Key = (String, String);

/// Parsing borrows text from the dump (`Block<&str>`). Deserialized blocks own it.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Block<S: Ord = String> {
    pub compound: S,
    pub name: S,
    pub cp: S,
    pub station: S,
    pub parameters: BTreeMap<S, S>,
}

impl<S: Ord + AsRef<str>> Block<S> {
    pub(crate) fn identity(&self) -> (&str, &str) {
        (self.compound.as_ref(), self.name.as_ref())
    }

    #[must_use]
    pub fn key(&self) -> Key {
        let (compound, name) = self.identity();
        (compound.into(), name.into())
    }
}

impl Block {
    #[must_use]
    pub fn field(&self, field: &str) -> Option<&str> {
        Some(match field {
            "COMPOUND" => &self.compound,
            "NAME" => &self.name,
            "CP" => &self.cp,
            "STATION" => &self.station,
            _ => self.parameters.get(field)?,
        })
    }
}

/// Index into one catalog revision. Resolve a stable [`Key`] again after applying an update.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct BlockId(pub(crate) usize);

/// The catalog uses compact block IDs. Only detail responses need named endpoints.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct Connection<B = BlockId> {
    pub src: B,
    pub output: String,
    pub dst: B,
    pub input: String,
}

/// A complete replacement when `base` is absent, otherwise a delta against `base`.
/// Encoders can borrow the blocks rather than cloning an entire configuration.
#[derive(Deserialize, Serialize)]
pub struct Update<Blocks = Vec<Block>> {
    pub base: Option<String>,
    pub version: String,
    pub upserts: Blocks,
    #[serde(default)]
    pub removed: Vec<Key>,
}

impl<Blocks> Update<Blocks> {
    pub(crate) fn full(version: &str, upserts: Blocks) -> Self {
        Self {
            base: None,
            version: version.to_owned(),
            upserts,
            removed: Vec::new(),
        }
    }
}
