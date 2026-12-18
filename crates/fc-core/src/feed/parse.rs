use std::{collections::BTreeMap, path::PathBuf};

use crate::Block;

use super::ParseError;

#[derive(Debug)]
pub(super) struct Dump {
    path: PathBuf,
    content: String,
}

pub(super) fn load_files(pattern: &str) -> Result<Vec<Dump>, ParseError> {
    glob::glob(pattern)
        .map_err(|err| ParseError::Pattern {
            pattern: pattern.into(),
            err,
        })?
        .map(|entry| {
            let path = entry.map_err(|err| ParseError::Glob { err })?;
            let content = std::fs::read_to_string(&path).map_err(|err| ParseError::FileOpen {
                path: path.clone(),
                err,
            })?;

            Ok(Dump { path, content })
        })
        .collect()
}

fn records(text: &str) -> impl Iterator<Item = BTreeMap<&str, &str>> {
    let mut params = BTreeMap::new();

    text.lines().chain(["END"]).filter_map(move |line| {
        if line.trim() == "END" && !params.is_empty() {
            return Some(std::mem::take(&mut params));
        }

        if let Some((key, value)) = line.split_once('=') {
            params.insert(key.trim(), value.trim());
        }

        None
    })
}

pub(super) fn blocks(files: &[Dump]) -> Result<Vec<Block<&str>>, ParseError> {
    let mut blocks = Vec::new();

    for file in files {
        let cp = file.path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        let start = blocks.len();
        let mut station = None;

        for parameters in records(&file.content) {
            let raw = *parameters.get("NAME").ok_or_else(|| ParseError::NoName {
                path: file.path.clone(),
            })?;

            let (compound, name) = if parameters.get("TYPE") == Some(&"COMPND") {
                (raw, raw)
            } else {
                raw.split_once(':')
                    .ok_or_else(|| ParseError::NameSplit { name: raw.into() })?
            };

            if parameters.get("TYPE") == Some(&"STA") {
                station.get_or_insert(compound);
            }

            blocks.push(Block {
                compound,
                name,
                cp,
                station: cp,
                parameters,
            });
        }

        if let Some(station) = station {
            for block in &mut blocks[start..] {
                block.station = station;
            }
        }
    }

    // Ordering also makes the version independent of file and record order.
    blocks.sort_unstable_by(|a, b| a.identity().cmp(&b.identity()));
    for [a, b] in blocks.array_windows() {
        if a.identity() == b.identity() {
            return Err(ParseError::Duplicate {
                name: format!("{}:{}", a.compound, a.name).into(),
            });
        }
    }
    Ok(blocks)
}
