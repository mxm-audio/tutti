//! What the schema cannot say (spec 5.1, 6, 7, 9): ids unique and well-formed, references
//! resolving, routing acyclic, every number within its bounds, every point list strictly
//! increasing, every file reference in its form. An error makes the document invalid; a warning
//! is reported and the document still opens (a dangling reference, an unknown name).

use std::collections::{HashMap, HashSet};
use std::fmt;

use crate::automation;
use crate::id;
use crate::id::Id;
use crate::model::*;
use crate::time::TICK_MAX;

/// How bad an issue is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    /// The document is invalid (spec 9).
    Error,
    /// Reported; the document opens.
    Warning,
}

/// One finding, at a JSON pointer into the document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issue {
    pub severity: Severity,
    pub pointer: String,
    pub message: String,
}

impl fmt::Display for Issue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let kind = match self.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        };
        write!(f, "{kind} {}: {}", self.pointer, self.message)
    }
}

/// Every finding of a validation.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub issues: Vec<Issue>,
}

impl Report {
    pub fn is_valid(&self) -> bool {
        self.issues.iter().all(|i| i.severity != Severity::Error)
    }

    pub fn errors(&self) -> impl Iterator<Item = &Issue> {
        self.issues.iter().filter(|i| i.severity == Severity::Error)
    }

    pub fn warnings(&self) -> impl Iterator<Item = &Issue> {
        self.issues
            .iter()
            .filter(|i| i.severity == Severity::Warning)
    }

    fn error(&mut self, pointer: &str, message: impl Into<String>) {
        self.issues.push(Issue {
            severity: Severity::Error,
            pointer: pointer.to_owned(),
            message: message.into(),
        });
    }

    fn warn(&mut self, pointer: &str, message: impl Into<String>) {
        self.issues.push(Issue {
            severity: Severity::Warning,
            pointer: pointer.to_owned(),
            message: message.into(),
        });
    }
}

/// The bounds the spec states (5.2, 5.3, 5.5, 6.2, 6.7).
pub const PPQ_MAX: u32 = 1 << 20;
pub const BPM_MAX: f64 = 1000.0;
pub const GAIN_MAX: f64 = 1000.0;
/// An audio piece's `speed` (spec 5.5), from a sixteenth to sixteen times: four octaves each way.
pub const SPEED_MIN: f64 = 1.0 / 16.0;
pub const SPEED_MAX: f64 = 16.0;
pub const NUMERATOR_MAX: u32 = 99;
pub const DENOMINATOR_MAX: u32 = 128;
pub const SAMPLE_RATE_MAX: u32 = 1 << 24;
pub const CHANNELS_MAX: u32 = 256;

/// The plugin id schemes (spec 7.2).
pub const PLUGIN_SCHEMES: &[&str] = &["clap:", "vst3:", "au:", "lv2:", "vst2:", "builtin:"];
/// The state kinds (spec 7.4).
pub const STATE_KINDS: &[&str] = &["clap", "vstpreset", "fxp", "aupreset", "lv2"];
/// The scale names (spec 5.4).
pub const SCALES: &[&str] = &[
    "major",
    "minor",
    "harmonic_minor",
    "melodic_minor",
    "dorian",
    "phrygian",
    "lydian",
    "mixolydian",
    "locrian",
    "major_pentatonic",
    "minor_pentatonic",
    "blues",
    "chromatic",
];
/// The chord qualities (spec 6.7).
pub const QUALITIES: &[&str] = &[
    "maj", "min", "dim", "aug", "maj7", "min7", "7", "min7b5", "dim7", "sus2", "sus4", "6", "min6",
    "9", "maj9", "min9", "add9", "11", "13", "5",
];
/// The parameter units (spec 7.3).
pub const UNITS: &[&str] = &[
    "linear",
    "normalized",
    "percent",
    "decibel",
    "hertz",
    "semitones",
    "seconds",
    "beats",
    "bpm",
    "bool",
    "enum",
    "other",
];

/// Whether `name` is a file name a writer may give (spec 2.1): `^[A-Za-z0-9_-]{1,120}\.[A-Za-z0-9]{1,8}$`.
pub fn is_file_name(name: &str) -> bool {
    let Some((stem, ext)) = name.rsplit_once('.') else {
        return false;
    };
    (1..=120).contains(&stem.len())
        && stem
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        && (1..=8).contains(&ext.len())
        && ext.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// A device's own file in the index, `plugins/files/<device id>/<path>` (spec 7.8): the device's
/// id and the path inside its folder.
pub fn device_file(path: &str) -> Option<(&str, &str)> {
    let rest = path.strip_prefix("plugins/files/")?;
    let (device, relative) = rest.split_once('/')?;
    (crate::id::check(device).is_ok() && !relative.is_empty()).then_some((device, relative))
}

/// Checks the path of a device's own file inside its folder (spec 7.8): safety is required
/// (a relative path of plain parts, as `zip::check_entry_name` says; the reason when not),
/// portability advised (every part in the file-name characters: `Ok(true)`, else `Ok(false)`).
pub fn check_device_file_path(relative: &str) -> Result<bool, String> {
    crate::zip::check_entry_name(relative)?;
    if relative.ends_with('/') {
        return Err("a folder, not a file".to_owned());
    }
    let portable = relative.split('/').all(|part| {
        let (stem, extension) = part.rsplit_once('.').unwrap_or((part, ""));
        !stem.is_empty()
            && stem
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            && extension.bytes().all(|b| b.is_ascii_alphanumeric())
    });
    Ok(portable)
}

/// Whether `reference` is `<folder>/<file name>` for one of the folders a reader reads (spec 2.2).
pub fn is_reference(reference: &str, folder: &str) -> bool {
    reference
        .strip_prefix(folder)
        .and_then(|r| r.strip_prefix('/'))
        .is_some_and(is_file_name)
}

/// 64 lower-case hexadecimal digits.
pub fn is_sha256(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// A reverse-DNS namespace (spec 8.1): `^[a-z0-9]+(\.[a-z0-9-]+)+$`.
pub fn is_namespace(text: &str) -> bool {
    let mut parts = text.split('.');
    let first = parts.next().unwrap_or("");
    let rest: Vec<&str> = parts.collect();
    !first.is_empty()
        && first
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        && !rest.is_empty()
        && rest.iter().all(|p| {
            !p.is_empty()
                && p.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
}

struct Ids<'a> {
    seen: HashMap<&'a str, String>,
    tracks: HashSet<&'a str>,
    scenes: HashSet<&'a str>,
}

/// Validates a document (spec 9). The document is taken as read: `read` has already refused
/// what a parser refuses.
pub fn validate(doc: &Document) -> Report {
    let mut r = Report::default();
    let mut ids = Ids {
        seen: HashMap::new(),
        tracks: HashSet::new(),
        scenes: HashSet::new(),
    };

    // Pass 1: every id, so references can be checked in pass 2.
    for (i, m) in doc.markers.iter().enumerate() {
        take_id(&mut r, &mut ids, &m.id, &format!("/markers/{i}/id"));
    }
    for (i, s) in doc.scenes.iter().enumerate() {
        take_id(&mut r, &mut ids, &s.id, &format!("/scenes/{i}/id"));
        ids.scenes.insert(s.id.as_str());
    }
    for (i, d) in doc.master.devices.iter().enumerate() {
        take_id(&mut r, &mut ids, &d.id, &format!("/master/devices/{i}/id"));
    }
    for (i, t) in doc.tracks.iter().enumerate() {
        collect_track_ids(&mut r, &mut ids, t, &format!("/tracks/{i}"));
    }

    // The manifest.
    if doc.format != crate::FORMAT {
        r.error(
            "/format",
            format!("the format is {:?}, not \"tutti\"", doc.format),
        );
    }
    match version_parts(&doc.version) {
        Some(_) => {}
        None => r.error("/version", "not major.minor"),
    }
    if let Some(min) = &doc.min_version {
        match (version_parts(min), version_parts(&doc.version)) {
            (Some((a, _)), Some((b, _))) if a == b => {}
            (Some(_), Some(_)) => r.error("/min_version", "a different major than the version"),
            _ => r.error("/min_version", "not major.minor"),
        }
    }
    if doc.generator.name.is_empty() {
        r.error("/generator/name", "empty");
    }
    for (i, ns) in doc.extensions_used.iter().enumerate() {
        if !is_namespace(ns) {
            r.error(
                &format!("/extensions_used/{i}"),
                "not a reverse-DNS namespace",
            );
        }
    }
    for (i, ns) in doc.extensions_required.iter().enumerate() {
        if !doc.extensions_used.contains(ns) {
            r.warn(
                &format!("/extensions_required/{i}"),
                "required but not listed as used",
            );
        }
    }
    let device_ids: HashSet<&str> = doc
        .master
        .devices
        .iter()
        .chain(doc.all_tracks().into_iter().flat_map(|t| t.devices.iter()))
        .map(|d| d.id.as_str())
        .collect();
    let mut paths = HashSet::new();
    for (i, f) in doc.files.iter().enumerate() {
        let p = format!("/files/{i}");
        let plain = ["audio", "plugins/states", "renders"]
            .iter()
            .any(|folder| is_reference(&f.path, folder));
        if !plain {
            match device_file(&f.path) {
                Some((device, relative)) => match check_device_file_path(relative) {
                    Err(reason) => r.error(&format!("{p}/path"), &reason),
                    Ok(portable) => {
                        if !portable {
                            r.warn(
                                &format!("{p}/path"),
                                "a part outside the file-name characters: may not travel to \
                                 every file system",
                            );
                        }
                        if !device_ids.contains(device) {
                            r.warn(&format!("{p}/path"), "no device with this id: stale");
                        }
                    }
                },
                None => r.error(
                    &format!("{p}/path"),
                    "not a reference into audio/, plugins/states/, renders/ or a device's \
                     plugins/files/<id>/",
                ),
            }
        }
        if !is_sha256(&f.sha256) {
            r.error(
                &format!("{p}/sha256"),
                "not 64 lower-case hexadecimal digits",
            );
        }
        if !paths.insert(f.path.as_str()) {
            r.error(&format!("{p}/path"), "listed twice");
        }
    }
    // Plugin documents (7.9): one per api and factory, each its plugins, each plugin in one, and
    // its archive.
    let mut documents = HashSet::new();
    let mut listed = HashSet::new();
    for (i, d) in doc.plugin_documents.iter().enumerate() {
        let p = format!("/plugin_documents/{i}");
        if d.api != crate::ARA_API {
            r.warn(
                &format!("{p}/api"),
                format!(
                    "{:?} is not an API this version knows; kept, covering nothing",
                    d.api
                ),
            );
        }
        if d.factory.is_empty() {
            r.error(&format!("{p}/factory"), "empty");
        }
        if !documents.insert((d.api.as_str(), d.factory.as_str())) {
            r.error(&format!("{p}/factory"), "listed twice");
        }
        if d.plugins.is_empty() {
            r.error(&format!("{p}/plugins"), "empty: at least one plugin");
        }
        let mut plugins = HashSet::new();
        for (j, plugin) in d.plugins.iter().enumerate() {
            check_plugin_id(&mut r, &format!("{p}/plugins/{j}"), plugin);
            if !plugins.insert(plugin.as_str()) {
                r.error(&format!("{p}/plugins/{j}"), "listed twice");
            } else if !listed.insert((d.api.as_str(), plugin.as_str())) {
                r.error(
                    &format!("{p}/plugins/{j}"),
                    "listed by another plugin document too",
                );
            }
        }
        if d.archive.is_empty() {
            r.error(&format!("{p}/archive"), "empty");
        }
        if !is_sha256(&d.state.sha256) {
            r.error(
                &format!("{p}/state/sha256"),
                "not 64 lower-case hexadecimal digits",
            );
        }
        if d.api == crate::ARA_API && d.state.kind != crate::ARA_STATE_KIND {
            r.error(
                &format!("{p}/state/kind"),
                format!("an ARA archive is of kind {:?}", crate::ARA_STATE_KIND),
            );
        } else if !is_file_name(&format!("{}.{}", d.state.sha256, d.state.kind)) {
            r.error(&format!("{p}/state"), "does not name a file");
        }
        check_extensions(&mut r, &p, &d.extensions, doc);
    }
    let mut dep_ids = HashSet::new();
    for (i, d) in doc.dependencies.iter().enumerate() {
        let p = format!("/dependencies/{i}");
        if !has_scheme(&d.id) {
            r.warn(&format!("{p}/id"), "no known plugin id scheme");
        }
        if d.kind != "plugin" {
            r.warn(
                &format!("{p}/kind"),
                format!("{:?} is not a kind this version knows", d.kind),
            );
        }
        if !dep_ids.insert(d.id.as_str()) {
            r.error(&format!("{p}/id"), "listed twice");
        }
    }

    // Time.
    if doc.ppq == 0 || doc.ppq > PPQ_MAX {
        r.error("/ppq", format!("not within 1 and {PPQ_MAX}"));
    }
    if doc.tempo.is_empty() {
        r.error("/tempo", "empty: a point at tick 0 is required");
    } else if doc.tempo[0].at != 0 {
        r.error("/tempo/0/at", "the first tempo point is not at tick 0");
    }
    check_increasing(&mut r, "/tempo", doc.tempo.iter().map(|p| p.at));
    for (i, p) in doc.tempo.iter().enumerate() {
        check_bpm(&mut r, &format!("/tempo/{i}/bpm"), p.bpm);
        check_tick(&mut r, &format!("/tempo/{i}/at"), p.at);
        if let Curve::Other(name) = &p.curve {
            r.warn(
                &format!("/tempo/{i}/curve"),
                format!("{name:?} is not a curve this version knows; played as linear"),
            );
        }
    }
    if doc.meter.is_empty() {
        r.error("/meter", "empty: a point at tick 0 is required");
    } else if doc.meter[0].at != 0 {
        r.error("/meter/0/at", "the first meter point is not at tick 0");
    }
    check_increasing(&mut r, "/meter", doc.meter.iter().map(|p| p.at));
    for (i, p) in doc.meter.iter().enumerate() {
        check_tick(&mut r, &format!("/meter/{i}/at"), p.at);
        if p.numerator == 0 || p.numerator > NUMERATOR_MAX {
            r.error(
                &format!("/meter/{i}/numerator"),
                format!("not within 1 and {NUMERATOR_MAX}"),
            );
        }
        if p.denominator == 0 || p.denominator > DENOMINATOR_MAX || !p.denominator.is_power_of_two()
        {
            r.error(
                &format!("/meter/{i}/denominator"),
                format!("not a power of two within 1 and {DENOMINATOR_MAX}"),
            );
        }
    }
    check_increasing(&mut r, "/key", doc.key.iter().map(|p| p.at));
    for (i, p) in doc.key.iter().enumerate() {
        check_tick(&mut r, &format!("/key/{i}/at"), p.at);
        check_key(&mut r, &format!("/key/{i}"), p.tonic, &p.scale);
    }
    for (i, m) in doc.markers.iter().enumerate() {
        let p = format!("/markers/{i}");
        check_tick(&mut r, &format!("{p}/at"), m.at);
        match m.kind.as_str() {
            "marker" => {}
            "section" => match m.length {
                Some(len) if len > 0 => check_tick(&mut r, &format!("{p}/length"), len),
                _ => r.error(&format!("{p}/length"), "a section needs a length above 0"),
            },
            other => r.warn(
                &format!("{p}/kind"),
                format!("{other:?} is not a kind this version knows; read as a marker"),
            ),
        }
        check_extensions(&mut r, &p, &m.extensions, doc);
    }
    if let Some(range) = &doc.range {
        check_tick(&mut r, "/range/start", range.start);
        check_tick(&mut r, "/range/end", range.end);
        if range.start >= range.end {
            r.error("/range", "start is not before end");
        }
    }

    // The master and the tracks.
    check_gain(&mut r, "/master/gain", doc.master.gain);
    check_pan(&mut r, "/master/pan", doc.master.pan);
    check_points(
        &mut r,
        "/master/automation",
        &doc.master.automation,
        (0.0, GAIN_MAX),
    );
    for (i, d) in doc.master.devices.iter().enumerate() {
        check_device(&mut r, &format!("/master/devices/{i}"), d, doc);
    }
    check_extensions(&mut r, "/master", &doc.master.extensions, doc);
    let mut edges: Vec<(String, String)> = Vec::new();
    for (i, t) in doc.tracks.iter().enumerate() {
        check_track(
            &mut r,
            &format!("/tracks/{i}"),
            t,
            None,
            doc,
            &ids,
            &mut edges,
        );
    }
    if let Some(cycle) = find_cycle(&edges) {
        r.error(
            "/tracks",
            format!("routing is not acyclic: {}", cycle.join(" -> ")),
        );
    }
    check_render_files(&mut r, doc);
    for (i, s) in doc.scenes.iter().enumerate() {
        check_extensions(&mut r, &format!("/scenes/{i}"), &s.extensions, doc);
    }
    check_extensions(&mut r, "", &doc.extensions, doc);
    r
}

fn take_id<'a>(r: &mut Report, ids: &mut Ids<'a>, id: &'a Id, pointer: &str) {
    if let Err(e) = id::check(id.as_str()) {
        r.error(pointer, e.to_string());
    }
    if id.as_str() == "master" {
        r.error(pointer, "\"master\" is reserved for the master channel");
    }
    if let Some(first) = ids.seen.insert(id.as_str(), pointer.to_owned()) {
        r.error(
            pointer,
            format!("the id {:?} is also at {first}", id.as_str()),
        );
    }
}

fn collect_track_ids<'a>(r: &mut Report, ids: &mut Ids<'a>, t: &'a Track, p: &str) {
    take_id(r, ids, &t.id, &format!("{p}/id"));
    ids.tracks.insert(t.id.as_str());
    for (i, d) in t.devices.iter().enumerate() {
        take_id(r, ids, &d.id, &format!("{p}/devices/{i}/id"));
    }
    for (i, pat) in t.patterns.iter().enumerate() {
        take_id(r, ids, &pat.id, &format!("{p}/patterns/{i}/id"));
        for (j, e) in pat.events.iter().enumerate() {
            let ep = format!("{p}/patterns/{i}/events/{j}/id");
            match e {
                Event::Note(n) => take_id(r, ids, &n.id, &ep),
                Event::Chord(c) => take_id(r, ids, &c.id, &ep),
                Event::Param(pe) => take_id(r, ids, &pe.id, &ep),
                Event::Unknown(_) => {
                    if e.id().is_empty() {
                        r.error(&ep, "an event needs an id");
                    } else {
                        // An unknown event's id is checked for form and uniqueness like any other.
                        if let Err(err) = id::check(e.id()) {
                            r.error(&ep, err.to_string());
                        }
                        if let Some(first) = ids.seen.insert(e.id(), ep.clone()) {
                            r.error(&ep, format!("the id {:?} is also at {first}", e.id()));
                        }
                    }
                }
            }
        }
    }
    for (i, part) in t.parts.iter().enumerate() {
        take_id(r, ids, &part.id, &format!("{p}/parts/{i}/id"));
    }
    for (i, child) in t.children.iter().enumerate() {
        collect_track_ids(r, ids, child, &format!("{p}/children/{i}"));
    }
}

#[allow(clippy::too_many_arguments)]
fn check_track(
    r: &mut Report,
    p: &str,
    t: &Track,
    parent: Option<&str>,
    doc: &Document,
    ids: &Ids<'_>,
    edges: &mut Vec<(String, String)>,
) {
    if let Some(c) = &t.color {
        let ok = c.len() == 7
            && c.starts_with('#')
            && c[1..]
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
        if !ok {
            r.warn(&format!("{p}/color"), "not #rrggbb in lower case");
        }
    }
    // The channel.
    let ch = &t.channel;
    check_gain(r, &format!("{p}/channel/gain"), ch.gain);
    check_pan(r, &format!("{p}/channel/pan"), ch.pan);
    if ch.channels != 1 && ch.channels != 2 {
        r.error(&format!("{p}/channel/channels"), "not 1 or 2");
    }
    let me = t.id.as_str().to_owned();
    // A track whose id is the reserved "master" is already an error; it takes no part in routing.
    let routes = me != "master";
    match &ch.destination {
        None if routes => edges.push((me.clone(), parent.unwrap_or("master").to_owned())),
        Some(d) if d.as_str() == "master" => {
            if routes {
                edges.push((me.clone(), "master".to_owned()));
            }
        }
        Some(d) if ids.tracks.contains(d.as_str()) => {
            if routes {
                edges.push((me.clone(), d.as_str().to_owned()));
            }
        }
        Some(d) => r.warn(
            &format!("{p}/channel/destination"),
            format!("{:?} is not a track; dangling", d.as_str()),
        ),
        None => {}
    }
    let mut send_targets = HashSet::new();
    for (i, s) in ch.sends.iter().enumerate() {
        let sp = format!("{p}/channel/sends/{i}");
        check_gain(r, &format!("{sp}/gain"), s.gain);
        if !send_targets.insert(s.to.as_str()) {
            r.error(&format!("{sp}/to"), "two sends to one destination");
        }
        if ids.tracks.contains(s.to.as_str()) {
            if routes {
                edges.push((me.clone(), s.to.as_str().to_owned()));
            }
        } else {
            r.warn(
                &format!("{sp}/to"),
                format!("{:?} is not a track; dangling", s.to.as_str()),
            );
        }
    }
    // Devices and promoted parameters.
    let mut device_ids: HashSet<&str> = HashSet::new();
    for (i, d) in t.devices.iter().enumerate() {
        check_device(r, &format!("{p}/devices/{i}"), d, doc);
        device_ids.insert(d.id.as_str());
    }
    let mut names = HashSet::new();
    for (i, pr) in t.parameters.iter().enumerate() {
        let pp = format!("{p}/parameters/{i}");
        if pr.name.is_empty() {
            r.error(&format!("{pp}/name"), "empty");
        }
        if !names.insert(pr.name.as_str()) {
            r.error(
                &format!("{pp}/name"),
                "two promoted parameters with one name",
            );
        }
        if !device_ids.contains(pr.device.as_str()) {
            r.warn(
                &format!("{pp}/device"),
                "not a device of this track; dangling",
            );
        }
    }
    if let Some(lanes) = &t.drum_map {
        for (i, l) in lanes.iter().enumerate() {
            if l.pitch > 127 {
                r.error(&format!("{p}/drum_map/{i}/pitch"), "above 127");
            }
        }
    }
    if let Some(z) = &t.zone {
        let zp = format!("{p}/zone");
        let [lo, hi] = z.keys;
        if lo > 127 || hi > 127 {
            r.error(&format!("{zp}/keys"), "a key above 127");
        }
        if lo > hi {
            r.error(&format!("{zp}/keys"), "low above high");
        }
        let [vlo, vhi] = z.velocities;
        if !(0.0..=1.0).contains(&vlo) || !(0.0..=1.0).contains(&vhi) {
            r.error(&format!("{zp}/velocities"), "a velocity outside 0 to 1");
        } else if vlo > vhi {
            r.error(&format!("{zp}/velocities"), "low above high");
        }
        if !(-127..=127).contains(&z.transpose) {
            r.error(&format!("{zp}/transpose"), "outside -127 to 127");
        }
        if z.choke > crate::model::CHOKE_GROUPS {
            r.error(&format!("{zp}/choke"), "above 16");
        }
        if parent.is_none() && !z.is_default() {
            r.warn(&zp, "has no folder: it receives nothing and chokes nothing");
        }
    }
    // Patterns.
    let mut pattern_ids: HashSet<&str> = HashSet::new();
    let mut pattern_lengths: HashMap<&str, i64> = HashMap::new();
    for (i, pat) in t.patterns.iter().enumerate() {
        let pp = format!("{p}/patterns/{i}");
        pattern_ids.insert(pat.id.as_str());
        pattern_lengths.insert(pat.id.as_str(), pat.length);
        if pat.length <= 0 {
            r.error(&format!("{pp}/length"), "not above 0");
        }
        check_tick(r, &format!("{pp}/length"), pat.length);
        if let Some(k) = &pat.key {
            check_key(r, &format!("{pp}/key"), k.tonic, &k.scale);
        }
        for (j, e) in pat.events.iter().enumerate() {
            let ep = format!("{pp}/events/{j}");
            check_event(r, &ep, e, &names, doc);
            if let Event::Note(n) = e {
                check_modulations(r, &ep, n, t, &device_ids, ids);
            }
            match e {
                Event::Param(pe) => {
                    if let Some(target) = &pe.target {
                        let (lo, hi) =
                            check_target(r, &format!("{ep}/target"), target, &device_ids, ids);
                        if pe.value.is_finite() && (pe.value < lo || pe.value > hi) {
                            r.error(&format!("{ep}/value"), format!("not within {lo} and {hi}"));
                        }
                    }
                }
                _ if pat.automation => r.warn(
                    &ep,
                    "an automation pattern holds param events alone; played as in any pattern",
                ),
                _ => {}
            }
        }
        for (j, rd) in pat.renders.iter().enumerate() {
            let rp = format!("{pp}/renders/{j}");
            r.issues.extend(check_pattern_render(&rp, rd).issues);
            check_render_context(
                r,
                &rp,
                &rd.file,
                &rd.devices,
                &rd.extensions,
                &device_ids,
                doc,
            );
        }
        check_extensions(r, &pp, &pat.extensions, doc);
    }
    // Parts.
    for (i, part) in t.parts.iter().enumerate() {
        let pp = format!("{p}/parts/{i}");
        check_tick(r, &format!("{pp}/at"), part.at);
        if part.length <= 0 {
            r.error(&format!("{pp}/length"), "not above 0");
        }
        check_tick(r, &format!("{pp}/length"), part.length);
        if part.offset < 0 {
            r.error(&format!("{pp}/offset"), "negative");
        }
        if !pattern_ids.contains(part.pattern.as_str()) {
            if ids.seen.contains_key(part.pattern.as_str()) {
                r.error(
                    &format!("{pp}/pattern"),
                    "a part only plays a pattern of its own track",
                );
            } else {
                r.warn(
                    &format!("{pp}/pattern"),
                    format!("{:?} is not a pattern; dangling", part.pattern.as_str()),
                );
            }
        }
        if let Some(l) = &part.r#loop {
            check_loop_range(
                r,
                &format!("{pp}/loop"),
                l,
                pattern_lengths.get(part.pattern.as_str()).copied(),
            );
        }
        // Its fades (6.6): a piece's rules, and each one's inside within the part.
        for (name, fade) in [("fade_in", &part.fade_in), ("fade_out", &part.fade_out)] {
            if let Some(f) = fade {
                let fp = format!("{pp}/{name}");
                check_fade(r, &fp, f);
                if f.length.saturating_sub(f.outside) > part.length {
                    r.error(&fp, "its inside, length − outside, is longer than the part");
                }
            }
        }
        check_extensions(r, &pp, &part.extensions, doc);
    }
    // Two parts setting one target at once (spec 6.8): a reader plays the later-starting.
    for overlap in crate::automation::overlaps(t) {
        let index = t
            .parts
            .iter()
            .position(|part| part.id == overlap.second)
            .unwrap_or(0);
        r.warn(
            &format!("{p}/parts/{index}"),
            format!(
                "sets {:?} while part {} does; the later-starting plays",
                overlap.target,
                overlap.first.as_str()
            ),
        );
    }
    // Renders.
    for (i, rd) in t.renders.iter().enumerate() {
        let rp = format!("{p}/renders/{i}");
        r.issues.extend(check_render(&rp, rd).issues);
        check_render_context(
            r,
            &rp,
            &rd.file,
            &rd.devices,
            &rd.extensions,
            &device_ids,
            doc,
        );
    }
    // Slots.
    let mut slot_scenes = HashSet::new();
    for (i, s) in t.slots.iter().enumerate() {
        let sp = format!("{p}/slots/{i}");
        if !ids.scenes.contains(s.scene.as_str()) {
            r.warn(
                &format!("{sp}/scene"),
                format!("{:?} is not a scene; dangling", s.scene.as_str()),
            );
        }
        if !slot_scenes.insert(s.scene.as_str()) {
            r.error(&format!("{sp}/scene"), "two slots in one scene");
        }
        if !pattern_ids.contains(s.pattern.as_str()) {
            r.error(
                &format!("{sp}/pattern"),
                "a slot only plays a pattern of its own track",
            );
        }
        if let Some(l) = &s.r#loop {
            check_loop_range(
                r,
                &format!("{sp}/loop"),
                l,
                pattern_lengths.get(s.pattern.as_str()).copied(),
            );
        }
    }
    check_extensions(r, p, &t.extensions, doc);
    for (i, child) in t.children.iter().enumerate() {
        check_track(
            r,
            &format!("{p}/children/{i}"),
            child,
            Some(t.id.as_str()),
            doc,
            ids,
            edges,
        );
    }
}

fn check_device(r: &mut Report, p: &str, d: &Device, doc: &Document) {
    if d.effective_role() == Role::Unknown {
        r.warn(
            &format!("{p}/role"),
            format!("{:?} is not a role this version knows; bypassed", d.role),
        );
    }
    check_plugin_id(r, &format!("{p}/plugin"), &d.plugin);
    for (i, a) in d.aliases.iter().enumerate() {
        check_plugin_id(r, &format!("{p}/aliases/{i}/plugin"), &a.plugin);
    }
    if let Some(s) = &d.state {
        if !is_sha256(&s.sha256) {
            r.error(
                &format!("{p}/state/sha256"),
                "not 64 lower-case hexadecimal digits",
            );
        }
        if s.kind == crate::ARA_STATE_KIND {
            r.error(
                &format!("{p}/state/kind"),
                "an ARA archive is a plugin document's (7.9), never a device's state",
            );
        } else if !STATE_KINDS.contains(&s.kind.as_str()) {
            r.warn(
                &format!("{p}/state/kind"),
                format!("{:?} is not a state kind this version knows", s.kind),
            );
        } else if !is_file_name(&format!("{}.{}", s.sha256, s.kind)) {
            r.error(&format!("{p}/state"), "does not name a file");
        }
    }
    let mut param_ids = HashSet::new();
    for (i, pa) in d.params.iter().enumerate() {
        let pp = format!("{p}/params/{i}");
        if pa.id.is_empty() {
            r.error(&format!("{pp}/id"), "empty");
        }
        if !param_ids.insert(pa.id.as_str()) {
            r.error(&format!("{pp}/id"), "listed twice");
        }
        if let Some(n) = pa.normalized {
            check_unit_interval(r, &format!("{pp}/normalized"), n);
        }
        if let (Some(min), Some(max)) = (pa.min, pa.max) {
            if min > max {
                r.error(&pp, "min is above max");
            }
        }
        if let Some(u) = &pa.unit {
            if !UNITS.contains(&u.as_str()) {
                r.warn(
                    &format!("{pp}/unit"),
                    format!("{u:?} is not a unit this version knows; read as other"),
                );
            }
        }
    }
    let mut overridden = HashSet::new();
    for (i, o) in d.overrides.iter().enumerate() {
        let op = format!("{p}/overrides/{i}");
        if !overridden.insert(o.param.as_str()) {
            r.error(&format!("{op}/param"), "listed twice");
        }
        if let Some(n) = o.normalized {
            check_unit_interval(r, &format!("{op}/normalized"), n);
        }
    }
    if !doc.dependencies.iter().any(|dep| dep.id == d.plugin) && !d.plugin.starts_with("builtin:") {
        r.warn(
            &format!("{p}/plugin"),
            "no dependencies entry for this plugin",
        );
    }
    check_extensions(r, p, &d.extensions, doc);
}

fn check_event(r: &mut Report, p: &str, e: &Event, promoted: &HashSet<&str>, doc: &Document) {
    match e {
        Event::Note(n) => {
            check_tick(r, &format!("{p}/at"), n.at);
            if n.length <= 0 {
                r.error(&format!("{p}/length"), "not above 0");
            }
            check_tick(r, &format!("{p}/length"), n.length);
            if n.pitch > 127 {
                r.error(&format!("{p}/pitch"), "above 127");
            }
            check_unit_interval(r, &format!("{p}/velocity"), n.velocity);
            check_unit_interval(r, &format!("{p}/release"), n.release);
            if let Some(x) = &n.expressions {
                for (name, points, lo, hi) in [
                    ("pitch", &x.pitch, f64::NEG_INFINITY, f64::INFINITY),
                    ("pressure", &x.pressure, 0.0, 1.0),
                    ("timbre", &x.timbre, 0.0, 1.0),
                    ("volume", &x.volume, 0.0, 1.0),
                    ("pan", &x.pan, -1.0, 1.0),
                ] {
                    let xp = format!("{p}/expressions/{name}");
                    check_increasing(r, &xp, points.iter().map(|pt| pt.at));
                    for (i, pt) in points.iter().enumerate() {
                        if pt.value < lo || pt.value > hi {
                            r.error(
                                &format!("{xp}/{i}/value"),
                                format!("not within {lo} and {hi}"),
                            );
                        }
                        check_shape(r, &format!("{xp}/{i}"), pt);
                    }
                }
            }
            if let Some(a) = &n.audio {
                check_audio(r, &format!("{p}/audio"), a, doc);
            }
            check_extensions(r, p, &n.extensions, doc);
        }
        Event::Chord(c) => {
            check_tick(r, &format!("{p}/at"), c.at);
            if c.length <= 0 {
                r.error(&format!("{p}/length"), "not above 0");
            }
            if c.root > 11 {
                r.error(&format!("{p}/root"), "above 11");
            }
            if c.bass.is_some_and(|b| b > 11) {
                r.error(&format!("{p}/bass"), "above 11");
            }
            if !QUALITIES.contains(&c.quality.as_str()) {
                r.warn(
                    &format!("{p}/quality"),
                    format!(
                        "{:?} is not a quality this version knows; its notes play",
                        c.quality
                    ),
                );
            }
            if c.notes.is_empty() {
                r.error(
                    &format!("{p}/notes"),
                    "empty: a chord carries the notes to play",
                );
            }
            for (i, n) in c.notes.iter().enumerate() {
                if *n > 127 {
                    r.error(&format!("{p}/notes/{i}"), "above 127");
                }
            }
            check_unit_interval(r, &format!("{p}/velocity"), c.velocity);
            check_extensions(r, p, &c.extensions, doc);
        }
        Event::Param(pe) => {
            check_tick(r, &format!("{p}/at"), pe.at);
            // `value` is the plain value (spec 6.7, 6.8): a finite number, in its target's range.
            if !pe.value.is_finite() {
                r.error(&format!("{p}/value"), "not a finite number");
            }
            match (&pe.param, &pe.target) {
                (Some(name), None) => {
                    if !promoted.contains(name.as_str()) {
                        r.warn(
                            &format!("{p}/param"),
                            format!("{name:?} is not a promoted parameter of this track; ignored"),
                        );
                    }
                }
                (None, Some(_)) => {}
                _ => r.error(p, "exactly one of param and target"),
            }
            if let Curve::Other(name) = &pe.curve {
                r.warn(
                    &format!("{p}/curve"),
                    format!("{name:?} is not a curve this version knows; linear"),
                );
            }
            check_extensions(r, p, &pe.extensions, doc);
        }
        Event::Unknown(map) => {
            let kind = map
                .get("type")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("");
            if kind.is_empty() {
                r.error(&format!("{p}/type"), "an event needs a type");
            } else {
                r.warn(
                    &format!("{p}/type"),
                    format!("{kind:?} is not an event type this version knows; kept, not played"),
                );
            }
        }
    }
}

/// A note's modulations (spec 6.7): each names one parameter, as a `param` event does, a device's
/// alone, at most once a note as it resolves; its offsets finite, its points in order.
fn check_modulations(
    r: &mut Report,
    p: &str,
    n: &Note,
    track: &Track,
    device_ids: &HashSet<&str>,
    ids: &Ids<'_>,
) {
    let mut seen = HashSet::new();
    for (i, m) in n.modulations.iter().enumerate() {
        let mp = format!("{p}/modulations/{i}");
        let resolved = match (&m.param, &m.target) {
            (Some(name), None) => {
                let resolved = automation::resolve_name(track, name);
                if matches!(resolved, automation::Resolved::Name(_)) {
                    r.warn(
                        &format!("{mp}/param"),
                        format!("{name:?} is not a promoted parameter of this track; ignored"),
                    );
                }
                Some(resolved)
            }
            (None, Some(target)) => {
                check_target(r, &format!("{mp}/target"), target, device_ids, ids);
                automation::resolve(target)
            }
            _ => {
                r.error(&mp, "exactly one of param and target");
                None
            }
        };
        if resolved.is_some_and(|resolved| !seen.insert(resolved)) {
            r.error(&mp, "a second entry for the same parameter of this note");
        }
        check_increasing(r, &format!("{mp}/points"), m.points.iter().map(|pt| pt.at));
        for (j, pt) in m.points.iter().enumerate() {
            if !pt.value.is_finite() {
                r.error(&format!("{mp}/points/{j}/value"), "not a finite number");
            }
            check_shape(r, &format!("{mp}/points/{j}"), pt);
        }
    }
}

fn check_audio(r: &mut Report, p: &str, a: &AudioPiece, doc: &Document) {
    if !is_reference(&a.file, "audio") {
        r.error(&format!("{p}/file"), "not a reference into audio/");
    }
    if !is_sha256(&a.sha256) {
        r.error(
            &format!("{p}/sha256"),
            "not 64 lower-case hexadecimal digits",
        );
    }
    if a.sample_rate == 0 || a.sample_rate > SAMPLE_RATE_MAX {
        r.error(
            &format!("{p}/sample_rate"),
            format!("not within 1 and {SAMPLE_RATE_MAX}"),
        );
    }
    if a.channels == 0 || a.channels > CHANNELS_MAX {
        r.error(
            &format!("{p}/channels"),
            format!("not within 1 and {CHANNELS_MAX}"),
        );
    }
    if !(a.from < a.to && a.to <= a.frames) {
        r.error(p, "from < to <= frames does not hold");
    }
    if a.map.is_empty() {
        r.error(&format!("{p}/map"), "empty: at least one point");
    }
    for w in a.map.windows(2) {
        if w[1].frame <= w[0].frame || w[1].tick <= w[0].tick {
            r.error(
                &format!("{p}/map"),
                "not strictly increasing in both frame and tick",
            );
            break;
        }
    }
    for (i, pt) in a.map.iter().enumerate() {
        if pt.tick.abs() > TICK_MAX {
            r.error(&format!("{p}/map/{i}/tick"), format!("beyond ±{TICK_MAX}"));
        }
    }
    match a.bpm {
        Some(bpm) => check_bpm(r, &format!("{p}/bpm"), bpm),
        None if a.map.len() > 1 => r.error(&format!("{p}/bpm"), "null needs exactly one map point"),
        None => {}
    }
    check_gain(r, &format!("{p}/gain"), a.gain);
    if !(SPEED_MIN..=SPEED_MAX).contains(&a.speed) {
        r.error(
            &format!("{p}/speed"),
            format!("not within {SPEED_MIN} and {SPEED_MAX}"),
        );
    }
    if !["as_recorded", "swap", "mono", "left", "right"].contains(&a.channel_mode.as_str()) {
        r.warn(
            &format!("{p}/channel_mode"),
            format!(
                "{:?} is not a mode this version knows; as recorded",
                a.channel_mode
            ),
        );
    }
    for (name, fade) in [("fade_in", &a.fade_in), ("fade_out", &a.fade_out)] {
        if let Some(f) = fade {
            check_fade(r, &format!("{p}/{name}"), f);
        }
    }
    if !doc.files.iter().any(|f| f.path == a.file) {
        r.warn(&format!("{p}/file"), "not in the files index");
    }
    check_extensions(r, p, &a.extensions, doc);
}

/// A fade's own rules, a piece's (6.7) or a part's (6.6): `0 <= outside <= length`, and a shape
/// this version knows, else linear.
fn check_fade(r: &mut Report, fp: &str, f: &Fade) {
    check_tick(r, &format!("{fp}/length"), f.length);
    check_tick(r, &format!("{fp}/outside"), f.outside);
    if f.length < 0 || f.outside < 0 || f.outside > f.length {
        r.error(fp, "needs 0 <= outside <= length");
    }
    if !["linear", "equal_power", "s_curve"].contains(&f.shape.as_str()) {
        r.warn(
            &format!("{fp}/shape"),
            format!("{:?} is not a shape this version knows; linear", f.shape),
        );
    }
}

/// The fields every render has (spec 7.7), for the checks a render takes on its own.
struct RenderFields<'a> {
    file: &'a str,
    sha256: &'a str,
    sample_rate: u32,
    channels: u32,
    frames: u64,
    devices: &'a [Id],
    from: Ticks,
    to: Ticks,
    fingerprint: &'a str,
}

/// What a track render must be on its own (spec 7.7), whatever the document around it: its file
/// a reference into `renders/`, its hashes in form, its facts and its range within their
/// bounds, its devices well-formed and each listed once. Errors only; `validate` adds what needs
/// the document (a device of the track, the files index, one file per render). A program that
/// takes a render from elsewhere, a command or a client, checks it with this before using it.
pub fn check_render(pointer: &str, render: &Render) -> Report {
    let mut r = Report::default();
    check_render_fields(
        &mut r,
        pointer,
        &RenderFields {
            file: &render.file,
            sha256: &render.sha256,
            sample_rate: render.sample_rate,
            channels: render.channels,
            frames: render.frames,
            devices: &render.devices,
            from: render.from,
            to: render.to,
            fingerprint: &render.fingerprint,
        },
    );
    r
}

/// What a pattern render must be on its own (spec 7.7): as [`check_render`], and its `bpm`
/// within 5.2's bounds.
pub fn check_pattern_render(pointer: &str, render: &PatternRender) -> Report {
    let mut r = Report::default();
    check_render_fields(
        &mut r,
        pointer,
        &RenderFields {
            file: &render.file,
            sha256: &render.sha256,
            sample_rate: render.sample_rate,
            channels: render.channels,
            frames: render.frames,
            devices: &render.devices,
            from: render.from,
            to: render.to,
            fingerprint: &render.fingerprint,
        },
    );
    check_bpm(&mut r, &format!("{pointer}/bpm"), render.bpm);
    r
}

fn check_render_fields(r: &mut Report, p: &str, f: &RenderFields<'_>) {
    if !is_reference(f.file, "renders") {
        r.error(&format!("{p}/file"), "not a reference into renders/");
    }
    if !is_sha256(f.sha256) {
        r.error(
            &format!("{p}/sha256"),
            "not 64 lower-case hexadecimal digits",
        );
    }
    if !is_sha256(f.fingerprint) {
        r.error(
            &format!("{p}/fingerprint"),
            "not 64 lower-case hexadecimal digits",
        );
    }
    if f.sample_rate == 0 || f.sample_rate > SAMPLE_RATE_MAX {
        r.error(
            &format!("{p}/sample_rate"),
            format!("not within 1 and {SAMPLE_RATE_MAX}"),
        );
    }
    if f.channels == 0 || f.channels > CHANNELS_MAX {
        r.error(
            &format!("{p}/channels"),
            format!("not within 1 and {CHANNELS_MAX}"),
        );
    }
    if f.frames == 0 {
        r.error(&format!("{p}/frames"), "not above 0");
    }
    let mut seen = HashSet::new();
    for (i, d) in f.devices.iter().enumerate() {
        let dp = format!("{p}/devices/{i}");
        if let Err(e) = id::check(d.as_str()) {
            r.error(&dp, e.to_string());
        }
        if !seen.insert(d.as_str()) {
            r.error(&dp, "listed twice");
        }
    }
    check_tick(r, &format!("{p}/from"), f.from);
    check_tick(r, &format!("{p}/to"), f.to);
    if f.from >= f.to {
        r.error(p, "from is not before to");
    }
}

/// What a render must be in its document (spec 7.7, 3.4): its devices the track's (else
/// dangling), its file in the files index, its extensions listed.
fn check_render_context(
    r: &mut Report,
    p: &str,
    file: &str,
    devices: &[Id],
    extensions: &Extensions,
    device_ids: &HashSet<&str>,
    doc: &Document,
) {
    for (i, d) in devices.iter().enumerate() {
        if !device_ids.contains(d.as_str()) {
            r.warn(
                &format!("{p}/devices/{i}"),
                format!("{:?} is not a device of this track; dangling", d.as_str()),
            );
        }
    }
    if !doc.files.iter().any(|f| f.path == file) {
        r.warn(&format!("{p}/file"), "not in the files index");
    }
    check_extensions(r, p, extensions, doc);
}

/// No two renders of the document name the same file (spec 7.7): a file is one render.
fn check_render_files(r: &mut Report, doc: &Document) {
    fn walk<'a>(tracks: &'a [Track], prefix: &str, out: &mut Vec<(String, &'a str)>) {
        for (i, t) in tracks.iter().enumerate() {
            let tp = format!("{prefix}/{i}");
            for (j, rd) in t.renders.iter().enumerate() {
                out.push((format!("{tp}/renders/{j}/file"), rd.file.as_str()));
            }
            for (k, pat) in t.patterns.iter().enumerate() {
                for (j, rd) in pat.renders.iter().enumerate() {
                    out.push((
                        format!("{tp}/patterns/{k}/renders/{j}/file"),
                        rd.file.as_str(),
                    ));
                }
            }
            walk(&t.children, &format!("{tp}/children"), out);
        }
    }
    let mut files = Vec::new();
    walk(&doc.tracks, "/tracks", &mut files);
    let mut first: HashMap<&str, &str> = HashMap::new();
    for (pointer, file) in &files {
        match first.get(file) {
            Some(at) => r.error(
                pointer,
                format!("{file} is also the file of the render at {at}: a file is one render"),
            ),
            None => {
                first.insert(file, pointer);
            }
        }
    }
}

/// A `param` event's target (spec 6.8): exactly one form, a device of this track or a send to a
/// track (a dangling one warned, never refused). Returns the range its values keep.
fn check_target(
    r: &mut Report,
    p: &str,
    t: &Target,
    device_ids: &HashSet<&str>,
    ids: &Ids<'_>,
) -> (f64, f64) {
    let forms = [t.device.is_some() || t.param.is_some(), t.channel.is_some()];
    match forms.iter().filter(|f| **f).count() {
        1 if t.device.is_some() => {
            if t.param.is_none() {
                r.error(p, "a device target needs a param");
            }
            if !device_ids.contains(t.device.as_ref().map(Id::as_str).unwrap_or("")) {
                r.warn(
                    &format!("{p}/device"),
                    "not a device of this track; dangling",
                );
            }
            // The plain value (spec 6.8, 7.3): the plugin's range, which the snapshot states
            // and this check does not know.
            (f64::NEG_INFINITY, f64::INFINITY)
        }
        1 if t.channel.is_some() => match t.channel.as_deref().unwrap_or("") {
            "gain" => (0.0, GAIN_MAX),
            "pan" => (-1.0, 1.0),
            "mute" => (0.0, 1.0),
            "send" => {
                match &t.to {
                    Some(to) if ids.tracks.contains(to.as_str()) => {}
                    Some(_) => r.warn(&format!("{p}/to"), "not a track; dangling"),
                    None => r.error(p, "a send target needs a to"),
                }
                (0.0, GAIN_MAX)
            }
            other => {
                r.error(
                    &format!("{p}/channel"),
                    format!("{other:?} is not gain, pan, mute or send"),
                );
                (f64::NEG_INFINITY, f64::INFINITY)
            }
        },
        _ => {
            r.error(p, "exactly one of device+param, or channel");
            (f64::NEG_INFINITY, f64::INFINITY)
        }
    }
}

/// The points of a value curve (spec 6.3): strictly increasing ticks, finite values within
/// `lo` and `hi`, a curve this version knows.
fn check_points(r: &mut Report, p: &str, points: &[Point], (lo, hi): (f64, f64)) {
    check_increasing(r, p, points.iter().map(|pt| pt.at));
    for (i, pt) in points.iter().enumerate() {
        check_tick(r, &format!("{p}/{i}/at"), pt.at);
        if !pt.value.is_finite() {
            r.error(&format!("{p}/{i}/value"), "not a finite number");
        } else if pt.value < lo || pt.value > hi {
            r.error(
                &format!("{p}/{i}/value"),
                format!("not within {lo} and {hi}"),
            );
        }
        if let Curve::Other(name) = &pt.curve {
            r.warn(
                &format!("{p}/{i}/curve"),
                format!("{name:?} is not a curve this version knows; linear"),
            );
        }
        check_shape(r, &format!("{p}/{i}"), pt);
        if pt.spread != 0.0 {
            r.warn(
                &format!("{p}/{i}/spread"),
                "a spread is a note's curves' alone; kept, ignored",
            );
        }
    }
}

/// A point's bend and spread (spec 6.7): `curvature` within −1 and 1, `spread` finite and not
/// negative.
fn check_shape(r: &mut Report, p: &str, pt: &Point) {
    if !(-1.0..=1.0).contains(&pt.curvature) {
        r.error(&format!("{p}/curvature"), "not within -1 and 1");
    }
    if !(pt.spread.is_finite() && pt.spread >= 0.0) {
        r.error(&format!("{p}/spread"), "not a finite number 0 or above");
    }
}

fn check_loop_range(r: &mut Report, p: &str, l: &LoopRange, pattern_length: Option<i64>) {
    if l.start < 0 || l.start >= l.end {
        r.error(p, "needs 0 <= start < end");
    }
    if let Some(len) = pattern_length {
        if l.end > len {
            r.error(&format!("{p}/end"), "beyond the pattern's length");
        }
    }
}

fn check_key(r: &mut Report, p: &str, tonic: u8, scale: &Scale) {
    if tonic > 11 {
        r.error(&format!("{p}/tonic"), "above 11");
    }
    match scale {
        Scale::Named(name) => {
            if !SCALES.contains(&name.as_str()) {
                r.warn(
                    &format!("{p}/scale"),
                    format!("{name:?} is not a scale this version knows; chromatic"),
                );
            }
        }
        Scale::Custom { custom } => {
            let ok = custom.first() == Some(&0)
                && custom.windows(2).all(|w| w[0] < w[1])
                && custom.iter().all(|s| *s < 12);
            if !ok {
                r.error(
                    &format!("{p}/scale/custom"),
                    "semitones above the tonic, ascending, 0 first, all below 12",
                );
            }
        }
    }
}

fn check_plugin_id(r: &mut Report, p: &str, plugin: &str) {
    if !has_scheme(plugin) {
        r.warn(
            p,
            "no plugin id scheme this version knows (clap:, vst3:, au:, lv2:, vst2:, builtin:)",
        );
        return;
    }
    if let Some(class) = plugin.strip_prefix("vst3:") {
        if class.len() != 32
            || !class
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'A'..=b'F').contains(&b))
        {
            r.warn(p, "a vst3 class id is 32 upper-case hexadecimal digits");
        }
    }
}

fn has_scheme(plugin: &str) -> bool {
    PLUGIN_SCHEMES
        .iter()
        .any(|s| plugin.starts_with(s) && plugin.len() > s.len())
}

fn check_extensions(r: &mut Report, p: &str, extensions: &Extensions, doc: &Document) {
    for ns in extensions.keys() {
        let pointer = format!(
            "{p}/extensions/{}",
            ns.replace('~', "~0").replace('/', "~1")
        );
        if !is_namespace(ns) {
            r.error(&pointer, "not a reverse-DNS namespace");
        } else if !doc.extensions_used.contains(ns) {
            r.warn(&pointer, "not listed in extensions_used");
        }
    }
}

fn check_increasing(r: &mut Report, p: &str, ticks: impl Iterator<Item = i64>) {
    let mut last: Option<i64> = None;
    for (i, t) in ticks.enumerate() {
        if last.is_some_and(|l| t <= l) {
            r.error(&format!("{p}/{i}/at"), "not strictly increasing");
            return;
        }
        last = Some(t);
    }
}

fn check_tick(r: &mut Report, p: &str, tick: i64) {
    if !(0..=TICK_MAX).contains(&tick) {
        r.error(p, format!("not within 0 and {TICK_MAX}"));
    }
}

fn check_bpm(r: &mut Report, p: &str, bpm: f64) {
    if !(bpm > 0.0 && bpm <= BPM_MAX) {
        r.error(p, format!("not above 0 and at most {BPM_MAX}"));
    }
}

fn check_gain(r: &mut Report, p: &str, gain: f64) {
    if !(0.0..=GAIN_MAX).contains(&gain) {
        r.error(p, format!("not within 0 and {GAIN_MAX}"));
    }
}

fn check_pan(r: &mut Report, p: &str, pan: f64) {
    if !(-1.0..=1.0).contains(&pan) {
        r.error(p, "not within -1 and 1");
    }
}

fn check_unit_interval(r: &mut Report, p: &str, x: f64) {
    if !(0.0..=1.0).contains(&x) {
        r.error(p, "not within 0 and 1");
    }
}

/// A cycle in the routing graph, if any, as the ids along it.
fn find_cycle(edges: &[(String, String)]) -> Option<Vec<String>> {
    let mut out: HashMap<&str, Vec<&str>> = HashMap::new();
    for (a, b) in edges {
        out.entry(a.as_str()).or_default().push(b.as_str());
    }
    #[derive(Clone, Copy, PartialEq)]
    enum Mark {
        Open,
        Done,
    }
    let mut marks: HashMap<&str, Mark> = HashMap::new();
    fn visit<'a>(
        node: &'a str,
        out: &HashMap<&'a str, Vec<&'a str>>,
        marks: &mut HashMap<&'a str, Mark>,
        path: &mut Vec<&'a str>,
    ) -> Option<Vec<String>> {
        match marks.get(node) {
            Some(Mark::Done) => return None,
            Some(Mark::Open) => {
                let start = path.iter().position(|n| *n == node).unwrap_or(0);
                let mut cycle: Vec<String> =
                    path[start..].iter().map(|s| (*s).to_owned()).collect();
                cycle.push(node.to_owned());
                return Some(cycle);
            }
            None => {}
        }
        marks.insert(node, Mark::Open);
        path.push(node);
        if let Some(next) = out.get(node) {
            for n in next {
                if let Some(cycle) = visit(n, out, marks, path) {
                    return Some(cycle);
                }
            }
        }
        path.pop();
        marks.insert(node, Mark::Done);
        None
    }
    let mut nodes: Vec<&str> = out.keys().copied().collect();
    nodes.sort_unstable();
    for node in nodes {
        let mut path = Vec::new();
        if let Some(cycle) = visit(node, &out, &mut marks, &mut path) {
            return Some(cycle);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::read;

    fn doc(extra: &str) -> Document {
        let text = format!(
            r#"{{"format": "tutti", "version": "1.0", "generator": {{"name": "t"}}, "ppq": 960,
            "tempo": [{{"at": 0, "bpm": 120}}], "meter": [{{"at": 0, "numerator": 4, "denominator": 4}}] {extra}}}"#
        );
        read(text.as_bytes()).unwrap()
    }

    fn errors(d: &Document) -> Vec<String> {
        validate(d).errors().map(|i| i.pointer.clone()).collect()
    }

    /// Automation in patterns (6.7, 6.8): a param event's one of `param` and `target`, its value
    /// within its target's range; two parts setting one target at once, the target as it
    /// resolves, warned; a note in an automation pattern warned; a track's lanes from before kept
    /// as keys this version doesn't know.
    #[test]
    fn automation_lives_in_patterns_and_two_parts_on_one_target_only_warn() {
        let d = doc(r#", "tracks": [{"id": "trk_a",
            "devices": [{"id": "dev_a", "role": "instrument", "plugin": "clap:x"}],
            "parameters": [{"name": "cutoff", "device": "dev_a", "param": "7"}],
            "patterns": [
              {"id": "pat_a", "length": 3840, "automation": true, "events": [
                {"type": "param", "id": "evt_a", "at": 0, "target": {"device": "dev_a", "param": "7"}, "value": 0.5, "curve": "linear"},
                {"type": "note", "id": "evt_b", "at": 0, "length": 960, "pitch": 60, "velocity": 0.8}]},
              {"id": "pat_b", "length": 3840, "events": [
                {"type": "param", "id": "evt_c", "at": 960, "param": "cutoff", "value": 0.25},
                {"type": "param", "id": "evt_d", "at": 0, "target": {"channel": "pan"}, "value": 2}]}],
            "parts": [
              {"id": "prt_a", "pattern": "pat_a", "at": 0, "length": 3840},
              {"id": "prt_b", "pattern": "pat_b", "at": 1920, "length": 3840}],
            "automation": [{"id": "aut_a", "target": {"channel": "gain"}}]}]"#);
        let r = validate(&d);
        assert_eq!(
            errors(&d),
            ["/tracks/0/patterns/1/events/1/value"],
            "pan 2 is outside −1 to 1"
        );
        let warned = |pointer: &str, what: &str| {
            r.warnings()
                .any(|w| w.pointer == pointer && w.message.contains(what))
        };
        assert!(warned("/tracks/0/parts/1", "while part prt_a does"));
        assert!(warned(
            "/tracks/0/patterns/0/events/1",
            "automation pattern"
        ));
        assert!(
            d.tracks[0].unknown.keys().any(|k| k.0 == "automation"),
            "the lanes kept"
        );
        let both = doc(
            r#", "tracks": [{"id": "trk_a", "patterns": [{"id": "pat_a", "length": 960, "events": [
            {"type": "param", "id": "evt_a", "at": 0, "param": "x", "target": {"channel": "gain"}, "value": 1}]}]}]"#,
        );
        assert_eq!(errors(&both), ["/tracks/0/patterns/0/events/0"]);
    }

    /// A plugin document (7.9): one per api and factory, at least one plugin, each once and in no
    /// other entry, an archive id, an ARA archive of kind `ara`, which no device's state may be;
    /// read sorts the entries by factory and their plugins.
    #[test]
    fn a_plugin_document_is_one_per_factory_and_its_archive_is_never_a_devices() {
        let sha = "a".repeat(64);
        let entry = |factory: &str, plugins: &str, kind: &str| {
            format!(
                r#"{{"api": "ara", "factory": "{factory}", "plugins": [{plugins}], "archive": "x.1",
                  "state": {{"sha256": "{sha}", "kind": "{kind}"}}}}"#
            )
        };
        let d = doc(&format!(
            r#", "plugin_documents": [{}, {}]"#,
            entry("g", r#""clap:b", "clap:a""#, "ara"),
            entry("f", r#""clap:c""#, "ara")
        ));
        let r = validate(&d);
        assert!(r.is_valid(), "{:?}", r.issues);
        assert_eq!(d.plugin_documents[0].factory, "f");
        assert_eq!(d.plugin_documents[1].plugins, ["clap:a", "clap:b"]);
        let d = doc(&format!(
            r#", "plugin_documents": [{}, {}, {}, {}]"#,
            entry("f", r#""clap:a""#, "ara"),
            entry("f", r#""clap:b""#, "ara"),
            entry("g", "", "ara"),
            // Sorted on reading: clap:a (another entry's), clap:c, clap:c.
            entry("h", r#""clap:c", "clap:c", "clap:a""#, "clap")
        ));
        assert_eq!(
            errors(&d),
            [
                "/plugin_documents/1/factory",
                "/plugin_documents/2/plugins",
                "/plugin_documents/3/plugins/0",
                "/plugin_documents/3/plugins/2",
                "/plugin_documents/3/state/kind",
            ]
        );
        let d = doc(&format!(
            r#", "tracks": [{{"id": "t", "devices": [{{"id": "d", "role": "audio_effect",
                "plugin": "clap:a", "state": {{"sha256": "{sha}", "kind": "ara"}}}}]}}]"#
        ));
        assert_eq!(errors(&d), ["/tracks/0/devices/0/state/kind"]);
    }

    /// A note's modulations (6.7): one of `param` and `target`, any parameter of the track, at
    /// most once a note as it resolves (a promoted name and its device's parameter are one),
    /// offsets finite and in order; a name the track doesn't promote warned, kept.
    #[test]
    fn a_notes_modulations_name_each_parameter_once_as_it_resolves() {
        let notes = |modulations: &str| {
            doc(&format!(
                r#", "tracks": [{{"id": "trk_a",
                "devices": [{{"id": "dev_a", "role": "instrument", "plugin": "clap:x"}}],
                "parameters": [{{"name": "cutoff", "device": "dev_a", "param": "7"}}],
                "patterns": [{{"id": "pat_a", "length": 960, "events": [
                  {{"type": "note", "id": "evt_a", "at": 0, "length": 960, "pitch": 60,
                    "velocity": 0.8, "modulations": [{modulations}]}}]}}]}}]"#
            ))
        };
        let fine = notes(
            r#"{"param": "cutoff", "points": [{"at": 0, "value": -0.5}, {"at": 480, "value": 2}]},
               {"target": {"device": "dev_a", "param": "8"}, "points": [{"at": 0, "value": 3}]}"#,
        );
        let r = validate(&fine);
        assert!(r.is_valid(), "{:?}", r.issues);
        assert!(
            !r.issues.iter().any(|i| i.pointer.contains("/modulations")),
            "{:?}",
            r.issues
        );
        match &fine.tracks[0].patterns[0].events[0] {
            Event::Note(n) => assert_eq!(n.modulations.len(), 2),
            other => panic!("{other:?}"),
        }
        let twice = notes(
            r#"{"param": "cutoff", "points": [{"at": 0, "value": 1}]},
               {"target": {"device": "dev_a", "param": "7"}, "points": [{"at": 480, "value": 1}, {"at": 0, "value": 2}]},
               {"param": "x", "target": {"device": "dev_a", "param": "9"}, "points": []}"#,
        );
        let p = "/tracks/0/patterns/0/events/0/modulations";
        assert_eq!(
            errors(&twice),
            [
                format!("{p}/1"),
                format!("{p}/1/points/1/at"),
                format!("{p}/2"),
            ]
        );
        let kept = notes(
            r#"{"param": "resonance", "points": []},
               {"target": {"channel": "gain"}, "points": [{"at": 0, "value": 0.5}]}"#,
        );
        let r = validate(&kept);
        assert!(r.is_valid(), "{:?}", r.issues);
        let warned = |pointer: &str| r.warnings().any(|w| w.pointer == pointer);
        assert!(warned(&format!("{p}/0/param")));
        // Any parameter of the track: the channel's and a send's too.
        assert!(!warned(&format!("{p}/1/target")));
        // A point's bend within -1 and 1, its spread not negative.
        let shaped = notes(
            r#"{"target": {"channel": "pan"}, "points": [
                 {"at": 0, "value": 0, "curvature": -1, "spread": 0.2},
                 {"at": 240, "value": 0.5, "curvature": 1.5},
                 {"at": 480, "value": 1, "spread": -0.1}]}"#,
        );
        assert_eq!(
            errors(&shaped),
            [
                format!("{p}/0/points/1/curvature"),
                format!("{p}/0/points/2/spread"),
            ]
        );
    }

    #[test]
    fn the_smallest_document_is_valid() {
        let r = validate(&doc(""));
        assert!(r.is_valid(), "{:?}", r.issues);
        assert!(r.issues.is_empty());
    }

    #[test]
    fn forms() {
        assert!(is_file_name("Drum-loop_2.wav"));
        assert!(!is_file_name("a/b.wav"));
        assert!(!is_file_name(".wav"));
        assert!(!is_file_name("x.toolongext"));
        assert!(is_reference("audio/x.wav", "audio"));
        assert!(!is_reference("audio/../x.wav", "audio"));
        assert!(is_reference("plugins/states/8de1.clap", "plugins/states"));
        assert!(is_namespace("dk.mxm.newdawn"));
        assert!(!is_namespace("newdawn"));
        assert!(!is_namespace("Dk.mxm"));
        assert!(is_sha256(&"a".repeat(64)));
        assert!(!is_sha256(&"A".repeat(64)));
    }

    #[test]
    fn ids_must_be_unique_and_well_formed_and_never_master() {
        let d = doc(r#", "tracks": [{"id": "x"}, {"id": "x"}, {"id": "master"}, {"id": "a b"}]"#);
        let e = errors(&d);
        assert_eq!(e, ["/tracks/1/id", "/tracks/2/id", "/tracks/3/id"]);
    }

    #[test]
    fn a_zone_out_of_range_is_an_error_and_one_without_a_folder_a_warning() {
        let read = |zone: &str, nested: bool| {
            let member = format!(r#"{{"id": "trk_m", "zone": {zone}}}"#);
            let tracks = if nested {
                format!(r#"[{{"id": "trk_f", "children": [{member}]}}]"#)
            } else {
                format!("[{member}]")
            };
            let text = format!(
                r#"{{"format": "tutti", "version": "1.0", "generator": {{"name": "x"}},
                "ppq": 960, "tempo": [{{"at": 0, "bpm": 120}}],
                "meter": [{{"at": 0, "numerator": 4, "denominator": 4}}], "tracks": {tracks}}}"#
            );
            validate(&crate::read(text.as_bytes()).unwrap())
        };
        assert!(read(r#"{"keys": [36, 48], "transpose": -12, "choke": 16}"#, true).is_valid());
        for bad in [
            r#"{"keys": [48, 36]}"#,
            r#"{"keys": [0, 200]}"#,
            r#"{"velocities": [0.5, 0.2]}"#,
            r#"{"velocities": [0.0, 1.5]}"#,
            r#"{"transpose": 128}"#,
            r#"{"choke": 17}"#,
        ] {
            assert!(!read(bad, true).is_valid(), "{bad}");
        }
        let top = read(r#"{"keys": [36, 36]}"#, false);
        assert!(top.is_valid());
        assert!(top.warnings().any(|w| w.message.contains("has no folder")));
        assert_eq!(
            read("{}", false).warnings().count(),
            0,
            "a default zone is no zone"
        );
    }

    #[test]
    fn a_parts_fades_keep_a_pieces_rules_and_their_insides_fit_the_part() {
        let d = doc(
            r#", "tracks": [{"id": "a", "patterns": [{"id": "pa", "length": 3840}],
                "parts": [
                  {"id": "p1", "pattern": "pa", "at": 0, "length": 3840,
                   "fade_in": {"length": 960, "outside": 480, "shape": "equal_power"},
                   "fade_out": {"length": 1920, "outside": 960}},
                  {"id": "p2", "pattern": "pa", "at": 3840, "length": 960,
                   "fade_in": {"length": 480, "outside": 960},
                   "fade_out": {"length": 2880, "outside": 960}}]}]"#,
        );
        assert_eq!(
            errors(&d),
            ["/tracks/0/parts/1/fade_in", "/tracks/0/parts/1/fade_out"],
            "outside past the length, and an inside longer than the part"
        );
        // Past the ticks a document holds: the fade's own numbers are refused.
        let huge = doc(&format!(
            r#", "tracks": [{{"id": "a", "patterns": [{{"id": "pa", "length": 3840}}],
                "parts": [{{"id": "p1", "pattern": "pa", "at": 0, "length": {TICK_MAX},
                  "fade_in": {{"length": {}, "outside": 1}}}}]}}]"#,
            TICK_MAX + 1
        ));
        assert!(
            errors(&huge).contains(&"/tracks/0/parts/0/fade_in/length".to_owned()),
            "{:?}",
            errors(&huge)
        );
        let past = doc(&format!(
            r#", "tracks": [{{"id": "a", "patterns": [{{"id": "pa", "length": 3840}}],
                "parts": [{{"id": "p1", "pattern": "pa", "at": 0, "length": 3840,
                  "fade_out": {{"length": {0}, "outside": {0}}}}}]}}]"#,
            TICK_MAX + 1
        ));
        assert!(
            errors(&past).contains(&"/tracks/0/parts/0/fade_out/outside".to_owned()),
            "{:?}",
            errors(&past)
        );
        assert!(
            crate::features::features(&d)
                .iter()
                .any(|f| f.name == "part fades" && f.level == 0)
        );
    }

    #[test]
    fn a_part_plays_only_its_own_tracks_pattern_and_a_dangling_reference_only_warns() {
        let d = doc(
            r#", "tracks": [{"id": "a", "patterns": [{"id": "pa", "length": 960}]},
                           {"id": "b", "parts": [{"id": "p1", "pattern": "pa", "at": 0, "length": 960},
                                                 {"id": "p2", "pattern": "nope", "at": 0, "length": 960}]}]"#,
        );
        let r = validate(&d);
        assert_eq!(errors(&d), ["/tracks/1/parts/0/pattern"]);
        assert!(
            r.warnings()
                .any(|w| w.pointer == "/tracks/1/parts/1/pattern")
        );
    }

    #[test]
    fn routing_must_be_acyclic() {
        let d = doc(
            r#", "tracks": [{"id": "a", "channel": {"sends": [{"to": "b"}]}},
                           {"id": "b", "channel": {"destination": "a"}}]"#,
        );
        assert_eq!(errors(&d), ["/tracks"]);
        let fine =
            doc(r#", "tracks": [{"id": "a", "channel": {"sends": [{"to": "b"}]}}, {"id": "b"}]"#);
        assert!(validate(&fine).is_valid());
    }

    #[test]
    fn point_lists_are_strictly_increasing_and_bounds_hold() {
        let d = doc(
            r#", "key": [{"at": 0, "tonic": 0, "scale": "major"}, {"at": 0, "tonic": 12, "scale": "x"}]"#,
        );
        let e = errors(&d);
        assert!(
            e.contains(&"/key/1/at".to_owned()) && e.contains(&"/key/1/tonic".to_owned()),
            "{e:?}"
        );
        let d = doc(
            r#", "tracks": [{"id": "t", "patterns": [{"id": "p", "length": 960, "events": [
            {"type": "note", "id": "n", "at": 0, "length": 0, "pitch": 128, "velocity": 2}]}]}]"#,
        );
        let e = errors(&d);
        assert_eq!(
            e,
            [
                "/tracks/0/patterns/0/events/0/length",
                "/tracks/0/patterns/0/events/0/pitch",
                "/tracks/0/patterns/0/events/0/velocity"
            ]
        );
        let huge = doc(&format!(
            r#", "markers": [{{"id": "m", "at": {}}}]"#,
            TICK_MAX + 1
        ));
        assert_eq!(errors(&huge), ["/markers/0/at"]);
    }

    #[test]
    fn an_audio_piece_is_checked_whole() {
        let d = doc(
            r#", "files": [{"path": "audio/x.wav", "sha256": "0000000000000000000000000000000000000000000000000000000000000000", "bytes": 1}],
            "tracks": [{"id": "t", "patterns": [{"id": "p", "length": 960, "events": [
            {"type": "note", "id": "n", "at": 0, "length": 960, "pitch": 60, "velocity": 1, "audio": {
              "file": "audio/x.wav", "sha256": "0000000000000000000000000000000000000000000000000000000000000000",
              "sample_rate": 44100, "channels": 2, "frames": 100, "from": 0, "to": 100,
              "map": [{"frame": 0, "tick": 0}, {"frame": 50, "tick": 480}], "bpm": null}}]}]}]"#,
        );
        assert_eq!(errors(&d), ["/tracks/0/patterns/0/events/0/audio/bpm"]);
    }

    const HASH: &str = "0000000000000000000000000000000000000000000000000000000000000000";

    fn render(file: &str, devices: &str, extra: &str) -> String {
        let channels = if extra.contains("\"channels\"") {
            String::new()
        } else {
            r#""channels": 2, "#.to_owned()
        };
        format!(
            r#"{{"file": "{file}", "sha256": "{HASH}", "sample_rate": 48000, {channels}
               "frames": 96000, "devices": {devices}, "from": 0, "to": 3840,
               "fingerprint": "{HASH}"{extra}}}"#
        )
    }

    #[test]
    fn a_render_is_checked_on_its_own_and_in_its_document() {
        let d = doc(&format!(
            r#", "files": [{{"path": "renders/a.wav", "sha256": "{HASH}", "bytes": 1}}],
            "tracks": [{{"id": "t", "devices": [{{"id": "i", "role": "instrument", "plugin": "clap:x"}}],
              "renders": [{}, {}],
              "patterns": [{{"id": "p", "length": 3840, "renders": [{}]}}]}}]"#,
            render("renders/a.wav", r#"["i"]"#, ""),
            render(
                "renders/b.wav",
                r#"["i", "i", "gone"]"#,
                r#", "channels": 0"#
            ),
            render("renders/c.wav", r#"["i"]"#, r#", "bpm": 0"#),
        ));
        assert_eq!(
            errors(&d),
            [
                "/tracks/0/patterns/0/renders/0/bpm",
                "/tracks/0/renders/1/channels",
                "/tracks/0/renders/1/devices/1"
            ]
        );
        let r = validate(&d);
        let warned = |p: &str| r.warnings().any(|w| w.pointer == p);
        assert!(
            warned("/tracks/0/renders/1/devices/2"),
            "a device that isn't the track's"
        );
        assert!(
            warned("/tracks/0/renders/1/file"),
            "a file not in the index"
        );
        assert!(!warned("/tracks/0/renders/0/file"));
    }

    #[test]
    fn a_file_is_one_render_in_the_whole_document() {
        let d = doc(&format!(
            r#", "tracks": [{{"id": "t", "renders": [{}, {}],
                              "patterns": [{{"id": "p", "length": 3840, "renders": [{}]}}]}},
                            {{"id": "u", "renders": [{}]}}]"#,
            render("renders/a.wav", "[]", ""),
            render("renders/b.wav", "[]", ""),
            render("renders/a.wav", "[]", r#", "bpm": 120"#),
            render("renders/b.wav", "[]", ""),
        ));
        assert_eq!(
            errors(&d),
            [
                "/tracks/0/patterns/0/renders/0/file",
                "/tracks/1/renders/0/file"
            ]
        );
    }

    #[test]
    fn the_range_has_its_start_before_its_end() {
        assert!(
            validate(&doc(
                r#", "range": {"start": 0, "end": 3840, "loop": true}"#
            ))
            .is_valid()
        );
        assert_eq!(
            errors(&doc(r#", "range": {"start": 960, "end": 960}"#)),
            ["/range"]
        );
    }
}
