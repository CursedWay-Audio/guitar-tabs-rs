use super::*;

#[test]
fn counts_follow_the_circle_of_fifths() {
    let key = KeySignature::new;
    let accidentals = KeySignature::accidental_count;
    assert_eq!(accidentals(key(0, false)), 0);
    assert_eq!(accidentals(key(7, false)), 1); // G major
    assert_eq!(accidentals(key(5, false)), -1); // F major
    assert_eq!(accidentals(key(1, true)), 4); // C# minor
    assert_eq!(accidentals(key(9, true)), 0); // A minor
    assert_eq!(accidentals(key(10, false)), -2); // Bb major
}
