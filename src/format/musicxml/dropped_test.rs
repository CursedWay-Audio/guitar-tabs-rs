use super::*;
use crate::format::Dropped;

#[test]
fn counts_by_kind_in_a_stable_order() {
    let mut losses = Losses::default();
    for name in [
        "dot",
        "direction",
        "note",
        "lyric",
        "dot",
        "harmony",
        "direction",
    ] {
        losses.record(name);
    }
    // `note` and `lyric` are read, so they are never reported.
    assert_eq!(
        losses.into_report(),
        [
            Dropped {
                what: "directions",
                count: 2
            },
            Dropped {
                what: "chord symbols",
                count: 1
            },
            Dropped {
                what: "dots",
                count: 2
            },
        ]
    );
}

#[test]
fn nothing_dropped_is_an_empty_report() {
    assert!(Losses::default().into_report().is_empty());
}
