use super::*;
use crate::format::gp::edits_time::START;
use crate::model::NoteValue::{Half, Quarter};

fn pieces(span: (Time, Time), takes: &[(Time, Time)]) -> Option<Vec<(Time, Rhythm)>> {
    remaining(span, takes)
}

#[test]
fn a_rest_keeps_the_silence_new_content_leaves_of_it() {
    let span = (START, (1, 1));
    assert_eq!(pieces(span, &[]), None);
    assert_eq!(pieces(span, &[((1, 1), (2, 1))]), None);
    assert_eq!(pieces(span, &[(START, (1, 1))]), Some(vec![]));
    assert_eq!(
        pieces(span, &[((1, 4), (1, 2))]),
        Some(vec![
            (START, Rhythm::new(Quarter)),
            ((1, 2), Rhythm::new(Half))
        ])
    );
    // A third of a whole note has no rest of its own.
    assert_eq!(pieces(span, &[((1, 3), (1, 1))]), None);
}

#[test]
fn a_rest_with_more_than_a_length_and_a_dynamic_is_not_plain() {
    let found = plain_rests(
        "<GPIF><Beats>\
<Beat id=\"0\"><Dynamic>MF</Dynamic><Rhythm ref=\"0\"/><ConcertPitchStemOrientation>Undefined</ConcertPitchStemOrientation></Beat>\
<Beat id=\"1\"><Rhythm ref=\"0\"/><FreeText>solo</FreeText></Beat>\
<Beat id=\"2\"><Rhythm ref=\"0\"/><Chord>0</Chord></Beat>\
<Beat id=\"3\"><Rhythm ref=\"0\"/><Lyrics><Line>la</Line></Lyrics></Beat>\
<Beat id=\"4\"><Rhythm ref=\"0\"/><Notes>0</Notes></Beat>\
<Beat id=\"5\"><Rhythm ref=\"0\"/><UnknownBeat/></Beat>\
<Beat id=\"6\"><Rhythm ref=\"0\"/><Properties><Property name=\"PrimaryPickupVolume\"/></Properties></Beat>\
<Beat id=\"7\"><Rhythm ref=\"0\"/><Properties><Property name=\"Brush\"/></Properties></Beat>\
</Beats></GPIF>",
    );
    assert_eq!(found, HashSet::from([0, 6]));
}
