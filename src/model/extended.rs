//! Extended properties: settings Guitar Pro stores by numeric id.

use serde::{Deserialize, Serialize};

/// The value of an extended property, in the type the file gives it.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
pub enum ExtendedValue {
    /// An integer.
    Int(i64),
    /// A single-precision number.
    Float(f64),
    /// A double-precision number.
    Double(f64),
}

/// One setting of a master bar, bar or beat, such as a forced beam or a brush
/// duration. The ids are Guitar Pro's and are not interpreted.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
pub struct ExtendedProperty {
    /// Guitar Pro's id of the setting.
    pub id: u32,
    /// Its value.
    pub value: ExtendedValue,
}

#[cfg(all(test, feature = "json"))]
#[path = "extended_test.rs"]
mod tests;
