use std::{
    collections::BTreeMap,
    sync::{Arc, PoisonError, RwLock},
};

use bytes::Bytes;
use sha2::{Digest, Sha256};

use crate::{Key, Update};

mod error;
mod parse;

pub use error::ParseError;

/// Readers see one complete revision while a background scan builds the next.
pub struct Feed {
    pattern: String,
    current: RwLock<Arc<EncodedSnapshot>>,
}

impl Feed {
    /// # Errors
    /// Returns an error if the pattern, a file or a block is invalid.
    pub fn load(pattern: &str) -> Result<Self, ParseError> {
        let snapshot = EncodedSnapshot::load(pattern, None)?;
        Ok(Self {
            pattern: pattern.into(),
            current: RwLock::new(snapshot),
        })
    }

    fn current(&self) -> Arc<EncodedSnapshot> {
        self.current
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    #[must_use]
    pub fn block_count(&self) -> usize {
        self.current().hashes.len()
    }

    /// Rescan the original files, retaining the last transition on unchanged scans.
    ///
    /// # Errors
    /// Leaves the current revision intact on any load or validation error.
    pub fn refresh(&self) -> Result<(), ParseError> {
        let current = self.current();
        let next = EncodedSnapshot::load(&self.pattern, Some(&current))?;
        *self.current.write().unwrap_or_else(PoisonError::into_inner) = next;
        Ok(())
    }

    /// Return a JSON delta for the previous revision, a full update for older or
    /// unknown revisions, or `None` if the caller already has this revision.
    #[must_use]
    pub fn update_since(&self, since: Option<&str>) -> Option<Bytes> {
        let snapshot = self.current();
        match &snapshot.delta {
            _ if since == Some(&snapshot.version) => None,
            Some((base, delta)) if since == Some(base) => Some(delta.clone()),
            _ => Some(snapshot.full.clone()),
        }
    }
}

struct EncodedSnapshot {
    version: String,
    hashes: BTreeMap<Key, [u8; 32]>,
    full: Bytes,
    delta: Option<(String, Bytes)>,
}

impl EncodedSnapshot {
    fn load(pattern: &str, previous: Option<&Arc<Self>>) -> Result<Arc<Self>, ParseError> {
        let files = parse::load_files(pattern)?;
        let blocks = parse::blocks(&files)?;
        let mut digest = Sha256::new();
        let mut hashes = BTreeMap::new();
        let mut changed = Vec::new();
        for block in &blocks {
            let key = block.key();
            let hash: [u8; 32] = Sha256::digest(serde_json::to_vec(block).unwrap()).into();
            digest.update(hash);
            if previous.is_some_and(|old| old.hashes.get(&key) != Some(&hash)) {
                changed.push(block);
            }
            hashes.insert(key, hash);
        }
        let version = format!("{:x}", Bytes::copy_from_slice(&digest.finalize()));
        if let Some(old) = previous.filter(|old| old.version == version) {
            return Ok(Arc::clone(old));
        }

        let full = encode(&Update::full(&version, &blocks));
        let delta = previous.map(|old| {
            let update = Update {
                base: Some(old.version.clone()),
                version: version.clone(),
                upserts: changed,
                removed: old
                    .hashes
                    .keys()
                    .filter(|key| !hashes.contains_key(*key))
                    .cloned()
                    .collect(),
            };
            (old.version.clone(), encode(&update))
        });
        Ok(Arc::new(Self {
            version,
            hashes,
            full,
            delta,
        }))
    }
}

fn encode(update: &Update<impl serde::Serialize>) -> Bytes {
    Bytes::from(serde_json::to_vec(update).unwrap())
}
