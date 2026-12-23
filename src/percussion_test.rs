use super::*;
use crate::model::Note;

fn drum_track() -> crate::model::Track {
    crate::fixtures::drum_patterns().tracks[0].clone()
}

fn drum_note(articulation: Option<i32>, midi: Option<i32>) -> Note {
    Note {
        origin: None,
        id: 0,
        midi,
        string: None,
        fret: None,
        articulation,
        techniques: Vec::new(),
    }
}

fn hi_hat_and_snare_map() -> PercussionMap {
    PercussionMap {
        articulations: [(42, 8)].into(),
        roles: [(DrumRole::HiHat, 22), (DrumRole::Snare, 40)].into(),
    }
}

#[test]
fn an_articulation_entry_wins_over_the_role_and_general_midi() {
    let key = hi_hat_and_snare_map().key(&drum_track(), &drum_note(Some(42), Some(42)));
    assert_eq!(key, Some(8));
}

#[test]
fn a_role_entry_maps_every_sound_of_that_role_without_an_articulation_entry() {
    let map = hi_hat_and_snare_map();
    let track = drum_track();
    assert_eq!(map.key(&track, &drum_note(Some(46), Some(46))), Some(22));
    assert_eq!(map.key(&track, &drum_note(None, Some(38))), Some(40));
}

#[test]
fn a_sound_the_map_does_not_name_keeps_its_general_midi_key() {
    let map = hi_hat_and_snare_map();
    let track = drum_track();
    assert_eq!(map.key(&track, &drum_note(Some(36), Some(36))), Some(36));
    assert_eq!(map.key(&track, &drum_note(None, None)), None);
}

#[test]
fn an_entry_above_127_is_ignored_and_reported_by_validate() {
    let map = PercussionMap {
        articulations: [(42, 200)].into(),
        roles: [(DrumRole::Kick, 128)].into(),
    };
    let track = drum_track();
    assert_eq!(map.key(&track, &drum_note(Some(42), Some(42))), Some(42));
    assert_eq!(map.key(&track, &drum_note(Some(36), Some(36))), Some(36));
    assert!(matches!(map.validate(), Err(crate::Error::Malformed(_))));
    assert!(hi_hat_and_snare_map().validate().is_ok());
    assert!(PercussionMap::default().validate().is_ok());
}

#[test]
fn the_documented_json_form_reads_into_a_map() {
    let json = r#"{ "articulations": { "42": 8, "46": 17 }, "roles": { "Kick": 24 } }"#;
    let map: PercussionMap = serde_json::from_str(json).expect("map parses");
    assert_eq!(map.articulations, [(42, 8), (46, 17)].into());
    assert_eq!(map.roles, [(DrumRole::Kick, 24)].into());
    let only_roles: PercussionMap =
        serde_json::from_str(r#"{ "roles": { "HiHat": 8 } }"#).expect("either part is optional");
    assert!(only_roles.articulations.is_empty());
    assert!(serde_json::from_str::<PercussionMap>(r#"{ "kick": 24 }"#).is_err());
}
