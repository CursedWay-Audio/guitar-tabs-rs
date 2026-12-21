use super::*;
use crate::format::gp::{container, Gp};
use crate::model::Document;
use crate::{ReadFormat, WriteFormat};

fn property(id: u32, value: ExtendedValue) -> ExtendedProperty {
    ExtendedProperty { id, value }
}

fn document() -> Document {
    let mut doc = crate::fixtures::all_note_values();
    doc.master_bars[0].extended_properties =
        vec![property(1_124_073_984, ExtendedValue::Double(1.5))];
    doc.bars[0].extended_properties = vec![property(1_124_139_520, ExtendedValue::Float(0.5))];
    doc.bars[0].voices[0].beats[0].extended_properties =
        vec![property(687_935_489, ExtendedValue::Int(60))];
    doc
}

fn owned(doc: &Document) -> [&[ExtendedProperty]; 3] {
    [
        &doc.master_bars[0].extended_properties,
        &doc.bars[0].extended_properties,
        &doc.bars[0].voices[0].beats[0].extended_properties,
    ]
}

#[test]
fn properties_of_master_bars_bars_and_beats_round_trip() {
    let doc = document();
    let (back, dropped) = Gp::read_with_report(&Gp::write(&doc).unwrap()).unwrap();
    assert!(dropped.is_empty(), "{dropped:?}");
    assert_eq!(owned(&back), owned(&doc));
}

#[test]
fn an_edited_property_of_a_loaded_file_is_saved() {
    let mut doc = Gp::read(&Gp::write(&document()).unwrap()).unwrap();
    doc.bars[0].voices[0].beats[0].extended_properties[0].value = ExtendedValue::Int(120);
    let back = Gp::read(&Gp::write(&doc).unwrap()).unwrap();
    assert_eq!(owned(&back), owned(&doc));
}

#[test]
fn properties_the_model_cannot_hold_are_reported() {
    let xml = crate::format::gp::write_payload(&document()).replace(
        "</GPIF>",
        "<MasterTrack><XProperties><XProperty id=\"1\"><Int>1</Int></XProperty>\
         </XProperties></MasterTrack></GPIF>",
    );
    let xml = xml.replace("<Int>60</Int>", "<Bitset>01</Bitset>");
    let bytes = container::write_payload_with_entries(&xml, &[]).unwrap();
    let (_, dropped) = Gp::read_with_report(&bytes).unwrap();
    assert_eq!(dropped[0].what, "extended properties");
    assert_eq!(dropped[0].count, 2);
}
