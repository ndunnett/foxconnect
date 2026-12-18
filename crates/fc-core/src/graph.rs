use std::collections::{BTreeMap, BTreeSet, VecDeque, btree_map::Entry};

use serde::{Deserialize, Serialize};

use crate::{BlockId, Catalog, Connection, Key};

const COLUMN_GAP: usize = 112;
const ROW_GAP: usize = 36;
const PORT_SPACING: usize = 28;

/// A diagram is ready to draw. No catalog IDs cross the worker boundary.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Diagram {
    pub width: usize,
    pub height: usize,
    pub nodes: Vec<Node>,
    pub wires: Vec<Wire>,
}

impl Diagram {
    pub const MAX_DEPTH: u8 = 5;
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Node {
    pub key: Key,
    pub description: String,
    pub kind: String,
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
    pub ports: Vec<Port>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Port {
    pub name: String,
    pub output: bool,
    pub x: usize,
    pub y: usize,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Wire {
    pub label: String,
    pub start: (usize, usize),
    pub end: (usize, usize),
    /// Vertical position of the detour below the nodes for back or non-adjacent edges.
    pub lane: Option<usize>,
}

impl Catalog {
    /// Follow incoming and outgoing connections in breadth-first order. First discovery
    /// fixes the column, including when a cycle leads back to an earlier block.
    #[must_use]
    pub fn diagram(&self, root: BlockId, depth: u8) -> Diagram {
        let depth = depth.clamp(1, Diagram::MAX_DEPTH);
        let mut queue = VecDeque::from([(root, 0)]);
        let mut columns = BTreeMap::from([(root, 0)]);
        let mut edges = BTreeSet::new();
        while let Some((id, distance)) = queue.pop_front() {
            if distance == depth {
                continue;
            }
            let column = columns[&id];
            let upstream = self.incoming(id).map(|edge| (edge, edge.src, column - 1));
            let downstream = self.outgoing(id).map(|edge| (edge, edge.dst, column + 1));
            for (edge, other, next_column) in upstream.chain(downstream) {
                if let Entry::Vacant(entry) = columns.entry(other) {
                    entry.insert(next_column);
                    queue.push_back((other, distance + 1));
                }
                edges.insert(edge);
            }
        }
        self.layout(&columns, &edges)
    }

    fn layout(&self, columns: &BTreeMap<BlockId, i32>, edges: &BTreeSet<&Connection>) -> Diagram {
        // Several wires can share a single output port.
        let mut inputs = BTreeMap::<_, BTreeSet<_>>::new();
        let mut outputs = BTreeMap::<_, BTreeSet<_>>::new();
        for edge in edges {
            inputs.entry(edge.dst).or_default().insert(&edge.input);
            outputs.entry(edge.src).or_default().insert(&edge.output);
        }

        let mut heights = BTreeMap::<i32, usize>::new();
        let mut width = 244;
        let mut nodes = Vec::with_capacity(columns.len());
        for (&id, &column) in columns {
            let block = self.block(id);
            let left = inputs.remove(&id).unwrap_or_default();
            let right = outputs.remove(&id).unwrap_or_default();
            let height = 94 + PORT_SPACING * left.len().max(right.len());
            *heights.entry(column).or_default() += height + ROW_GAP;
            let label_len = block.compound.len() + 1 + block.name.len();
            width = width.max(label_len * 10 + 36);
            for name in left.iter().chain(&right) {
                width = width.max(name.len() * 16 + 64);
            }
            nodes.push((id, column, height, left, right));
        }

        // Center each column vertically and route longer wires below the nodes.
        let mut height = heights.values().max().copied().unwrap_or_default() + 32;
        let stride = width + COLUMN_GAP;
        let canvas = heights.len() * stride - COLUMN_GAP + 64;
        let mut positions: BTreeMap<_, _> = heights
            .into_iter()
            .enumerate()
            .map(|(i, (column, h))| (column, (32 + i * stride, (ROW_GAP + height - h) / 2)))
            .collect();
        let mut anchors = BTreeMap::new();
        let nodes = nodes
            .into_iter()
            .map(|(id, column, height, left, right)| {
                let block = self.block(id);
                let position = positions.get_mut(&column).expect("measured column");
                let (x, y) = *position;
                position.1 += height + ROW_GAP;
                let mut ports = Vec::new();
                for (output, names) in [(false, left), (true, right)] {
                    for (i, name) in names.into_iter().enumerate() {
                        let x = if output { x + width } else { x };
                        let y = y + 92 + i * PORT_SPACING;
                        anchors.insert((id, output, name), (x, y));
                        ports.push(Port {
                            name: name.clone(),
                            output,
                            x,
                            y,
                        });
                    }
                }
                Node {
                    key: block.key(),
                    description: block.field("DESCRP").unwrap_or_default().into(),
                    kind: block.field("TYPE").unwrap_or_default().into(),
                    x,
                    y,
                    width,
                    height,
                    ports,
                }
            })
            .collect();
        let wires = edges
            .iter()
            .map(|edge| {
                let start = anchors[&(edge.src, true, &edge.output)];
                let end = anchors[&(edge.dst, false, &edge.input)];
                let lane = (end.0 != start.0 + COLUMN_GAP).then(|| {
                    height += 12;
                    height
                });
                let src = self.block(edge.src);
                let dst = self.block(edge.dst);
                let label = format!(
                    "{}:{}.{} → {}:{}.{}",
                    src.compound, src.name, edge.output, dst.compound, dst.name, edge.input
                );
                Wire {
                    label,
                    start,
                    end,
                    lane,
                }
            })
            .collect();
        Diagram {
            width: canvas,
            height: height + 16,
            nodes,
            wires,
        }
    }
}
