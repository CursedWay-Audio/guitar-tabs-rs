use super::*;

#[test]
fn facade_reexports_the_diff_api() {
    let left = crate::fixtures::power_chords();
    let mut right = left.clone();
    right.title = "Changed".into();
    let changes = diff::diff(&left, &right);
    assert_eq!(changes.title, Some((left.title.clone(), "Changed".into())));
    assert!(diff::diff(&left, &left).is_empty());
}

#[cfg(feature = "midi")]
#[test]
fn export_midi_rejects_a_meter_with_a_zero_denominator() {
    let mut document = crate::fixtures::power_chords();
    assert!(export_midi(&document).is_ok());
    document.master_bars[0].time.1 = 0;
    assert!(matches!(export_midi(&document), Err(Error::Malformed(_))));
}

#[cfg(feature = "midi")]
#[test]
fn export_midi_with_writes_drums_through_the_callers_percussion_map() {
    let document = crate::fixtures::drum_patterns();
    let map = crate::percussion::PercussionMap {
        articulations: [(42, 8)].into(),
        roles: Default::default(),
    };
    assert_eq!(
        export_midi_with(&document, None).expect("exports"),
        export_midi(&document).expect("exports")
    );
    let mapped = export_midi_with(&document, Some(&map)).expect("exports");
    assert_ne!(mapped, export_midi(&document).expect("exports"));
    assert_eq!(
        mapped,
        crate::format::midi::write_with(&document, Some(&map))
    );
}
