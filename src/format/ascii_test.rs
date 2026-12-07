use super::*;

#[test]
fn renders_aligned_lyrics_only_in_the_selected_bars() {
    let doc = crate::fixtures::power_chords()
        .with_lyric_lines(
            0,
            vec![crate::model::LyricLine {
                start_bar: 1,
                text: "thunder rolls".into(),
            }],
        )
        .unwrap();
    let tab = render_track(&doc, 0, 1, 1).unwrap();
    let rows: Vec<_> = tab.lines().collect();
    let lyrics = rows.last().unwrap();
    assert!(lyrics.starts_with("ly|thunder"));
    assert!(lyrics.contains("rolls"));
    assert_eq!(lyrics.len(), rows[1].len());
    assert!(!render_track(&doc, 0, 0, 0).unwrap().contains("ly|"));
}
