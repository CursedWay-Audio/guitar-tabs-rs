//! One id-addressed table of a patched score, such as `<Beats>`.

use std::collections::{BTreeMap, HashMap, HashSet};

use super::tree::{self, Item, Node};

pub(super) struct Table {
    name: &'static str,
    source: HashMap<i64, String>,
    /// Ids the source refers to more than once.
    shared: HashSet<i64>,
    /// Ids the source's master bars lead to; unused ones are dropped.
    used: HashSet<i64>,
    out: BTreeMap<i64, String>,
    next: i64,
}

impl Table {
    /// `source` holds the rows of the opened score as written there.
    pub fn new(name: &'static str, source: HashMap<i64, String>, references: &[i64]) -> Self {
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
    pub fn keep(&mut self, id: i64, xml: String) -> i64 {
        self.out.insert(id, xml);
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
                node.xml() == **other
            })
            .map(|(id, _)| *id)
            .min();
        match same {
            Some(id) => {
                node.set_attr("id", &id.to_string());
                self.keep(id, node.xml())
            }
            None => {
                let id = self.take_id();
                node.set_attr("id", &id.to_string());
                self.keep(id, node.xml())
            }
        }
    }

    fn take_id(&mut self) -> i64 {
        self.next += 1;
        self.next - 1
    }

    /// Writes one use of an element. `own` is the source id it came from: it
    /// keeps that id unless another use already holds it with a right to it, so
    /// a copy gets a new id and an edit of one use of a shared element does not
    /// change the others.
    pub fn emit(&mut self, own: Option<i64>, xml: String) -> i64 {
        if let Some(id) = own {
            let xml = with_id(&xml, id);
            let shared = self.shared.contains(&id);
            match self.out.get(&id) {
                None if !shared || self.source.get(&id) == Some(&xml) => {
                    return self.keep(id, xml)
                }
                Some(written) if shared && *written == xml => return id,
                _ => {}
            }
        }
        let id = self.take_id();
        let xml = with_id(&xml, id);
        self.keep(id, xml)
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
                        *node = Node::raw(written);
                    } else if used.contains(&id) {
                        table.items.remove(index);
                        continue;
                    }
                }
            }
            index += 1;
        }
        for xml in self.out.into_values() {
            table.insert(None, Node::raw(xml));
        }
    }
}

/// The element with this id. It is parsed only when the id differs.
fn with_id(xml: &str, id: i64) -> String {
    let id = id.to_string();
    let start = xml.split_once('>').map_or(xml, |(start, _)| start);
    let has = [format!(" id=\"{id}\""), format!(" id='{id}'")]
        .iter()
        .any(|attr| start.contains(attr.as_str()));
    if has {
        return xml.to_string();
    }
    tree::row(xml).map_or_else(
        |_| xml.to_string(),
        |mut node| {
            node.set_attr("id", &id);
            node.xml()
        },
    )
}

#[cfg(test)]
#[path = "tables_test.rs"]
mod tests;
