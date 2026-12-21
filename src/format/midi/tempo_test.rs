use super::*;
use crate::model::TempoChange;

fn doc(meters: &[(u32, u32)], tempo_map: Vec<TempoChange>) -> Document {
    let mut doc = crate::fixtures::repeated_frets();
    doc.master_bars.truncate(meters.len());
    for (master, &time) in doc.master_bars.iter_mut().zip(meters) {
        master.time = time;
    }
    doc.tempo_map = tempo_map;
    doc
}

fn change(at_bar: usize, bpm: f64, linear: bool) -> TempoChange {
    TempoChange {
        at_bar,
        bpm,
        linear,
    }
}

#[test]
fn bar_starts_follow_the_score_order_and_end_with_the_total() {
    let doc = doc(&[(3, 4), (4, 4), (6, 8)], Vec::new());

    assert_eq!(bar_starts(&doc), vec![0, 1440, 3360, 4800]);
}

#[test]
fn a_document_without_a_tempo_map_plays_at_120() {
    let doc = doc(&[(4, 4), (4, 4)], Vec::new());
    let starts = bar_starts(&doc);

    assert_eq!(bar_tempos(&doc, &starts, 0), vec![(0, 120.0)]);
    assert_eq!(bar_tempos(&doc, &starts, 1), vec![(0, 120.0)]);
}

#[test]
fn a_step_change_gives_one_tempo_at_the_start_of_each_bar() {
    let doc = doc(
        &[(4, 4), (4, 4), (4, 4)],
        vec![change(0, 100.0, false), change(2, 140.0, false)],
    );
    let starts = bar_starts(&doc);

    assert_eq!(bar_tempos(&doc, &starts, 1), vec![(0, 100.0)]);
    assert_eq!(bar_tempos(&doc, &starts, 2), vec![(0, 140.0)]);
}

#[test]
fn a_linear_change_ramps_from_the_previous_change_in_sixteenth_note_steps() {
    let doc = doc(
        &[(4, 4), (4, 4), (4, 4)],
        vec![change(0, 100.0, false), change(2, 132.0, true)],
    );
    let starts = bar_starts(&doc);

    let first = bar_tempos(&doc, &starts, 0);
    let second = bar_tempos(&doc, &starts, 1);
    assert_eq!(first.len(), 16);
    assert_eq!(first[0], (0, 100.0));
    assert_eq!(first[1], (120, 101.0));
    assert_eq!(second[0], (0, 116.0));
    assert_eq!(second[15], (1800, 131.0));
    assert_eq!(bar_tempos(&doc, &starts, 2), vec![(0, 132.0)]);
}

#[test]
fn a_ramp_is_spread_over_ticks_when_the_meters_differ() {
    // 3/4 then 5/4: 1440 + 2400 = 3840 ticks from 100 to 132 BPM.
    let doc = doc(
        &[(3, 4), (5, 4), (4, 4)],
        vec![change(0, 100.0, false), change(2, 132.0, true)],
    );
    let starts = bar_starts(&doc);

    let second = bar_tempos(&doc, &starts, 1);
    assert_eq!(second[0], (0, 100.0 + 32.0 * 1440.0 / 3840.0));
    assert_eq!(second.len(), 20);
}

#[test]
fn a_first_linear_change_ramps_from_the_default_tempo() {
    let doc = doc(&[(4, 4), (4, 4)], vec![change(1, 136.0, true)]);
    let starts = bar_starts(&doc);

    let first = bar_tempos(&doc, &starts, 0);
    assert_eq!(first[0], (0, 120.0));
    assert_eq!(first[8], (960, 128.0));
    assert_eq!(bar_tempos(&doc, &starts, 1), vec![(0, 136.0)]);
}

#[test]
fn a_linear_change_after_the_last_bar_ramps_up_to_the_end_of_the_score() {
    let doc = doc(
        &[(4, 4), (4, 4)],
        vec![change(0, 100.0, false), change(5, 132.0, true)],
    );
    let starts = bar_starts(&doc);

    let second = bar_tempos(&doc, &starts, 1);
    assert_eq!(second[0], (0, 116.0));
    assert_eq!(second[15], (1800, 131.0));
}

#[test]
fn an_unsorted_tempo_map_gives_the_same_ramp() {
    let sorted = doc(
        &[(4, 4), (4, 4), (4, 4)],
        vec![change(0, 100.0, false), change(2, 132.0, true)],
    );
    let mut unsorted = sorted.clone();
    unsorted.tempo_map.reverse();
    let starts = bar_starts(&sorted);

    for bar in 0..3 {
        assert_eq!(
            bar_tempos(&unsorted, &starts, bar),
            bar_tempos(&sorted, &starts, bar)
        );
    }
}

#[test]
fn the_conductor_track_states_each_meter_and_tempo_once() {
    let doc = doc(&[(3, 4), (3, 4)], vec![change(0, 100.0, false)]);

    assert_eq!(
        conductor_track(&doc),
        vec![
            0, 0xff, 0x58, 4, 3, 2, 24, 8, // 3/4 at tick 0
            0, 0xff, 0x51, 3, 0x09, 0x27, 0xc0, // 100 BPM: 600 000 microseconds a quarter
            0, 0xff, 0x2f, 0, // end of track
        ]
    );
}
