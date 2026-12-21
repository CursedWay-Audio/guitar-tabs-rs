use super::super::*;

#[test]
fn a_new_diagram_starts_at_the_nut_with_every_part_shown_and_no_fingers() {
    let diagram = ChordDiagram::new("A5", vec![None, Some(0), Some(2), Some(2), None, None]);
    assert_eq!(diagram.name, "A5");
    assert_eq!(diagram.base_fret, 0);
    assert_eq!(diagram.fret_count, DEFAULT_DIAGRAM_FRETS);
    assert_eq!(diagram.fingers, vec![None; 6]);
    assert!(diagram.show_name && diagram.show_diagram && diagram.show_fingering);
}

#[test]
fn a_beat_without_a_chord_diagram_keeps_its_json_and_one_with_it_round_trips() {
    let beat = crate::fixtures::power_chords().bars[0].voices[0].beats[0].clone();
    assert_eq!(beat.chord_diagram, None);
    let json = serde_json::to_string(&beat).unwrap();
    assert!(
        !json.contains("chord_diagram"),
        "absent means unchanged JSON"
    );

    let mut diagram = ChordDiagram::new("D5", vec![Some(0), Some(0), Some(0), None, None, None]);
    diagram.base_fret = 2;
    diagram.fingers[0] = Some(Finger::Index);
    diagram.show_fingering = false;
    let placed = Beat {
        chord_diagram: Some(diagram),
        ..beat
    };
    let json = serde_json::to_string(&placed).unwrap();
    assert_eq!(serde_json::from_str::<Beat>(&json).unwrap(), placed);
}
