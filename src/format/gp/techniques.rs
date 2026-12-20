use super::super::dom::Element;
use crate::model::{HarmonicKind, PickStroke, Technique, UnsupportedTechnique};

pub(super) fn techniques_of(note: &Element) -> Vec<Technique> {
    let mut out = Vec::new();
    if let Some(accent) = note
        .child_text("Accent")
        .and_then(|v| v.parse::<u32>().ok())
    {
        if accent & 0x01 != 0 {
            out.push(Technique::Staccato);
        }
        if accent & 0x04 != 0 {
            out.push(Technique::HeavyAccent);
        }
        if accent & 0x08 != 0 {
            out.push(Technique::Accent);
        }
    }
    if note.child("AntiAccent").is_some() {
        out.push(Technique::Ghost);
    }
    if note.has_property("PalmMuted") {
        out.push(Technique::PalmMute);
    }
    if note.has_property("Muted") {
        out.push(Technique::Dead);
    }
    if note.has_property("Tapped") {
        out.push(Technique::Tapped);
    }
    if note.has_property("HopoOrigin") {
        out.push(Technique::HammerOrigin);
    }
    if note.has_property("HopoDestination") {
        out.push(Technique::HammerDestination);
    }
    if note.has_property("LetRing") || note.child("LetRing").is_some() {
        out.push(Technique::LetRing);
    }
    if let Some(tie) = note
        .child("Tie")
        .or_else(|| note.child("Properties").and_then(|p| p.child("Tie")))
    {
        if tie.attr("origin") == Some("true") || tie.child("Origin").is_some() {
            out.push(Technique::TieOrigin);
        }
        if tie.attr("destination") == Some("true") || tie.child("Destination").is_some() {
            out.push(Technique::TieDestination);
        }
    }
    if let Some(vibrato) = note.child("Vibrato").or_else(|| note.property("Vibrato")) {
        if vibrato.text.trim().eq_ignore_ascii_case("wide")
            || vibrato
                .child_text("Type")
                .is_some_and(|kind| kind.trim().eq_ignore_ascii_case("wide"))
            || vibrato.child("Wide").is_some()
        {
            out.push(Technique::Unsupported(UnsupportedTechnique::WideVibrato));
        } else {
            out.push(Technique::Vibrato);
        }
    }
    if note.child("Trill").is_some() || note.has_property("Trill") {
        out.push(Technique::Unsupported(UnsupportedTechnique::Trill));
    }
    if let Some(tremolo) = tremolo_of(note) {
        out.push(tremolo);
    }
    if note.child("WhammyBar").is_some()
        || note.child("Properties").is_some_and(|properties| {
            properties.children_named("Property").any(|property| {
                property
                    .attr("name")
                    .is_some_and(|name| name.starts_with("WhammyBar"))
            })
        })
    {
        out.push(Technique::Unsupported(UnsupportedTechnique::WhammyBar));
    }
    if note.has_property("LeftHandTapped") {
        out.push(Technique::Unsupported(UnsupportedTechnique::LeftHandTap));
    }
    if note.has_property("BendOriginOffset")
        || note.has_property("BendMiddleOffset1")
        || note.has_property("BendMiddleOffset2")
        || note.has_property("BendDestinationOffset")
    {
        out.push(Technique::Unsupported(UnsupportedTechnique::BendTiming));
    }
    if note.child("PickStroke").is_some() || note.has_property("PickStroke") {
        out.push(Technique::Unsupported(UnsupportedTechnique::PickStroke));
    }
    if let Some(p) = note.property("Slide") {
        let flags = p
            .child_text("Flags")
            .and_then(|f| f.parse().ok())
            .unwrap_or(0);
        out.push(Technique::Slide { flags });
    }
    if note.has_property("Bended") || note.has_property("Bend") {
        // Guitar Pro writes bend values as `<Float>50.000000</Float>`; an
        // integer-only parse read every such bend as flat.
        let g = |n: &str| {
            note.property(n)
                .and_then(|p| p.children.first())
                .and_then(|value| value.text.trim().parse::<f64>().ok())
                .filter(|value| value.is_finite() && value.abs() <= 10_000.0)
                .map_or(0, |value| {
                    // Bounded above, so the rounded value fits an i32.
                    value.round() as i32
                })
        };
        out.push(Technique::Bend {
            origin: g("BendOriginValue"),
            middle: g("BendMiddleValue"),
            dest: g("BendDestinationValue"),
        });
    }
    if let Some(p) = note.property("HarmonicType") {
        // Guitar Pro spells the kind as an `<HType>` child.
        let kind = match p.child_text("HType").unwrap_or(&p.text).trim() {
            "Artificial" => HarmonicKind::Artificial,
            "Pinch" => HarmonicKind::Pinch,
            "Tap" => HarmonicKind::Tap,
            "Semi" => HarmonicKind::Semi,
            "Feedback" => HarmonicKind::Feedback,
            _ => HarmonicKind::Natural,
        };
        let fret = note
            .property("HarmonicFret")
            // Guitar Pro writes the fret as a float (`7.000000`).
            .and_then(|f| f.children.first())
            .and_then(|e| e.text.trim().parse::<f64>().ok())
            .map(|v| v.round() as i32);
        out.push(Technique::Harmonic { kind, fret });
    }
    out
}

/// Effects a beat carries as the files spell them (a `Whammy` element with attributes, `Brush`,
/// `Slapped`, `Popped` and `VibratoWTremBar` properties, `Arpeggio`, `Legato`, `Hairpin`,
/// `Fadding` and `FreeText` elements), which the model does not hold. The reader reports each
/// so a caller can name it instead of losing it silently.
pub(super) fn beat_effects_of(beat: &Element) -> Vec<UnsupportedTechnique> {
    let mut out = Vec::new();
    let named = |name: &str| beat.child(name).is_some() || beat.has_property(name);
    if named("Whammy")
        || named("WhammyBar")
        || beat
            .children
            .iter()
            .any(|e| e.name.starts_with("WhammyBar"))
    {
        out.push(UnsupportedTechnique::WhammyBar);
    }
    if named("VibratoWTremBar") {
        out.push(UnsupportedTechnique::WideVibrato);
    }
    for (name, effect) in [
        ("Brush", UnsupportedTechnique::Brush),
        ("Arpeggio", UnsupportedTechnique::Arpeggio),
        ("Slapped", UnsupportedTechnique::Slap),
        ("Popped", UnsupportedTechnique::Pop),
        ("Legato", UnsupportedTechnique::Legato),
        ("Hairpin", UnsupportedTechnique::Hairpin),
        ("Fadding", UnsupportedTechnique::Fade),
        ("FreeText", UnsupportedTechnique::FreeText),
    ] {
        if named(name) {
            out.push(effect);
        }
    }
    out
}

#[path = "techniques_test.rs"]
mod tests;

/// Read the GPIF picking subdivision. Unknown values remain reportable as unsupported.
pub(super) fn tremolo_of(element: &Element) -> Option<Technique> {
    let effect = element
        .child("Tremolo")
        .or_else(|| element.property("Tremolo"))?;
    let subdivision = effect
        .text
        .trim()
        .strip_prefix("1/")
        .and_then(|value| value.parse::<u8>().ok());
    Some(match subdivision {
        Some(subdivision @ (8 | 16 | 32)) => Technique::TremoloPicking { subdivision },
        _ => Technique::Unsupported(UnsupportedTechnique::TremoloPicking),
    })
}

/// The pick stroke of a GPIF `<Beat>`: `<Property name="PickStroke">` with a
/// `<Direction>` of `Down` or `Up`. Any other spelling is not a stroke the
/// model knows, so the caller reports it instead.
pub(super) fn pick_stroke_of(beat: &Element) -> Option<PickStroke> {
    let direction = beat
        .property("PickStroke")
        .and_then(|property| property.child_text("Direction"))
        .or_else(|| beat.child_text("PickStroke"))?;
    match direction.trim() {
        "Down" => Some(PickStroke::Down),
        "Up" => Some(PickStroke::Up),
        _ => None,
    }
}
