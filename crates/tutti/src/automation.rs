//! Automation, worked out from the document alone (spec 6.8): a target as it resolves on its
//! track, what a pattern's `param` events give a target at a pattern tick, the span a part sets it
//! over, the value a track's parts give it at a tick, and where two parts would set one target at
//! once. A conformance fixture's expected values are made with it. The master's automation is
//! `Master::gain_at` (spec 6.3).

use std::collections::BTreeSet;

use crate::id::Id;
use crate::model::{Curve, Event, ParamEvent, Part, Pattern, Target, Ticks, Track};
use crate::play::spans;

/// A target as it resolves on its track (spec 6.8): a promoted name and the device parameter it
/// names are one target.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Resolved {
    /// A device's parameter, by the device's id and the parameter's.
    Device { device: Id, param: String },
    /// The channel's `gain`, `pan` or `mute`.
    Channel(String),
    /// A send's gain, by the track it goes to.
    Send(Id),
    /// A promoted name the track doesn't have: dangling, setting nothing.
    Name(String),
}

/// What a target is; `None` when it holds no one form (spec 6.8).
pub fn resolve(target: &Target) -> Option<Resolved> {
    match (&target.device, &target.param, &target.channel) {
        (Some(device), Some(param), None) => Some(Resolved::Device {
            device: device.clone(),
            param: param.clone(),
        }),
        (None, None, Some(channel)) if channel == "send" => target.to.clone().map(Resolved::Send),
        (None, None, Some(channel)) if target.to.is_none() => {
            Some(Resolved::Channel(channel.clone()))
        }
        _ => None,
    }
}

/// What a promoted name on `track` resolves to: the device parameter it names, or itself,
/// dangling (spec 6.8).
pub fn resolve_name(track: &Track, name: &str) -> Resolved {
    match track.parameters.iter().find(|p| p.name == name) {
        Some(promoted) => Resolved::Device {
            device: promoted.device.clone(),
            param: promoted.param.clone(),
        },
        None => Resolved::Name(name.to_owned()),
    }
}

/// What a `param` event on `track` sets (spec 6.7, 6.8): its promoted parameter or its target;
/// `None` when it holds neither, or not one form.
pub fn sets(track: &Track, event: &ParamEvent) -> Option<Resolved> {
    match (&event.param, &event.target) {
        (Some(name), None) => Some(resolve_name(track, name)),
        (None, Some(target)) => resolve(target),
        _ => None,
    }
}

/// One event of a target, as automation reads it: its tick, its value and whether it runs
/// linearly to the next (`curve` as a reader plays it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Change {
    pub at: Ticks,
    pub value: f64,
    pub linear: bool,
}

/// A pattern's events of a target on `track`, in tick order; of two at one tick, the later by id
/// last.
pub fn changes(pattern: &Pattern, track: &Track, target: &Resolved) -> Vec<Change> {
    let mut out: Vec<(Ticks, &Id, Change)> = pattern
        .events
        .iter()
        .filter_map(|event| match event {
            Event::Param(p) if sets(track, p).as_ref() == Some(target) => Some((
                p.at,
                &p.id,
                Change {
                    at: p.at,
                    value: p.value,
                    linear: p.curve.effective() == Curve::Linear,
                },
            )),
            _ => None,
        })
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(b.1)));
    out.into_iter().map(|(_, _, change)| change).collect()
}

/// A pattern's automation at a pattern tick (spec 6.8): at a change's tick its value; after a
/// `hold` change its value; after a `linear` one the straight line in ticks to the next change's
/// value, or its value when none follows. `None` before the first change.
pub fn pattern_value(changes: &[Change], tick: f64) -> Option<f64> {
    let after = changes.partition_point(|c| c.at as f64 <= tick);
    let change = changes.get(after.checked_sub(1)?)?;
    Some(run_to(change, changes.get(after), tick))
}

/// What a pattern's automation gives just before `tick`: the value running into it, from the last
/// change before it.
fn value_into(changes: &[Change], tick: f64) -> Option<f64> {
    let after = changes.partition_point(|c| (c.at as f64) < tick);
    let change = changes.get(after.checked_sub(1)?)?;
    Some(run_to(change, changes.get(after), tick))
}

fn run_to(change: &Change, next: Option<&Change>, tick: f64) -> f64 {
    match next {
        Some(next) if change.linear && next.at > change.at => {
            let along = (tick - change.at as f64) / (next.at - change.at) as f64;
            change.value + (next.value - change.value) * along.clamp(0.0, 1.0)
        }
        _ => change.value,
    }
}

/// A part's span of a target (spec 6.8): from the first of the target's changes it plays to the
/// part's end, in track ticks. `None` when it plays none, or is muted: a muted part sets nothing.
pub fn span(part: &Part, changes: &[Change]) -> Option<(Ticks, Ticks)> {
    if part.mute || part.length <= 0 {
        return None;
    }
    spans(part).into_iter().find_map(|(from, to, at)| {
        changes.iter().find(|c| c.at >= from && c.at < to).map(|c| {
            (
                at.saturating_add(c.at - from),
                part.at.saturating_add(part.length),
            )
        })
    })
}

/// The value a part gives a target at a track tick (spec 6.8): the pattern's automation at the
/// pattern tick the part plays there, inside its span; across a loop's repetitions, before a
/// repetition's first change, the value the one before ran into at its end. `None` outside the
/// span.
pub fn part_value(part: &Part, changes: &[Change], tick: f64) -> Option<f64> {
    let (start, end) = span(part, changes)?;
    if tick < start as f64 || tick >= end as f64 {
        return None;
    }
    let played = spans(part);
    let index = played.iter().position(|&(from, to, at)| {
        tick >= at as f64 && tick < at.saturating_add(to - from) as f64
    })?;
    let (from, to, at) = played[index];
    let pattern_tick = from as f64 + (tick - at as f64);
    let first_here = changes.iter().find(|c| c.at >= from && c.at < to);
    if index > 0 && first_here.is_none_or(|c| pattern_tick < c.at as f64) {
        // Before this repetition's first change: where the one before left it.
        return held_from(&played[..index], changes);
    }
    pattern_value(changes, pattern_tick)
}

/// What the last of `played` ran into at its end, or, if it plays no change, the one before it.
fn held_from(played: &[(Ticks, Ticks, Ticks)], changes: &[Change]) -> Option<f64> {
    let (&(from, to, _), before) = played.split_last()?;
    if changes.iter().any(|c| c.at >= from && c.at < to) {
        value_into(changes, to as f64)
    } else {
        held_from(before, changes)
    }
}

/// The value a track's parts give a target at a track tick (spec 6.8): the part whose span holds
/// the tick, the later-starting of two (of two starting together, the one whose id sorts later).
/// `None` where no part's span holds it: there the target has its own value.
pub fn value_at(track: &Track, resolved: &Resolved, tick: f64) -> Option<f64> {
    let mut playing: Option<(Ticks, &Id, f64)> = None;
    for part in &track.parts {
        let Some(pattern) = track.patterns.iter().find(|p| p.id == part.pattern) else {
            continue;
        };
        let changes = changes(pattern, track, resolved);
        let Some(value) = part_value(part, &changes, tick) else {
            continue;
        };
        if playing.is_none_or(|(at, id, _)| (part.at, &part.id) > (at, id)) {
            playing = Some((part.at, &part.id, value));
        }
    }
    playing.map(|(_, _, value)| value)
}

/// Two parts of one track setting one target at once (spec 6.8), which a writer MUST NOT leave.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Overlap {
    pub target: Resolved,
    /// The part whose span starts first, and the other; the later-starting part plays.
    pub first: Id,
    pub second: Id,
}

/// Every pair of a track's parts whose spans of one target overlap, by target, then by where the
/// first starts.
pub fn overlaps(track: &Track) -> Vec<Overlap> {
    let targets: BTreeSet<Resolved> = track
        .patterns
        .iter()
        .flat_map(|pattern| pattern.events.iter())
        .filter_map(|event| match event {
            Event::Param(p) => sets(track, p),
            _ => None,
        })
        .collect();
    let mut out = Vec::new();
    for target in targets {
        let mut spans: Vec<(Ticks, Ticks, &Id)> = track
            .parts
            .iter()
            .filter_map(|part| {
                let pattern = track.patterns.iter().find(|p| p.id == part.pattern)?;
                let (start, end) = span(part, &changes(pattern, track, &target))?;
                Some((start, end, &part.id))
            })
            .collect();
        spans.sort();
        for (i, a) in spans.iter().enumerate() {
            for b in &spans[i + 1..] {
                if b.0 < a.1 {
                    out.push(Overlap {
                        target: target.clone(),
                        first: a.2.clone(),
                        second: b.2.clone(),
                    });
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{LoopRange, ParamEvent, Promoted};

    fn id(s: &str) -> Id {
        Id::from(s)
    }

    fn gain() -> Resolved {
        Resolved::Channel("gain".into())
    }

    fn change(id_: &str, at: Ticks, value: f64, curve: Curve) -> Event {
        let mut e = ParamEvent::of(id(id_), at, Target::channel("gain"), value);
        e.curve = curve;
        Event::Param(e)
    }

    /// The spec's worked example (6.8): a pattern 3840 long, gain held at 1 from 960, 0.5 at 1920
    /// running linearly to 0.25 at 2880.
    fn worked() -> Track {
        let mut track = Track::new(id("t"), "T");
        let mut pattern = Pattern::new(id("p"), 3840);
        pattern.events = vec![
            change("e1", 960, 1.0, Curve::Hold),
            change("e2", 1920, 0.5, Curve::Linear),
            change("e3", 2880, 0.25, Curve::Hold),
        ];
        track.patterns.push(pattern);
        track.parts.push(Part::new(id("a"), id("p"), 7680, 3840));
        track
    }

    #[test]
    fn a_part_sets_its_target_from_its_first_change_to_its_end() {
        let track = worked();
        let gain = |tick| value_at(&track, &gain(), tick);
        assert_eq!(gain(8639.0), None, "before the span: the channel's own");
        assert_eq!(gain(8640.0), Some(1.0));
        assert_eq!(gain(9599.0), Some(1.0));
        assert_eq!(gain(9600.0), Some(0.5));
        assert_eq!(gain(10080.0), Some(0.375));
        assert_eq!(gain(10560.0), Some(0.25));
        assert_eq!(gain(11519.0), Some(0.25));
        assert_eq!(
            gain(11520.0),
            None,
            "from the part's end, the channel's own"
        );
    }

    #[test]
    fn a_looped_part_holds_across_its_seam_until_the_next_first_change() {
        let mut track = worked();
        track.parts[0].length = 7680;
        track.parts[0].r#loop = Some(LoopRange::new(0, 3840));
        let gain = |tick| value_at(&track, &gain(), tick);
        assert_eq!(gain(10560.0), Some(0.25));
        assert_eq!(gain(12479.0), Some(0.25), "the seam held");
        assert_eq!(
            gain(12480.0),
            Some(1.0),
            "the second repetition's first change"
        );
        assert_eq!(gain(15359.0), Some(0.25));
        assert_eq!(gain(15360.0), None);
    }

    #[test]
    fn a_linear_change_ramps_to_one_at_the_parts_end_and_a_last_linear_one_holds() {
        let mut track = Track::new(id("t"), "T");
        let mut pattern = Pattern::new(id("p"), 960);
        pattern.events = vec![
            change("e1", 0, 1.0, Curve::Linear),
            change("e2", 960, 0.0, Curve::Linear),
        ];
        track.patterns.push(pattern);
        track.parts.push(Part::new(id("a"), id("p"), 0, 960));
        let gain = |tick| value_at(&track, &gain(), tick);
        assert_eq!(
            gain(480.0),
            Some(0.5),
            "the ramp reaches 0 at the part's end"
        );
        assert_eq!(gain(960.0), None);
        // A last linear change, nothing after it: it holds.
        let mut changes = changes(
            &track.patterns[0],
            &track,
            &Resolved::Channel("gain".into()),
        );
        changes.truncate(1);
        assert_eq!(pattern_value(&changes, 700.0), Some(1.0));
    }

    #[test]
    fn a_part_from_inside_its_pattern_counts_only_what_it_plays() {
        let mut track = worked();
        track.parts[0].offset = 1920;
        track.parts[0].length = 1920;
        let gain = |tick| value_at(&track, &gain(), tick);
        assert_eq!(
            gain(7680.0),
            Some(0.5),
            "its first change is the one at 1920"
        );
        assert_eq!(gain(8160.0), Some(0.375));
    }

    #[test]
    fn a_muted_part_sets_nothing_and_two_at_once_play_the_later_and_are_overlaps() {
        let mut track = worked();
        track.parts[0].mute = true;
        assert_eq!(value_at(&track, &gain(), 9000.0), None);
        track.parts[0].mute = false;
        // A second part of the same pattern, starting a bar later, overlapping the first.
        track.parts.push(Part::new(id("b"), id("p"), 8640, 3840));
        assert_eq!(
            value_at(&track, &gain(), 9600.0),
            Some(1.0),
            "the later-starting part, its first change at 9600"
        );
        assert_eq!(
            overlaps(&track),
            vec![Overlap {
                target: Resolved::Channel("gain".into()),
                first: id("a"),
                second: id("b"),
            }]
        );
    }

    /// A document that breaks the rules is walked too, by `validate`, before it's refused: a part
    /// past the format's range saturates rather than overflowing.
    #[test]
    fn a_part_past_the_range_is_walked_without_overflowing() {
        let mut track = worked();
        track.parts[0].at = i64::MAX - 10;
        track
            .parts
            .push(Part::new(id("b"), id("p"), i64::MAX - 5, i64::MAX));
        let _ = overlaps(&track);
        assert_eq!(value_at(&track, &gain(), 0.0), None);
    }

    #[test]
    fn a_promoted_name_and_its_device_parameter_are_one_target() {
        let mut track = worked();
        track
            .parameters
            .push(Promoted::new("cutoff", id("synth"), "7"));
        let direct = Target::device(id("synth"), "7");
        assert_eq!(Some(resolve_name(&track, "cutoff")), resolve(&direct));
        assert_eq!(resolve_name(&track, "gone"), Resolved::Name("gone".into()));
        assert_eq!(resolve(&Target::default()), None, "no one form");
        let both = ParamEvent {
            target: Some(direct),
            ..ParamEvent::named(id("e"), 0, "cutoff", 1.0)
        };
        assert_eq!(sets(&track, &both), None, "a param and a target");
    }
}
