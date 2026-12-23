//! One id-addressed table of a patched score, such as `<Beats>`.

use std::collections::{BTreeMap, HashMap, HashSet};

use super::tree::{Item, Node};

pub(super) struct Table {
    name: &'static str,
    source: HashMap<i64, Node>,
    /// Ids the source refers to more than once.
    shared: HashSet<i64>,
    /// Ids the source's master bars lead to; unused ones are dropped.
    used: HashSet<i64>,
    out: BTreeMap<i64, Node>,
    next: i64,
}

impl Table {
    pub fn new(name: &'static str, table: Option<&Node>, references: &[i64]) -> Self {
        let source: HashMap<i64, Node> = table
            .into_iter()
            .flat_map(Node::nodes)
            .filter_map(|node| Some((i64::from(node.id()?), node.clone())))
            .collect();
        let mut used = HashSet::new();
        let shared = references
            .iter()
            .filter(|id| !used.insert(**id))
            .copied()
            .collect();
        let next = source.keys().max().map_or(0, |id| id + 1);
        Self {
            name,
            source,
            shared,
            used,
            out: BTreeMap::new(),
            next,
        }
    }

    /// Writes an element that must keep its id, such as a rhythm.
    pub fn keep(&mut self, id: i64, node: Node) -> i64 {
        self.out.insert(id, node);
        id
    }

    /// Reuses an element of the same content, or adds it.
    pub fn shared(&mut self, mut node: Node) -> i64 {
        let same = self
            .source
            .iter()
            .chain(&self.out)
            .filter(|(id, other)| {
                node.set_attr("id", &id.to_string());
                node == **other
            })
            .map(|(id, _)| *id)
            .min();
        match same {
            Some(id) => {
                node.set_attr("id", &id.to_string());
                self.keep(id, node)
            }
            None => self.add(node),
        }
    }

    fn add(&mut self, mut node: Node) -> i64 {
        let id = self.next;
        self.next += 1;
        node.set_attr("id", &id.to_string());
        self.keep(id, node)
    }

    /// Writes one use of an element. `own` is the source id it came from: it
    /// keeps that id unless another use already holds it with a right to it, so
    /// a copy gets a new id and an edit of one use of a shared element does not
    /// change the others.
    pub fn emit(&mut self, own: Option<i64>, mut node: Node) -> i64 {
        if let Some(id) = own {
            node.set_attr("id", &id.to_string());
            let shared = self.shared.contains(&id);
            match self.out.get(&id) {
                None if !shared || self.source.get(&id) == Some(&node) => {
                    return self.keep(id, node)
                }
                Some(written) if shared && *written == node => return id,
                _ => {}
            }
        }
        self.add(node)
    }

    /// Puts the written elements into the score, in source order, new ones last.
    pub fn write_into(mut self, root: &mut Node) {
        if root.child(self.name).is_none() {
            if self.out.is_empty() {
                return;
            }
            root.insert(None, Node::leaf(self.name, ""));
        }
        let Some(table) = root.child_mut(self.name) else {
            return;
        };
        let used = &self.used;
        let out = &mut self.out;
        let mut index = 0;
        while index < table.items.len() {
            if let Item::Node(node) = &mut table.items[index] {
                if let Some(id) = node.id().map(i64::from) {
                    if let Some(written) = out.remove(&id) {
                        *node = written;
                    } else if used.contains(&id) {
                        table.items.remove(index);
                        continue;
                    }
                }
            }
            index += 1;
        }
        for node in self.out.into_values() {
            table.insert(None, node);
        }
    }
}

#[cfg(test)]
#[path = "tables_test.rs"]
mod tests;
