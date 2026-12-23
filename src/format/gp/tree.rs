//! A lossless XML tree for patching a source score: every byte that is not
//! edited is written back as it was read, comments, CDATA and spacing included.

use quick_xml::events::Event;
use quick_xml::Reader;

use crate::error::{Error, Result};

#[cfg(test)]
std::thread_local! {
    /// Elements built into trees by this thread, so that a test can count the work.
    pub(super) static BUILT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn count() {
    #[cfg(test)]
    BUILT.with(|built| built.set(built.get() + 1));
}

/// A child of an element: another element, or anything else kept verbatim.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Item {
    Node(Node),
    Raw(String),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Node {
    pub name: String,
    /// Attribute values as written, references unresolved.
    attrs: Vec<(String, String)>,
    /// The start tag as written; for `<a/>` it is the whole element.
    open: String,
    pub items: Vec<Item>,
    /// The end tag; empty for `<a/>`.
    close: String,
}

fn attributes(event: &quick_xml::events::BytesStart<'_>) -> Result<Vec<(String, String)>> {
    event
        .attributes()
        .map(|a| {
            let a = a.map_err(|error| Error::format("gp", error))?;
            Ok((a.key.as_ref().to_string(), a.value.into_owned()))
        })
        .collect()
}

/// The score tables with a row per bar, voice, beat or note.
const TABLES: [&str; 4] = ["Bars", "Voices", "Beats", "Notes"];

/// Parses into a nameless node whose items are the top level of the document.
pub(super) fn parse(xml: &str) -> Result<Node> {
    read(xml, false)
}

/// Parses a score, leaving each row of the long tables as one unparsed element:
/// it is written as read, and [`row`] parses the ones that are looked into.
pub(super) fn parse_score(xml: &str) -> Result<Node> {
    read(xml, true)
}

/// Parses the text of one element.
pub(super) fn row(xml: &str) -> Result<Node> {
    parse(xml)?
        .nodes_mut()
        .next()
        .map(std::mem::take)
        .ok_or_else(|| Error::Malformed("a table row is not an element".into()))
}

/// Whether the stack is inside one of the long tables of `<GPIF>`.
fn in_table(stack: &[Node]) -> bool {
    matches!(stack, [_, root, table] if root.name == "GPIF" && TABLES.contains(&table.name.as_str()))
}

fn read(xml: &str, shallow: bool) -> Result<Node> {
    let mut reader = Reader::from_str(xml);
    let mut stack = vec![Node::default()];
    let mut at = 0;
    let unbalanced = || Error::Malformed("unbalanced XML".into());
    loop {
        let event = reader.read_event().map_err(|e| Error::format("gp", e))?;
        let end = usize::try_from(reader.buffer_position()).map_err(|_| unbalanced())?;
        let raw = xml.get(at..end).ok_or_else(unbalanced)?.to_string();
        at = end;
        if matches!(event, Event::Start(_) | Event::Empty(_)) {
            count();
        }
        match event {
            Event::Start(e) if shallow && in_table(&stack) => {
                let attrs = attributes(&e)?;
                let start = end - raw.len();
                reader
                    .read_to_end(e.name())
                    .map_err(|error| Error::format("gp", error))?;
                at = usize::try_from(reader.buffer_position()).map_err(|_| unbalanced())?;
                let whole = xml.get(start..at).ok_or_else(unbalanced)?;
                let mut node = Node::raw(whole.to_string());
                node.name = e.name().as_ref().to_string();
                node.attrs = attrs;
                stack
                    .last_mut()
                    .ok_or_else(unbalanced)?
                    .items
                    .push(Item::Node(node));
            }
            Event::Start(e) => stack.push(Node {
                name: e.name().as_ref().to_string(),
                attrs: attributes(&e)?,
                open: raw,
                ..Node::default()
            }),
            Event::Empty(e) => {
                let node = Node {
                    name: e.name().as_ref().to_string(),
                    attrs: attributes(&e)?,
                    open: raw,
                    ..Node::default()
                };
                let parent = stack.last_mut().ok_or_else(unbalanced)?;
                parent.items.push(Item::Node(node));
            }
            Event::End(_) => {
                let mut done = stack.pop().ok_or_else(unbalanced)?;
                done.close = raw;
                let parent = stack.last_mut().ok_or_else(unbalanced)?;
                parent.items.push(Item::Node(done));
            }
            Event::Eof => break,
            _ => stack
                .last_mut()
                .ok_or_else(unbalanced)?
                .items
                .push(Item::Raw(raw)),
        }
    }
    let root = stack.pop().ok_or_else(unbalanced)?;
    if stack.is_empty() {
        Ok(root)
    } else {
        Err(unbalanced())
    }
}

impl Node {
    /// A new element holding `text`, which must need no escaping.
    pub fn leaf(name: &str, text: &str) -> Node {
        Node {
            name: name.to_string(),
            open: format!("<{name}>"),
            items: vec![Item::Raw(text.to_string())],
            close: format!("</{name}>"),
            ..Node::default()
        }
    }

    /// An element written as `xml`, whose content is not looked into.
    pub fn raw(xml: String) -> Node {
        Node {
            open: xml,
            ..Node::default()
        }
    }

    /// The text of an element [`parse_score`] left unparsed.
    pub fn unparsed(&self) -> &str {
        &self.open
    }

    pub fn write(&self, out: &mut String) {
        out.push_str(&self.open);
        for item in &self.items {
            match item {
                Item::Node(node) => node.write(out),
                Item::Raw(raw) => out.push_str(raw),
            }
        }
        out.push_str(&self.close);
    }

    pub fn xml(&self) -> String {
        let mut out = String::new();
        self.write(&mut out);
        out
    }

    pub fn attr(&self, key: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.as_str())
    }

    /// The `id` attribute as a number.
    pub fn id(&self) -> Option<u32> {
        self.attr("id")?.trim().parse().ok()
    }

    /// Sets an attribute, rewriting the start tag only when the value differs.
    pub fn set_attr(&mut self, key: &str, value: &str) {
        match self.attrs.iter_mut().find(|(name, _)| name == key) {
            Some((_, old)) if old == value => return,
            Some((_, old)) => *old = value.to_string(),
            None => self.attrs.push((key.to_string(), value.to_string())),
        }
        let attrs: String = self
            .attrs
            .iter()
            .map(|(name, value)| {
                let quote = if value.contains('"') { '\'' } else { '"' };
                format!(" {name}={quote}{value}{quote}")
            })
            .collect();
        let end = if self.close.is_empty() { "/>" } else { ">" };
        self.open = format!("<{}{attrs}{end}", self.name);
    }

    pub fn nodes(&self) -> impl Iterator<Item = &Node> {
        self.items.iter().filter_map(|item| match item {
            Item::Node(node) => Some(node),
            Item::Raw(_) => None,
        })
    }

    pub fn nodes_mut(&mut self) -> impl Iterator<Item = &mut Node> {
        self.items.iter_mut().filter_map(|item| match item {
            Item::Node(node) => Some(node),
            Item::Raw(_) => None,
        })
    }

    pub fn child(&self, name: &str) -> Option<&Node> {
        self.nodes().find(|node| node.name == name)
    }

    pub fn child_mut(&mut self, name: &str) -> Option<&mut Node> {
        self.nodes_mut().find(|node| node.name == name)
    }

    pub fn named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Node> {
        self.nodes().filter(move |node| node.name == name)
    }

    /// The raw character data directly inside the element.
    pub fn text(&self) -> String {
        self.items
            .iter()
            .filter_map(|item| match item {
                Item::Raw(raw) => Some(raw.as_str()),
                Item::Node(_) => None,
            })
            .collect()
    }

    /// The numbers of a child that lists references, such as `<Notes>1 2</Notes>`.
    pub fn refs(&self, name: &str) -> Vec<i64> {
        self.child(name)
            .map(|list| {
                list.text()
                    .split_whitespace()
                    .filter_map(|id| id.parse().ok())
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Opens a self-closing element so it can hold children.
    fn expand(&mut self) {
        if self.close.is_empty() {
            let start = self.open.trim_end_matches("/>").trim_end();
            self.open = format!("{start}>");
            self.close = format!("</{}>", self.name);
        }
    }

    /// Inserts a child before the item at `at`, or appends it.
    pub fn insert(&mut self, at: Option<usize>, node: Node) {
        self.expand();
        match at {
            Some(at) => self.items.insert(at, Item::Node(node)),
            None => self.items.push(Item::Node(node)),
        }
    }

    /// Item index of the `n`th child element matching `test`.
    pub fn position(&self, test: impl Fn(&Node) -> bool, n: usize) -> Option<usize> {
        self.items
            .iter()
            .enumerate()
            .filter(|(_, item)| matches!(item, Item::Node(node) if test(node)))
            .nth(n)
            .map(|(index, _)| index)
    }

    /// Writes a reference list into the child `name`, leaving it alone when it
    /// already holds these numbers. An empty list removes an absent child only.
    pub fn set_refs(&mut self, name: &str, ids: &[i64]) {
        if self.refs(name) == ids {
            return;
        }
        let text = ids.iter().map(i64::to_string).collect::<Vec<_>>().join(" ");
        match self.child_mut(name) {
            Some(list) => {
                list.expand();
                list.items = vec![Item::Raw(text)];
            }
            None => self.insert(None, Node::leaf(name, &text)),
        }
    }

    /// Makes the children called `name` exactly `nodes`, in place where one was.
    pub fn replace_all(&mut self, name: &str, nodes: Vec<Node>) {
        let mut nodes = nodes.into_iter();
        let mut after = None;
        let mut index = 0;
        while index < self.items.len() {
            if matches!(&self.items[index], Item::Node(node) if node.name == name) {
                match nodes.next() {
                    Some(node) => {
                        self.items[index] = Item::Node(node);
                        index += 1;
                        after = Some(index);
                    }
                    None => {
                        self.items.remove(index);
                    }
                }
            } else {
                index += 1;
            }
        }
        for (offset, node) in nodes.enumerate() {
            self.insert(after.map(|at| at + offset), node);
        }
    }
}

#[cfg(test)]
#[path = "tree_test.rs"]
mod tests;
