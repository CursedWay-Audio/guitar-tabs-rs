use super::*;
use crate::model::BeatUnit;

fn tempo(bar: usize, bpm: f64, label: Option<&str>) -> Automation {
    Automation {
        track: None,
        bar,
        position: 0.0,
        linear: false,
        visible: true,
        label: label.map(str::to_string),
        value: AutomationValue::Tempo {
            bpm,
            unit: BeatUnit::Quarter,
        },
    }
}

#[test]
fn the_change_of_the_same_position_is_taken_first() {
    let mut late = tempo(0, 90.0, None);
    late.position = 0.25;
    let mut list = vec![tempo(0, 80.0, None), late.clone()];
    assert_eq!(take(&mut list, &late), Some(late));
    assert_eq!(take(&mut list, &tempo(1, 80.0, None)), None);
    assert_eq!(list, [tempo(0, 80.0, None)]);
}
