//! The score stylesheet: layout and engraving settings.

use serde::{Deserialize, Serialize};

use super::Document;

/// A setting's value, in the types Guitar Pro stores.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub enum StyleValue {
    /// A switch.
    Bool(bool),
    /// A 32-bit integer, also used for choices.
    Integer(i32),
    /// A 32-bit float.
    Float(f32),
    /// Text, such as a header template.
    Text(String),
    /// A point as `x, y`.
    Point(i32, i32),
    /// A size as `width, height`.
    Size(i32, i32),
    /// A rectangle as `x, y, width, height`.
    Rect(i32, i32, i32, i32),
    /// A colour as red, green, blue, alpha.
    Color([u8; 4]),
}

/// Stylesheet settings by key, such as `Header/Title`, in file order.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
pub struct Stylesheet {
    /// Key and value of each setting.
    pub entries: Vec<(String, StyleValue)>,
}

impl Stylesheet {
    /// The value of a setting.
    pub fn get(&self, key: &str) -> Option<&StyleValue> {
        self.entries.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    /// Returns the stylesheet with the setting set, in its place when it exists.
    #[must_use]
    pub fn with(mut self, key: &str, value: StyleValue) -> Self {
        match self.entries.iter_mut().find(|(k, _)| k == key) {
            Some(entry) => entry.1 = value,
            None => self.entries.push((key.to_string(), value)),
        }
        self
    }

    /// Returns the stylesheet without the setting.
    #[must_use]
    pub fn without(mut self, key: &str) -> Self {
        self.entries.retain(|(k, _)| k != key);
        self
    }
}

impl Document {
    /// The score stylesheet, when the document has one.
    pub fn stylesheet(&self) -> Option<&Stylesheet> {
        self.stylesheet.as_ref()
    }

    /// Returns a new document with this stylesheet; `None` removes it.
    #[must_use]
    pub fn with_stylesheet(&self, stylesheet: Option<Stylesheet>) -> Self {
        let mut out = self.clone();
        out.stylesheet = stylesheet;
        out
    }
}

#[cfg(test)]
#[path = "stylesheet_test.rs"]
mod tests;
