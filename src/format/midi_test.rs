use super::*;
use crate::inspect::{self, BarFeel};
use crate::model::{NoteValue, Rhythm};

#[test]
fn reader_preserves_the_onsets_written_in_midi_ticks() {
    let mut source = crate::fixtures::drum_patterns();
    source.master_bars.truncate(1);
    source.bars.retain(|bar| bar.id == 0);
    let beats = &mut source.bars[0].voices[0].beats;
    for (index, beat) in beats.iter_mut().enumerate() {
        beat.rhythm = if index % 2 == 0 {
            Rhythm {
                value: NoteValue::Eighth,
                dots: 1,
                tuplet: None,
            }
        } else {
            Rhythm::new(NoteValue::Sixteenth)
        };
    }
    let bytes = write(&source);

    let imported = read(&bytes).expect("MIDI reads");
    let positions = inspect::beat_positions(&imported, 0, 0, 0);
    let sounding = positions
        .iter()
        .filter(|position| {
            !imported.bars[0].voices[0].beats[position.beat_index]
                .notes
                .is_empty()
        })
        .map(|position| position.onset)
        .collect::<Vec<_>>();
    let expected = [
        (0, 1),
        (3, 16),
        (1, 4),
        (7, 16),
        (1, 2),
        (11, 16),
        (3, 4),
        (15, 16),
    ]
    .map(|(numerator, denominator)| inspect::Fraction::new(numerator, denominator));

    assert_eq!(imported.note_count(), source.note_count());
    assert_eq!(sounding, expected);
}

#[test]
fn reader_preserves_triplet_subdivision_timing_for_feel_detection() {
    let mut source = crate::fixtures::drum_patterns();
    source.master_bars.truncate(1);
    source.bars.retain(|bar| bar.id == 0);
    for beat in &mut source.bars[0].voices[0].beats {
        beat.rhythm = Rhythm {
            value: NoteValue::Eighth,
            dots: 0,
            tuplet: Some((3, 2)),
        };
    }

    let imported = read(&write(&source)).expect("triplet MIDI reads");
    assert_eq!(
        inspect::detect_bar_feel(&imported, 0, 0, 0),
        BarFeel::Triplet
    );
}

/// A header (division 1) and one track holding a single note-on after `delta` ticks.
fn single_note_after(delta: &[u8]) -> Vec<u8> {
    let mut track = delta.to_vec();
    track.extend([0x90, 60, 100]);
    let mut bytes = b"MThd\0\0\0\x06\0\x01\0\x01\0\x01MTrk".to_vec();
    bytes.extend((track.len() as u32).to_be_bytes());
    bytes.extend(track);
    bytes
}

#[test]
fn reader_rejects_a_note_so_late_that_it_implies_an_absurd_bar_count() {
    // 0xFF 0xFF 0x7F = 2_097_151 ticks = more than 500_000 bars, over the limit at division 1.
    let err = read(&single_note_after(&[0xff, 0xff, 0x7f])).expect_err("too many bars");

    assert!(
        matches!(
            err,
            Error::LimitExceeded {
                resource: "MIDI bars",
                ..
            }
        ),
        "{err:?}"
    );
}

#[test]
fn reader_still_reads_a_note_within_the_bar_limit() {
    // 0x8F 0x7F = 2_047 ticks = 512 bars at division 1.
    let doc = read(&single_note_after(&[0x8f, 0x7f])).expect("reads");

    assert_eq!(doc.bars.len(), 512);
    assert_eq!(doc.note_count(), 1);
}
