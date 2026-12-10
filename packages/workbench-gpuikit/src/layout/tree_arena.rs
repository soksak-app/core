//! The slicing tree of a grid while the grid works on it: every node has a number that names it while the tree
//! changes, so the drawn place of a node is found by its number ([the model](../../../../packages/soksak/docs/layout.md#the-model)).

use super::state::{Axis, Card, Node};

/// The number of a node in its arena.
pub type NodeId = usize;

/// A kid of a cut: its node and the share of the extent of the cut that it takes.
#[derive(Clone, Debug, PartialEq)]
pub struct Kid {
    pub share: f64,
    pub node: NodeId,
}

/// A node of the tree.
#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    Card(Card),
    Box {
        id: String,
        data: Option<serde_json::Value>,
        inner: NodeId,
    },
    Cut {
        axis: Axis,
        kids: Vec<Kid>,
    },
}

/// The nodes of a tree. A node that leaves the tree stays in the arena, so every number keeps its node.
#[derive(Clone, Debug, Default)]
pub struct Arena {
    items: Vec<Item>,
}

impl Arena {
    pub fn add(&mut self, item: Item) -> NodeId {
        self.items.push(item);
        self.items.len() - 1
    }

    pub fn get(&self, node: NodeId) -> &Item {
        &self.items[node]
    }

    pub fn get_mut(&mut self, node: NodeId) -> &mut Item {
        &mut self.items[node]
    }

    /// The kids of a cut; no kids for another node.
    pub fn kids(&self, node: NodeId) -> &Vec<Kid> {
        static NONE: Vec<Kid> = Vec::new();
        match &self.items[node] {
            Item::Cut { kids, .. } => kids,
            _ => &NONE,
        }
    }

    /// The place of `node` among the kids of the cut `holder`, which the parent index of the tree names as its holder.
    pub fn kid_index(&self, holder: NodeId, node: NodeId) -> usize {
        match self.kids(holder).iter().position(|kid| kid.node == node) {
            Some(at) => at,
            // invariant: the parent index of the tree names holder as the holder of node.
            None => panic!("node {node} is no kid of its holder {holder}"),
        }
    }

    pub fn kids_mut(&mut self, node: NodeId) -> &mut Vec<Kid> {
        match &mut self.items[node] {
            Item::Cut { kids, .. } => kids,
            // invariant: callers pass only the holder of a kid, which is a cut.
            other => panic!("node {other:?} is no cut"),
        }
    }

    /// The axis of a cut.
    pub fn axis(&self, node: NodeId) -> Axis {
        match &self.items[node] {
            Item::Cut { axis, .. } => *axis,
            // invariant: callers pass only the holder of a kid, which is a cut.
            other => panic!("node {other:?} is no cut"),
        }
    }

    /// Adds a copy of `node` with new numbers and returns the number of its root.
    pub fn add_node(&mut self, node: &Node) -> NodeId {
        match node {
            Node::Card(card) => self.add(Item::Card(card.clone())),
            Node::Box { id, data, inner } => {
                let inner = self.add_node(inner);
                self.add(Item::Box {
                    id: id.clone(),
                    data: data.clone(),
                    inner,
                })
            }
            Node::Cut { axis, kids } => {
                let kids = kids
                    .iter()
                    .map(|(share, kid)| Kid {
                        share: *share,
                        node: self.add_node(kid),
                    })
                    .collect();
                self.add(Item::Cut { axis: *axis, kids })
            }
        }
    }

    /// The node `node` with its subtree.
    pub fn to_node(&self, node: NodeId) -> Node {
        match &self.items[node] {
            Item::Card(card) => Node::Card(card.clone()),
            Item::Box { id, data, inner } => Node::Box {
                id: id.clone(),
                data: data.clone(),
                inner: Box::new(self.to_node(*inner)),
            },
            Item::Cut { axis, kids } => Node::Cut {
                axis: *axis,
                kids: kids
                    .iter()
                    .map(|kid| (kid.share, self.to_node(kid.node)))
                    .collect(),
            },
        }
    }
}
