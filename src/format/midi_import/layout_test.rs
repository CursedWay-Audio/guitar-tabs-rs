use super::*;

fn smf(meters: Vec<(f64, u32, u32)>, tempos: Vec<(f64, u32)>) -> Smf {
    Smf {
        tempos,
        meters,
        tracks: Vec::new(),
    }
}

#[test]
fn a_seven_eight_bar_ends_with_a_short_span() {
    let layout = Layout::new(&smf(vec![(0.0, 7, 8)], vec![]), 0.0).expect("lays out");
    assert_eq!(layout.bars[0], (0, (7, 8)));
    let spans: Vec<(u64, u64)> = layout.spans().into_iter().take(4).collect();
    assert_eq!(spans, [(0, 480), (480, 480), (960, 480), (1440, 240)]);
}

#[test]
fn trim_keeps_the_bars_before_the_end() {
    let mut layout = Layout::new(&smf(vec![], vec![]), 3000.0).expect("lays out");
    layout.trim(3000);
    assert_eq!(layout.bars.len(), 2);
    assert_eq!(layout.end, 3840);
    assert_eq!(layout.bar_of(1920), 1);
}

#[test]
fn a_tempo_change_inside_a_bar_keeps_the_bar_length() {
    // Half a bar at 120, half at 60: the bar lasts 3 seconds, 80 BPM on average.
    let tempos = vec![(0.0, 500_000), (960.0, 1_000_000), (1920.0, 500_000)];
    let mut layout = Layout::new(&smf(vec![], tempos.clone()), 3000.0).expect("lays out");
    layout.trim(3000);
    let map: Vec<(usize, f64)> = layout
        .tempo_map(&smf(vec![], tempos))
        .iter()
        .map(|change| (change.at_bar, change.bpm))
        .collect();
    assert_eq!(map, [(0, 80.0), (1, 120.0)]);
}

#[test]
fn a_file_without_tempo_plays_at_120() {
    let layout = Layout::new(&smf(vec![], vec![]), 0.0).expect("lays out");
    assert_eq!(layout.tempo_map(&smf(vec![], vec![]))[0].bpm, 120.0);
}

#[test]
fn bars_past_the_last_note_do_not_count_toward_the_limit() {
    // 9 999 whole-note bars of music: the overshoot bar past the end is allowed.
    let last = 9_999.0 * 1920.0;
    assert!(Layout::new(&smf(vec![], vec![]), last).is_ok());
    assert!(Layout::new(&smf(vec![], vec![]), last + 2.0 * 1920.0).is_err());
}
