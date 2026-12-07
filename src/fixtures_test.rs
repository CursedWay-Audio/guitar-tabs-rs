use super::*;

#[test]
fn generated_scores_start_without_lyrics() {
    let doc = power_chords();
    assert!(doc.lyric_lines(0).is_empty());
    assert!(doc.lyrics_by_beat(0).is_empty());
}
