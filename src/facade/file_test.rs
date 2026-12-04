#[cfg(feature = "midi")]
use super::*;

#[cfg(feature = "midi")]
#[test]
fn export_midi_reports_bytes_that_are_not_a_gp_file() {
    assert!(export_midi(b"not a guitar pro file").is_err());
}
