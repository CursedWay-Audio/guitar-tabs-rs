//! Text escaping shared by the GPIF writers.

pub(super) fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Guitar Pro reads section names only from CDATA; given a bare text node it
/// keeps the marker and discards the name. `]]>` has to be split across two
/// blocks, as any XML writer must.
pub(super) fn cdata(s: &str) -> String {
    format!("<![CDATA[{}]]>", s.replace("]]>", "]]]]><![CDATA[>"))
}

#[cfg(test)]
#[path = "xml_test.rs"]
mod tests;
