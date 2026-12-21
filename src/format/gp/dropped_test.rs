use super::*;
use crate::format::Dropped;

fn root(xml: &str) -> Element {
    super::super::dom::parse_xml(xml).expect("xml parses")
}

#[test]
fn counts_automations_the_model_does_not_hold() {
    let gpif = root(
        "<GPIF><MasterTrack><Automations>\
         <Automation><Type>Tempo</Type><Bar>0</Bar><Value>120 2</Value></Automation>\
         <Automation><Type>Volume</Type><Bar>1</Bar><Value>0.5</Value></Automation>\
         <Automation type=\"Pan\"><Bar>2</Bar></Automation>\
         </Automations></MasterTrack>\
         <Tracks><Track id=\"0\"><Automations>\
         <Automation><Type>Sound</Type><Bar>0</Bar><Value>a;b;c</Value></Automation>\
         <Automation><Type>Sound</Type><Bar>3</Bar><Value>a;b;c</Value></Automation>\
         </Automations></Track></Tracks></GPIF>",
    );
    assert_eq!(
        dropped(&gpif, &[]),
        [Dropped {
            what: "automations",
            count: 3
        }]
    );
}

#[test]
fn counts_stylesheet_entries() {
    let entries = [
        "Content/BinaryStylesheet",
        "Content/score.gpif",
        "Content/Stylesheets/0",
    ]
    .map(String::from);
    assert_eq!(
        dropped(&root("<GPIF/>"), &entries),
        [Dropped {
            what: "stylesheets",
            count: 2
        }]
    );
}

#[test]
fn a_plain_score_reports_nothing() {
    assert!(dropped(&root("<GPIF><MasterTrack/></GPIF>"), &[]).is_empty());
}
