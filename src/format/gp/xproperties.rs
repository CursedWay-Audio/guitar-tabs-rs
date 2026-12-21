//! GPIF `<XProperties>` of master bars, bars and beats.

use super::dom::Element;
use crate::model::{ExtendedProperty, ExtendedValue};

/// The GPIF tables whose entries the model keeps properties for.
const OWNERS: [(&str, &str); 3] = [
    ("MasterBars", "MasterBar"),
    ("Bars", "Bar"),
    ("Beats", "Beat"),
];

fn property(element: &Element) -> Option<ExtendedProperty> {
    let id = element.attr("id")?.parse().ok()?;
    let [value] = element.children.as_slice() else {
        return None;
    };
    let text = value.text.trim();
    let value = match value.name.as_str() {
        "Int" => ExtendedValue::Int(text.parse().ok()?),
        "Float" => ExtendedValue::Float(text.parse().ok()?),
        "Double" => ExtendedValue::Double(text.parse().ok()?),
        _ => return None,
    };
    Some(ExtendedProperty { id, value })
}

fn entries(owner: &Element) -> impl Iterator<Item = &Element> {
    owner
        .child("XProperties")
        .into_iter()
        .flat_map(|list| list.children_named("XProperty"))
}

/// The properties of one master bar, bar or beat.
pub(super) fn read(owner: &Element) -> Vec<ExtendedProperty> {
    entries(owner).filter_map(property).collect()
}

fn count(element: &Element) -> usize {
    let own = usize::from(element.name == "XProperty");
    own + element.children.iter().map(count).sum::<usize>()
}

/// How many `<XProperty>` elements of the score the model does not hold.
pub(super) fn dropped(root: &Element) -> usize {
    let held: usize = OWNERS
        .iter()
        .filter_map(|(table, name)| Some((root.child(table)?, name)))
        .flat_map(|(table, name)| table.children_named(name))
        .map(|owner| read(owner).len())
        .sum();
    count(root).saturating_sub(held)
}

/// The `<XProperties>` element, or nothing when there are none.
pub(super) fn xml(properties: &[ExtendedProperty]) -> String {
    if properties.is_empty() {
        return String::new();
    }
    let entries: String = properties
        .iter()
        .map(|p| {
            let (kind, value) = match p.value {
                ExtendedValue::Int(v) => ("Int", v.to_string()),
                ExtendedValue::Float(v) => ("Float", v.to_string()),
                ExtendedValue::Double(v) => ("Double", v.to_string()),
            };
            format!(
                "<XProperty id=\"{}\"><{kind}>{value}</{kind}></XProperty>",
                p.id
            )
        })
        .collect();
    format!("<XProperties>{entries}</XProperties>")
}

#[cfg(test)]
#[path = "xproperties_test.rs"]
mod tests;
