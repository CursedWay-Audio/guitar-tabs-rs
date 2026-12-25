//! The automations of a saved edit: the file's own, moved with their bars, with
//! only what the caller changed between its two renderings applied to them.

use std::collections::HashMap;
use std::mem::discriminant;

use crate::model::{Automation, AutomationValue, Document, Origin};

/// Whether two changes are of the same thing at the same bar.
fn same_place(a: &Automation, b: &Automation) -> bool {
    let kind = |value: &AutomationValue| match value {
        AutomationValue::Other { kind, .. } => Some(kind.clone()),
        _ => None,
    };
    a.bar == b.bar
        && a.track == b.track
        && discriminant(&a.value) == discriminant(&b.value)
        && kind(&a.value) == kind(&b.value)
}

/// `doc`'s automations under the bar numbers and track ids of `current`. One of
/// a bar or track `current` no longer has is left out.
fn relocated(doc: &Document, current: &Document) -> Vec<Automation> {
    let mut bars: HashMap<Origin, usize> = HashMap::new();
    for (i, master) in current.master_bars.iter().enumerate() {
        if let Some(origin) = master.origin {
            bars.entry(origin).or_insert(i);
        }
    }
    let track = |id: u32| {
        let origin = doc.tracks.iter().find(|t| t.id == id)?.origin;
        let same = current
            .tracks
            .iter()
            .find(|t| origin.is_some() && t.origin == origin);
        Some(same.map(|t| t.id))?
    };
    doc.automations()
        .into_iter()
        .filter_map(|mut a| {
            a.bar = match doc.master_bars.get(a.bar)?.origin {
                Some(origin) => *bars.get(&origin)?,
                None => a.bar,
            };
            if let Some(id) = a.track {
                a.track = Some(track(id)?);
            }
            (a.bar < current.master_bars.len()).then_some(a)
        })
        .collect()
}

/// Takes out of `list` the change at the place of `like`, preferably at the same
/// position in the bar.
fn take(list: &mut Vec<Automation>, like: &Automation) -> Option<Automation> {
    let at = list
        .iter()
        .position(|a| same_place(a, like) && a.position == like.position)
        .or_else(|| list.iter().position(|a| same_place(a, like)))?;
    Some(list.remove(at))
}

/// What the file should hold after the edit from `baseline` to `current`.
pub(super) fn moved(source: &Document, baseline: &Document, current: &Document) -> Vec<Automation> {
    let mut file = relocated(source, current);
    let mut new = current.automations();
    let mut old = relocated(baseline, current);
    old.retain(|was| match new.iter().position(|now| now == was) {
        Some(at) => {
            new.remove(at);
            false
        }
        None => true,
    });
    for was in old {
        let now = take(&mut new, &was);
        let held = take(&mut file, &was);
        let Some(mut now) = now else {
            continue;
        };
        if let Some(mut held) = held {
            // Only the fields the caller changed are its to say.
            if was.position != now.position {
                held.position = now.position;
            }
            if was.linear != now.linear {
                held.linear = now.linear;
            }
            if was.visible != now.visible {
                held.visible = now.visible;
            }
            if was.label != now.label {
                held.label.clone_from(&now.label);
            }
            if was.value != now.value {
                held.value = now.value;
            }
            now = held;
        }
        file.push(now);
    }
    for now in new {
        take(&mut file, &now);
        file.push(now);
    }
    file
}

/// The file's automations and `list`, both in the same order, on copies of the
/// file and of `doc` whose tracks have the ids they are saved with.
pub(super) fn on_file(
    file: &Document,
    doc: &Document,
    mut list: Vec<Automation>,
    ids: &[Option<u32>],
) -> (Document, Document) {
    let (mut was, mut now) = (file.clone(), doc.clone());
    for (track, id) in now.tracks.iter_mut().zip(ids) {
        track.id = id.unwrap_or(track.id);
    }
    for automation in &mut list {
        let at = doc
            .tracks
            .iter()
            .position(|t| Some(t.id) == automation.track);
        if let Some(track) = at.and_then(|at| now.tracks.get(at)) {
            automation.track = Some(track.id);
        }
    }
    was.set_moved_automations(file.automations());
    now.set_moved_automations(list);
    (was, now)
}

#[cfg(test)]
#[path = "edits_automations_test.rs"]
mod tests;
