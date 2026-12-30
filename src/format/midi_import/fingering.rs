//! String and fret for every note of a pitched part.
//!
//! Each chord (the notes struck together) gets every playable placement, one
//! note per string, and a minimum-cost path picks one placement per chord:
//! moving the hand costs the distance in frets, a higher position costs a
//! little, a skipped string costs more (except in the octave shape), and a
//! stretch beyond four frets costs a lot; beyond seven it is not played at
//! all. Open strings need no hand position, so they are preferred where they
//! fit. In a drop tuning a power chord up to fret 12 is one finger across the
//! lowest strings. A chord that comes back keeps the shape it got most often.

use std::collections::BTreeMap;

/// The highest fret a placement may use.
pub(super) const MAX_FRET: i32 = 24;

/// The widest stretch between fretted notes of one chord, in frets.
const MAX_STRETCH: i32 = 7;

/// Placements kept per chord, cheapest first.
const KEPT: usize = 64;

/// Search steps per chord. A wide chord on a long tuning has factorially many
/// placements; past this budget the search keeps what it has found, which
/// favours the lower-numbered strings for the first notes.
const BUDGET: usize = 100_000;

/// The cost of each unplayed string between two played ones.
const SKIP: f64 = 3.0;

/// The highest fret of the drop-tuning one-finger shape.
const BARRE_FRET: i32 = 12;

/// One placement: a (string, fret) per chord note, in the chord's note order.
type Placement = Vec<(u32, i32)>;

#[derive(Debug)]
struct Candidate {
    placement: Placement,
    /// Lowest fretted fret: where the hand is. `None` when every note is open.
    position: Option<i32>,
    cost: f64,
}

fn candidate(placement: Placement, octave: bool) -> Candidate {
    let fretted = placement
        .iter()
        .map(|(_, fret)| *fret)
        .filter(|fret| *fret > 0);
    let low = fretted.clone().min();
    let span = low.map_or(0, |low| fretted.max().unwrap_or(low) - low);
    let strings = placement.iter().map(|(string, _)| *string);
    let reach = strings
        .clone()
        .max()
        .zip(strings.min())
        .map_or(0, |(high, low)| high - low + 1);
    let mut skipped = f64::from(reach) - placement.len() as f64;
    // The usual octave shape mutes the string between its two notes.
    if octave && skipped == 1.0 {
        skipped = 0.0;
    }
    let cost =
        f64::from(low.unwrap_or(0)) * 0.3 + f64::from((span - 4).max(0)) * 10.0 + skipped * SKIP;
    Candidate {
        placement,
        position: low,
        cost,
    }
}

/// The one-finger shape of a drop tuning: `pitches` (lowest first) on the
/// lowest strings at one fret.
fn drop_barre(pitches: &[i32], tuning: &[i32]) -> Option<Placement> {
    let drop = tuning.len() > 1 && tuning[1] - tuning[0] == 7;
    if !drop || pitches.len() < 2 || pitches.len() > tuning.len() {
        return None;
    }
    let fret = pitches[0] - tuning[0];
    let flat = pitches.iter().zip(tuning).all(|(p, open)| p - open == fret);
    (flat && (0..=BARRE_FRET).contains(&fret))
        .then(|| (0..pitches.len() as u32).map(|s| (s, fret)).collect())
}

/// Whether `pitches` can be struck at once, one note per string.
pub(super) fn playable(pitches: &[i32], tuning: &[i32]) -> bool {
    !placements(pitches, tuning).is_empty()
}

/// Every placement of `pitches` on `tuning`, one note per string; only the
/// one-finger shape where a drop tuning has it.
fn placements(pitches: &[i32], tuning: &[i32]) -> Vec<Candidate> {
    fn assign(
        pitches: &[i32],
        tuning: &[i32],
        used: &mut Vec<u32>,
        current: &mut Placement,
        out: &mut Vec<Placement>,
        budget: &mut usize,
    ) {
        if *budget == 0 {
            return;
        }
        *budget -= 1;
        // A partial placement already wider than a hand can stretch is cut
        // here, so the budget goes to placements that can be played.
        let fretted = current
            .iter()
            .map(|(_, fret)| *fret)
            .filter(|fret| *fret > 0);
        if fretted.clone().max().unwrap_or(0) - fretted.min().unwrap_or(0) > MAX_STRETCH {
            return;
        }
        let Some((&pitch, rest)) = pitches.split_first() else {
            out.push(current.clone());
            return;
        };
        for (string, open) in tuning.iter().enumerate() {
            let string = string as u32;
            let fret = pitch - open;
            if (0..=MAX_FRET).contains(&fret) && !used.contains(&string) {
                used.push(string);
                current.push((string, fret));
                assign(rest, tuning, used, current, out, budget);
                current.pop();
                used.pop();
            }
        }
    }
    let octave = matches!(pitches, [a, b] if (a - b).abs() == 12);
    if let Some(barre) = drop_barre(pitches, tuning) {
        return vec![candidate(barre, octave)];
    }
    let mut out = Vec::new();
    let mut budget = BUDGET;
    assign(
        pitches,
        tuning,
        &mut Vec::new(),
        &mut Vec::new(),
        &mut out,
        &mut budget,
    );
    let mut candidates: Vec<Candidate> = out
        .into_iter()
        .map(|placement| candidate(placement, octave))
        .collect();
    // Stable: equal costs keep the enumeration order, so the result is deterministic.
    candidates.sort_by(|a, b| a.cost.total_cmp(&b.cost));
    candidates.truncate(KEPT);
    candidates
}

fn movement(from: &Candidate, to: &Candidate) -> f64 {
    match (from.position, to.position) {
        (Some(a), Some(b)) => f64::from((a - b).abs()),
        _ => 0.0,
    }
}

/// A placement for every chord, or the index of the first chord that cannot be played.
pub(super) fn finger(chords: &[Vec<i32>], tuning: &[i32]) -> Result<Vec<Placement>, usize> {
    let mut layers: Vec<Vec<Candidate>> = Vec::with_capacity(chords.len());
    for (index, chord) in chords.iter().enumerate() {
        let candidates = placements(chord, tuning);
        if candidates.is_empty() {
            return Err(index);
        }
        layers.push(candidates);
    }
    // A chord that comes back keeps one shape: the one the first pass gave it
    // most often (the earliest on a tie), then the path is searched again.
    let mut shapes: BTreeMap<&[i32], Vec<(Placement, usize)>> = BTreeMap::new();
    for (chord, placement) in chords.iter().zip(path(&layers)) {
        if chord.len() < 2 {
            continue;
        }
        let seen = shapes.entry(chord).or_default();
        match seen.iter_mut().find(|(shape, _)| *shape == placement) {
            Some((_, count)) => *count += 1,
            None => seen.push((placement, 1)),
        }
    }
    for (chord, layer) in chords.iter().zip(&mut layers) {
        let Some(seen) = shapes.get(chord.as_slice()) else {
            continue;
        };
        let most = seen.iter().map(|(_, count)| *count).max();
        if let Some((shape, _)) = seen.iter().find(|(_, count)| Some(*count) == most) {
            layer.retain(|candidate| candidate.placement == *shape);
        }
    }
    Ok(path(&layers))
}

/// The cheapest path through `layers`, none of them empty.
fn path(layers: &[Vec<Candidate>]) -> Vec<Placement> {
    // Per layer: (total cost, index of the best predecessor).
    let mut best: Vec<Vec<(f64, usize)>> = Vec::with_capacity(layers.len());
    for (index, candidates) in layers.iter().enumerate() {
        let scores = candidates
            .iter()
            .map(|candidate| {
                let (total, from) = match best.last() {
                    Some(totals) => layers[index - 1]
                        .iter()
                        .zip(totals)
                        .enumerate()
                        .map(|(at, (from, (total, _)))| (total + movement(from, candidate), at))
                        .fold((f64::INFINITY, 0), |a, b| if b.0 < a.0 { b } else { a }),
                    None => (0.0, 0),
                };
                (total + candidate.cost, from)
            })
            .collect();
        best.push(scores);
    }
    let Some(last) = best.last() else {
        return Vec::new();
    };
    let mut pick = last
        .iter()
        .enumerate()
        .fold((f64::INFINITY, 0), |a, (at, (total, _))| {
            if *total < a.0 {
                (*total, at)
            } else {
                a
            }
        })
        .1;
    let mut result = vec![Vec::new(); layers.len()];
    for index in (0..layers.len()).rev() {
        result[index] = layers[index][pick].placement.clone();
        pick = best[index][pick].1;
    }
    result
}

#[cfg(test)]
#[path = "fingering_test.rs"]
mod tests;
