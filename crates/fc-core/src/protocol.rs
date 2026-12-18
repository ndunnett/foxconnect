use serde::{Deserialize, Serialize};

use crate::{Block, Catalog, Connection, Diagram, Key, Results, Search};

/// The worker echoes the request ID so the app can discard stale results.
#[derive(Deserialize, Serialize)]
pub struct Request(pub u32, pub Query);

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub enum Query {
    Search(Search),
    Detail(Key),
    Diagram(Key, u8),
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Detail {
    pub block: Block,
    pub incoming: Vec<Connection<Key>>,
    pub outgoing: Vec<Connection<Key>>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub enum Page {
    Search(Results),
    Detail(Detail),
    Diagram(Diagram),
    Missing,
}

#[derive(Deserialize, Serialize)]
pub enum Message {
    Ready,
    Status(String),
    Result(u32, Page),
}

impl Catalog {
    /// Resolve stable query names against the current revision at the worker boundary.
    #[must_use]
    pub fn page(&self, query: &Query) -> Page {
        match query {
            Query::Search(search) => Page::Search(self.search(search)),
            Query::Diagram((compound, name), depth) => self
                .find(compound, name)
                .map_or(Page::Missing, |id| Page::Diagram(self.diagram(id, *depth))),
            Query::Detail((compound, name)) => {
                let Some(id) = self.find(compound, name) else {
                    return Page::Missing;
                };
                let named = |edge: &Connection| Connection {
                    src: self.block(edge.src).key(),
                    output: edge.output.clone(),
                    dst: self.block(edge.dst).key(),
                    input: edge.input.clone(),
                };
                let mut outgoing: Vec<_> = self.outgoing(id).map(named).collect();
                outgoing.sort_by(|a, b| a.output.cmp(&b.output));
                Page::Detail(Detail {
                    block: self.block(id).clone(),
                    incoming: self.incoming(id).map(named).collect(),
                    outgoing,
                })
            }
        }
    }
}
