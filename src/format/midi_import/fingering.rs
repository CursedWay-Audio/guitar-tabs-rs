//! String and fret for every note of a pitched part.
//!
//! Each chord (the notes struck together) gets every playable placement, one
//! note per string, and a minimum-cost path picks one placement per chord:
//! moving the hand costs the distance in frets, a higher position costs a
//! little, and a stretch beyond four frets costs a lot; beyond seven it is not
//! played at all. Open strings need no
//! hand position, so they are preferred where they fit.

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

/// One placement: a (string, fret) per chord note, in the chord's note order.
type Placement = Vec<(u32, i32)>;

#[derive(Debug)]
struct Candidate {
    placement: Placement,
    /// Lowest fretted fret: where the hand is. `None` when every note is open.
    position: Option<i32>,
    cost: f64,
}

fn candidate(placement: Placement) -> Candidate {
    let fretted = placement
        .iter()
        .map(|(_, fret)| *fret)
        .filter(|fret| *fret > 0);
    let low = fretted.clone().min();
    let span = low.map_or(0, |low| fretted.max().unwrap_or(low) - low);
    let cost = f64::from(low.unwrap_or(0)) * 0.3 + f64::from((span - 4).max(0)) * 10.0;
    Candidate {
        placement,
        position: low,
        cost,
    }
}

/// Every placement of `pitches` on `tuning`, one note per string.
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
    let mut candidates: Vec<Candidate> = out.into_iter().map(candidate).collect();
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
    // Per layer: (total cost, index of the best predecessor).
    let mut best: Vec<Vec<(f64, usize)>> = Vec::with_capacity(chords.len());
    for (index, chord) in chords.iter().enumerate() {
        let candidates = placements(chord, tuning);
        if candidates.is_empty() {
            return Err(index);
        }
        let scores = candidates
            .iter()
            .map(|candidate| match (layers.last(), best.last()) {
                (Some(previous), Some(totals)) => previous
                    .iter()
                    .zip(totals)
                    .enumerate()
                    .map(|(at, (from, (total, _)))| (total + movement(from, candidate), at))
                    .fold((f64::INFINITY, 0), |a, b| if b.0 < a.0 { b } else { a }),
                _ => (0.0, 0),
            })
            .zip(&candidates)
            .map(|((total, from), candidate)| (total + candidate.cost, from))
            .collect();
        layers.push(candidates);
        best.push(scores);
    }
    let Some(last) = best.last() else {
        return Ok(Vec::new());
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
    let mut result = vec![Vec::new(); chords.len()];
    for index in (0..chords.len()).rev() {
        result[index] = std::mem::take(&mut layers[index][pick].placement);
        pick = best[index][pick].1;
    }
    Ok(result)
}

#[cfg(test)]
#[path = "fingering_test.rs"]
mod tests;
