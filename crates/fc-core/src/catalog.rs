use std::{collections::BTreeSet, ops::Range};

use crate::{Block, BlockId, Connection, Update};

/// Blocks are sorted by (compound, name), so their positions serve as compact IDs.
/// Connections are grouped by destination. The reverse index stores only offsets.
#[derive(Default)]
pub struct Catalog {
    version: Option<String>,
    blocks: Vec<Block>,
    connections: Vec<Connection>,
    incoming: Vec<Range<usize>>,
    outgoing: Vec<Vec<usize>>,
}

impl Catalog {
    #[must_use]
    pub fn version(&self) -> Option<&str> {
        self.version.as_deref()
    }

    #[must_use]
    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    #[must_use]
    pub fn find(&self, compound: &str, name: &str) -> Option<BlockId> {
        self.blocks
            .binary_search_by(|block| block.identity().cmp(&(compound, name)))
            .ok()
            .map(BlockId)
    }

    #[must_use]
    pub fn block(&self, id: BlockId) -> &Block {
        &self.blocks[id.0]
    }

    pub fn incoming(&self, id: BlockId) -> impl Iterator<Item = &Connection> {
        self.connections[self.incoming[id.0].clone()].iter()
    }

    pub fn outgoing(&self, id: BlockId) -> impl Iterator<Item = &Connection> {
        self.outgoing[id.0].iter().map(|&i| &self.connections[i])
    }

    /// Replace the catalog or apply a delta. A successful update invalidates all block IDs.
    ///
    /// # Errors
    /// Rejects a stale delta before changing any records.
    pub fn apply(&mut self, update: Update) -> Result<(), &'static str> {
        if update.base.is_none() {
            self.blocks = update.upserts;
        } else {
            if update.base != self.version {
                return Err("Incorrect delta base");
            }
            let removed: BTreeSet<_> = update
                .removed
                .iter()
                .map(|(c, n)| (c.as_str(), n.as_str()))
                .collect();
            self.blocks
                .retain(|block| !removed.contains(&block.identity()));
            self.blocks.extend(update.upserts);
        }

        // Stable sorting puts replacements after old records. Keep the last upsert.
        self.blocks.sort_by(|a, b| a.identity().cmp(&b.identity()));
        self.blocks.dedup_by(|new, old| {
            if new.identity() != old.identity() {
                return false;
            }
            std::mem::swap(old, new);
            true
        });
        self.version = Some(update.version);
        self.index_connections();
        Ok(())
    }

    /// Export a standalone update for offline storage, without copying the blocks.
    #[must_use]
    pub fn full_update(&self) -> Option<Update<&[Block]>> {
        Some(Update::full(self.version()?, self.blocks()))
    }

    // Unchanged references can start or stop resolving when another block changes.
    fn index_connections(&mut self) {
        self.connections.clear();
        self.incoming.clear();
        self.outgoing = vec![Vec::new(); self.blocks.len()];
        for (dst, block) in self.blocks.iter().enumerate() {
            let start = self.connections.len();
            for (input, value) in &block.parameters {
                let Some((compound, name, output)) = reference(value, &block.compound) else {
                    continue;
                };
                let Some(src) = self.find(compound, name) else {
                    continue;
                };
                self.outgoing[src.0].push(self.connections.len());
                self.connections.push(Connection {
                    src,
                    output: output.into(),
                    dst: BlockId(dst),
                    input: input.clone(),
                });
            }
            self.incoming.push(start..self.connections.len());
        }
    }
}

/// An empty compound in an ICC parameter reference denotes the local compound.
fn reference<'a>(value: &'a str, local: &'a str) -> Option<(&'a str, &'a str, &'a str)> {
    let (compound, rest) = value.split_once(':')?;
    let (name, parameter) = rest.split_once('.')?;
    let word = |s: &str| s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    if !word(compound) || !word(name) || name.is_empty() || parameter.is_empty() {
        return None;
    }
    let compound = if compound.is_empty() { local } else { compound };
    Some((compound, name, parameter))
}
