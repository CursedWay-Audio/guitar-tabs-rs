//! Three-way merge of one element: what differs between the element written
//! from the imported node (`base`) and from the current node (`new`) is put
//! into the source element. Everything else in it stays.

use super::tree::{Item, Node};

type Key = (String, Option<String>, usize);

fn keyed(node: &Node) -> Vec<(Key, &Node)> {
    let mut seen = std::collections::HashMap::new();
    node.nodes()
        .map(|child| {
            let id = (child.name.clone(), child.attr("name").map(str::to_string));
            let ordinal = seen.entry(id.clone()).or_insert(0);
            let key = (id.0, id.1, *ordinal);
            *ordinal += 1;
            (key, child)
        })
        .collect()
}

fn position(node: &Node, key: &Key) -> Option<usize> {
    node.position(
        |child| child.name == key.0 && child.attr("name") == key.1.as_deref(),
        key.2,
    )
}

/// What the writer spells one way and a reader also takes in others: when the
/// model drops one, every spelling in the source goes.
const SPELLINGS: [(&str, &[&str]); 7] = [
    ("AlternateEndings", &["AlternateEndings", "Alternative"]),
    ("Bended", &["Bended", "Bend"]),
    ("LetRing", &["LetRing"]),
    ("PickStroke", &["PickStroke"]),
    ("Tie", &["Tie"]),
    ("Tremolo", &["Tremolo"]),
    ("Vibrato", &["Vibrato"]),
];

/// Whether an element says `name`, as a child or as a property.
pub(super) fn says(node: &Node, name: &str) -> bool {
    node.child(name).is_some()
        || node
            .child("Properties")
            .is_some_and(|list| list.nodes().any(|p| p.attr("name") == Some(name)))
}

/// Removes `name` as a child, a property and a child of the properties.
pub(super) fn strip(node: &mut Node, name: &str) {
    let named = |item: &Item| matches!(item, Item::Node(n) if n.name == name);
    node.items.retain(|item| !named(item));
    if let Some(list) = node.child_mut("Properties") {
        list.items.retain(|item| {
            !named(item) && !matches!(item, Item::Node(n) if n.attr("name") == Some(name))
        });
    }
}

/// Strips from `source` what `base` said and `new` no longer says.
pub(super) fn strip_removed(source: &mut Node, base: &Node, new: &Node) {
    for (name, spellings) in SPELLINGS {
        if says(base, name) && !says(new, name) {
            for spelling in spellings {
                strip(source, spelling);
            }
        }
    }
}

/// Applies the changes from `base` to `new` onto `source`. Children named in
/// `skip` are left to the caller, at any depth.
pub(super) fn merge(source: &mut Node, base: &Node, new: &Node, skip: &[&str]) {
    if base == new {
        return;
    }
    if base.nodes().next().is_none() && new.nodes().next().is_none() {
        replace(source, base, new);
        return;
    }
    let (before, after) = (keyed(base), keyed(new));
    let find = |list: &[(Key, &Node)], key: &Key| {
        list.iter()
            .find(|(other, _)| other == key)
            .map(|(_, node)| (*node).clone())
    };
    // Last first, so that removing one repeat does not renumber the next.
    for (key, _) in before.iter().rev() {
        if skip.contains(&key.0.as_str()) || find(&after, key).is_some() {
            continue;
        }
        // Gone from the model: the element written for it goes too.
        if let Some(at) = position(source, key) {
            source.items.remove(at);
        }
    }
    for (index, (key, node)) in after.iter().enumerate() {
        let old = find(&before, key);
        if skip.contains(&key.0.as_str()) || old.as_ref() == Some(*node) {
            continue;
        }
        match position(source, key) {
            Some(at) => {
                if let Item::Node(mine) = &mut source.items[at] {
                    match &old {
                        Some(old) => merge(mine, old, node, skip),
                        None => *mine = (*node).clone(),
                    }
                }
            }
            None => {
                // Guitar Pro reads some elements only in sequence, so the new one
                // goes where the writer puts it among its neighbours.
                let next = after[index + 1..]
                    .iter()
                    .find_map(|(key, _)| position(source, key));
                let previous = || {
                    after[..index]
                        .iter()
                        .rev()
                        .find_map(|(key, _)| position(source, key))
                        .map(|at| at + 1)
                };
                let at = next.or_else(previous);
                source.insert(at, (*node).clone());
            }
        }
    }
}

/// Replaces a value element. The bits of an accent the model does not know stay.
fn replace(source: &mut Node, base: &Node, new: &Node) {
    let bits = |node: &Node| node.text().trim().parse::<u32>().ok();
    if new.name == "Accent" {
        if let (Some(mine), Some(old), Some(now)) = (bits(source), bits(base), bits(new)) {
            let changed = old ^ now;
            let value = (mine & !changed) | (now & changed);
            *source = Node::leaf("Accent", &value.to_string());
            return;
        }
    }
    *source = new.clone();
}

#[cfg(test)]
#[path = "merge_test.rs"]
mod tests;
