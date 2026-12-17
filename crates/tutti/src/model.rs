//! The model: the types a document deserialises into, in the spec's key order, every object
//! keeping the keys it does not know (`unknown`) and its `extensions`. Defaults are the spec's
//! (section 4): an absent key reads as its default, and a key at its default is left out when
//! written. Nothing here checks a value against its bounds: that is `validate`'s, so that a
//! document with a fault still loads and reports it.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::canon::utf16_cmp;
use crate::id::Id;

/// A key of an unknown field, ordered by UTF-16 code units, so unknown keys are written in JCS
/// order after the known ones.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(transparent)]
pub struct Key(pub String);

/// The name a [`Key`] serialises under: a JSON serialiser writes a newtype as the string it
/// holds, and [`crate::unknown`] tells an unknown key from a field's own name by it.
pub(crate) const KEY_NAME: &str = "tutti::Key";

impl Serialize for Key {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_newtype_struct(KEY_NAME, &self.0)
    }
}

impl PartialOrd for Key {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Key {
    fn cmp(&self, other: &Self) -> Ordering {
        utf16_cmp(&self.0, &other.0)
    }
}

/// The keys an object carried that this version does not know: kept and written back (spec 8.2).
pub type Unknown = BTreeMap<Key, Value>;

/// Vendor data by namespace (spec 8.1).
pub type Extensions = BTreeMap<String, Value>;

/// Ticks: integer musical time at `ppq` per quarter note (spec 5.2).
pub type Ticks = i64;

fn is_false(b: &bool) -> bool {
    !*b
}

fn is_true(b: &bool) -> bool {
    *b
}

fn r#true() -> bool {
    true
}

fn is_zero(x: &f64) -> bool {
    *x == 0.0
}

fn is_one(x: &f64) -> bool {
    *x == 1.0
}

fn one() -> f64 {
    1.0
}

fn is_zero_ticks(t: &Ticks) -> bool {
    *t == 0
}

fn is_empty_string(s: &str) -> bool {
    s.is_empty()
}

// --- the document ----------------------------------------------------------------------------

/// A whole project: the manifest first, then the music (spec 3).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Document {
    pub format: String,
    pub version: String,
    #[serde(default, skip_serializing_if = "is_default_min_version")]
    pub min_version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spec: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schema: Option<String>,
    pub generator: Generator,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extensions_used: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extensions_required: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<FileEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dependencies: Vec<Dependency>,
    #[serde(default, skip_serializing_if = "Metadata::is_empty")]
    pub metadata: Metadata,
    pub ppq: u32,
    pub tempo: Vec<TempoPoint>,
    pub meter: Vec<MeterPoint>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub key: Vec<KeyPoint>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub markers: Vec<Marker>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<Range>,
    #[serde(default, skip_serializing_if = "Master::is_default")]
    pub master: Master,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tracks: Vec<Track>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scenes: Vec<Scene>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub plugin_documents: Vec<PluginDocument>,
    #[serde(default, skip_serializing_if = "Extensions::is_empty")]
    pub extensions: Extensions,
    #[serde(flatten)]
    pub unknown: Unknown,
}

impl Document {
    /// An empty project at 120 bpm in 4/4, `ppq` 960, written by `generator`.
    pub fn new(generator: Generator) -> Self {
        Self {
            format: crate::FORMAT.to_owned(),
            version: crate::VERSION.to_owned(),
            min_version: None,
            about: Some(crate::ABOUT.to_owned()),
            spec: Some(crate::SPEC_URL.to_owned()),
            schema: Some(crate::SCHEMA_URL.to_owned()),
            generator,
            extensions_used: Vec::new(),
            extensions_required: Vec::new(),
            files: Vec::new(),
            dependencies: Vec::new(),
            metadata: Metadata::default(),
            ppq: 960,
            tempo: vec![TempoPoint {
                at: 0,
                bpm: 120.0,
                curve: Curve::Hold,
                unknown: Unknown::new(),
            }],
            meter: vec![MeterPoint {
                at: 0,
                numerator: 4,
                denominator: 4,
                unknown: Unknown::new(),
            }],
            key: Vec::new(),
            markers: Vec::new(),
            range: None,
            master: Master::default(),
            tracks: Vec::new(),
            scenes: Vec::new(),
            plugin_documents: Vec::new(),
            extensions: Extensions::new(),
            unknown: Unknown::new(),
        }
    }

    /// The `major.minor` of `version`, when it has that form.
    pub fn version_parts(&self) -> Option<(u32, u32)> {
        version_parts(&self.version)
    }

    /// Puts every set of identified objects in its canonical order (spec 3.1): patterns, parts,
    /// events, automation lanes, markers and scenes by id; renders, a track's and a pattern's,
    /// by file; `files` by path;
    /// `dependencies` by id; sends by destination; params by id; overrides by param. Ordered
    /// lists (tracks, children, devices, points) are left as they are.
    pub fn normalise(&mut self) {
        self.files.sort_by(|a, b| a.path.cmp(&b.path));
        self.dependencies.sort_by(|a, b| a.id.cmp(&b.id));
        self.markers.sort_by(|a, b| a.id.cmp(&b.id));
        self.scenes.sort_by(|a, b| a.id.cmp(&b.id));
        for document in &mut self.plugin_documents {
            document.plugins.sort();
        }
        self.plugin_documents
            .sort_by(|a, b| (&a.factory, &a.api).cmp(&(&b.factory, &b.api)));
        self.master.normalise();
        for track in &mut self.tracks {
            track.normalise();
        }
    }

    /// Every track in the tree, parents before children, in display order.
    pub fn all_tracks(&self) -> Vec<&Track> {
        fn walk<'a>(tracks: &'a [Track], out: &mut Vec<&'a Track>) {
            for t in tracks {
                out.push(t);
                walk(&t.children, out);
            }
        }
        let mut out = Vec::new();
        walk(&self.tracks, &mut out);
        out
    }

    /// The track with this id, wherever it is in the tree.
    pub fn track(&self, id: &Id) -> Option<&Track> {
        self.all_tracks().into_iter().find(|track| &track.id == id)
    }

    /// The track with this id, wherever it is in the tree, to change.
    pub fn track_mut(&mut self, id: &Id) -> Option<&mut Track> {
        fn find<'a>(tracks: &'a mut [Track], id: &Id) -> Option<&'a mut Track> {
            for track in tracks {
                if &track.id == id {
                    return Some(track);
                }
                if let Some(found) = find(&mut track.children, id) {
                    return Some(found);
                }
            }
            None
        }
        find(&mut self.tracks, id)
    }
}

/// A `min_version` of `<major>.0` is the default (spec 3.2) and is left out when written.
fn is_default_min_version(min: &Option<String>) -> bool {
    match min {
        None => true,
        Some(v) => version_parts(v).is_some_and(|(_, minor)| minor == 0),
    }
}

/// `major.minor` of a version string.
pub fn version_parts(version: &str) -> Option<(u32, u32)> {
    let (major, minor) = version.split_once('.')?;
    Some((major.parse().ok()?, minor.parse().ok()?))
}

/// The last program that wrote the document (spec 3.2).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Generator {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(flatten)]
    pub unknown: Unknown,
}

impl Generator {
    pub fn new(name: &str, version: &str, url: &str) -> Self {
        Self {
            name: name.to_owned(),
            version: Some(version.to_owned()),
            url: Some(url.to_owned()),
            unknown: Unknown::new(),
        }
    }
}

/// An entry of the files index (spec 3.4).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileEntry {
    pub path: String,
    pub sha256: String,
    pub bytes: u64,
    #[serde(flatten)]
    pub unknown: Unknown,
}

/// What the project needs beyond its folder (spec 3.5).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Dependency {
    pub id: String,
    pub kind: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vendor: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repository: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub formats: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub platforms: Vec<String>,
    #[serde(flatten)]
    pub unknown: Unknown,
}

impl Dependency {
    /// A plugin the project needs, by its id in the scheme form of spec 7.2 and the name it shows.
    pub fn plugin(id: &str, name: &str) -> Self {
        Self {
            id: id.to_owned(),
            kind: "plugin".to_owned(),
            name: name.to_owned(),
            ..Self::default()
        }
    }
}

/// Who and what the project is (spec 3.2).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Metadata {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artist: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub album: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub year: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub genre: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copyright: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created: Option<String>,
    #[serde(flatten)]
    pub unknown: Unknown,
}

impl Metadata {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

// --- time --------------------------------------------------------------------------------------

/// How a value runs from a point to the next (spec 5.2, 6.8). An unknown name reads as
/// `Other`, kept as read and played as the fallback.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Curve {
    Hold,
    Linear,
    #[serde(untagged)]
    Other(String),
}

impl Curve {
    fn is_hold(&self) -> bool {
        *self == Curve::Hold
    }

    fn is_linear(&self) -> bool {
        *self == Curve::Linear
    }

    /// What a reader plays: `linear` for a name it does not know (spec 5.2, 6.8).
    pub fn effective(&self) -> Curve {
        match self {
            Curve::Hold => Curve::Hold,
            _ => Curve::Linear,
        }
    }
}

/// A point of the tempo map (spec 5.2).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TempoPoint {
    pub at: Ticks,
    pub bpm: f64,
    #[serde(default = "hold", skip_serializing_if = "Curve::is_hold")]
    pub curve: Curve,
    #[serde(flatten)]
    pub unknown: Unknown,
}

impl TempoPoint {
    /// A tempo from `at`, held to the next point.
    pub fn new(at: Ticks, bpm: f64) -> Self {
        Self {
            at,
            bpm,
            curve: Curve::Hold,
            unknown: Unknown::new(),
        }
    }
}

fn hold() -> Curve {
    Curve::Hold
}

fn linear() -> Curve {
    Curve::Linear
}

/// A point of the meter map (spec 5.3).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MeterPoint {
    pub at: Ticks,
    pub numerator: u32,
    pub denominator: u32,
    #[serde(flatten)]
    pub unknown: Unknown,
}

impl MeterPoint {
    /// A bar of `numerator/denominator` from `at`.
    pub fn new(at: Ticks, numerator: u32, denominator: u32) -> Self {
        Self {
            at,
            numerator,
            denominator,
            unknown: Unknown::new(),
        }
    }
}

/// A scale: a name from the spec's list, or a custom set of semitones above the tonic.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Scale {
    Named(String),
    Custom { custom: Vec<u8> },
}

/// A point of the key map (spec 5.4).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyPoint {
    pub at: Ticks,
    pub tonic: u8,
    pub scale: Scale,
    #[serde(flatten)]
    pub unknown: Unknown,
}

/// A pattern's own key (spec 6.5).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PatternKey {
    pub tonic: u8,
    pub scale: Scale,
    #[serde(flatten)]
    pub unknown: Unknown,
}

/// A named point or section (spec 6.9).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Marker {
    pub id: Id,
    pub at: Ticks,
    #[serde(default, skip_serializing_if = "is_empty_string")]
    pub name: String,
    #[serde(default = "marker_kind", skip_serializing_if = "is_marker")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<Ticks>,
    #[serde(default, skip_serializing_if = "Extensions::is_empty")]
    pub extensions: Extensions,
    #[serde(flatten)]
    pub unknown: Unknown,
}

fn marker_kind() -> String {
    "marker".to_owned()
}

fn is_marker(kind: &str) -> bool {
    kind == "marker"
}

/// The span the user marks on the timeline (spec 3.6): what playback loops over when `loop` is
/// on, and what an export covers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Range {
    pub start: Ticks,
    pub end: Ticks,
    #[serde(default, skip_serializing_if = "is_false")]
    pub r#loop: bool,
    #[serde(flatten)]
    pub unknown: Unknown,
}

impl Range {
    /// The span from `start` to `end`, playback not looping over it.
    pub fn new(start: Ticks, end: Ticks) -> Self {
        Self {
            start,
            end,
            r#loop: false,
            unknown: Unknown::new(),
        }
    }
}

// --- tracks and channels -----------------------------------------------------------------------

/// The master channel (spec 6.3).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Master {
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub gain: f64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub pan: f64,
    #[serde(default, skip_serializing_if = "is_false")]
    pub mute: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub devices: Vec<Device>,
    /// Its gain over the song (spec 6.3), strictly increasing in `at`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub automation: Vec<Point>,
    #[serde(default, skip_serializing_if = "Extensions::is_empty")]
    pub extensions: Extensions,
    #[serde(flatten)]
    pub unknown: Unknown,
}

impl Default for Master {
    fn default() -> Self {
        Self {
            gain: 1.0,
            pan: 0.0,
            mute: false,
            devices: Vec::new(),
            automation: Vec::new(),
            extensions: Extensions::new(),
            unknown: Unknown::new(),
        }
    }
}

impl Master {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// The master's gain at a tick of the song (spec 6.3): its automation's value there, its
    /// first point's before it and its last's after it; `gain` with no points.
    pub fn gain_at(&self, tick: f64) -> f64 {
        crate::time::curve_value(&self.automation, tick).unwrap_or(self.gain)
    }

    fn normalise(&mut self) {
        for device in &mut self.devices {
            device.normalise();
        }
    }
}

/// A track and its channel (spec 6.1).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub id: Id,
    #[serde(default, skip_serializing_if = "is_empty_string")]
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<Track>,
    #[serde(default, skip_serializing_if = "Channel::is_default")]
    pub channel: Channel,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub devices: Vec<Device>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parameters: Vec<Promoted>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drum_map: Option<Vec<Lane>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zone: Option<Zone>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub patterns: Vec<Pattern>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<Part>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub renders: Vec<Render>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub slots: Vec<Slot>,
    #[serde(default, skip_serializing_if = "Extensions::is_empty")]
    pub extensions: Extensions,
    #[serde(flatten)]
    pub unknown: Unknown,
}

impl Track {
    /// A track with nothing on it.
    pub fn new(id: Id, name: &str) -> Self {
        Self {
            id,
            name: name.to_owned(),
            color: None,
            children: Vec::new(),
            channel: Channel::default(),
            devices: Vec::new(),
            parameters: Vec::new(),
            drum_map: None,
            zone: None,
            patterns: Vec::new(),
            parts: Vec::new(),
            renders: Vec::new(),
            slots: Vec::new(),
            extensions: Extensions::new(),
            unknown: Unknown::new(),
        }
    }

    fn normalise(&mut self) {
        self.channel.sends.sort_by(|a, b| a.to.cmp(&b.to));
        for device in &mut self.devices {
            device.normalise();
        }
        self.patterns.sort_by(|a, b| a.id.cmp(&b.id));
        for pattern in &mut self.patterns {
            pattern.events.sort_by(|a, b| a.id().cmp(b.id()));
            pattern.renders.sort_by(|a, b| a.file.cmp(&b.file));
        }
        self.parts.sort_by(|a, b| a.id.cmp(&b.id));
        self.renders.sort_by(|a, b| a.file.cmp(&b.file));
        for child in &mut self.children {
            child.normalise();
        }
    }
}

/// The mixer strip (spec 6.2).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Channel {
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub gain: f64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub pan: f64,
    #[serde(default, skip_serializing_if = "is_false")]
    pub mute: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub solo: bool,
    #[serde(default = "two", skip_serializing_if = "is_two")]
    pub channels: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub destination: Option<Id>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sends: Vec<Send>,
    #[serde(flatten)]
    pub unknown: Unknown,
}

fn two() -> u32 {
    2
}

fn is_two(n: &u32) -> bool {
    *n == 2
}

impl Default for Channel {
    fn default() -> Self {
        Self {
            gain: 1.0,
            pan: 0.0,
            mute: false,
            solo: false,
            channels: 2,
            destination: None,
            sends: Vec::new(),
            unknown: Unknown::new(),
        }
    }
}

impl Channel {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// A send to another track (spec 6.2).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Send {
    pub to: Id,
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub gain: f64,
    #[serde(default, skip_serializing_if = "is_false")]
    pub pre_fader: bool,
    #[serde(default = "r#true", skip_serializing_if = "is_true")]
    pub enabled: bool,
    #[serde(flatten)]
    pub unknown: Unknown,
}

/// A promoted parameter (spec 6.8).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Promoted {
    pub name: String,
    pub device: Id,
    pub param: String,
    #[serde(flatten)]
    pub unknown: Unknown,
}

impl Promoted {
    /// A device's parameter `param` under the short name `name` (spec 6.8).
    pub fn new(name: &str, device: Id, param: &str) -> Self {
        Self {
            name: name.to_owned(),
            device,
            param: param.to_owned(),
            unknown: Unknown::new(),
        }
    }
}

/// A drum lane (spec 6.11).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lane {
    pub pitch: u8,
    #[serde(default, skip_serializing_if = "is_empty_string")]
    pub name: String,
    #[serde(flatten)]
    pub unknown: Unknown,
}

/// Which of its folder's notes a member receives, transposed by how much, and its choke group
/// (spec 6.12).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Zone {
    /// The pitches received, both ends in.
    #[serde(default = "all_keys", skip_serializing_if = "is_all_keys")]
    pub keys: [u8; 2],
    /// The velocities received, both ends in.
    #[serde(default = "all_velocities", skip_serializing_if = "is_all_velocities")]
    pub velocities: [f64; 2],
    /// Semitones added to a received note's pitch.
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub transpose: i32,
    /// The choke group among the folder's members; 0 is none.
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub choke: u8,
    #[serde(default, skip_serializing_if = "Extensions::is_empty")]
    pub extensions: Extensions,
    #[serde(flatten)]
    pub unknown: Unknown,
}

/// The most choke groups a folder's members take (spec 6.12).
pub const CHOKE_GROUPS: u8 = 16;

fn all_keys() -> [u8; 2] {
    [0, 127]
}

fn is_all_keys(k: &[u8; 2]) -> bool {
    *k == [0, 127]
}

fn all_velocities() -> [f64; 2] {
    [0.0, 1.0]
}

fn is_all_velocities(v: &[f64; 2]) -> bool {
    *v == [0.0, 1.0]
}

fn is_zero_i32(v: &i32) -> bool {
    *v == 0
}

fn is_zero_u8(v: &u8) -> bool {
    *v == 0
}

impl Default for Zone {
    fn default() -> Self {
        Self {
            keys: all_keys(),
            velocities: all_velocities(),
            transpose: 0,
            choke: 0,
            extensions: Extensions::new(),
            unknown: Unknown::new(),
        }
    }
}

impl Zone {
    /// Every key, every velocity, no transpose, no choke: the same as no zone.
    pub fn is_default(&self) -> bool {
        *self == Zone::default()
    }

    /// The pitch a note of the folder's at `pitch` and `velocity` arrives at, or none when this
    /// zone doesn't receive it or its transpose takes it past 0 or 127.
    pub fn pass(&self, pitch: u8, velocity: f64) -> Option<u8> {
        let [lo, hi] = self.keys;
        let [vlo, vhi] = self.velocities;
        if pitch < lo || pitch > hi || velocity < vlo || velocity > vhi {
            return None;
        }
        u8::try_from(pitch as i32 + self.transpose)
            .ok()
            .filter(|p| *p <= 127)
    }
}

// --- devices -----------------------------------------------------------------------------------

/// A device in a chain (spec 7.1).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Device {
    pub id: Id,
    pub role: String,
    #[serde(default, skip_serializing_if = "is_empty_string")]
    pub name: String,
    pub plugin: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<Alias>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<StateRef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub params: Vec<Param>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub overrides: Vec<Override>,
    #[serde(default = "r#true", skip_serializing_if = "is_true")]
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Extensions::is_empty")]
    pub extensions: Extensions,
    #[serde(flatten)]
    pub unknown: Unknown,
}

impl Device {
    /// A device in its role (`instrument`, `note_effect`, `audio_effect`, `analyzer`), playing
    /// `plugin` in the scheme form of spec 7.2, with no state yet: on, as the spec's default is.
    pub fn new(id: Id, role: &str, plugin: &str) -> Self {
        Self {
            id,
            role: role.to_owned(),
            name: String::new(),
            plugin: plugin.to_owned(),
            aliases: Vec::new(),
            state: None,
            params: Vec::new(),
            overrides: Vec::new(),
            enabled: true,
            extensions: Extensions::new(),
            unknown: Unknown::new(),
        }
    }

    fn normalise(&mut self) {
        self.params.sort_by(|a, b| a.id.cmp(&b.id));
        self.overrides.sort_by(|a, b| a.param.cmp(&b.param));
    }

    /// The role a reader plays: `audio_effect`, bypassed, for a role it does not know (spec 7.1).
    pub fn effective_role(&self) -> Role {
        match self.role.as_str() {
            "instrument" => Role::Instrument,
            "note_effect" => Role::NoteEffect,
            "audio_effect" => Role::AudioEffect,
            "analyzer" => Role::Analyzer,
            _ => Role::Unknown,
        }
    }
}

/// A device's place in the chain (spec 7.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Instrument,
    NoteEffect,
    AudioEffect,
    Analyzer,
    /// A role this version does not know: treated as an audio effect, bypassed.
    Unknown,
}

/// The same plugin in another format (spec 7.2).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Alias {
    pub plugin: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub state_compatible: bool,
    #[serde(flatten)]
    pub unknown: Unknown,
}

/// A state sidecar (spec 7.4): `plugins/states/<sha256>.<kind>`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StateRef {
    pub sha256: String,
    pub kind: String,
    #[serde(flatten)]
    pub unknown: Unknown,
}

impl StateRef {
    /// The sidecar's reference, `plugins/states/<sha256>.<kind>`.
    pub fn path(&self) -> String {
        format!("plugins/states/{}.{}", self.sha256, self.kind)
    }
}

/// One parameter of the snapshot (spec 7.3).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Param {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub value: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub normalized: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(flatten)]
    pub unknown: Unknown,
}

/// A value applied after the state (spec 7.5).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Override {
    pub param: String,
    pub value: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub normalized: Option<f64>,
    #[serde(flatten)]
    pub unknown: Unknown,
}

/// What an audio file holds, as a render states it inline (spec 7.7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AudioFacts {
    pub sample_rate: u32,
    pub channels: u32,
    pub frames: u64,
}

/// A track render (spec 7.7): what the listed devices made of the track from `from` to `to`
/// (absolute ticks), before the fader, exactly that long.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Render {
    pub file: String,
    pub sha256: String,
    #[serde(default, skip_serializing_if = "is_empty_string")]
    pub name: String,
    pub sample_rate: u32,
    pub channels: u32,
    pub frames: u64,
    pub devices: Vec<Id>,
    pub from: Ticks,
    pub to: Ticks,
    pub fingerprint: String,
    #[serde(default, skip_serializing_if = "Extensions::is_empty")]
    pub extensions: Extensions,
    #[serde(flatten)]
    pub unknown: Unknown,
}

impl Render {
    /// A render of `devices` from `from` to `to`, in the file `file` (`renders/<name>`) holding
    /// `facts`, unnamed; its `fingerprint` is the caller's to set
    /// ([`crate::render::render_fingerprint`]).
    pub fn new(
        file: &str,
        sha256: &str,
        facts: AudioFacts,
        devices: Vec<Id>,
        from: Ticks,
        to: Ticks,
    ) -> Self {
        Self {
            file: file.to_owned(),
            sha256: sha256.to_owned(),
            name: String::new(),
            sample_rate: facts.sample_rate,
            channels: facts.channels,
            frames: facts.frames,
            devices,
            from,
            to,
            fingerprint: String::new(),
            extensions: Extensions::new(),
            unknown: Unknown::new(),
        }
    }

    /// The file's facts as the render states them.
    pub fn facts(&self) -> AudioFacts {
        AudioFacts {
            sample_rate: self.sample_rate,
            channels: self.channels,
            frames: self.frames,
        }
    }
}

/// A pattern render (spec 7.7): the pattern alone, once from `from` to `to` (pattern ticks) at
/// `bpm`, through the listed devices from rest, exactly that long.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PatternRender {
    pub file: String,
    pub sha256: String,
    #[serde(default, skip_serializing_if = "is_empty_string")]
    pub name: String,
    pub sample_rate: u32,
    pub channels: u32,
    pub frames: u64,
    pub devices: Vec<Id>,
    pub from: Ticks,
    pub to: Ticks,
    pub bpm: f64,
    pub fingerprint: String,
    #[serde(default, skip_serializing_if = "Extensions::is_empty")]
    pub extensions: Extensions,
    #[serde(flatten)]
    pub unknown: Unknown,
}

impl PatternRender {
    /// A render of `devices` playing the pattern from `from` to `to` at `bpm`, as
    /// [`Render::new`]; its `fingerprint` is the caller's to set
    /// ([`crate::render::pattern_render_fingerprint`]).
    pub fn new(
        file: &str,
        sha256: &str,
        facts: AudioFacts,
        devices: Vec<Id>,
        from: Ticks,
        to: Ticks,
        bpm: f64,
    ) -> Self {
        Self {
            file: file.to_owned(),
            sha256: sha256.to_owned(),
            name: String::new(),
            sample_rate: facts.sample_rate,
            channels: facts.channels,
            frames: facts.frames,
            devices,
            from,
            to,
            bpm,
            fingerprint: String::new(),
            extensions: Extensions::new(),
            unknown: Unknown::new(),
        }
    }

    /// The file's facts as the render states them.
    pub fn facts(&self) -> AudioFacts {
        AudioFacts {
            sample_rate: self.sample_rate,
            channels: self.channels,
            frames: self.frames,
        }
    }
}

// --- patterns, parts, events -------------------------------------------------------------------

/// Reusable content (spec 6.5).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pattern {
    pub id: Id,
    #[serde(default, skip_serializing_if = "is_empty_string")]
    pub name: String,
    pub length: Ticks,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<PatternKey>,
    /// An automation pattern: `param` events alone (spec 6.5, 6.8).
    #[serde(default, skip_serializing_if = "is_false")]
    pub automation: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub events: Vec<Event>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub renders: Vec<PatternRender>,
    #[serde(default, skip_serializing_if = "Extensions::is_empty")]
    pub extensions: Extensions,
    #[serde(flatten)]
    pub unknown: Unknown,
}

impl Pattern {
    /// An empty pattern `length` ticks long.
    pub fn new(id: Id, length: Ticks) -> Self {
        Self {
            id,
            name: String::new(),
            length,
            key: None,
            automation: false,
            events: Vec::new(),
            renders: Vec::new(),
            extensions: Extensions::new(),
            unknown: Unknown::new(),
        }
    }
}

/// A window on a pattern, placed on a track (spec 6.6).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Part {
    pub id: Id,
    pub pattern: Id,
    pub at: Ticks,
    pub length: Ticks,
    #[serde(default, skip_serializing_if = "is_zero_ticks")]
    pub offset: Ticks,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub r#loop: Option<LoopRange>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub mute: bool,
    /// A fade over the part's audio pieces at its start, shaped as a piece's (spec 6.6).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fade_in: Option<Fade>,
    /// Likewise at its end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fade_out: Option<Fade>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Extensions::is_empty")]
    pub extensions: Extensions,
    #[serde(flatten)]
    pub unknown: Unknown,
}

impl Part {
    /// The pattern `pattern` from its start, at `at` on the track, for `length` ticks, once.
    pub fn new(id: Id, pattern: Id, at: Ticks, length: Ticks) -> Self {
        Self {
            id,
            pattern,
            at,
            length,
            offset: 0,
            r#loop: None,
            mute: false,
            fade_in: None,
            fade_out: None,
            name: None,
            extensions: Extensions::new(),
            unknown: Unknown::new(),
        }
    }
}

/// A loop inside a pattern, in pattern ticks (spec 6.6, 6.10).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoopRange {
    pub start: Ticks,
    pub end: Ticks,
    #[serde(flatten)]
    pub unknown: Unknown,
}

impl LoopRange {
    /// Pattern ticks `start..end` played over and over (spec 6.6).
    pub fn new(start: Ticks, end: Ticks) -> Self {
        Self {
            start,
            end,
            unknown: Unknown::new(),
        }
    }
}

/// An event of a pattern (spec 6.7): a known kind, or one this version does not know, kept
/// whole and played as nothing. A note is the common case and the largest variant; boxing it
/// would cost an allocation per note for nothing.
#[derive(Clone, Debug, PartialEq)]
#[allow(clippy::large_enum_variant)]
pub enum Event {
    Note(Note),
    Chord(Chord),
    Param(ParamEvent),
    /// An event whose `type` this version does not know, as read.
    Unknown(serde_json::Map<String, Value>),
}

impl Event {
    /// The event's id, or an empty string for an unknown event without one.
    pub fn id(&self) -> &str {
        match self {
            Event::Note(e) => e.id.as_str(),
            Event::Chord(e) => e.id.as_str(),
            Event::Param(e) => e.id.as_str(),
            Event::Unknown(map) => map.get("id").and_then(Value::as_str).unwrap_or(""),
        }
    }

    /// Where the event starts, in pattern ticks, when it says.
    pub fn at(&self) -> Option<Ticks> {
        match self {
            Event::Note(e) => Some(e.at),
            Event::Chord(e) => Some(e.at),
            Event::Param(e) => Some(e.at),
            Event::Unknown(map) => map.get("at").and_then(Value::as_i64),
        }
    }

    /// The `type` as read.
    pub fn kind(&self) -> &str {
        match self {
            Event::Note(_) => "note",
            Event::Chord(_) => "chord",
            Event::Param(_) => "param",
            Event::Unknown(map) => map.get("type").and_then(Value::as_str).unwrap_or(""),
        }
    }
}

/// The known kinds, tagged by `type`, for serde.
#[derive(Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
#[allow(clippy::large_enum_variant)]
enum KnownEvent {
    Note(Note),
    Chord(Chord),
    Param(ParamEvent),
}

impl Serialize for Event {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Event::Note(e) => KnownEvent::Note(e.clone()).serialize(serializer),
            Event::Chord(e) => KnownEvent::Chord(e.clone()).serialize(serializer),
            Event::Param(e) => KnownEvent::Param(e.clone()).serialize(serializer),
            Event::Unknown(map) => map.serialize(serializer),
        }
    }
}

impl<'de> Deserialize<'de> for Event {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = Value::deserialize(deserializer)?;
        let map = match value {
            Value::Object(map) => map,
            other => {
                return Err(serde::de::Error::custom(format!(
                    "an event is an object, not {other}"
                )));
            }
        };
        match map.get("type").and_then(Value::as_str) {
            Some("note" | "chord" | "param") => {
                let known: KnownEvent =
                    serde_json::from_value(Value::Object(map)).map_err(serde::de::Error::custom)?;
                Ok(match known {
                    KnownEvent::Note(e) => Event::Note(e),
                    KnownEvent::Chord(e) => Event::Chord(e),
                    KnownEvent::Param(e) => Event::Param(e),
                })
            }
            _ => Ok(Event::Unknown(map)),
        }
    }
}

/// A note (spec 6.7).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Note {
    pub id: Id,
    pub at: Ticks,
    pub length: Ticks,
    pub pitch: u8,
    pub velocity: f64,
    #[serde(default = "half", skip_serializing_if = "is_half")]
    pub release: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expressions: Option<Expressions>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modulations: Vec<Modulation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio: Option<AudioPiece>,
    #[serde(default, skip_serializing_if = "Extensions::is_empty")]
    pub extensions: Extensions,
    #[serde(flatten)]
    pub unknown: Unknown,
}

impl Note {
    /// A note of `pitch` from `at` for `length` ticks at `velocity` (0 to 1), released at the
    /// spec's default.
    pub fn new(id: Id, at: Ticks, length: Ticks, pitch: u8, velocity: f64) -> Self {
        Self {
            id,
            at,
            length,
            pitch,
            velocity,
            release: half(),
            expressions: None,
            modulations: Vec::new(),
            audio: None,
            extensions: Extensions::new(),
            unknown: Unknown::new(),
        }
    }
}

fn half() -> f64 {
    0.5
}

fn is_half(x: &f64) -> bool {
    *x == 0.5
}

/// Per-note curves, each relative to the note's start (spec 6.7).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Expressions {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pitch: Vec<Point>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pressure: Vec<Point>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub timbre: Vec<Point>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub volume: Vec<Point>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pan: Vec<Point>,
    #[serde(flatten)]
    pub unknown: Unknown,
}

/// A note's own modulation of a parameter of its track (spec 6.7): the parameter, named as a
/// `param` event names it, and a curve of plain offsets added to it while the note plays, per note
/// where the instrument can take it, else as one value the latest note sets.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Modulation {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub param: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<Target>,
    pub points: Vec<Point>,
    #[serde(flatten)]
    pub unknown: Unknown,
}

impl Modulation {
    /// A promoted parameter's modulation by `points`.
    pub fn named(param: &str, points: Vec<Point>) -> Self {
        Self {
            param: Some(param.to_owned()),
            points,
            ..Self::default()
        }
    }

    /// A device parameter's modulation by `points`.
    pub fn device(device: Id, param: &str, points: Vec<Point>) -> Self {
        Self {
            target: Some(Target::device(device, param)),
            points,
            ..Self::default()
        }
    }
}

/// A point of a value curve (spec 6.3, 6.7): `curvature` bends a `linear` segment from it (−1 to
/// 1, 0 straight), `spread` lets a note's curve land anywhere within `value ± spread` each time
/// the note plays (0 or more; a note's curves alone).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub at: Ticks,
    pub value: f64,
    #[serde(default = "linear", skip_serializing_if = "Curve::is_linear")]
    pub curve: Curve,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub curvature: f64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub spread: f64,
    #[serde(flatten)]
    pub unknown: Unknown,
}

impl Point {
    /// A point with no curvature, spread or unknown keys.
    pub fn new(at: Ticks, value: f64, curve: Curve) -> Self {
        Self {
            at,
            value,
            curve,
            curvature: 0.0,
            spread: 0.0,
            unknown: Unknown::new(),
        }
    }
}

/// Frames of a file placed in a pattern (spec 5.5, 6.7).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AudioPiece {
    pub file: String,
    pub sha256: String,
    pub sample_rate: u32,
    pub channels: u32,
    pub frames: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub from: u64,
    pub to: u64,
    pub map: Vec<MapPoint>,
    pub bpm: Option<f64>,
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub gain: f64,
    #[serde(default, skip_serializing_if = "is_false")]
    pub polarity: bool,
    #[serde(default = "as_recorded", skip_serializing_if = "is_as_recorded")]
    pub channel_mode: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fade_in: Option<Fade>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fade_out: Option<Fade>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub reverse: bool,
    /// How many times as fast as recorded the file plays, its pitch following (spec 5.5): 1 as
    /// recorded, 2 an octave up.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub speed: f64,
    #[serde(default, skip_serializing_if = "Extensions::is_empty")]
    pub extensions: Extensions,
    #[serde(flatten)]
    pub unknown: Unknown,
}

fn as_recorded() -> String {
    "as_recorded".to_owned()
}

fn is_as_recorded(mode: &str) -> bool {
    mode == "as_recorded"
}

/// A point of an audio piece's map (spec 5.5).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapPoint {
    pub frame: u64,
    pub tick: Ticks,
    #[serde(flatten)]
    pub unknown: Unknown,
}

/// A fade at one edge of a piece (spec 6.7) or of a part (6.6).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fade {
    pub length: Ticks,
    #[serde(default, skip_serializing_if = "is_zero_ticks")]
    pub outside: Ticks,
    #[serde(default = "linear_shape", skip_serializing_if = "is_linear_shape")]
    pub shape: String,
    #[serde(flatten)]
    pub unknown: Unknown,
}

fn linear_shape() -> String {
    "linear".to_owned()
}

fn is_linear_shape(shape: &str) -> bool {
    shape == "linear"
}

/// A chord with its voicing (spec 6.7).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Chord {
    pub id: Id,
    pub at: Ticks,
    pub length: Ticks,
    pub root: u8,
    pub quality: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bass: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbol: Option<String>,
    pub notes: Vec<u8>,
    #[serde(default = "point_eight", skip_serializing_if = "is_point_eight")]
    pub velocity: f64,
    #[serde(default, skip_serializing_if = "Extensions::is_empty")]
    pub extensions: Extensions,
    #[serde(flatten)]
    pub unknown: Unknown,
}

fn point_eight() -> f64 {
    0.8
}

fn is_point_eight(x: &f64) -> bool {
    *x == 0.8
}

/// A parameter set at a point in a pattern (spec 6.7): exactly one of `param`, a promoted name,
/// and `target`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ParamEvent {
    pub id: Id,
    pub at: Ticks,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub param: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<Target>,
    pub value: f64,
    /// How the value runs to the next event of the same target in the pattern.
    #[serde(default = "hold", skip_serializing_if = "Curve::is_hold")]
    pub curve: Curve,
    #[serde(default, skip_serializing_if = "Extensions::is_empty")]
    pub extensions: Extensions,
    #[serde(flatten)]
    pub unknown: Unknown,
}

impl ParamEvent {
    /// A promoted parameter's value at `at`, held to the next event.
    pub fn named(id: Id, at: Ticks, param: &str, value: f64) -> Self {
        Self {
            id,
            at,
            param: Some(param.to_owned()),
            target: None,
            value,
            curve: Curve::Hold,
            extensions: Extensions::new(),
            unknown: Unknown::new(),
        }
    }

    /// A target's value at `at`, held to the next event.
    pub fn of(id: Id, at: Ticks, target: Target, value: f64) -> Self {
        Self {
            id,
            at,
            param: None,
            target: Some(target),
            value,
            curve: Curve::Hold,
            extensions: Extensions::new(),
            unknown: Unknown::new(),
        }
    }
}

// --- automation, scenes --------------------------------------------------------------------------

/// What a `param` event sets, other than a promoted parameter (spec 6.8): exactly one of a
/// device's parameter (`device` and `param`) or the channel (`channel`: `gain`, `pan`, `mute`, or
/// `send` with `to`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Target {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub param: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<Id>,
    #[serde(flatten)]
    pub unknown: Unknown,
}

impl Target {
    /// A device's parameter, by the parameter's id (spec 7.3).
    pub fn device(device: Id, param: &str) -> Self {
        Self {
            device: Some(device),
            param: Some(param.to_owned()),
            ..Self::default()
        }
    }

    /// The channel's `gain`, `pan` or `mute`.
    pub fn channel(control: &str) -> Self {
        Self {
            channel: Some(control.to_owned()),
            ..Self::default()
        }
    }

    /// A send's gain, by the track it goes to.
    pub fn send(to: Id) -> Self {
        Self {
            channel: Some("send".to_owned()),
            to: Some(to),
            ..Self::default()
        }
    }
}

/// The API of a plugin document this version knows (spec 7.9): ARA's.
pub const ARA_API: &str = "ara";
/// The state kind of an ARA archive (spec 7.4, 7.9).
pub const ARA_STATE_KIND: &str = "ara";

/// What a plugin keeps for the whole project (spec 7.9): ARA's archive, one per plugin.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PluginDocument {
    pub api: String,
    pub factory: String,
    pub plugins: Vec<String>,
    pub archive: String,
    #[serde(default, skip_serializing_if = "is_empty_string")]
    pub name: String,
    #[serde(default, skip_serializing_if = "is_empty_string")]
    pub version: String,
    pub state: StateRef,
    #[serde(default, skip_serializing_if = "Extensions::is_empty")]
    pub extensions: Extensions,
    #[serde(flatten)]
    pub unknown: Unknown,
}

impl PluginDocument {
    /// An ARA plugin's document: its factory, the plugins whose devices work through it, and its
    /// archive's id and sidecar, unnamed and of no version.
    pub fn ara(factory: &str, plugins: Vec<String>, archive: &str, sha256: &str) -> Self {
        Self {
            api: ARA_API.to_owned(),
            factory: factory.to_owned(),
            plugins,
            archive: archive.to_owned(),
            name: String::new(),
            version: String::new(),
            state: StateRef {
                sha256: sha256.to_owned(),
                kind: ARA_STATE_KIND.to_owned(),
                unknown: Unknown::new(),
            },
            extensions: Extensions::new(),
            unknown: Unknown::new(),
        }
    }
}

impl Document {
    /// The plugin document a device works through (spec 7.9): the one listing its own plugin,
    /// else the one listing its first alias that one lists; `None` for a device of no document.
    /// Only an API this version knows covers anything.
    pub fn plugin_document_of(&self, device: &Device) -> Option<&PluginDocument> {
        let listing = |plugin: &String| {
            self.plugin_documents
                .iter()
                .find(|entry| entry.api == ARA_API && entry.plugins.contains(plugin))
        };
        listing(&device.plugin).or_else(|| device.aliases.iter().find_map(|a| listing(&a.plugin)))
    }
}

/// A scene of the clip launcher (spec 6.10).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub id: Id,
    #[serde(default, skip_serializing_if = "is_empty_string")]
    pub name: String,
    #[serde(default, skip_serializing_if = "Extensions::is_empty")]
    pub extensions: Extensions,
    #[serde(flatten)]
    pub unknown: Unknown,
}

/// A track's slot in a scene (spec 6.10).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Slot {
    pub scene: Id,
    pub pattern: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub r#loop: Option<LoopRange>,
    #[serde(flatten)]
    pub unknown: Unknown,
}
