//! What a project uses, and so the lowest conformance level a reader needs to play it in full
//! (`conformance.md` 3): what `tutti check` reports about a project.

use crate::model::{Curve, Document, Event};

/// A feature a project uses, with the level that first covers it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Feature {
    pub name: &'static str,
    pub level: u8,
}

const fn feature(name: &'static str, level: u8) -> Feature {
    Feature { name, level }
}

/// The features a document uses, each once, in level order.
pub fn features(doc: &Document) -> Vec<Feature> {
    let mut out: Vec<Feature> = Vec::new();
    let mut add = |f: Feature| {
        if !out.contains(&f) {
            out.push(f);
        }
    };
    if doc.tempo.len() > 1 {
        add(feature("tempo changes", 0));
    }
    if doc.meter.len() > 1 {
        add(feature("meter changes", 1));
    }
    if !doc.key.is_empty() {
        add(feature("key map", 1));
    }
    if !doc.markers.is_empty() {
        add(feature("markers", 1));
    }
    if !doc.scenes.is_empty() {
        add(feature("scenes", 2));
    }
    if !doc.extensions_required.is_empty() {
        add(feature("required extensions", 2));
    }
    if !doc.master.devices.is_empty() {
        add(feature("plugins", 1));
    }
    if !doc.master.automation.is_empty() {
        add(feature("automation", 1));
    }
    if doc
        .files
        .iter()
        .any(|f| crate::validate::device_file(&f.path).is_some())
    {
        add(feature("plugin files", 1));
    }
    for t in doc.all_tracks() {
        if !t.children.is_empty() {
            add(feature("folders", 0));
            let notes = t.patterns.iter().flat_map(|p| &p.events).any(|e| {
                matches!(e, Event::Note(n) if n.audio.is_none()) || matches!(e, Event::Chord(_))
            });
            if notes {
                add(feature("folder notes", 1));
            }
        }
        if t.zone.as_ref().is_some_and(|z| !z.is_default()) {
            add(feature("zones", 1));
        }
        if !t.channel.sends.is_empty() {
            add(feature("sends", 1));
        }
        if !t.devices.is_empty() {
            add(feature("plugins", 1));
        }
        if !t.renders.is_empty() || t.patterns.iter().any(|p| !p.renders.is_empty()) {
            add(feature("renders", 1));
        }
        if !t.slots.is_empty() {
            add(feature("scenes", 2));
        }
        if t.parts
            .iter()
            .any(|part| part.fade_in.is_some() || part.fade_out.is_some())
        {
            add(feature("part fades", 0));
        }
        for p in &t.patterns {
            if p.automation {
                add(feature("automation", 1));
            }
            for e in &p.events {
                match e {
                    Event::Note(n) => {
                        add(feature("notes", 0));
                        if n.expressions.is_some() {
                            add(feature("expressions", 1));
                        }
                        if !n.modulations.is_empty() {
                            add(feature("note modulations", 1));
                        }
                        if let Some(a) = &n.audio {
                            add(feature("audio", 0));
                            if a.map.len() > 1 {
                                add(feature("warps", 1));
                            }
                            if a.speed != 1.0 {
                                add(feature("audio speed", 1));
                            }
                        }
                    }
                    Event::Chord(_) => add(feature("chords", 0)),
                    Event::Param(pe) => {
                        add(feature("parameter events", 1));
                        // A target of its own or a curve is automation (spec 6.8).
                        if pe.target.is_some() || pe.curve != Curve::Hold {
                            add(feature("automation", 1));
                        }
                    }
                    Event::Unknown(_) => add(feature("unknown event types", 0)),
                }
            }
        }
    }
    out.sort();
    out
}

/// The lowest level a reader needs to play the document in full.
pub fn level_needed(doc: &Document) -> u8 {
    features(doc).iter().map(|f| f.level).max().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::read;

    fn with_folder(events: &str) -> Document {
        let doc = format!(
            r#"{{"format": "tutti", "version": "1.0", "generator": {{"name": "t"}}, "ppq": 960,
            "tempo": [{{"at": 0, "bpm": 120}}], "meter": [{{"at": 0, "numerator": 4, "denominator": 4}}],
            "tracks": [{{"id": "f", "children": [{{"id": "t"}}],
              "patterns": [{{"id": "p", "length": 960, "events": [{events}]}}]}}]}}"#
        );
        read(doc.as_bytes()).unwrap()
    }

    #[test]
    fn a_folders_notes_need_level_1() {
        let note =
            r#"{"type": "note", "id": "n", "at": 0, "length": 480, "pitch": 60, "velocity": 0.8}"#;
        assert_eq!(level_needed(&with_folder(note)), 1);
        assert!(features(&with_folder(note)).contains(&feature("folder notes", 1)));
        let zoned = read(
            r#"{"format": "tutti", "version": "1.0", "generator": {"name": "x"}, "ppq": 960,
            "tempo": [{"at": 0, "bpm": 120}], "meter": [{"at": 0, "numerator": 4, "denominator": 4}],
            "tracks": [{"id": "f", "children": [{"id": "m", "zone": {"keys": [36, 36]}}]}]}"#
                .as_bytes(),
        )
        .unwrap();
        assert!(features(&zoned).contains(&feature("zones", 1)));
        assert_eq!(
            level_needed(&with_folder("")),
            0,
            "a folder alone is Level 0"
        );
    }
}
