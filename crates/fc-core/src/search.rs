use std::collections::BTreeMap;

use regex::RegexBuilder;
use serde::{Deserialize, Serialize};

use crate::Catalog;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Search {
    pub fields: Vec<String>,
    pub filters: BTreeMap<String, String>,
    pub lines: usize,
    pub page: usize,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Results {
    pub rows: Vec<Vec<String>>,
    pub total: usize,
    pub page: usize,
    pub pages: usize,
    pub message: Option<String>,
}

impl Search {
    pub const MAX_LINES: usize = 200;
}

impl Catalog {
    #[must_use]
    pub fn search(&self, q: &Search) -> Results {
        let lines = q.lines.clamp(1, Search::MAX_LINES);
        let mut result = Results {
            rows: vec![],
            total: 0,
            page: 1,
            pages: 1,
            message: None,
        };
        let mut filters = vec![];
        for field in &q.fields {
            if let Some(pattern) = q.filters.get(field).filter(|s| !s.is_empty()) {
                match RegexBuilder::new(pattern).case_insensitive(true).build() {
                    Ok(re) => filters.push((field, re)),
                    Err(e) => {
                        result.message = Some(format!("Invalid expression for {field}: {e}"));
                        return result;
                    }
                }
            }
        }
        let matches: Vec<_> = self
            .blocks()
            .iter()
            .filter(|b| {
                filters
                    .iter()
                    .all(|(field, re)| b.field(field).is_some_and(|value| re.is_match(value)))
            })
            .collect();
        result.total = matches.len();
        result.pages = matches.len().div_ceil(lines).max(1);
        result.page = q.page.clamp(1, result.pages);
        if matches.is_empty() {
            result.message = Some(
                if self.blocks().is_empty() {
                    "No configuration data loaded."
                } else {
                    "No blocks match these filters."
                }
                .into(),
            );
        }
        result.rows = matches
            .into_iter()
            .skip((result.page - 1) * lines)
            .take(lines)
            .map(|b| {
                q.fields
                    .iter()
                    .map(|field| b.field(field).unwrap_or_default().to_owned())
                    .collect()
            })
            .collect();
        result
    }
}
