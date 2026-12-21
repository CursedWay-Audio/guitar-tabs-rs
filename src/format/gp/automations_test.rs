use crate::format::gp::{container, Gp};
use crate::model::{Automation, AutomationValue, BeatUnit, Document};
use crate::{ReadFormat, WriteFormat};

/// Two bars, one track, with master, channel-strip and track automations.
pub(super) const SCORE: &str = r#"<GPIF><Score><Title>t</Title></Score>
<MasterTrack><Tracks>0</Tracks><Automations>
<Automation><Type>Tempo</Type><Linear>false</Linear><Bar>0</Bar><Position>0</Position><Visible>true</Visible><Value>120 2</Value></Automation>
<Automation><Type>Tempo</Type><Linear>true</Linear><Bar>1</Bar><Position>0.25</Position><Visible>true</Visible><Value>60 3</Value><Text>slower</Text></Automation>
<Automation><Type>SyncPoint</Type><Linear>false</Linear><Bar>1</Bar><Position>0</Position><Visible>true</Visible><Value><BarIndex>1</BarIndex><FrameOffset>44100</FrameOffset></Value></Automation>
</Automations></MasterTrack>
<Tracks><Track id="0"><Name>g</Name><Untouched>keep me</Untouched>
<RSE><ChannelStrip><Parameters>0.5</Parameters><Automations>
<Automation><Type>DSPParam_12</Type><Linear>false</Linear><Bar>0</Bar><Position>0</Position><Visible>false</Visible><Value>0.61</Value></Automation>
<Automation><Type>DSPParam_12</Type><Linear>true</Linear><Bar>1</Bar><Position>0.5</Position><Visible>true</Visible><Value>0.3</Value></Automation>
<Automation><Type>DSPParam_11</Type><Linear>false</Linear><Bar>1</Bar><Position>0</Position><Visible>true</Visible><Value>0.9</Value></Automation>
</Automations></ChannelStrip></RSE>
<Automations>
<Automation><Type>Sound</Type><Linear>false</Linear><Bar>0</Bar><Position>0</Position><Visible>true</Visible><Value><![CDATA[p;Clean;Factory]]></Value></Automation>
<Automation><Type>Sound</Type><Linear>false</Linear><Bar>1</Bar><Position>0</Position><Visible>true</Visible><Value><![CDATA[p;Drive;Factory]]></Value></Automation>
</Automations></Track></Tracks>
<MasterBars><MasterBar><Time>4/4</Time><Bars>0</Bars></MasterBar><MasterBar><Time>4/4</Time><Bars>1</Bars></MasterBar></MasterBars>
<Bars><Bar id="0"><Voices>0 -1 -1 -1</Voices></Bar><Bar id="1"><Voices>1 -1 -1 -1</Voices></Bar></Bars>
<Voices><Voice id="0"><Beats>0</Beats></Voice><Voice id="1"><Beats>1</Beats></Voice></Voices>
<Beats><Beat id="0"><Rhythm ref="0"/><Notes>0</Notes></Beat><Beat id="1"><Rhythm ref="0"/><Notes>1</Notes></Beat></Beats>
<Notes><Note id="0"><Properties><Property name="Midi"><Number>60</Number></Property></Properties></Note><Note id="1"><Properties><Property name="Midi"><Number>60</Number></Property></Properties></Note></Notes>
<Rhythms><Rhythm id="0"><NoteValue>Whole</NoteValue></Rhythm></Rhythms></GPIF>"#;

fn gp(xml: &str) -> Vec<u8> {
    container::write_entries(&[("Content/score.gpif".into(), xml.as_bytes().to_vec())]).unwrap()
}

fn payload(bytes: &[u8]) -> String {
    container::read_payload(bytes).unwrap()
}

fn automation(track: Option<u32>, bar: usize, position: f64, value: AutomationValue) -> Automation {
    Automation {
        track,
        bar,
        position,
        linear: false,
        visible: true,
        label: None,
        value,
    }
}

fn read() -> Document {
    Gp::read(&gp(SCORE)).unwrap()
}

#[test]
fn reads_every_automation_with_its_exact_position() {
    let (doc, dropped) = Gp::read_with_report(&gp(SCORE)).unwrap();
    assert!(dropped.is_empty(), "{dropped:?}");
    let all = doc.automations();
    assert_eq!(all.len(), 6);
    assert_eq!(
        all[2],
        Automation {
            linear: true,
            label: Some("slower".into()),
            ..automation(
                None,
                1,
                0.25,
                AutomationValue::Tempo {
                    bpm: 90.0,
                    unit: BeatUnit::DottedQuarter
                }
            )
        }
    );
    assert!(all.contains(&automation(Some(0), 1, 0.0, AutomationValue::Pan(0.9))));
    assert!(all.contains(&automation(
        Some(0),
        1,
        0.0,
        AutomationValue::Sound("p;Drive;Factory".into())
    )));
    let tempo: Vec<_> = doc.tempo_map.iter().map(|t| (t.at_bar, t.bpm)).collect();
    assert_eq!(tempo, [(0, 120.0), (1, 90.0)]);
}

#[test]
fn a_regenerated_file_keeps_every_automation() {
    let mut doc = read();
    doc.source = None;
    let back = Gp::read(&Gp::write(&doc).unwrap()).unwrap();
    assert_eq!(back.automations(), doc.automations());
    assert_eq!(back.tempo_map, doc.tempo_map);
}

#[test]
fn a_document_without_automations_gains_none_from_the_track_template() {
    let mut doc = read().with_automations(Vec::new()).unwrap();
    doc.source = None;
    let back = Gp::read(&Gp::write(&doc).unwrap()).unwrap();
    assert!(back.automations().is_empty(), "{:?}", back.automations());
    assert!(back.tempo_map.is_empty());
}

#[test]
fn an_edited_automation_is_patched_into_the_source() {
    let doc = read();
    let mut all = doc.automations();
    for a in &mut all {
        match &mut a.value {
            AutomationValue::Volume(level) => *level = 0.7,
            AutomationValue::Sound(sound) => *sound = "p;Lead;Factory".into(),
            _ => {}
        }
    }
    let edited = doc.with_automations(all.clone()).unwrap();
    let bytes = Gp::write(&edited).unwrap();
    assert_eq!(Gp::read(&bytes).unwrap().automations(), all);
    let xml = payload(&bytes);
    assert!(xml.contains("<Untouched>keep me</Untouched>"), "{xml}");
    assert!(
        xml.contains("<Value>0.61</Value>"),
        "initial mixer state kept"
    );
    assert!(xml.contains("p;Clean;Factory"), "initial sound kept");
    assert!(!xml.contains("p;Drive;Factory"));
}

#[test]
fn an_edited_tempo_map_wins_over_the_stored_tempo_automations() {
    let mut doc = read();
    doc.tempo_map[1].bpm = 75.0;
    let back = Gp::read(&Gp::write(&doc).unwrap()).unwrap();
    assert_eq!(back.tempo_map, doc.tempo_map);
    assert_eq!(back.automations(), doc.automations());
    assert_eq!(back.automations().len(), 6);
}

#[test]
fn invalid_automations_are_rejected() {
    let doc = read();
    let volume = AutomationValue::Volume(0.5);
    for bad in [
        automation(Some(0), 2, 0.0, volume.clone()),
        automation(Some(9), 0, 0.5, volume.clone()),
        automation(None, 0, 0.5, volume.clone()),
        automation(Some(0), 0, f64::NAN, volume),
        automation(Some(0), 0, 0.0, AutomationValue::Sound("x".into())),
    ] {
        assert!(doc.with_automations(vec![bad.clone()]).is_err(), "{bad:?}");
    }
}

#[test]
fn slicing_and_appending_move_automations_with_their_bars() {
    let doc = read();
    let second = crate::edits::slice(&doc, 1, 1).unwrap();
    assert!(second.automations().iter().all(|a| a.bar == 0));
    // The tempo in force at the cut carries over until the change at 0.25.
    let tempo: Vec<_> = second
        .automations()
        .into_iter()
        .filter(|a| matches!(a.value, AutomationValue::Tempo { .. }))
        .map(|a| a.position)
        .collect();
    assert_eq!(tempo, [0.0, 0.25]);
    let mut joined = doc.clone();
    crate::edits::append(&mut joined, &second).unwrap();
    assert!(joined
        .automations()
        .iter()
        .any(|a| a.bar == 2 && a.value == AutomationValue::Pan(0.9)));
}

#[test]
fn removing_a_track_removes_its_automations() {
    let mut doc = read();
    let other = doc.tracks[0].clone();
    crate::edits::create_track(&mut doc, other);
    crate::edits::remove_track(&mut doc, 0).unwrap();
    assert!(doc.automations().iter().all(|a| a.track.is_none()));
}
