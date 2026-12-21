use super::*;

fn tempo(bar: usize, position: f64, bpm: f64) -> Automation {
    Automation {
        track: None,
        bar,
        position,
        linear: false,
        visible: true,
        label: None,
        value: AutomationValue::Tempo {
            bpm,
            unit: BeatUnit::Quarter,
        },
    }
}

#[test]
fn tempo_takes_the_nearest_bar_line() {
    let list = [
        tempo(0, 0.0, 100.0),
        tempo(0, 0.9, 110.0),
        tempo(2, 0.4, 90.0),
    ];
    let map: Vec<_> = tempo_map_of(&list, 3)
        .iter()
        .map(|t| (t.at_bar, t.bpm))
        .collect();
    assert_eq!(map, [(0, 100.0), (1, 110.0), (2, 90.0)]);
}

#[test]
fn a_window_restates_what_is_still_in_force() {
    let list = [
        tempo(0, 0.0, 100.0),
        tempo(1, 0.0, 110.0),
        tempo(3, 0.5, 90.0),
    ];
    let cut = window(&list, 2, 4, 5);
    let got: Vec<_> = cut.iter().map(|a| (a.bar, a.position)).collect();
    assert_eq!(got, [(5, 0.0), (6, 0.5)]);
    assert!(matches!(cut[0].value, AutomationValue::Tempo { bpm, .. } if bpm == 110.0));
}
