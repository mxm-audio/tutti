//! Writes `examples/`: the example projects (`minimal`, `typical`, `every-feature`) and the
//! conformance fixtures of Levels 0, 1 and 2 and the hostile ones, from the crate itself, so
//! every document is the pretty form and every hash and fingerprint is real. Deterministic: ids
//! from fixed times, audio from closed forms, so running it again changes nothing (`cargo run -p
//! tutti-schema --bin make-examples`). A new case goes after the ones before it, so their ids
//! stay as they are.

use std::collections::BTreeMap;
use std::f64::consts::PI;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use tutti::folder::Store;
use tutti::render::{render_fingerprint, sha256_hex};
use tutti::*;
use tutti_fs::DirStore;

const RATE: u32 = 44_100;

fn main() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let examples = root.join("examples");
    let mut ids = Ids::default();
    write_project(&examples.join("minimal"), "Minimal", minimal(&mut ids));
    write_project(&examples.join("typical"), "Typical", typical(&mut ids));
    write_project(
        &examples.join("every-feature"),
        "Every-feature",
        every_feature(&mut ids),
    );
    let l0 = examples.join("conformance/l0");
    for (name, project, expected) in fixtures(&mut ids) {
        write_project(&l0.join(name), &title_case(name), project);
        write_text(
            &l0.join(name).join("expected.json"),
            &format!("{}\n", serde_json::to_string_pretty(&expected).unwrap()),
        );
    }
    let hostile_dir = examples.join("conformance/hostile");
    let _ = fs::remove_dir_all(&hostile_dir);
    for case in hostile(&mut ids) {
        let folder = hostile_dir.join(case.name);
        fs::create_dir_all(&folder).unwrap();
        for (reference, bytes) in &case.files {
            let path = folder.join(reference);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, bytes).unwrap();
        }
        let mut expected = json!({"what": case.what, "error": case.error});
        if let Some((path, target)) = case.link {
            expected["link"] = json!({"path": path, "target": target});
        }
        write_text(
            &folder.join("expected.json"),
            &format!("{}\n", serde_json::to_string_pretty(&expected).unwrap()),
        );
    }
    // After the hostile cases, so the ids of everything above stay as they were.
    let l1 = examples.join("conformance/l1");
    for fixture in level_1(&mut ids) {
        let folder = l1.join(fixture.name);
        write_project(&folder, &title_case(fixture.name), fixture.project);
        write_json(&folder.join("expected.json"), &fixture.expected);
    }
    let l2 = examples.join("conformance/l2");
    everything(&l2.join("everything"), &mut ids);
    merge_different_tracks(&l2.join("merge-different-tracks"), &mut ids);
    // Cases added since go here, each after the one before, so the ids above stay as they were.
    let fixture = render_choice(&mut ids);
    let folder = l1.join(fixture.name);
    write_project(&folder, &title_case(fixture.name), fixture.project);
    write_json(&folder.join("expected.json"), &fixture.expected);
    // Track groups (newDAWn's plan, 2026-10-28): solo through folders and returns, where a send
    // taps, overlapping parts, a folder's notes.
    for (level, fixture) in [
        (&l0, folder_solo(&mut ids)),
        (&l0, overlap(&mut ids)),
        (&l1, return_solo(&mut ids)),
        (&l1, folder_notes(&mut ids)),
    ] {
        let folder = level.join(fixture.name);
        write_project(&folder, &title_case(fixture.name), fixture.project);
        write_json(&folder.join("expected.json"), &fixture.expected);
    }
    // A note at its part's end (the owner, 2026-11-03).
    let fixture = part_end(&mut ids);
    let folder = l0.join(fixture.name);
    write_project(&folder, &title_case(fixture.name), fixture.project);
    write_json(&folder.join("expected.json"), &fixture.expected);
    // A folder's members by key zone, transposed, with choke (the owner, 2026-11-04).
    let fixture = folder_zones(&mut ids);
    let folder = l1.join(fixture.name);
    write_project(&folder, &title_case(fixture.name), fixture.project);
    write_json(&folder.join("expected.json"), &fixture.expected);
    // A part's fades (newDAWn's audio recording, the owner, 2026-11-05).
    let fixture = part_fades(&mut ids);
    let folder = l0.join(fixture.name);
    write_project(&folder, &title_case(fixture.name), fixture.project);
    write_json(&folder.join("expected.json"), &fixture.expected);
    // Automation in patterns (newDAWn's owner, 2026-11-24): Level 1's, last.
    let fixture = automation(&mut ids);
    let folder = l1.join(fixture.name);
    write_project(&folder, &title_case(fixture.name), fixture.project);
    write_json(&folder.join("expected.json"), &fixture.expected);
    // A note's own modulation of its instrument's parameters (newDAWn's owner, 2026-12-10).
    let fixture = note_modulations(&mut ids);
    let folder = l1.join(fixture.name);
    write_project(&folder, &title_case(fixture.name), fixture.project);
    write_json(&folder.join("expected.json"), &fixture.expected);
    println!("examples written under {}", examples.display());
}

fn write_json(path: &Path, value: &Value) {
    write_text(
        path,
        &format!("{}\n", serde_json::to_string_pretty(value).unwrap()),
    );
}

fn title_case(name: &str) -> String {
    let mut c = name.chars();
    match c.next() {
        Some(first) => first.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

// --- a project in the making --------------------------------------------------------------------

/// A project with the files it carries, before it is written.
struct Project {
    document: Document,
    /// Reference (`audio/x.wav`) to bytes.
    files: BTreeMap<String, Vec<u8>>,
}

impl Project {
    fn new(generator: Generator) -> Self {
        Self {
            document: Document::new(generator),
            files: BTreeMap::new(),
        }
    }

    /// Puts a file in the folder and the index, and returns its hash.
    fn add_file(&mut self, reference: &str, bytes: Vec<u8>) -> String {
        let hash = sha256_hex(&bytes);
        self.document.files.push(FileEntry {
            path: reference.to_owned(),
            sha256: hash.clone(),
            bytes: bytes.len() as u64,
            unknown: Unknown::new(),
        });
        self.files.insert(reference.to_owned(), bytes);
        hash
    }

    /// A state sidecar from its bytes, named by content.
    fn add_state(&mut self, bytes: Vec<u8>, kind: &str) -> StateRef {
        let hash = sha256_hex(&bytes);
        self.add_file(&format!("plugins/states/{hash}.{kind}"), bytes);
        StateRef {
            sha256: hash,
            kind: kind.to_owned(),
            unknown: Unknown::new(),
        }
    }
}

/// Writes an example as any writer does: the files into the store, then the document through
/// `Project::save`, which indexes and verifies them and writes the README.
fn write_project(folder: &Path, title: &str, mut project: Project) {
    let _ = fs::remove_dir_all(folder);
    project.document.metadata.title = Some(title.replace('-', " "));
    let store = DirStore::new(folder);
    store.make_folder("").expect("the folder");
    for (reference, bytes) in &project.files {
        store
            .write_new(reference, bytes)
            .expect("a file of the example");
    }
    let generator = project.document.generator.clone();
    let mut example = tutti::Project::adopt(store, &format!("{title}.tutti"), project.document)
        .expect("a document name");
    match example.save(&generator) {
        Ok(saved) => {
            for issue in &saved.warnings {
                println!("  {} {title}: {issue}", folder.display());
            }
        }
        Err(e) => panic!("{title} must save: {e}"),
    }
}

fn write_text(path: &Path, text: &str) {
    fs::write(path, text.as_bytes()).expect("written");
}

fn generator() -> Generator {
    Generator::new("tutti-examples", VERSION, REPOSITORY_URL)
}

/// Deterministic ids: a fixed time, counting up.
#[derive(Default)]
struct Ids {
    n: u64,
}

impl Ids {
    fn next(&mut self, prefix: &str) -> Id {
        self.n += 1;
        Id::ulid(
            prefix,
            1_760_000_000_000 + self.n,
            0x5A5A_0000_0000_0000_0000 + self.n as u128,
        )
    }

    /// Passes over `n` ids: the places of what a case generated before others gave up, so the ids
    /// of every case after it stay as they were.
    fn skip(&mut self, n: u64) {
        self.n += n;
    }

    /// The `n`th id outside the count: for what a case generated before others gains later, so
    /// the ids of every case after it stay as they were.
    fn aside(prefix: &str, n: u64) -> Id {
        let n = 1_000_000 + n;
        Id::ulid(
            prefix,
            1_760_000_000_000 + n,
            0x5A5A_0000_0000_0000_0000 + n as u128,
        )
    }
}

// --- audio made, never taken ----------------------------------------------------------------------

/// 16-bit PCM WAV from interleaved samples in -1..1.
fn wav(channels: u16, rate: u32, samples: &[f32]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * channels as u32 * 2).to_le_bytes());
    out.extend_from_slice(&(channels * 2).to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        let v = (s.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

/// A click loop: `bars` bars of 4/4 at `bpm`, a 5 ms decaying 1 kHz burst on every beat, mono.
fn click_loop(bpm: f64, bars: u32, rate: u32) -> (Vec<f32>, u64) {
    let frames = ((bars * 4) as f64 * 60.0 / bpm * rate as f64).round() as u64;
    let mut out = vec![0.0f32; frames as usize];
    let beat = 60.0 / bpm * rate as f64;
    for b in 0..(bars * 4) {
        let start = (b as f64 * beat).round() as usize;
        for i in 0..(rate as usize * 5 / 1000) {
            if start + i < out.len() {
                let t = i as f64 / rate as f64;
                out[start + i] = ((2.0 * PI * 1000.0 * t).sin() * (-t * 800.0).exp() * 0.8) as f32;
            }
        }
    }
    (out, frames)
}

/// The rate the examples' renders are made at: low, so the files stay small.
const RENDER_RATE: u32 = 8_000;

/// A render's file: a mono sine at 110 Hz, exactly `frames` long.
fn render_wav(amplitude: f64, frames: i64) -> Vec<u8> {
    let samples: Vec<f32> = (0..frames)
        .map(|i| (amplitude * (2.0 * PI * 110.0 * i as f64 / RENDER_RATE as f64).sin()) as f32)
        .collect();
    wav(1, RENDER_RATE, &samples)
}

/// A track render of `devices` over `range`, exactly its length, and its file (spec 7.7).
fn track_render(
    doc: &Document,
    track: &Track,
    file: &str,
    name: &str,
    devices: Vec<Id>,
    (from, to): (i64, i64),
    amplitude: f64,
) -> (Render, Vec<u8>) {
    let frames = render::track_render_frames(doc, from, to, RENDER_RATE);
    let bytes = render_wav(amplitude, frames);
    let facts = AudioFacts {
        sample_rate: RENDER_RATE,
        channels: 1,
        frames: frames as u64,
    };
    let mut r = Render::new(file, &sha256_hex(&bytes), facts, devices, from, to);
    r.name = name.to_owned();
    r.fingerprint = render::render_fingerprint(doc, track, &r.devices, from, to);
    (r, bytes)
}

/// A render of a track's whole pattern through `devices` at `bpm`, exactly its length, and its
/// file (spec 7.7).
fn pattern_render(
    doc: &Document,
    track: &Track,
    pattern: &Pattern,
    file: &str,
    devices: Vec<Id>,
    bpm: f64,
) -> (PatternRender, Vec<u8>) {
    let frames = render::pattern_render_frames(doc.ppq, 0, pattern.length, bpm, RENDER_RATE);
    let bytes = render_wav(0.3, frames);
    let facts = AudioFacts {
        sample_rate: RENDER_RATE,
        channels: 1,
        frames: frames as u64,
    };
    let mut r = PatternRender::new(
        file,
        &sha256_hex(&bytes),
        facts,
        devices,
        0,
        pattern.length,
        bpm,
    );
    r.fingerprint =
        render::pattern_render_fingerprint(doc, track, pattern, &r.devices, 0, pattern.length, bpm);
    (r, bytes)
}

/// A sine, mono.
fn sine(hz: f64, seconds: f64, amplitude: f64, rate: u32) -> (Vec<f32>, u64) {
    let frames = (seconds * rate as f64).round() as u64;
    let out = (0..frames)
        .map(|i| (amplitude * (2.0 * PI * hz * i as f64 / rate as f64).sin()) as f32)
        .collect();
    (out, frames)
}

// --- the projects ----------------------------------------------------------------------------

fn minimal(_ids: &mut Ids) -> Project {
    Project::new(generator())
}

fn note(ids: &mut Ids, at: i64, length: i64, pitch: u8, velocity: f64) -> Event {
    Event::Note(Note {
        id: ids.next("evt"),
        at,
        length,
        pitch,
        velocity,
        release: 0.5,
        expressions: None,
        modulations: Vec::new(),
        audio: None,
        extensions: Extensions::new(),
        unknown: Unknown::new(),
    })
}

fn pattern(ids: &mut Ids, name: &str, length: i64, events: Vec<Event>) -> Pattern {
    let mut p = Pattern::new(ids.next("pat"), length);
    p.name = name.to_owned();
    p.events = events;
    p
}

fn part(ids: &mut Ids, pattern: &Id, at: i64, length: i64) -> Part {
    Part {
        id: ids.next("prt"),
        pattern: pattern.clone(),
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

fn device(ids: &mut Ids, role: &str, name: &str, plugin: &str) -> Device {
    Device {
        id: ids.next("dev"),
        role: role.to_owned(),
        name: name.to_owned(),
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

fn mono_01_dependency() -> Dependency {
    Dependency {
        id: "clap:dk.mxm.mxm-mono-01".to_owned(),
        kind: "plugin".to_owned(),
        name: "mxm-mono-01".to_owned(),
        vendor: Some("MXM".to_owned()),
        version: Some("0.1.1".to_owned()),
        url: Some("https://github.com/mxm-audio/mxm-mono-01".to_owned()),
        repository: Some("https://github.com/mxm-audio/mxm-mono-01.git".to_owned()),
        commit: None,
        license: Some("GPL-3.0-or-later".to_owned()),
        formats: vec!["clap".to_owned(), "vst3".to_owned()],
        platforms: vec!["windows".to_owned(), "macos".to_owned(), "linux".to_owned()],
        unknown: Unknown::new(),
    }
}

fn audio_piece(reference: &str, hash: &str, frames: u64, bpm: Option<f64>) -> AudioPiece {
    AudioPiece {
        file: reference.to_owned(),
        sha256: hash.to_owned(),
        sample_rate: RATE,
        channels: 1,
        frames,
        name: None,
        from: 0,
        to: frames,
        map: vec![MapPoint {
            frame: 0,
            tick: 0,
            unknown: Unknown::new(),
        }],
        bpm,
        gain: 1.0,
        polarity: false,
        channel_mode: "as_recorded".to_owned(),
        fade_in: None,
        fade_out: None,
        reverse: false,
        speed: 1.0,
        extensions: Extensions::new(),
        unknown: Unknown::new(),
    }
}

/// A song: drums with a drum map, a bass with a real (open-source) plugin and a state, a loop of
/// made clicks at its own tempo, chords, a reverb return with sends, automation through a
/// promoted parameter, sections.
fn typical(ids: &mut Ids) -> Project {
    let mut p = Project::new(generator());
    let state = p.add_state(
        br#"{"example": "a plugin's own state bytes"}"#.to_vec(),
        "clap",
    );
    let (samples, frames) = click_loop(95.0, 2, RATE);
    let hash = p.add_file("audio/Click-loop_95.wav", wav(1, RATE, &samples));
    let d = &mut p.document;
    d.tempo[0].bpm = 87.0;
    d.key.push(KeyPoint {
        at: 0,
        tonic: 9,
        scale: Scale::Named("minor".to_owned()),
        unknown: Unknown::new(),
    });
    d.metadata.artist = Some("tutti".to_owned());
    d.metadata.created = Some("2026-10-20".to_owned());
    d.dependencies.push(mono_01_dependency());
    let bar = 960 * 4;
    for (name, at, len) in [
        ("Intro", 0, 2 * bar),
        ("Verse", 2 * bar, 4 * bar),
        ("Chorus", 6 * bar, 4 * bar),
    ] {
        d.markers.push(Marker {
            id: ids.next("mrk"),
            at,
            name: name.to_owned(),
            kind: "section".to_owned(),
            length: Some(len),
            extensions: Extensions::new(),
            unknown: Unknown::new(),
        });
    }
    d.range = Some(Range::new(2 * bar, 6 * bar));

    // Drums: kick, snare, hats, with a drum map.
    let mut drums = Track::new(ids.next("trk"), "Drums");
    drums.color = Some("#d94a4a".to_owned());
    drums.devices.push(device(
        ids,
        "instrument",
        "Example drums",
        "builtin:example:drums",
    ));
    drums.drum_map = Some(
        [(36, "Kick"), (38, "Snare"), (42, "Hat")]
            .into_iter()
            .map(|(pitch, name)| Lane {
                pitch,
                name: name.to_owned(),
                unknown: Unknown::new(),
            })
            .collect(),
    );
    let mut events = Vec::new();
    for beat in 0..4 {
        if beat % 2 == 0 {
            events.push(note(ids, beat * 960, 240, 36, 0.9));
        } else {
            events.push(note(ids, beat * 960, 240, 38, 0.85));
        }
        events.push(note(ids, beat * 960, 120, 42, 0.5));
        events.push(note(ids, beat * 960 + 480, 120, 42, 0.35));
    }
    let beat_pattern = pattern(ids, "Beat", bar, events);
    let beat_id = beat_pattern.id.clone();
    drums.patterns.push(beat_pattern);
    for b in 2..10 {
        drums.parts.push(part(ids, &beat_id, b * bar, bar));
    }

    // Bass: a real open-source plugin with a state and a snapshot, a promoted cutoff, automation.
    let mut bass = Track::new(ids.next("trk"), "Bass");
    bass.color = Some("#4a90d9".to_owned());
    bass.channel.gain = 0.7943; // -2 dB
    let mut synth = device(ids, "instrument", "mxm-mono-01", "clap:dk.mxm.mxm-mono-01");
    synth.state = Some(state);
    synth.params.push(Param {
        id: "374".to_owned(),
        name: Some("Cutoff".to_owned()),
        value: 218.4,
        normalized: Some(0.37),
        min: Some(20.0),
        max: Some(20000.0),
        unit: Some("hertz".to_owned()),
        text: Some("218 Hz".to_owned()),
        unknown: Unknown::new(),
    });
    let synth_id = synth.id.clone();
    bass.devices.push(synth);
    bass.parameters.push(Promoted {
        name: "cutoff".to_owned(),
        device: synth_id,
        param: "374".to_owned(),
        unknown: Unknown::new(),
    });
    let line = [45u8, 45, 52, 48, 45, 45, 43, 48];
    let mut events: Vec<Event> = line
        .iter()
        .enumerate()
        .map(|(i, pitch)| note(ids, i as i64 * 480, 420, *pitch, 0.8))
        .collect();
    // The plain value, hertz as the snapshot says.
    events.push(named(ids.next("evt"), 1920, "cutoff", 440.0, Curve::Hold));
    let bass_pattern = pattern(ids, "Verse bass", bar, events);
    let bass_id = bass_pattern.id.clone();
    bass.patterns.push(bass_pattern);
    for b in 2..10 {
        bass.parts.push(part(ids, &bass_id, b * bar, bar));
    }
    // A fader ride over bars 6 to 10, an automation part of its own (spec 6.8); its ids aside,
    // the place of what it stands for kept.
    ids.skip(1);
    let fader = channel_target("gain", None);
    let mut ride = Pattern::new(Ids::aside("pat", 2), 4 * bar);
    ride.name = "Fader ride".to_owned();
    ride.automation = true;
    ride.events = vec![
        change(Ids::aside("evt", 3), 0, &fader, 1.0, Curve::Linear),
        change(Ids::aside("evt", 4), 4 * bar, &fader, 0.5, Curve::Hold),
    ];
    bass.parts.push(Part::new(
        Ids::aside("prt", 5),
        ride.id.clone(),
        6 * bar,
        4 * bar,
    ));
    bass.patterns.push(ride);

    // A click loop recorded at 95 bpm, played in the 87 bpm song: stretched, pitch kept.
    let mut loop_track = Track::new(ids.next("trk"), "Loop");
    let mut piece = audio_piece("audio/Click-loop_95.wav", &hash, frames, Some(95.0));
    piece.gain = 0.5;
    piece.fade_in = Some(Fade {
        length: 48,
        outside: 0,
        shape: "equal_power".to_owned(),
        unknown: Unknown::new(),
    });
    let mut n = note(ids, 0, 2 * bar, 60, 1.0);
    if let Event::Note(note) = &mut n {
        note.audio = Some(piece);
    }
    let loop_pattern = pattern(ids, "Click loop", 2 * bar, vec![n]);
    let loop_id = loop_pattern.id.clone();
    loop_track.patterns.push(loop_pattern);
    loop_track.parts.push(part(ids, &loop_id, 0, 2 * bar));

    // Chords, with their voicings.
    let mut chords = Track::new(ids.next("trk"), "Chords");
    chords.devices.push(device(
        ids,
        "instrument",
        "Example piano",
        "builtin:example:piano",
    ));
    let progression = [
        (9u8, "min", "Am", vec![57u8, 60, 64]),
        (5, "maj", "F", vec![53, 57, 60]),
        (0, "maj", "C", vec![48, 52, 55]),
        (7, "maj", "G", vec![55, 59, 62]),
    ];
    let events: Vec<Event> = progression
        .into_iter()
        .enumerate()
        .map(|(i, (root, quality, symbol, notes))| {
            Event::Chord(Chord {
                id: ids.next("evt"),
                at: i as i64 * bar,
                length: bar,
                root,
                quality: quality.to_owned(),
                bass: None,
                symbol: Some(symbol.to_owned()),
                notes,
                velocity: 0.7,
                extensions: Extensions::new(),
                unknown: Unknown::new(),
            })
        })
        .collect();
    let chord_pattern = pattern(ids, "Progression", 4 * bar, events);
    let chord_id = chord_pattern.id.clone();
    chords.patterns.push(chord_pattern);
    chords.parts.push(part(ids, &chord_id, 2 * bar, 4 * bar));
    chords.parts.push(part(ids, &chord_id, 6 * bar, 4 * bar));

    // A reverb return the chords and the loop send to.
    let mut reverb = Track::new(ids.next("trk"), "Reverb");
    reverb.devices.push(device(
        ids,
        "audio_effect",
        "Example reverb",
        "builtin:example:reverb",
    ));
    let reverb_id = reverb.id.clone();
    for (track, gain) in [(&mut chords, 0.3), (&mut loop_track, 0.15)] {
        track.channel.sends.push(Send {
            to: reverb_id.clone(),
            gain,
            pre_fader: false,
            enabled: true,
            unknown: Unknown::new(),
        });
    }

    d.tracks = vec![drums, bass, loop_track, chords, reverb];
    p
}

/// Every feature the format has, once each.
fn every_feature(ids: &mut Ids) -> Project {
    let mut p = typical(ids);
    let d = &mut p.document;
    let bar = 960 * 4;
    d.tempo = vec![
        TempoPoint {
            at: 0,
            bpm: 87.0,
            curve: Curve::Hold,
            unknown: Unknown::new(),
        },
        TempoPoint {
            at: 6 * bar,
            bpm: 87.0,
            curve: Curve::Linear,
            unknown: Unknown::new(),
        },
        TempoPoint {
            at: 8 * bar,
            bpm: 92.0,
            curve: Curve::Hold,
            unknown: Unknown::new(),
        },
    ];
    d.meter.push(MeterPoint {
        at: 8 * bar,
        numerator: 3,
        denominator: 4,
        unknown: Unknown::new(),
    });
    d.key.push(KeyPoint {
        at: 6 * bar,
        tonic: 2,
        scale: Scale::Custom {
            custom: vec![0, 2, 3, 5, 7, 9, 10],
        },
        unknown: Unknown::new(),
    });
    d.markers.push(Marker {
        id: ids.next("mrk"),
        at: 10 * bar,
        name: "Drop".to_owned(),
        kind: "marker".to_owned(),
        length: None,
        extensions: Extensions::new(),
        unknown: Unknown::new(),
    });
    d.range.as_mut().unwrap().r#loop = true;
    d.metadata.album = Some("Examples".to_owned());
    d.metadata.year = Some("2026".to_owned());
    d.metadata.genre = Some("test".to_owned());
    d.metadata.comment = Some("Every feature of the format, once.".to_owned());
    d.metadata.copyright = Some("MIT".to_owned());
    d.dependencies[0].commit = Some("0000000000000000000000000000000000000000".to_owned());
    if let Some(chords) = d.tracks.iter_mut().find(|t| t.name == "Chords") {
        chords.channel.solo = true;
        if let Some(Event::Chord(c)) = chords.patterns[0].events.first_mut() {
            c.bass = Some(4);
            c.symbol = Some("Am/E".to_owned());
        }
    }
    d.extensions_used.push("dk.mxm.newdawn".to_owned());
    d.extensions_used.push("org.example.lyrics".to_owned());
    d.extensions_required.push("org.example.lyrics".to_owned());
    d.extensions.insert(
        "org.example.lyrics".to_owned(),
        json!({"language": "en", "lines": [{"at": 0, "text": "la"}]}),
    );
    d.master.gain = 0.891;
    // The master's fade at the end (spec 6.3): from its gain at bar 10 to nothing at bar 12.
    d.master.automation = vec![
        point(10 * bar, 0.891, Curve::Linear),
        point(12 * bar, 0.0, Curve::Hold),
    ];
    d.master.devices.push(device(
        ids,
        "audio_effect",
        "Example limiter",
        "builtin:example:limiter",
    ));
    d.scenes.push(Scene {
        id: ids.next("scn"),
        name: "Verse".to_owned(),
        extensions: Extensions::new(),
        unknown: Unknown::new(),
    });
    d.scenes.push(Scene {
        id: ids.next("scn"),
        name: "Chorus".to_owned(),
        extensions: Extensions::new(),
        unknown: Unknown::new(),
    });
    let scene_ids: Vec<Id> = d.scenes.iter().map(|s| s.id.clone()).collect();

    // A folder holding the drums and the bass, with a group bus device and a child's own
    // destination; a VCA-less world, so a return for the folder.
    let mut drums = d.tracks.remove(0);
    let mut bass = d.tracks.remove(0);
    drums
        .extensions
        .insert("dk.mxm.newdawn".to_owned(), json!({"armed": true}));
    drums.slots.push(Slot {
        scene: scene_ids[0].clone(),
        pattern: drums.patterns[0].id.clone(),
        r#loop: None,
        unknown: Unknown::new(),
    });
    // Expressions on the first bass note, an alias and overrides on its synth.
    if let Some(Event::Note(n)) = bass.patterns[0].events.first_mut() {
        n.expressions = Some(Expressions {
            pitch: vec![
                Point::new(0, -0.5, Curve::Linear),
                Point::new(240, 0.0, Curve::Hold),
            ],
            pressure: vec![Point::new(0, 0.6, Curve::Hold)],
            ..Expressions::default()
        });
    }
    bass.devices[0].aliases.push(Alias {
        plugin: "vst3:5653545A4D4F4E6F6D786D2D6D6F6E6F".to_owned(),
        state_compatible: true,
        unknown: Unknown::new(),
    });
    bass.devices[0].overrides.push(Override {
        param: "374".to_owned(),
        value: 440.0,
        normalized: Some(0.45),
        unknown: Unknown::new(),
    });
    bass.devices.push(device(
        ids,
        "audio_effect",
        "Example compressor",
        "builtin:example:compressor",
    ));
    let compressor_id = bass.devices[1].id.clone();
    // Its automation part (spec 6.8): the compressor's parameter held, and the fader a line over
    // two bars; its ids aside, the places of what it stands for kept.
    ids.skip(2);
    let compressor = Target::device(compressor_id, "1");
    let fader = channel_target("gain", None);
    let mut ride = Pattern::new(Ids::aside("pat", 10), 2 * bar);
    ride.name = "Bass ride".to_owned();
    ride.automation = true;
    ride.events = vec![
        change(Ids::aside("evt", 11), 0, &compressor, 0.2, Curve::Hold),
        change(Ids::aside("evt", 12), 0, &fader, 0.5, Curve::Linear),
        change(Ids::aside("evt", 13), 2 * bar, &fader, 0.7943, Curve::Hold),
    ];
    bass.parts.push(Part::new(
        Ids::aside("prt", 14),
        ride.id.clone(),
        0,
        2 * bar,
    ));
    bass.patterns.push(ride);
    // The parts loop over half the pattern.
    for part in bass.parts.iter_mut().skip(4) {
        part.r#loop = Some(LoopRange {
            start: 0,
            end: bar / 2,
            unknown: Unknown::new(),
        });
        part.offset = 480;
        part.name = Some("Half bass".to_owned());
    }
    bass.parts[0].mute = true;
    bass.slots.push(Slot {
        scene: scene_ids[1].clone(),
        pattern: bass.patterns[0].id.clone(),
        r#loop: Some(LoopRange {
            start: 0,
            end: bar,
            unknown: Unknown::new(),
        }),
        unknown: Unknown::new(),
    });
    if let Some(Event::Note(n)) = bass.patterns[0].events.first_mut() {
        n.release = 0.6;
        if let Some(x) = &mut n.expressions {
            x.timbre.push(Point::new(0, 0.3, Curve::Hold));
            x.volume.push(Point::new(0, 0.9, Curve::Linear));
        }
        // Its own modulation of the synth's cutoff: 400 Hz up at its start, give or take 50,
        // back over an eighth on a bent line.
        let mut start = point(0, 400.0, Curve::Linear);
        start.curvature = -0.5;
        start.spread = 50.0;
        n.modulations = vec![Modulation::named(
            "cutoff",
            vec![start, point(240, 0.0, Curve::Hold)],
        )];
    }
    let mut folder = Track::new(ids.next("trk"), "Rhythm");
    folder.color = Some("#777777".to_owned());
    folder.channel.gain = 0.9;
    folder.devices.push(device(
        ids,
        "audio_effect",
        "Example glue",
        "builtin:example:glue",
    ));
    let reverb_id = d
        .tracks
        .iter()
        .find(|t| t.name == "Reverb")
        .unwrap()
        .id
        .clone();
    folder.channel.sends.push(Send {
        to: reverb_id.clone(),
        gain: 0.1,
        pre_fader: true,
        enabled: false,
        unknown: Unknown::new(),
    });
    // Its automation part (spec 6.8): the send held, the folder muted for bar 10; its ids aside,
    // the places of what it stands for kept.
    ids.skip(2);
    let reverb_send = channel_target("send", Some(reverb_id));
    let mute = channel_target("mute", None);
    let mut ride = Pattern::new(Ids::aside("pat", 15), 11 * bar);
    ride.name = "Folder ride".to_owned();
    ride.automation = true;
    ride.events = vec![
        change(Ids::aside("evt", 16), 0, &reverb_send, 0.1, Curve::Hold),
        change(Ids::aside("evt", 17), 9 * bar, &mute, 1.0, Curve::Hold),
        change(Ids::aside("evt", 18), 10 * bar, &mute, 0.0, Curve::Hold),
    ];
    folder.parts.push(Part::new(
        Ids::aside("prt", 19),
        ride.id.clone(),
        0,
        11 * bar,
    ));
    folder.patterns.push(ride);
    drums.channel.destination = Some(Id::from("master")); // the drums bypass the folder bus
    drums.channel.pan = -0.1;
    drums.channel.channels = 1;
    // The bass handed over as stems (spec 7.7): over the document's range, without its effects
    // and with them, each file exactly the range; and its verse pattern alone, at a tempo of
    // its own.
    let range = d.range.clone().expect("the range");
    let mut stems = Vec::new();
    for (name, file, devices, amplitude) in [
        (
            "Bass, without effects",
            "renders/Bass_dry.wav",
            render::without_effects(&bass),
            0.3,
        ),
        (
            "Bass, with effects",
            "renders/Bass_wet.wav",
            render::with_effects(&bass),
            0.2,
        ),
    ] {
        let (r, bytes) = track_render(
            d,
            &bass,
            file,
            name,
            devices,
            (range.start, range.end),
            amplitude,
        );
        bass.renders.push(r);
        stems.push((file, bytes));
    }
    let verse = bass.patterns[0].clone();
    let (mut r, bytes) = pattern_render(
        d,
        &bass,
        &verse,
        "renders/Verse-bass_120.wav",
        render::without_effects(&bass),
        120.0,
    );
    r.name = "Verse bass, without effects, at 120 bpm".to_owned();
    bass.patterns[0].renders.push(r);
    stems.push(("renders/Verse-bass_120.wav", bytes));
    // Drums, a member, takes a zone (6.12): every key set, so the example covers them.
    drums.zone = Some(Zone {
        keys: [24, 96],
        velocities: [0.1, 1.0],
        transpose: -12,
        choke: 1,
        extensions: Extensions::new(),
        unknown: Unknown::new(),
    });
    folder.children = vec![drums, bass];

    // The loop track gets a warped second piece, an unwarped pad, a reversed piece, every channel
    // mode, a fade out with a handle, and a render.
    let loop_track = d.tracks.iter_mut().find(|t| t.name == "Loop").unwrap();
    let (pad, pad_frames) = sine(220.0, 1.5, 0.3, RATE);
    let pad_bytes = wav(1, RATE, &pad);
    let pad_hash = sha256_hex(&pad_bytes);
    let loop_hash = d
        .files
        .iter()
        .find(|f| f.path == "audio/Click-loop_95.wav")
        .unwrap()
        .sha256
        .clone();
    let loop_frames = (2 * 4) as f64 * 60.0 / 95.0 * RATE as f64;
    let loop_frames = loop_frames.round() as u64;
    let mut warped = audio_piece(
        "audio/Click-loop_95.wav",
        &loop_hash,
        loop_frames,
        Some(95.0),
    );
    warped.map = vec![
        MapPoint {
            frame: 0,
            tick: 0,
            unknown: Unknown::new(),
        },
        MapPoint {
            frame: loop_frames / 2,
            tick: 2 * 960 * 2 + 240,
            unknown: Unknown::new(),
        },
    ];
    warped.channel_mode = "mono".to_owned();
    warped.polarity = true;
    warped.fade_out = Some(Fade {
        length: 96,
        outside: 48,
        shape: "s_curve".to_owned(),
        unknown: Unknown::new(),
    });
    let mut unwarped = audio_piece("audio/Pad-220.wav", &pad_hash, pad_frames, None);
    unwarped.reverse = true;
    unwarped.channel_mode = "left".to_owned();
    unwarped.name = Some("Pad 220 Hz.wav".to_owned());
    // Two semitones down, as a record played slow (5.5).
    unwarped.speed = 2f64.powf(-2.0 / 12.0);
    let mut n1 = note(ids, 2 * bar, 2 * bar, 60, 0.9);
    if let Event::Note(x) = &mut n1 {
        x.audio = Some(warped);
    }
    let mut n2 = note(ids, 4 * bar, 960, 60, 1.0);
    if let Event::Note(x) = &mut n2 {
        x.audio = Some(unwarped);
    }
    let more = pattern(ids, "More audio", 6 * bar, vec![n1, n2]);
    let more_id = more.id.clone();
    loop_track.patterns.push(more);
    // Faded in and out, its fade-out partly past its end (6.6).
    let mut faded = part(ids, &more_id, 2 * bar, 6 * bar);
    faded.fade_in = Some(fade(240, 0, "equal_power"));
    faded.fade_out = Some(fade(480, 120, "linear"));
    loop_track.parts.push(faded);
    // A pitch editor working through its document (7.9) covers the track's pieces, its archive
    // the project's; added after the cases that follow were, so its id is aside.
    loop_track.devices.push(Device {
        id: Ids::aside("dev", 1),
        role: "audio_effect".to_owned(),
        name: "Example pitch editor".to_owned(),
        plugin: "clap:org.example.pitch-editor".to_owned(),
        aliases: Vec::new(),
        state: None,
        params: Vec::new(),
        overrides: Vec::new(),
        enabled: true,
        extensions: Extensions::new(),
        unknown: Unknown::new(),
    });
    let archive = b"org.example.pitch-editor archive: no edits".to_vec();
    let mut document = PluginDocument::ara(
        "org.example.pitch-editor.factory",
        vec!["clap:org.example.pitch-editor".to_owned()],
        "org.example.pitch-editor.archive.1",
        &sha256_hex(&archive),
    );
    document.name = "Example pitch editor".to_owned();
    document.version = "1.0.0".to_owned();
    let archive_reference = document.state.path();
    d.plugin_documents.push(document);
    // Its render lists no devices: its audio as placed, as the pitch editor plays it, the
    // archive and the editor in its fingerprint (7.7).
    let loop_track_clone = loop_track.clone();
    let (loop_render, loop_render_bytes) = track_render(
        d,
        &loop_track_clone,
        "renders/Loop_000.wav",
        "",
        Vec::new(),
        (0, 2 * bar),
        0.2,
    );
    let loop_track = d.tracks.iter_mut().find(|t| t.name == "Loop").unwrap();
    loop_track.renders.push(loop_render);
    d.tracks.insert(0, folder);
    p.add_file("audio/Pad-220.wav", pad_bytes);
    p.add_file("renders/Loop_000.wav", loop_render_bytes);
    p.add_file(&archive_reference, archive);
    for (file, bytes) in stems {
        p.add_file(file, bytes);
    }
    // A plugin's own files, in its device's folder (spec 7.8), nested as the plugin likes.
    let synth_id = p
        .document
        .all_tracks()
        .iter()
        .flat_map(|t| t.devices.iter())
        .find(|d| d.plugin == "clap:dk.mxm.mxm-mono-01")
        .map(|d| d.id.as_str().to_owned())
        .expect("the synth");
    p.add_file(
        &format!("plugins/files/{synth_id}/presets/Init.txt"),
        b"cutoff=218
"
        .to_vec(),
    );
    p
}

// --- the Level 0 fixtures ------------------------------------------------------------------------

/// Each fixture: its name, the project, and the expected table a reader is checked against.
fn fixtures(ids: &mut Ids) -> Vec<(&'static str, Project, Value)> {
    let mut out = Vec::new();

    // scale: C major up, one note a beat at 120 bpm, ppq 480 (not 960: the ppq is declared).
    let mut p = Project::new(generator());
    p.document.ppq = 480;
    let mut t = Track::new(ids.next("trk"), "Scale");
    let pitches = [60u8, 62, 64, 65, 67, 69, 71, 72];
    let events: Vec<Event> = pitches
        .iter()
        .enumerate()
        .map(|(i, pitch)| note(ids, i as i64 * 480, 240, *pitch, 0.8))
        .collect();
    let pat = pattern(ids, "Scale", 8 * 480, events);
    let pat_id = pat.id.clone();
    t.patterns.push(pat);
    t.parts.push(part(ids, &pat_id, 0, 8 * 480));
    p.document.tracks.push(t);
    let map = time::TempoMap::new(480, &p.document.tempo);
    let notes: Vec<Value> = pitches
        .iter()
        .enumerate()
        .map(|(i, pitch)| {
            let tick = i as f64 * 480.0;
            json!({"pitch": pitch, "tick": tick as i64, "seconds": map.seconds_at(tick), "sample_48000": map.samples_at(tick, 48_000)})
        })
        .collect();
    out.push((
        "scale",
        p,
        json!({"what": "each note starts at these seconds and samples; its length is half a beat", "rate": 48000, "notes": notes}),
    ));

    // ramp: the spec's vectors (5.2).
    let mut p = Project::new(generator());
    p.document.tempo = vec![
        TempoPoint {
            at: 0,
            bpm: 120.0,
            curve: Curve::Linear,
            unknown: Unknown::new(),
        },
        TempoPoint {
            at: 3840,
            bpm: 60.0,
            curve: Curve::Hold,
            unknown: Unknown::new(),
        },
    ];
    let mut t = Track::new(ids.next("trk"), "Ramp");
    let events: Vec<Event> = (1..=5)
        .map(|beat| note(ids, beat * 960, 240, 69, 0.8))
        .collect();
    let pat = pattern(ids, "Beats", 6 * 960, events);
    let pat_id = pat.id.clone();
    t.patterns.push(pat);
    t.parts.push(part(ids, &pat_id, 0, 6 * 960));
    p.document.tracks.push(t);
    let map = time::TempoMap::new(960, &p.document.tempo);
    let beats: Vec<Value> = (1..=5).map(|beat| {
        let tick = beat as f64 * 960.0;
        json!({"beat": beat, "tick": tick as i64, "seconds": map.seconds_at(tick), "sample_48000": map.samples_at(tick, 48_000)})
    }).collect();
    out.push(("ramp", p, json!({"what": "120 to 60 bpm linear over four beats, then 60: the notes fall on these samples (hold segments exact, linear within one sample)", "rate": 48000, "beats": beats})));

    // loop-audio: a click loop at 95 bpm in a project at 87 bpm.
    let mut p = Project::new(generator());
    p.document.tempo[0].bpm = 87.0;
    let (samples, frames) = click_loop(95.0, 2, RATE);
    let hash = p.add_file("audio/Click-loop_95.wav", wav(1, RATE, &samples));
    let mut t = Track::new(ids.next("trk"), "Loop");
    let piece = audio_piece("audio/Click-loop_95.wav", &hash, frames, Some(95.0));
    let mut n = note(ids, 0, 8 * 960, 60, 1.0);
    if let Event::Note(x) = &mut n {
        x.audio = Some(piece);
    }
    let pat = pattern(ids, "Loop", 8 * 960, vec![n]);
    let pat_id = pat.id.clone();
    t.patterns.push(pat);
    t.parts.push(part(ids, &pat_id, 0, 8 * 960));
    p.document.tracks.push(t);
    let placement = time::Placement::new(
        960,
        RATE,
        &[MapPoint {
            frame: 0,
            tick: 0,
            unknown: Unknown::new(),
        }],
        Some(95.0),
    );
    let map = time::TempoMap::new(960, &p.document.tempo);
    let clicks: Vec<Value> = (0..8).map(|k| {
        let source_frame = (k as f64 * 60.0 / 95.0 * RATE as f64).round();
        let tick = placement.tick_of_frame(source_frame).unwrap();
        json!({"click": k, "source_frame": source_frame as u64, "tick": tick, "seconds": map.seconds_at(tick)})
    }).collect();
    out.push(("loop-audio", p, json!({"what": "eight clicks recorded at 95 bpm play in an 87 bpm project at these seconds, stretched by 95/87, pitch kept", "stretch": 95.0 / 87.0, "clicks": clicks})));

    // mixer: four sine tracks at known gains and pans; expected RMS per channel.
    let mut p = Project::new(generator());
    let (tone, frames) = sine(440.0, 1.0, 0.5, RATE);
    let hash = p.add_file("audio/Tone-440.wav", wav(1, RATE, &tone));
    let rms_mono = 0.5 / 2f64.sqrt();
    let cases = [
        ("Centre", 1.0, 0.0, false, false),
        ("Half left", 0.5, -1.0, false, false),
        ("Muted", 1.0, 0.0, true, false),
        ("Right", 1.0, 1.0, false, false),
    ];
    let mut expected = Vec::new();
    for (name, gain, pan, mute, solo) in cases {
        let mut t = Track::new(ids.next("trk"), name);
        t.channel.gain = gain;
        t.channel.pan = pan;
        t.channel.mute = mute;
        t.channel.solo = solo;
        let piece = audio_piece("audio/Tone-440.wav", &hash, frames, None);
        let mut n = note(ids, 0, 960 * 2, 60, 1.0);
        if let Event::Note(x) = &mut n {
            x.audio = Some(piece);
        }
        let pat = pattern(ids, name, 960 * 2, vec![n]);
        let pat_id = pat.id.clone();
        t.patterns.push(pat);
        t.parts.push(part(ids, &pat_id, 0, 960 * 2));
        let id = t.id.clone();
        p.document.tracks.push(t);
        // Equal-power law for a mono source: left = cos(theta), right = sin(theta), theta = (pan + 1) * pi / 4.
        let theta = (pan + 1.0) * PI / 4.0;
        let (l, r) = if mute {
            (0.0, 0.0)
        } else {
            (gain * theta.cos() * rms_mono, gain * theta.sin() * rms_mono)
        };
        expected.push(json!({"track": id.as_str(), "name": name, "rms_left": l, "rms_right": r}));
    }
    out.push(("mixer", p, json!({"what": "each track soloed in turn: the RMS of its first second per output channel, within 0.5 dB", "tolerance_db": 0.5, "tracks": expected})));

    // folders: a folder at gain 0.5 with a child at gain 0.5: the child's tone arrives at 0.25.
    let mut p = Project::new(generator());
    let hash = p.add_file("audio/Tone-440.wav", wav(1, RATE, &tone));
    let mut child = Track::new(ids.next("trk"), "Child");
    child.channel.gain = 0.5;
    let piece = audio_piece("audio/Tone-440.wav", &hash, frames, None);
    let mut n = note(ids, 0, 960 * 2, 60, 1.0);
    if let Event::Note(x) = &mut n {
        x.audio = Some(piece);
    }
    let pat = pattern(ids, "Tone", 960 * 2, vec![n]);
    let pat_id = pat.id.clone();
    child.patterns.push(pat);
    child.parts.push(part(ids, &pat_id, 0, 960 * 2));
    let mut sibling = Track::new(ids.next("trk"), "Bypasses the folder");
    sibling.channel.destination = Some(Id::from("master"));
    sibling.channel.gain = 0.5;
    let piece = audio_piece("audio/Tone-440.wav", &hash, frames, None);
    let mut n = note(ids, 0, 960 * 2, 60, 1.0);
    if let Event::Note(x) = &mut n {
        x.audio = Some(piece);
    }
    let pat = pattern(ids, "Tone", 960 * 2, vec![n]);
    let pat_id = pat.id.clone();
    sibling.patterns.push(pat);
    sibling.parts.push(part(ids, &pat_id, 0, 960 * 2));
    let mut folder = Track::new(ids.next("trk"), "Folder");
    folder.channel.gain = 0.5;
    let (child_id, sibling_id) = (child.id.clone(), sibling.id.clone());
    folder.children = vec![child, sibling];
    p.document.tracks.push(folder);
    let centre = rms_mono * (PI / 4.0).cos();
    out.push(("folders", p, json!({"what": "each child soloed in turn: the child through the folder arrives at 0.25 of the tone, the sibling routed to the master at 0.5; RMS per channel within 0.5 dB", "tolerance_db": 0.5,
        "tracks": [{"track": child_id.as_str(), "rms_each_channel": 0.25 * centre}, {"track": sibling_id.as_str(), "rms_each_channel": 0.5 * centre}]})));

    // preserve: unknown keys at every level, an unknown event type, two extensions.
    let mut p = Project::new(generator());
    p.document.extensions_used = vec!["org.example.view".to_owned(), "dk.mxm.newdawn".to_owned()];
    p.document.unknown.insert(
        Key("future_top_level_key".to_owned()),
        json!({"keep": "me"}),
    );
    p.document
        .extensions
        .insert("org.example.view".to_owned(), json!({"zoom": 1.5}));
    let mut t = Track::new(ids.next("trk"), "Keep");
    t.unknown
        .insert(Key("future_track_key".to_owned()), json!([1, 2, 3]));
    t.extensions
        .insert("dk.mxm.newdawn".to_owned(), json!({"armed": true}));
    let mut events = vec![note(ids, 0, 960, 60, 0.8)];
    if let Event::Note(n) = &mut events[0] {
        n.unknown
            .insert(Key("future_note_key".to_owned()), json!("x"));
    }
    let mut unknown_event = serde_json::Map::new();
    unknown_event.insert("type".to_owned(), json!("glide"));
    unknown_event.insert("id".to_owned(), json!(ids.next("evt").as_str()));
    unknown_event.insert("at".to_owned(), json!(960));
    unknown_event.insert("to".to_owned(), json!(64));
    events.push(Event::Unknown(unknown_event));
    let pat = pattern(ids, "Keep", 1920, events);
    let pat_id = pat.id.clone();
    t.patterns.push(pat);
    t.parts.push(part(ids, &pat_id, 0, 1920));
    p.document.tracks.push(t);
    out.push(("preserve", p, json!({"what": "read, write, and compare by JCS after defaults: equal; and these survive", "must_survive": ["/future_top_level_key", "/extensions/org.example.view", "/tracks/0/future_track_key", "/tracks/0/extensions/dk.mxm.newdawn", "/tracks/0/patterns/0/events/0/future_note_key", "/tracks/0/patterns/0/events/1 (type glide)"]})));

    out
}

// --- the hostile fixtures ---------------------------------------------------------------------

/// A folder a reader must refuse, with the refusal it must give (`conformance.md` 4).
struct Hostile {
    name: &'static str,
    what: &'static str,
    /// What the first refusal must contain, in the words of `read`, `validate` or `check_files`.
    error: &'static str,
    /// Reference to bytes; the document among them.
    files: Vec<(String, Vec<u8>)>,
    /// A link the runner makes before the check, `(path, target)`, the target relative to the
    /// link's folder: git keeps no link on every system (Windows checks one out as a file).
    link: Option<(&'static str, &'static str)>,
}

/// A zip of stored entries, written by hand so a fixture can declare any length: each entry
/// `(name, bytes, declared)`, the declared length the bytes' unless given.
fn stored_zip(entries: &[(&str, &[u8], Option<u32>)]) -> Vec<u8> {
    fn le16(out: &mut Vec<u8>, v: u16) {
        out.extend_from_slice(&v.to_le_bytes());
    }
    fn le32(out: &mut Vec<u8>, v: u32) {
        out.extend_from_slice(&v.to_le_bytes());
    }
    fn crc32(bytes: &[u8]) -> u32 {
        let mut crc = 0xFFFF_FFFFu32;
        for &b in bytes {
            crc ^= u32::from(b);
            for _ in 0..8 {
                crc = if crc & 1 != 0 {
                    (crc >> 1) ^ 0xEDB8_8320
                } else {
                    crc >> 1
                };
            }
        }
        !crc
    }
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, bytes, declared) in entries {
        let offset = out.len() as u32;
        let crc = crc32(bytes);
        let size = declared.unwrap_or(bytes.len() as u32);
        // The local header.
        out.extend_from_slice(b"PK\x03\x04");
        le16(&mut out, 10);
        le16(&mut out, 0);
        le16(&mut out, 0);
        le16(&mut out, 0);
        le16(&mut out, 0x21);
        le32(&mut out, crc);
        le32(&mut out, bytes.len() as u32);
        le32(&mut out, size);
        le16(&mut out, name.len() as u16);
        le16(&mut out, 0);
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(bytes);
        // The central directory's record of it.
        central.extend_from_slice(b"PK\x01\x02");
        le16(&mut central, 20);
        le16(&mut central, 10);
        le16(&mut central, 0);
        le16(&mut central, 0);
        le16(&mut central, 0);
        le16(&mut central, 0x21);
        le32(&mut central, crc);
        le32(&mut central, bytes.len() as u32);
        le32(&mut central, size);
        le16(&mut central, name.len() as u16);
        le16(&mut central, 0);
        le16(&mut central, 0);
        le16(&mut central, 0);
        le16(&mut central, 0);
        le32(&mut central, 0);
        le32(&mut central, offset);
        central.extend_from_slice(name.as_bytes());
    }
    let central_offset = out.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(b"PK\x05\x06");
    le16(&mut out, 0);
    le16(&mut out, 0);
    le16(&mut out, entries.len() as u16);
    le16(&mut out, entries.len() as u16);
    le32(&mut out, central.len() as u32);
    le32(&mut out, central_offset);
    le16(&mut out, 0);
    out
}

fn hostile_document(ids: &mut Ids, mutate: impl FnOnce(&mut Document, &mut Ids)) -> Vec<u8> {
    let mut p = Project::new(generator());
    let mut t = Track::new(ids.next("trk"), "Track");
    let first_note = note(ids, 0, 960, 60, 0.8);
    let pat = pattern(ids, "P", 960, vec![first_note]);
    let pat_id = pat.id.clone();
    t.patterns.push(pat);
    t.parts.push(part(ids, &pat_id, 0, 960));
    p.document.tracks.push(t);
    mutate(&mut p.document, ids);
    write(&p.document).into_bytes()
}

fn hostile(ids: &mut Ids) -> Vec<Hostile> {
    let hash = "0000000000000000000000000000000000000000000000000000000000000000";
    let piece = |file: &str| AudioPiece {
        file: file.to_owned(),
        sha256: hash.to_owned(),
        sample_rate: RATE,
        channels: 1,
        frames: 100,
        name: None,
        from: 0,
        to: 100,
        map: vec![MapPoint {
            frame: 0,
            tick: 0,
            unknown: Unknown::new(),
        }],
        bpm: Some(120.0),
        gain: 1.0,
        polarity: false,
        channel_mode: "as_recorded".to_owned(),
        fade_in: None,
        fade_out: None,
        reverse: false,
        speed: 1.0,
        extensions: Extensions::new(),
        unknown: Unknown::new(),
    };
    let doc_name = "Hostile.tutti".to_owned();
    let mut out = Vec::new();

    out.push(Hostile {
        name: "dup-id",
        what: "two tracks with one id",
        error: "error /tracks/1/id",
        files: vec![(
            doc_name.clone(),
            hostile_document(ids, |d, _| {
                let mut twin = d.tracks[0].clone();
                twin.patterns.clear();
                twin.parts.clear();
                d.tracks.push(twin);
            }),
        )],
        link: None,
    });
    out.push(Hostile {
        name: "send-cycle",
        what: "a send to a track whose destination is the sender",
        error: "error /tracks: routing is not acyclic",
        files: vec![(
            doc_name.clone(),
            hostile_document(ids, |d, ids| {
                let mut b = Track::new(ids.next("trk"), "B");
                b.channel.destination = Some(d.tracks[0].id.clone());
                d.tracks[0].channel.sends.push(Send {
                    to: b.id.clone(),
                    gain: 1.0,
                    pre_fader: false,
                    enabled: true,
                    unknown: Unknown::new(),
                });
                d.tracks.push(b);
            }),
        )],
        link: None,
    });
    out.push(Hostile {
        name: "huge-tick",
        what: "a marker beyond 2^40 ticks",
        error: "error /markers/0/at",
        files: vec![(
            doc_name.clone(),
            hostile_document(ids, |d, ids| {
                d.markers.push(Marker {
                    id: ids.next("mrk"),
                    at: time::TICK_MAX + 1,
                    name: "Far".to_owned(),
                    kind: "marker".to_owned(),
                    length: None,
                    extensions: Extensions::new(),
                    unknown: Unknown::new(),
                });
            }),
        )],
        link: None,
    });
    out.push(Hostile {
        name: "map-unordered",
        what: "an audio map whose second point goes back in time",
        error: "error /tracks/0/patterns/0/events/0/audio/map",
        files: vec![(
            doc_name.clone(),
            hostile_document(ids, |d, _| {
                if let Event::Note(n) = &mut d.tracks[0].patterns[0].events[0] {
                    let mut a = piece("audio/x.wav");
                    a.map.push(MapPoint {
                        frame: 50,
                        tick: -10,
                        unknown: Unknown::new(),
                    });
                    n.audio = Some(a);
                }
            }),
        )],
        link: None,
    });
    out.push(Hostile {
        name: "path-escape",
        what: "an audio reference that leaves the folder",
        error: "error /tracks/0/patterns/0/events/0/audio/file",
        files: vec![(
            doc_name.clone(),
            hostile_document(ids, |d, _| {
                if let Event::Note(n) = &mut d.tracks[0].patterns[0].events[0] {
                    n.audio = Some(piece("audio/../../secret.wav"));
                }
            }),
        )],
        link: None,
    });
    let (tone, _) = sine(440.0, 0.1, 0.5, RATE);
    let tone_bytes = wav(1, RATE, &tone);
    let tone_hash = sha256_hex(&tone_bytes);
    out.push(Hostile {
        name: "size-lie",
        what: "the files index claims a length the file does not have",
        error: "error /files/0/bytes",
        files: vec![
            (
                doc_name.clone(),
                hostile_document(ids, |d, _| {
                    d.files.push(FileEntry {
                        path: "audio/Tone.wav".to_owned(),
                        sha256: tone_hash.clone(),
                        bytes: 4_000_000_000,
                        unknown: Unknown::new(),
                    });
                }),
            ),
            ("audio/Tone.wav".to_owned(), tone_bytes.clone()),
        ],
        link: None,
    });
    out.push(Hostile {
        name: "two-documents",
        what: "two .tutti files at the top of one folder",
        error: "2 documents",
        files: {
            let first = hostile_document(ids, |_, _| {});
            let second = hostile_document(ids, |_, _| {});
            vec![
                (doc_name.clone(), first),
                ("Other.tutti".to_owned(), second),
            ]
        },
        link: None,
    });
    out.push(Hostile {
        name: "higher-major",
        what: "a document of a major version this reader does not know",
        error: "tutti 2.0 is newer",
        files: vec![(
            doc_name.clone(),
            hostile_document(ids, |d, _| {
                d.version = "2.0".to_owned();
            }),
        )],
        link: None,
    });
    out.push(Hostile {
        name: "nan-token",
        what: "a number that is not a number",
        error: "not a tutti document",
        files: vec![(
            doc_name.clone(),
            br#"{"format": "tutti", "version": "1.0", "generator": {"name": "x"}, "ppq": 960,
  "tempo": [{"at": 0, "bpm": NaN}], "meter": [{"at": 0, "numerator": 4, "denominator": 4}]}
"#
            .to_vec(),
        )],
        link: None,
    });
    out.push(Hostile {
        name: "duplicate-key",
        what: "the same key twice in one object",
        error: "duplicate key at /tempo/0/bpm",
        files: vec![(doc_name, br#"{"format": "tutti", "version": "1.0", "generator": {"name": "x"}, "ppq": 960,
  "tempo": [{"at": 0, "bpm": 120, "bpm": 130}], "meter": [{"at": 0, "numerator": 4, "denominator": 4}]}
"#.to_vec())],
        link: None,
    });
    // A project as one file (spec 2.5): an entry that leaves the folder, and one that
    // declares more than a project file may be.
    let slip_document = hostile_document(ids, |_, _| {});
    out.push(Hostile {
        name: "zip-slip",
        what: "a project as one file with an entry whose name leaves the folder",
        error: "leaves the folder",
        files: vec![(
            "Slip.tutti.zip".to_owned(),
            stored_zip(&[
                ("Slip.tutti", &slip_document, None),
                ("../escape.wav", b"RIFF", None),
            ]),
        )],
        link: None,
    });
    let bomb_document = hostile_document(ids, |_, _| {});
    out.push(Hostile {
        name: "zip-bomb",
        what: "a project as one file with an entry that declares more than a project file may be",
        error: "more than a project file may be",
        files: vec![(
            "Bomb.tutti.zip".to_owned(),
            stored_zip(&[
                ("Bomb.tutti", &bomb_document, None),
                ("analysis/big.bin", b"ten bytes!", Some(0xF000_0000)),
            ]),
        )],
        link: None,
    });
    out.push(Hostile {
        name: "device-files-escape",
        what: "a device's own file indexed under a path that leaves its folder",
        error: "error /files/0/path",
        files: vec![(
            "Hostile.tutti".to_owned(),
            hostile_document(ids, |d, _| {
                d.files.push(FileEntry {
                    path: "plugins/files/dev_x/../escape.txt".to_owned(),
                    sha256: "0".repeat(64),
                    bytes: 1,
                    unknown: Unknown::new(),
                });
            }),
        )],
        link: None,
    });
    // A link in place of a folder the reader reads (spec 9): `audio` a link to a folder beside
    // it that holds the very file the index names, so only the link is wrong. A folder link,
    // not a file link: a junction makes it on Windows without a privilege, and a reader that
    // looks only at the last part of a path misses it.
    let tone_frames = (tone_bytes.len() as u64 - 44) / 2;
    out.push(Hostile {
        name: "symlink-audio",
        what: "the audio folder is a link (to link-target/ beside it, which holds the file the index names): refused, nothing read through it. Git keeps no link on every system, so the runner makes it before the check: a copy of this folder, its `audio` a link to `link-target`",
        error: "error /files/0/path: audio/Tone.wav: a link",
        files: vec![
            (
                "Hostile.tutti".to_owned(),
                hostile_document(ids, |d, _| {
                    if let Event::Note(n) = &mut d.tracks[0].patterns[0].events[0] {
                        let mut a = piece("audio/Tone.wav");
                        a.sha256 = tone_hash.clone();
                        a.frames = tone_frames;
                        a.to = tone_frames;
                        a.bpm = None;
                        n.audio = Some(a);
                    }
                    d.files.push(FileEntry {
                        path: "audio/Tone.wav".to_owned(),
                        sha256: tone_hash.clone(),
                        bytes: tone_bytes.len() as u64,
                        unknown: Unknown::new(),
                    });
                }),
            ),
            ("link-target/Tone.wav".to_owned(), tone_bytes.clone()),
        ],
        link: Some(("audio", "link-target")),
    });
    out
}

// --- the Level 1 fixtures ------------------------------------------------------------------------

/// A Level 1 fixture: its name, the project, and the expected table a reader is checked against.
struct Fixture {
    name: &'static str,
    project: Project,
    expected: Value,
}

/// Ticks in a second at the fixtures' 120 bpm and `ppq` 960.
const SECOND: i64 = 1920;

/// The fictitious plugins: no one has them, so what they are given is a table, not a sound.
const PROBE: &str = "clap:org.example.parameter-probe";
const MISSING: &str = "clap:org.example.missing-synth";
const MISSING_EFFECT: &str = "clap:org.example.missing-halver";

/// The ids the `automation` case takes first among Level 1's, its places kept: the case itself is
/// generated last (`main`), so the cases after these keep their ids.
const AUTOMATION_PLACES: u64 = 36;

fn level_1(ids: &mut Ids) -> Vec<Fixture> {
    ids.skip(AUTOMATION_PLACES);
    vec![
        sends(ids),
        warps(ids),
        expressions(ids),
        missing_plugin(ids),
    ]
}

/// A sine on two channels, each at its own amplitude, interleaved.
fn stereo_sine(hz: f64, seconds: f64, left: f64, right: f64, rate: u32) -> (Vec<f32>, u64) {
    let frames = (seconds * rate as f64).round() as u64;
    let mut out = Vec::with_capacity(frames as usize * 2);
    for i in 0..frames {
        let s = (2.0 * PI * hz * i as f64 / rate as f64).sin();
        out.push((left * s) as f32);
        out.push((right * s) as f32);
    }
    (out, frames)
}

/// The RMS of a sine of `amplitude` under a gain running linearly from `g0` to `g1` across a
/// window of many cycles: the sine's mean square times the mean of the squared line,
/// `amplitude / √2 · √((g0² + g0·g1 + g1²) / 3)`; a constant gain when the two are equal.
fn rms_under_ramp(amplitude: f64, g0: f64, g1: f64) -> f64 {
    amplitude / 2f64.sqrt() * ((g0 * g0 + g0 * g1 + g1 * g1) / 3.0).sqrt()
}

/// A value that is zero but for rounding (`cos(π/2)`), written as zero.
fn clean(x: f64) -> f64 {
    if x.abs() < 1e-12 { 0.0 } else { x }
}

/// A tick that is whole but for rounding, written whole.
fn snap(tick: f64) -> f64 {
    if (tick - tick.round()).abs() < 1e-6 {
        tick.round()
    } else {
        tick
    }
}

/// A curve's value at a tick (spec 6.8, and 6.7's expressions): `hold` keeps a point's value
/// until the next point, `linear` runs to it. The fixtures ask nothing before a curve's first
/// point or after its last, which the spec leaves unsaid.
/// A curve's value at a tick, by the core's arithmetic (spec 6.8).
fn curve_value(points: &[Point], tick: f64) -> f64 {
    time::curve_value(points, tick).expect("a curve with points")
}

fn point(at: i64, value: f64, curve: Curve) -> Point {
    Point::new(at, value, curve)
}

fn channel_target(channel: &str, to: Option<Id>) -> Target {
    Target {
        channel: Some(channel.to_owned()),
        to,
        ..Target::default()
    }
}

/// A parameter event setting `target` (spec 6.7).
fn change(id: Id, at: i64, target: &Target, value: f64, curve: Curve) -> Event {
    let mut event = ParamEvent::of(id, at, target.clone(), value);
    event.curve = curve;
    Event::Param(event)
}

/// A promoted parameter's event (spec 6.7).
fn named(id: Id, at: i64, name: &str, value: f64, curve: Curve) -> Event {
    let mut event = ParamEvent::named(id, at, name, value);
    event.curve = curve;
    Event::Param(event)
}

/// An automation pattern (spec 6.5, 6.8): `param` events alone.
fn automation_pattern(ids: &mut Ids, name: &str, length: i64, events: Vec<Event>) -> Pattern {
    let mut pattern = pattern(ids, name, length, events);
    pattern.automation = true;
    pattern
}

fn send_to(to: &Id, gain: f64, pre_fader: bool, enabled: bool) -> Send {
    Send {
        to: to.clone(),
        gain,
        pre_fader,
        enabled,
        unknown: Unknown::new(),
    }
}

/// `b`'s keys after `a`'s, in one object.
fn join(mut a: Value, b: Value) -> Value {
    if let (Value::Object(a), Value::Object(b)) = (&mut a, b) {
        a.extend(b);
    }
    a
}

/// A time on the tempo map, as the tables give it: the tick (an integer when it is whole), its
/// seconds, its sample at 48 kHz.
fn when(map: &time::TempoMap, tick: f64) -> Value {
    let at = if tick.fract() == 0.0 {
        json!(tick as i64)
    } else {
        json!(tick)
    };
    json!({"tick": at, "seconds": map.seconds_at(tick), "sample_48000": map.samples_at(tick, 48_000)})
}

/// What `sets` (`what` in the table: a `target`, or a promoted `param`) is on a track at each of
/// `ticks`, one row each (spec 6.8): a part's automation where a part's span holds the tick, else
/// `own`, its own value.
fn value_rows(
    map: &time::TempoMap,
    track: &Track,
    what: Value,
    sets: &automation::Resolved,
    own: f64,
    ticks: &[i64],
    out: &mut Vec<Value>,
) {
    for &tick in ticks {
        let (value, from) = match automation::value_at(track, sets, tick as f64) {
            Some(value) => (value, "a part"),
            None => (own, "its own"),
        };
        out.push(join(
            join(
                join(json!({"track": track.id.as_str()}), what.clone()),
                when(map, tick as f64),
            ),
            json!({"value": value, "from": from}),
        ));
    }
}

/// A target, as a value row names it.
fn target_row(target: &Target) -> Value {
    json!({"target": serde_json::to_value(target).unwrap()})
}

/// What the master carries over a window of seconds while one track sounds: the RMS of each
/// output channel.
fn heard(track: &Track, from: f64, to: f64, left: f64, right: f64) -> Value {
    json!({"track": track.id.as_str(), "name": track.name, "from_seconds": from, "to_seconds": to,
        "rms_left": clean(left), "rms_right": clean(right)})
}

/// A track playing `piece` `times` times back to back, a second each (the tones are whole
/// cycles, so they join without a seam), from `at` on the track.
fn tone_track(ids: &mut Ids, name: &str, at: i64, times: i64, piece: &AudioPiece) -> Track {
    let mut t = Track::new(ids.next("trk"), name);
    let mut events = Vec::new();
    for k in 0..times {
        let mut n = note(ids, k * SECOND, SECOND, 60, 1.0);
        if let Event::Note(x) = &mut n {
            x.audio = Some(piece.clone());
        }
        events.push(n);
    }
    let pat = pattern(ids, name, times * SECOND, events);
    let pat_id = pat.id.clone();
    t.patterns.push(pat);
    t.parts.push(part(ids, &pat_id, at, times * SECOND));
    t
}

fn param(id: &str, name: &str, value: f64, min: f64, max: f64, unit: &str) -> Param {
    Param {
        id: id.to_owned(),
        name: Some(name.to_owned()),
        value,
        normalized: None,
        min: Some(min),
        max: Some(max),
        unit: Some(unit.to_owned()),
        text: None,
        unknown: Unknown::new(),
    }
}

fn example_dependency(id: &str, name: &str, page: &str) -> Dependency {
    Dependency {
        vendor: Some("Example".to_owned()),
        version: Some("1.0.0".to_owned()),
        url: Some(format!("https://example.org/{page}")),
        formats: vec!["clap".to_owned()],
        ..Dependency::plugin(id, name)
    }
}

/// automation (spec 6.8, 6.3): channel targets heard, each track alone in its own seconds so no
/// solo enters, each one's automation an automation part over its tone (gain held, then a line
/// running to the part's end; pan held; mute a line, muted from 0.5; a send's gain); values at
/// stated ticks of a fictitious device's parameters, its own parameter in one pattern two parts
/// share and a third loops, a promoted name in an automation part, and a parameter event in a
/// pattern of its own, each target's own value outside a part's span; and the master's gain over
/// the song, after every track has ended.
fn automation(ids: &mut Ids) -> Fixture {
    let mut p = Project::new(generator());
    let (mono, mono_frames) = sine(440.0, 1.0, 0.5, RATE);
    let mono_hash = p.add_file("audio/Tone-440.wav", wav(1, RATE, &mono));
    let (stereo, stereo_frames) = stereo_sine(440.0, 1.0, 0.5, 0.25, RATE);
    let stereo_hash = p.add_file("audio/Tone-440-stereo.wav", wav(2, RATE, &stereo));
    let mono_piece = audio_piece("audio/Tone-440.wav", &mono_hash, mono_frames, None);
    let mut stereo_piece = audio_piece(
        "audio/Tone-440-stereo.wav",
        &stereo_hash,
        stereo_frames,
        None,
    );
    stereo_piece.channels = 2;
    let map = time::TempoMap::new(960, &p.document.tempo);
    let rms = 0.5 / 2f64.sqrt();
    // A mono source at the centre, each side (equal power, spec 6.2).
    let centre = (PI / 4.0).cos();
    let mut heard_rows = Vec::new();
    let mut values = Vec::new();
    let windows = |base: f64| {
        [
            (base + 0.1, base + 0.9),
            (base + 1.1, base + 1.9),
            (base + 2.1, base + 2.9),
        ]
    };
    // An automation part playing `events` at `at` for three seconds, on `track`.
    let ride = |ids: &mut Ids, track: &mut Track, name: &str, at: i64, events: Vec<Event>| {
        let pattern = automation_pattern(ids, name, 3 * SECOND, events);
        let pattern_id = pattern.id.clone();
        track.patterns.push(pattern);
        track.parts.push(part(ids, &pattern_id, at, 3 * SECOND));
    };

    // Gain, from second 0: held at 1, then a line from 0.5 to 0.25 at the part's end, three
    // seconds on.
    let mut gain = tone_track(ids, "Gain", 0, 3, &mono_piece);
    let target = channel_target("gain", None);
    let events = vec![
        change(ids.next("evt"), 0, &target, 1.0, Curve::Hold),
        change(ids.next("evt"), SECOND, &target, 0.5, Curve::Linear),
        change(ids.next("evt"), 3 * SECOND, &target, 0.25, Curve::Hold),
    ];
    ride(ids, &mut gain, "Gain ride", 0, events);
    let value = |track: &Track, target: &Target, seconds: f64| {
        let sets = automation::resolve(target).unwrap();
        automation::value_at(track, &sets, map.tick_at(seconds)).unwrap()
    };
    for (from, to) in windows(0.0) {
        let (g0, g1) = (value(&gain, &target, from), value(&gain, &target, to));
        let each = centre * rms_under_ramp(0.5, g0, g1);
        heard_rows.push(heard(&gain, from, to, each, each));
    }
    value_rows(
        &map,
        &gain,
        target_row(&target),
        &automation::resolve(&target).unwrap(),
        gain.channel.gain,
        &[0, SECOND - 1, SECOND, 2 * SECOND, 3 * SECOND, 4 * SECOND],
        &mut values,
    );

    // Pan, from second 4: hard left, hard right, centre, each held.
    let b = 4 * SECOND;
    let mut pan = tone_track(ids, "Pan", b, 3, &mono_piece);
    let target = channel_target("pan", None);
    let events = vec![
        change(ids.next("evt"), 0, &target, -1.0, Curve::Hold),
        change(ids.next("evt"), SECOND, &target, 1.0, Curve::Hold),
        change(ids.next("evt"), 2 * SECOND, &target, 0.0, Curve::Hold),
    ];
    ride(ids, &mut pan, "Pan ride", b, events);
    for (from, to) in windows(4.0) {
        let theta = (value(&pan, &target, from) + 1.0) * PI / 4.0;
        heard_rows.push(heard(&pan, from, to, rms * theta.cos(), rms * theta.sin()));
    }
    value_rows(
        &map,
        &pan,
        target_row(&target),
        &automation::resolve(&target).unwrap(),
        pan.channel.pan,
        &[
            0,
            b,
            b + SECOND - 1,
            b + SECOND,
            b + 2 * SECOND,
            b + 3 * SECOND,
        ],
        &mut values,
    );

    // Mute, from second 8: a line from 0 to 1 over two seconds, muted from 0.5 (second 9) on,
    // then held at 1, and 0 again from second 10.5.
    let b = 8 * SECOND;
    let mut mute = tone_track(ids, "Mute", b, 3, &mono_piece);
    let target = channel_target("mute", None);
    let events = vec![
        change(ids.next("evt"), 0, &target, 0.0, Curve::Linear),
        change(ids.next("evt"), 2 * SECOND, &target, 1.0, Curve::Hold),
        change(
            ids.next("evt"),
            2 * SECOND + SECOND / 2,
            &target,
            0.0,
            Curve::Hold,
        ),
    ];
    ride(ids, &mut mute, "Mute ride", b, events);
    for (from, to) in [(8.1, 8.9), (9.1, 10.4), (10.6, 10.9)] {
        let muted = value(&mute, &target, from) >= 0.5;
        assert_eq!(
            muted,
            value(&mute, &target, to) >= 0.5,
            "a window the mute does not change in"
        );
        let each = if muted { 0.0 } else { centre * rms };
        heard_rows.push(heard(&mute, from, to, each, each));
    }
    let first = values.len();
    value_rows(
        &map,
        &mute,
        target_row(&target),
        &automation::resolve(&target).unwrap(),
        0.0,
        &[
            b,
            b + SECOND - 1,
            b + SECOND,
            b + 2 * SECOND,
            b + 2 * SECOND + SECOND / 2 - 1,
            b + 2 * SECOND + SECOND / 2,
        ],
        &mut values,
    );
    for row in &mut values[first..] {
        let muted = row["value"].as_f64().unwrap() >= 0.5;
        row["muted"] = json!(muted);
    }

    // A send's gain, from second 12: a stereo tone (so no pan law enters), the fader down and a
    // pre-fader send, so only the return is heard; the send held at 1, then a line from 0.5 to
    // 0 over a second, then held at 0.
    let b = 12 * SECOND;
    let ret = Track::new(ids.next("trk"), "Return");
    let mut send = tone_track(ids, "Send", b, 3, &stereo_piece);
    send.channel.gain = 0.0;
    send.channel.sends.push(send_to(&ret.id, 1.0, true, true));
    let target = channel_target("send", Some(ret.id.clone()));
    let events = vec![
        change(ids.next("evt"), 0, &target, 1.0, Curve::Hold),
        change(ids.next("evt"), SECOND, &target, 0.5, Curve::Linear),
        change(ids.next("evt"), 2 * SECOND, &target, 0.0, Curve::Hold),
    ];
    ride(ids, &mut send, "Send ride", b, events);
    for (from, to) in windows(12.0) {
        let (g0, g1) = (value(&send, &target, from), value(&send, &target, to));
        heard_rows.push(heard(
            &send,
            from,
            to,
            rms_under_ramp(0.5, g0, g1),
            rms_under_ramp(0.25, g0, g1),
        ));
    }
    value_rows(
        &map,
        &send,
        target_row(&target),
        &automation::resolve(&target).unwrap(),
        1.0,
        &[
            b,
            b + SECOND - 1,
            b + SECOND,
            b + SECOND + SECOND / 2,
            b + 2 * SECOND,
            b + 3 * SECOND,
        ],
        &mut values,
    );

    // A device of a fictitious plugin, on a track that sounds nothing.
    let mut device_track = Track::new(ids.next("trk"), "Device");
    let mut probe = device(ids, "audio_effect", "Parameter probe", PROBE);
    probe.params = vec![
        param("1", "Amount", 0.0, 0.0, 1.0, "linear"),
        param("2", "Frequency", 220.0, 20.0, 20000.0, "hertz"),
        param("3", "Steps", 0.0, 0.0, 16.0, "other"),
    ];
    let probe_id = probe.id.clone();
    device_track.devices.push(probe);
    for (name, param) in [("frequency", "2"), ("steps", "3")] {
        device_track
            .parameters
            .push(Promoted::new(name, probe_id.clone(), param));
    }
    // Its own parameter: a pattern a second long, a line from 0 to 1 over its first half, played
    // by a part at second 0 and one at second 2, which share it, and looped twice by a third at
    // second 4.
    let amount = Target::device(probe_id.clone(), "1");
    let events = vec![
        change(ids.next("evt"), 0, &amount, 0.0, Curve::Linear),
        change(ids.next("evt"), SECOND / 2, &amount, 1.0, Curve::Hold),
    ];
    let shared = automation_pattern(ids, "Amount", SECOND, events);
    let shared_id = shared.id.clone();
    device_track.patterns.push(shared);
    device_track.parts.push(part(ids, &shared_id, 0, SECOND));
    device_track
        .parts
        .push(part(ids, &shared_id, 2 * SECOND, SECOND));
    let mut looped = part(ids, &shared_id, 4 * SECOND, 2 * SECOND);
    looped.r#loop = Some(LoopRange::new(0, SECOND));
    device_track.parts.push(looped);
    // A promoted name: steps of a second each in an automation part.
    let events = vec![
        named(ids.next("evt"), 0, "frequency", 220.0, Curve::Hold),
        named(ids.next("evt"), SECOND, "frequency", 440.0, Curve::Hold),
        named(ids.next("evt"), 2 * SECOND, "frequency", 880.0, Curve::Hold),
    ];
    ride(ids, &mut device_track, "Frequency", 0, events);
    // A parameter event through another promoted name, in a pattern that isn't automation's own.
    let step_at = 3 * SECOND / 2;
    let step = named(ids.next("evt"), step_at, "steps", 4.0, Curve::Hold);
    let steps = pattern(ids, "Steps", 3 * SECOND, vec![step]);
    let steps_id = steps.id.clone();
    device_track.patterns.push(steps);
    device_track.parts.push(part(ids, &steps_id, 0, 3 * SECOND));
    value_rows(
        &map,
        &device_track,
        target_row(&amount),
        &automation::resolve(&amount).unwrap(),
        0.0,
        &[
            0,
            SECOND / 4,
            SECOND / 2,
            SECOND - 1,
            SECOND,
            2 * SECOND + SECOND / 4,
            3 * SECOND,
            4 * SECOND + SECOND / 4,
            5 * SECOND - 1,
            5 * SECOND,
            5 * SECOND + SECOND / 4,
            6 * SECOND,
        ],
        &mut values,
    );
    for (name, param, own, ticks) in [
        (
            "frequency",
            "2",
            220.0,
            vec![
                0,
                SECOND - 1,
                SECOND,
                2 * SECOND - 1,
                2 * SECOND,
                3 * SECOND,
            ],
        ),
        ("steps", "3", 0.0, vec![step_at - 1, step_at, 3 * SECOND]),
    ] {
        value_rows(
            &map,
            &device_track,
            json!({"param": name, "resolves_to": {"device": probe_id.as_str(), "param": param}}),
            &automation::resolve_name(&device_track, name),
            own,
            &ticks,
            &mut values,
        );
    }

    // The master's gain (spec 6.3), after every track has ended: 1 to second 16, a line to 0.5
    // at second 17, held after.
    p.document.master.automation = vec![
        point(16 * SECOND, 1.0, Curve::Linear),
        point(17 * SECOND, 0.5, Curve::Hold),
    ];
    let master: Vec<Value> = [
        0,
        16 * SECOND,
        16 * SECOND + SECOND / 2,
        17 * SECOND,
        18 * SECOND,
    ]
    .iter()
    .map(|&tick| {
        join(
            when(&map, tick as f64),
            json!({"gain": p.document.master.gain_at(tick as f64)}),
        )
    })
    .collect();

    p.document.dependencies.push(example_dependency(
        PROBE,
        "Parameter probe",
        "parameter-probe",
    ));
    p.document.tracks = vec![gain, pan, mute, send, ret, device_track];
    Fixture {
        name: "automation",
        project: p,
        expected: json!({
            "what": "Automation in patterns (6.8), heard and given. Channel targets, heard: each track sounds alone in its own seconds (no solo), its automation an automation part over its tone, and the master's RMS per output channel over each window is within 0.5 dB of these: gain held at 1, then a line from 0.5 to 0.25 at the part's end; pan held hard left, hard right, centre (a mono tone, equal power); mute a line from 0 to 1, muted from 0.5 on; a send's gain held at 1, then a line from 0.5 to 0, the source's fader down and its send pre-fader so only the return is heard (a stereo tone, left 0.5 and right 0.25). And each target's value at these ticks, which is what a host gives it, the plain value: a part's automation inside the part's span, from its first change of the target to its end, and the target's own value outside it (the channel's, the snapshot's): a device's parameter in one pattern two parts share and a third loops, a promoted name resolving to a parameter of the device, a parameter event through another promoted name. The master's gain over the song (6.3), after every track has ended, so nothing heard changes. The device's plugin is fictitious: its values are heard only through a plugin that shows them (the `plugin` case's reference CLAP, once there is one); until then a host checks its own evaluation against them.",
            "rate": 48000,
            "tolerance_db": 0.5,
            "heard": heard_rows,
            "values": values,
            "master": master,
        }),
    }
}

/// note-modulations: notes on an instrument of a fictitious plugin, one modulating a promoted
/// parameter, one a device's parameter by its id, one neither: what each note's own voice is
/// given; two leading the channel's gain in turn, one value for the track; an audio note
/// offsetting its own track's pan.
fn note_modulations(ids: &mut Ids) -> Fixture {
    let mut p = Project::new(generator());
    let map = time::TempoMap::new(960, &p.document.tempo);
    let length = 2 * SECOND;
    let mut track = Track::new(ids.next("trk"), "Voices");
    let mut probe = device(ids, "instrument", "Parameter probe", PROBE);
    probe.params = vec![
        param("1", "Amount", 0.5, 0.0, 1.0, "linear"),
        param("2", "Frequency", 1000.0, 20.0, 20000.0, "hertz"),
    ];
    let probe_id = probe.id.clone();
    track.devices.push(probe);
    track
        .parameters
        .push(Promoted::new("amount", probe_id.clone(), "1"));
    // The promoted name: up by 0.25 over the first second, held there.
    let swell = vec![
        point(0, 0.0, Curve::Linear),
        point(SECOND, 0.25, Curve::Hold),
    ];
    // The device's parameter by its id: down 500 Hz from the start, back up from half a second
    // on, by a straight line to its end.
    let dip = vec![
        point(0, -500.0, Curve::Hold),
        point(SECOND / 2, -500.0, Curve::Linear),
        point(length, 0.0, Curve::Hold),
    ];
    let mut swelled = note(ids, 0, length, 60, 0.8);
    if let Event::Note(n) = &mut swelled {
        n.modulations = vec![Modulation::named("amount", swell.clone())];
    }
    let mut dipped = note(ids, 0, length, 64, 0.8);
    if let Event::Note(n) = &mut dipped {
        n.modulations = vec![Modulation::device(probe_id.clone(), "2", dip.clone())];
    }
    let plain = note(ids, 0, length, 67, 0.8);
    // The channel's gain, one value for the track: C5 (72) from the start, down 0.5 over the
    // first second on a bent line; D5 (74) from the second second, the latest note, takes it
    // over: -0.25, spread 0.1.
    let mut bent_start = point(0, 0.0, Curve::Linear);
    bent_start.curvature = 0.5;
    let bent = vec![bent_start, point(SECOND, -0.5, Curve::Hold)];
    let mut spread_point = point(0, -0.25, Curve::Hold);
    spread_point.spread = 0.1;
    let spread = vec![spread_point];
    let gain = channel_target("gain", None);
    let mut first = note(ids, 0, length, 72, 0.8);
    if let Event::Note(n) = &mut first {
        n.modulations = vec![Modulation {
            target: Some(gain.clone()),
            points: bent.clone(),
            ..Modulation::default()
        }];
    }
    let mut latest = note(ids, SECOND, SECOND, 74, 0.8);
    if let Event::Note(n) = &mut latest {
        n.modulations = vec![Modulation {
            target: Some(gain.clone()),
            points: spread.clone(),
            ..Modulation::default()
        }];
    }
    let ticks = [0i64, SECOND / 4, SECOND / 2, SECOND, 3 * SECOND / 2];
    let rows = |points: &[Point]| -> Vec<Value> {
        ticks
            .iter()
            .map(|&tick| {
                join(
                    when(&map, tick as f64),
                    json!({"offset": curve_value(points, tick as f64)}),
                )
            })
            .collect()
    };
    let notes = vec![
        json!({"note": swelled.id(), "pitch": 60, "param": "amount", "resolves_to": {"device": probe_id.as_str(), "param": "1"}, "times": rows(&swell)}),
        json!({"note": dipped.id(), "pitch": 64, "target": {"device": probe_id.as_str(), "param": "2"}, "times": rows(&dip)}),
        json!({"note": plain.id(), "pitch": 67, "modulations": []}),
    ];
    let shared = ticks
        .iter()
        .map(|&tick| {
            let (by, points, start) = if tick < SECOND {
                (first.id(), &bent, 0)
            } else {
                (latest.id(), &spread, SECOND)
            };
            let offset = curve_value(points, (tick - start) as f64);
            let row = json!({"leading": by, "offset": offset});
            let row = if points[0].spread > 0.0 {
                join(row, json!({"within": points[0].spread}))
            } else {
                row
            };
            join(when(&map, tick as f64), row)
        })
        .collect::<Vec<_>>();
    let pat = pattern(
        ids,
        "Voices",
        length,
        vec![swelled, dipped, plain, first, latest],
    );
    let pat_id = pat.id.clone();
    track.patterns.push(pat);
    track.parts.push(part(ids, &pat_id, 0, length));
    p.document.tracks.push(track);
    // An audio note offsets its own track's pan: left 0.5 for its whole length.
    let (tone, frames) = sine(440.0, 2.0, 0.5, RATE);
    let hash = p.add_file("audio/Tone-440.wav", wav(1, RATE, &tone));
    let piece = audio_piece("audio/Tone-440.wav", &hash, frames, None);
    let mut voice = tone_track(ids, "Voice", 0, 1, &piece);
    let leftward = vec![point(0, -0.5, Curve::Hold)];
    let voice_note = match voice.patterns[0].events.first_mut() {
        Some(Event::Note(n)) => {
            n.modulations = vec![Modulation {
                target: Some(channel_target("pan", None)),
                points: leftward.clone(),
                ..Modulation::default()
            }];
            n.id.clone()
        }
        _ => unreachable!("tone_track makes one note"),
    };
    let voice_rows = [0i64, SECOND / 2]
        .iter()
        .map(|&tick| {
            join(
                when(&map, tick as f64),
                json!({"offset": curve_value(&leftward, tick as f64)}),
            )
        })
        .collect::<Vec<_>>();
    p.document.tracks.push(voice);
    p.document.dependencies.push(example_dependency(
        PROBE,
        "Parameter probe",
        "parameter-probe",
    ));
    Fixture {
        name: "note-modulations",
        project: p,
        expected: json!({
            "what": "A note's own modulation of its track's parameters (6.7). Notes on an instrument of a fictitious plugin: C4 (60) modulates the promoted `amount`, up 0.25 over the first second and held; E4 (64) modulates the device's parameter 2 by its id, down 500 Hz, held for half a second, then a line back to 0 at its end; G4 (67) modulates nothing. If the instrument modulates them per note, each of those notes' own voice is given the offsets in `notes`, a plain value added to the parameter for that note alone (a CLAP host's polyphonic modulation amount), the parameter's own value and the other notes' voices untouched. C5 (72) and D5 (74) modulate the track's channel gain, one value for the track: C5 from the start down 0.5 over the first second on a line bent by curvature 0.5; D5, starting at the second second, is then the latest note and leads with -0.25, drawn anew each time it plays within 0.1 of that (`within`). `shared` gives the gain's offset and the note leading it. The track Voice's audio note offsets that track's pan by -0.5 while it plays (`voice`). The plugin is fictitious: a host checks its own evaluation against these.",
            "rate": 48000,
            "notes": notes,
            "shared": {"target": {"channel": "gain"}, "times": shared},
            "voice": {"note": voice_note.as_str(), "target": {"channel": "pan"}, "times": voice_rows},
        }),
    }
}

/// sends: a send to a return pre-fader with the fader down, post-fader through two faders, and
/// one switched off; each source alone in its own seconds.
fn sends(ids: &mut Ids) -> Fixture {
    let mut p = Project::new(generator());
    let (stereo, frames) = stereo_sine(440.0, 1.0, 0.5, 0.25, RATE);
    let hash = p.add_file("audio/Tone-440-stereo.wav", wav(2, RATE, &stereo));
    let mut piece = audio_piece("audio/Tone-440-stereo.wav", &hash, frames, None);
    piece.channels = 2;
    let (left, right) = (0.5 / 2f64.sqrt(), 0.25 / 2f64.sqrt());
    let return_a = Track::new(ids.next("trk"), "Return A");
    let mut return_b = Track::new(ids.next("trk"), "Return B");
    return_b.channel.gain = 0.5;
    let mut sink = Track::new(ids.next("trk"), "Sink");
    sink.channel.mute = true;
    // From second 0: the fader down, a pre-fader send at 0.5 to Return A, still heard.
    let mut pre = tone_track(ids, "Pre-fader", 0, 1, &piece);
    pre.channel.gain = 0.0;
    pre.channel
        .sends
        .push(send_to(&return_a.id, 0.5, true, true));
    // From second 2: the fader at 0.5, a post-fader send at 0.5 to Return B (fader 0.5); the
    // source's own output goes to a muted track, so only the return is heard.
    let mut post = tone_track(ids, "Post-fader", 2 * SECOND, 1, &piece);
    post.channel.gain = 0.5;
    post.channel.destination = Some(sink.id.clone());
    post.channel
        .sends
        .push(send_to(&return_b.id, 0.5, false, true));
    // From second 4: the fader down, a pre-fader send to Return A switched off.
    let mut off = tone_track(ids, "Disabled", 4 * SECOND, 1, &piece);
    off.channel.gain = 0.0;
    off.channel
        .sends
        .push(send_to(&return_a.id, 1.0, true, false));
    let heard_rows = vec![
        join(
            heard(&pre, 0.1, 0.9, 0.5 * left, 0.5 * right),
            json!({"path": "the pre-fader send at 0.5 into Return A at 1"}),
        ),
        join(
            heard(&post, 2.1, 2.9, 0.125 * left, 0.125 * right),
            json!({"path": "the fader at 0.5, the post-fader send at 0.5, Return B at 0.5"}),
        ),
        join(
            heard(&off, 4.1, 4.9, 0.0, 0.0),
            json!({"path": "a disabled send: nothing"}),
        ),
    ];
    p.document.tracks = vec![pre, post, off, return_a, return_b, sink];
    Fixture {
        name: "sends",
        project: p,
        expected: json!({
            "what": "Each source sounds alone in its own seconds (no solo), and the master's RMS per output channel over each window is within 0.5 dB of these: a pre-fader send is heard with its source's fader down; a post-fader send follows the source's fader, and its return's fader after it; a disabled send sends nothing. The tone is stereo, left 0.5 and right 0.25, at the centre, so no pan law enters.",
            "tolerance_db": 0.5,
            "heard": heard_rows,
        }),
    }
}

/// warps: one click loop three ways under the spec's tempo ramp: warped by a three-point map,
/// anchored by one point at its bpm, and unwarped.
fn warps(ids: &mut Ids) -> Fixture {
    let mut p = Project::new(generator());
    p.document.tempo = vec![
        TempoPoint {
            at: 0,
            bpm: 120.0,
            curve: Curve::Linear,
            unknown: Unknown::new(),
        },
        TempoPoint {
            at: 3840,
            bpm: 60.0,
            curve: Curve::Hold,
            unknown: Unknown::new(),
        },
    ];
    let (samples, frames) = click_loop(100.0, 2, RATE);
    let hash = p.add_file("audio/Click-loop_100.wav", wav(1, RATE, &samples));
    // A click every beat at 100 bpm: 0.6 s, 26 460 frames.
    let beat = 26_460u64;
    assert_eq!(frames, 8 * beat);
    let map = time::TempoMap::new(960, &p.document.tempo);
    let map_point = |frame: u64, tick: i64| MapPoint {
        frame,
        tick,
        unknown: Unknown::new(),
    };
    let mut warped = audio_piece("audio/Click-loop_100.wav", &hash, frames, Some(100.0));
    // Two clicks squeezed into a beat and a half, the next two stretched over three beats, the
    // rest at the loop's own 100 bpm.
    warped.map = vec![
        map_point(0, 0),
        map_point(2 * beat, 1440),
        map_point(4 * beat, 4320),
    ];
    let anchored = audio_piece("audio/Click-loop_100.wav", &hash, frames, Some(100.0));
    let unwarped = audio_piece("audio/Click-loop_100.wav", &hash, frames, None);
    // The window every piece plays in: the warped loop's last frame falls at tick 8160.
    let window = 8160;
    let mut tracks = Vec::new();
    for (name, piece) in [
        ("Warped", warped),
        ("Anchored", anchored),
        ("Unwarped", unwarped),
    ] {
        let placement = time::Placement::new(960, RATE, &piece.map, piece.bpm);
        let clicks: Vec<Value> = (0..8)
            .map(|k| {
                let frame = k * beat;
                let head = json!({"click": k, "source_frame": frame});
                match placement.tick_of_frame(frame as f64) {
                    Some(tick) => join(head, when(&map, snap(tick))),
                    None => {
                        // Unwarped: its start follows the grid, its content plays at 1×.
                        let seconds = map.seconds_at(0.0) + frame as f64 / RATE as f64;
                        join(
                            head,
                            json!({"seconds": seconds, "sample_48000": time::round_half_up(seconds * 48_000.0)}),
                        )
                    }
                }
            })
            .collect();
        let mut t = Track::new(ids.next("trk"), name);
        tracks.push(json!({"track": t.id.as_str(), "name": name,
            "map": serde_json::to_value(&piece.map).unwrap(), "bpm": piece.bpm, "clicks": clicks}));
        let mut n = note(ids, 0, window, 60, 1.0);
        if let Event::Note(x) = &mut n {
            x.audio = Some(piece);
        }
        let pat = pattern(ids, name, window, vec![n]);
        let pat_id = pat.id.clone();
        t.patterns.push(pat);
        t.parts.push(part(ids, &pat_id, 0, window));
        p.document.tracks.push(t);
    }
    Fixture {
        name: "warps",
        project: p,
        expected: json!({
            "what": "A click loop recorded at 100 bpm (a 1 kHz click every 26460 frames at 44100 Hz), three ways, each track soloed in turn, under the tempo ramp of 5.2 (120 to 60 bpm over four beats, then 60): warped by a three-point map (two clicks squeezed into a beat and a half, the next two stretched over three beats, the rest at its bpm); anchored by one point at its bpm; unwarped (bpm null). Each click starts at these seconds and samples at 48000 Hz. The warped and anchored loops follow the map and the ramp, stretched with the pitch kept (the clicks stay 1 kHz); the unwarped one plays at its own speed whatever the tempo.",
            "rate": 48000,
            "click_hz": 1000,
            "tracks": tracks,
        }),
    }
}

/// expressions: two notes at once, one bent by its own pitch curve, the other not.
fn expressions(ids: &mut Ids) -> Fixture {
    let mut p = Project::new(generator());
    let map = time::TempoMap::new(960, &p.document.tempo);
    let length = 4 * 960;
    // Held at 0 for a beat, up an octave over the next two, held there.
    let curve = vec![
        point(0, 0.0, Curve::Hold),
        point(960, 0.0, Curve::Linear),
        point(2880, 12.0, Curve::Hold),
        point(length, 12.0, Curve::Hold),
    ];
    let mut bent = note(ids, 0, length, 69, 0.8);
    if let Event::Note(n) = &mut bent {
        n.expressions = Some(Expressions {
            pitch: curve.clone(),
            ..Expressions::default()
        });
    }
    let still = note(ids, 0, length, 57, 0.8);
    let ticks = [480i64, 1440, 1920, 2400, 3360];
    let rows = |points: Option<&[Point]>| -> Vec<Value> {
        ticks
            .iter()
            .map(|&tick| {
                let semitones = points.map_or(0.0, |p| curve_value(p, tick as f64));
                join(
                    when(&map, tick as f64),
                    json!({"semitones": semitones, "ratio": 2f64.powf(semitones / 12.0)}),
                )
            })
            .collect()
    };
    let notes = vec![
        json!({"note": bent.id(), "pitch": 69, "times": rows(Some(curve.as_slice()))}),
        json!({"note": still.id(), "pitch": 57, "times": rows(None)}),
    ];
    let mut t = Track::new(ids.next("trk"), "Bend");
    let pat = pattern(ids, "Bend", length, vec![bent, still]);
    let pat_id = pat.id.clone();
    t.patterns.push(pat);
    t.parts.push(part(ids, &pat_id, 0, length));
    p.document.tracks.push(t);
    Fixture {
        name: "expressions",
        project: p,
        expected: json!({
            "what": "Two notes at once on a track without a device, sounded by the reader's own instrument as Level 0's notes are: A4 (69) bends by its own pitch curve (6.7: held at 0 for a beat, up an octave over the next two, held there), A3 (57) carries none and stays: a note's curve, not the channel's bend. The pitch heard, in semitones above each note's own pitch and as a frequency ratio, at these times, within 10 cents.",
            "rate": 48000,
            "tolerance_cents": 10,
            "notes": notes,
        }),
    }
}

/// missing-plugin: a device of a fictitious plugin with a state, a snapshot, a dependency entry
/// and a current render.
fn missing_plugin(ids: &mut Ids) -> Fixture {
    let mut p = Project::new(generator());
    let state = p.add_state(
        b"tutti fixture: the state of a plugin no one has\n".to_vec(),
        "clap",
    );
    let dependency = example_dependency(MISSING, "Missing synth", "missing-synth");
    p.document.dependencies.push(dependency.clone());
    let mut t = Track::new(ids.next("trk"), "Synth");
    t.channel.gain = 0.5;
    let mut synth = device(ids, "instrument", "Missing synth", MISSING);
    synth.state = Some(state.clone());
    let mut level = param("0", "Level", 0.5, 0.0, 1.0, "linear");
    level.normalized = Some(0.5);
    level.text = Some("50 %".to_owned());
    synth.params.push(level);
    let synth_json = serde_json::to_value(&synth).unwrap();
    let synth_id = synth.id.clone();
    t.devices.push(synth);
    let events: Vec<Event> = (0..4).map(|i| note(ids, i * 480, 420, 69, 0.8)).collect();
    let pat = pattern(ids, "Notes", SECOND, events);
    let pat_id = pat.id.clone();
    t.patterns.push(pat);
    t.parts.push(part(ids, &pat_id, 0, SECOND));
    // The chain's output over the part, before the fader: a stereo sine, both sides 0.5, exactly
    // the second the range is.
    let (render, frames) = stereo_sine(440.0, 1.0, 0.5, 0.5, RATE);
    let render_bytes = wav(2, RATE, &render);
    let facts = AudioFacts {
        sample_rate: RATE,
        channels: 2,
        frames,
    };
    let devices = render::with_effects(&t);
    let mut r = Render::new(
        "renders/Synth_000.wav",
        &sha256_hex(&render_bytes),
        facts,
        devices,
        0,
        SECOND,
    );
    r.fingerprint = render_fingerprint(&p.document, &t, &r.devices, 0, SECOND);
    t.renders.push(r);
    p.add_file("renders/Synth_000.wav", render_bytes);
    let each = 0.5 * 0.5 / 2f64.sqrt();
    let heard_rows = vec![heard(&t, 0.1, 0.9, each, each)];
    p.document.tracks.push(t);
    Fixture {
        name: "missing-plugin",
        project: p,
        expected: json!({
            "what": "A device of a plugin no one has (fictitious), with a state, a snapshot, a dependency entry and a current render (7.6, 7.7). A reader opens the project; names the missing plugin from its dependencies entry; plays the render in the device's place, through the track's fader at 0.5, so the master's RMS per output channel over the window is within 0.5 dB of these; keeps the device, its state file and its snapshot as they are; and writes an edit it makes to that device into overrides only, after which the render is stale (the fingerprint covers the device).",
            "plugin": MISSING,
            "reports": {"name": dependency.name, "vendor": dependency.vendor, "version": dependency.version, "url": dependency.url},
            "tolerance_db": 0.5,
            "heard": heard_rows,
            "keeps": {"device": synth_json, "state_file": state.path()},
            "edit": {"device": synth_id.as_str(), "param": "0", "value": 0.25},
            "after_edit": {"overrides": [{"param": "0", "value": 0.25}], "render_stale": true},
        }),
    }
}

/// render-choice: an instrument and an effect no one has, a render without effects, one with
/// effects and a pattern render (spec 7.6, 7.7).
fn render_choice(ids: &mut Ids) -> Fixture {
    let mut p = Project::new(generator());
    let synth_dep = example_dependency(MISSING, "Missing synth", "missing-synth");
    let halver_dep = example_dependency(MISSING_EFFECT, "Missing halver", "missing-halver");
    p.document.dependencies.push(synth_dep);
    p.document.dependencies.push(halver_dep);
    let mut t = Track::new(ids.next("trk"), "Synth");
    t.channel.gain = 0.5;
    t.devices
        .push(device(ids, "instrument", "Missing synth", MISSING));
    let mut halver = device(ids, "audio_effect", "Missing halver", MISSING_EFFECT);
    halver
        .params
        .push(param("0", "Amount", 0.5, 0.0, 1.0, "linear"));
    let halver_id = halver.id.clone();
    t.devices.push(halver);
    let events: Vec<Event> = (0..4).map(|i| note(ids, i * 480, 420, 69, 0.8)).collect();
    let pat = pattern(ids, "Notes", SECOND, events);
    let pat_id = pat.id.clone();
    t.patterns.push(pat);
    t.parts.push(part(ids, &pat_id, 0, SECOND));
    // Without effects, the synth alone: a stereo sine at 0.5; with effects, halved: at 0.25.
    let mut files = Vec::new();
    for (name, file, devices, amplitude) in [
        (
            "Synth, without effects",
            "renders/Synth_dry.wav",
            render::without_effects(&t),
            0.5,
        ),
        (
            "Synth, with effects",
            "renders/Synth_wet.wav",
            render::with_effects(&t),
            0.25,
        ),
    ] {
        let (samples, frames) = stereo_sine(440.0, 1.0, amplitude, amplitude, RATE);
        let bytes = wav(2, RATE, &samples);
        let facts = AudioFacts {
            sample_rate: RATE,
            channels: 2,
            frames,
        };
        let mut r = Render::new(file, &sha256_hex(&bytes), facts, devices, 0, SECOND);
        r.name = name.to_owned();
        r.fingerprint = render_fingerprint(&p.document, &t, &r.devices, 0, SECOND);
        t.renders.push(r);
        files.push((file, bytes));
    }
    let notes_pattern = t.patterns[0].clone();
    let (r, bytes) = pattern_render(
        &p.document,
        &t,
        &notes_pattern,
        "renders/Notes_120.wav",
        render::without_effects(&t),
        120.0,
    );
    t.patterns[0].renders.push(r);
    files.push(("renders/Notes_120.wav", bytes));
    for (file, bytes) in files {
        p.add_file(file, bytes);
    }
    let each = 0.25 * 0.5 / 2f64.sqrt();
    let heard_rows = vec![heard(&t, 0.1, 0.9, each, each)];
    let fingerprints: serde_json::Map<String, Value> = t
        .renders
        .iter()
        .map(|r| (r.file.clone(), json!(r.fingerprint)))
        .chain(
            t.patterns[0]
                .renders
                .iter()
                .map(|r| (r.file.clone(), json!(r.fingerprint))),
        )
        .collect();
    p.document.tracks.push(t);
    Fixture {
        name: "render-choice",
        project: p,
        expected: json!({
            "what": "An instrument and an effect of plugins no one has (fictitious), with a render without effects (the synth alone), one with effects (the synth halved) and a render of the pattern alone at 120 bpm (7.6, 7.7). A reader that has neither plugin plays the render that stands in for both, the one with effects, through the track's fader at 0.5, so the master's RMS per output channel over the window is within 0.5 dB of these. An edit to the effect makes only the render that holds it stale; a note edit makes all three stale. The fingerprints are the test vectors of 7.7's two descriptors.",
            "plays": "renders/Synth_wet.wav",
            "tolerance_db": 0.5,
            "heard": heard_rows,
            "fingerprints": fingerprints,
            "effect_edit": {
                "device": halver_id.as_str(), "param": "0", "value": 0.75,
                "stale": {"renders/Notes_120.wav": false, "renders/Synth_dry.wav": false, "renders/Synth_wet.wav": true},
            },
            "note_edit": {
                "velocity": 0.5,
                "stale": {"renders/Notes_120.wav": true, "renders/Synth_dry.wav": true, "renders/Synth_wet.wav": true},
            },
        }),
    }
}

// --- track groups: folders, returns and a folder's notes -----------------------------------------

/// The RMS on each side of a mono tone of `amplitude` panned to the centre (equal power, 6.2).
fn centred(amplitude: f64) -> f64 {
    amplitude / 2f64.sqrt() * (PI / 4.0).cos()
}

/// folder-solo (Level 0): a folder soloed keeps every track inside it, a folder inside it and a
/// track routed past it included, and silences a track outside it (6.2).
fn folder_solo(ids: &mut Ids) -> Fixture {
    let mut p = Project::new(generator());
    let (tone, frames) = sine(440.0, 1.0, 0.5, RATE);
    let hash = p.add_file("audio/Tone-440.wav", wav(1, RATE, &tone));
    let piece = audio_piece("audio/Tone-440.wav", &hash, frames, None);
    let kick = tone_track(ids, "Kick", 0, 1, &piece);
    let mut routed = tone_track(ids, "Routed past", 2 * SECOND, 1, &piece);
    routed.channel.destination = Some(Id::from("master"));
    let outside = tone_track(ids, "Outside", 4 * SECOND, 1, &piece);
    let rows = vec![
        join(
            heard(&kick, 0.1, 0.9, 0.5 * centred(0.5), 0.5 * centred(0.5)),
            json!({"path": "inside Drums, a folder at 0.5 inside the soloed Rhythms"}),
        ),
        join(
            heard(&routed, 2.1, 2.9, centred(0.5), centred(0.5)),
            json!({"path": "inside Rhythms, routed to the master past it: soloed with it"}),
        ),
        join(
            heard(&outside, 4.1, 4.9, 0.0, 0.0),
            json!({"path": "outside Rhythms: silent"}),
        ),
    ];
    let mut drums = Track::new(ids.next("trk"), "Drums");
    drums.channel.gain = 0.5;
    drums.children = vec![kick];
    let mut rhythms = Track::new(ids.next("trk"), "Rhythms");
    rhythms.channel.solo = true;
    rhythms.children = vec![drums, routed];
    p.document.tracks = vec![rhythms, outside];
    Fixture {
        name: "folder-solo",
        project: p,
        expected: json!({
            "what": "Rhythms is soloed in the document; each track sounds alone in its own seconds, and the master's RMS per output channel over each window is within 0.5 dB of these (6.2): a track in a folder inside the soloed one is heard through that folder's fader, a track inside it routed to the master past it is heard, and a track outside it is silent. A mono tone at the centre, equal power.",
            "tolerance_db": 0.5,
            "heard": rows,
        }),
    }
}

/// overlap (Level 0): two parts overlapping on one track both play, and their sound sums (6.6).
fn overlap(ids: &mut Ids) -> Fixture {
    let mut p = Project::new(generator());
    let mut t = Track::new(ids.next("trk"), "Overlapping");
    for (name, hz, at) in [("Tone-440", 440.0, 0), ("Tone-660", 660.0, SECOND)] {
        let (tone, frames) = sine(hz, 1.0, 0.5, RATE);
        let file = format!("audio/{name}.wav");
        let hash = p.add_file(&file, wav(1, RATE, &tone));
        let piece = audio_piece(&file, &hash, frames, None);
        let events = (0..2)
            .map(|k| {
                let mut n = note(ids, k * SECOND, SECOND, 60, 1.0);
                if let Event::Note(x) = &mut n {
                    x.audio = Some(piece.clone());
                }
                n
            })
            .collect();
        let pat = pattern(ids, name, 2 * SECOND, events);
        let pat_id = pat.id.clone();
        t.patterns.push(pat);
        t.parts.push(part(ids, &pat_id, at, 2 * SECOND));
    }
    let one = centred(0.5);
    let rows = vec![
        join(
            heard(&t, 0.1, 0.9, one, one),
            json!({"path": "the first part alone"}),
        ),
        join(
            heard(&t, 1.1, 1.9, 2f64.sqrt() * one, 2f64.sqrt() * one),
            json!({"path": "both parts: two tones at one level, of different pitch, sum to √2 of it"}),
        ),
        join(
            heard(&t, 2.1, 2.9, one, one),
            json!({"path": "the second part alone"}),
        ),
    ];
    p.document.tracks.push(t);
    Fixture {
        name: "overlap",
        project: p,
        expected: json!({
            "what": "Two parts on one track overlap for a second, each playing a mono tone at the centre (440 Hz, then 660 Hz); the master's RMS per output channel over each window is within 0.5 dB of these: both play where they overlap, and their sound sums (6.6).",
            "tolerance_db": 0.5,
            "heard": rows,
        }),
    }
}

/// A fade, a piece's or a part's (6.6, 6.7).
fn fade(length: i64, outside: i64, shape: &str) -> Fade {
    Fade {
        length,
        outside,
        shape: shape.to_owned(),
        unknown: Unknown::new(),
    }
}

/// part-fades (Level 0): a part faded in and out, its fade-out half past its end, where the piece
/// it cuts plays on through its handle (6.6).
fn part_fades(ids: &mut Ids) -> Fixture {
    let mut p = Project::new(generator());
    let mut t = Track::new(ids.next("trk"), "Faded");
    let (tone, frames) = sine(440.0, 3.0, 0.5, RATE);
    let file = "audio/Tone-440-3s.wav";
    let hash = p.add_file(file, wav(1, RATE, &tone));
    let piece = audio_piece(file, &hash, frames, None);
    let mut n = note(ids, 0, 3 * SECOND, 60, 1.0);
    if let Event::Note(x) = &mut n {
        x.audio = Some(piece);
    }
    let pat = pattern(ids, "Tone", 3 * SECOND, vec![n]);
    let pat_id = pat.id.clone();
    t.patterns.push(pat);
    let mut faded = part(ids, &pat_id, 0, 2 * SECOND);
    faded.fade_in = Some(fade(SECOND, 0, "linear"));
    faded.fade_out = Some(fade(SECOND, SECOND / 2, "linear"));
    t.parts.push(faded);
    // A second part butted after it at two seconds, a tone of 660 Hz from a second into its
    // pattern, faded in over the same second, half of it before its start in the piece its start
    // cuts: the two crossfade.
    let (other, other_frames) = sine(660.0, 3.0, 0.5, RATE);
    let other_file = "audio/Tone-660-3s.wav";
    let other_hash = p.add_file(other_file, wav(1, RATE, &other));
    let mut n = note(ids, 0, 3 * SECOND, 60, 1.0);
    if let Event::Note(x) = &mut n {
        x.audio = Some(audio_piece(other_file, &other_hash, other_frames, None));
    }
    let after = pattern(ids, "Other tone", 3 * SECOND, vec![n]);
    let after_id = after.id.clone();
    t.patterns.push(after);
    let mut butted = part(ids, &after_id, 2 * SECOND, SECOND);
    butted.offset = SECOND;
    butted.fade_in = Some(fade(SECOND, SECOND / 2, "linear"));
    t.parts.push(butted);
    // A third, a second long from 3.5 s, playing the first tone, faded in and out over all of it:
    // the two fades overlap, and their gains multiply.
    let mut short = part(ids, &pat_id, 7 * SECOND / 2, SECOND);
    short.fade_in = Some(fade(SECOND, 0, "linear"));
    short.fade_out = Some(fade(SECOND, 0, "linear"));
    t.parts.push(short);
    // A tone under a linear gain from `a` to `b`: its RMS, the mean of the gain's square; two
    // tones of different pitch sum in power.
    let one = centred(0.5);
    let ramp = |a: f64, b: f64| one * ((a * a + a * b + b * b) / 3.0).sqrt();
    let both = |x: f64, y: f64| (x * x + y * y).sqrt();
    let rows = vec![
        join(
            heard(&t, 0.0, 1.0, ramp(0.0, 1.0), ramp(0.0, 1.0)),
            json!({"path": "the fade-in, from silence at the part's start to full a second in"}),
        ),
        join(
            heard(&t, 1.1, 1.4, one, one),
            json!({"path": "between the fades: full"}),
        ),
        join(
            heard(
                &t,
                1.5,
                2.0,
                both(ramp(1.0, 0.5), ramp(0.0, 0.5)),
                both(ramp(1.0, 0.5), ramp(0.0, 0.5)),
            ),
            json!({"path": "the crossfade's first half: the first part's fade-out inside it, from full to half; the second's fade-in outside its start, from silence to half, in the piece its start cuts"}),
        ),
        join(
            heard(
                &t,
                2.0,
                2.5,
                both(ramp(0.5, 0.0), ramp(0.5, 1.0)),
                both(ramp(0.5, 0.0), ramp(0.5, 1.0)),
            ),
            json!({"path": "its second half: the first part past its end, from half to silence; the second inside, from half to full"}),
        ),
        join(
            heard(&t, 2.6, 2.9, one, one),
            json!({"path": "after the crossfade: the second part alone, full"}),
        ),
        join(
            heard(&t, 3.5, 4.5, one / 30f64.sqrt(), one / 30f64.sqrt()),
            json!({"path": "a part faded in and out over all of it: the gains multiply, x(1 - x), whose square's mean is 1/30"}),
        ),
    ];
    p.document.tracks.push(t);
    Fixture {
        name: "part-fades",
        project: p,
        expected: json!({
            "what": "One part, two seconds long, plays a three-second mono tone at the centre (440 Hz), faded in over its first second and out over a second centred on its end (`outside` half of it); a second part butted after it plays another tone (660 Hz) from a second into its pattern, faded in over the same second centred on its start: the two crossfade, each sounding past its edge in the piece that edge cuts (6.6). The master's RMS per output channel over each window is within 0.5 dB of these, every fade linear, the two tones summing in power. A third part, a second long, is faded in and out over all of it: its two fades overlap and multiply.",
            "tolerance_db": 0.5,
            "heard": rows,
        }),
    }
}

/// part-end (Level 0): a note outlasting its pattern sounds for as long as its part lasts, and
/// ends at the part's end when the part ends first (6.6).
fn part_end(ids: &mut Ids) -> Fixture {
    let mut p = Project::new(generator());
    let beat = 960;
    let mut t = Track::new(ids.next("trk"), "Ringing");
    let ring = note(ids, beat, 2 * beat, 60, 1.0);
    let pat = pattern(ids, "Ring", 2 * beat, vec![ring]);
    let pat_id = pat.id.clone();
    t.patterns.push(pat);
    t.parts.push(part(ids, &pat_id, 0, 2 * beat + beat / 2));
    t.parts.push(part(ids, &pat_id, 4 * beat, 4 * beat));
    p.document.tracks.push(t);
    let map = time::TempoMap::new(960, &p.document.tempo);
    let row = |start: i64, end: i64, why: &str| json!({"pitch": 60, "start": when(&map, start as f64), "end": when(&map, end as f64), "why": why});
    Fixture {
        name: "part-end",
        project: p,
        expected: json!({
            "what": "One pattern, two beats long, holds a note from beat 1 lasting two beats, past the pattern's end; two parts play it. A part sounds a note for as long as the part lasts, past the pattern's length, and ends it at the part's end (6.6): each note starts and ends at these seconds and samples.",
            "rate": 48000,
            "notes": [
                row(beat, 2 * beat + beat / 2, "the first part ends at 2.5 beats, before the note does: the part's end ends it"),
                row(5 * beat, 7 * beat, "the second part lasts four beats: the note sounds its whole length, a beat past the pattern's end"),
            ],
        }),
    }
}

/// return-solo (Level 1): a return soloed plays what is sent to it, without its senders' own
/// outputs; a post-fader send taps after the pan, a pre-fader one before the mute (6.2).
fn return_solo(ids: &mut Ids) -> Fixture {
    let mut p = Project::new(generator());
    let (mono, mono_frames) = sine(440.0, 1.0, 0.5, RATE);
    let mono_hash = p.add_file("audio/Tone-440.wav", wav(1, RATE, &mono));
    let mono_piece = audio_piece("audio/Tone-440.wav", &mono_hash, mono_frames, None);
    let (stereo, frames) = stereo_sine(440.0, 1.0, 0.5, 0.25, RATE);
    let hash = p.add_file("audio/Tone-440-stereo.wav", wav(2, RATE, &stereo));
    let mut stereo_piece = audio_piece("audio/Tone-440-stereo.wav", &hash, frames, None);
    stereo_piece.channels = 2;
    let mut ret = Track::new(ids.next("trk"), "Return");
    ret.channel.solo = true;
    // From second 0: a mono tone panned hard left, sent post-fader at 0.5.
    let mut panned = tone_track(ids, "Panned, post-fader", 0, 1, &mono_piece);
    panned.channel.pan = -1.0;
    panned
        .channel
        .sends
        .push(send_to(&ret.id, 0.5, false, true));
    // From second 2: a stereo tone, muted, sent pre-fader at 0.5.
    let mut muted = tone_track(ids, "Muted, pre-fader", 2 * SECOND, 1, &stereo_piece);
    muted.channel.mute = true;
    muted.channel.sends.push(send_to(&ret.id, 0.5, true, true));
    // From second 4: a stereo tone with no send.
    let plain = tone_track(ids, "No send", 4 * SECOND, 1, &stereo_piece);
    let rows = vec![
        join(
            heard(&panned, 0.1, 0.9, 0.5 * 0.5 / 2f64.sqrt(), 0.0),
            json!({"path": "the post-fader send taps after the pan, hard left; the source's own output silent"}),
        ),
        join(
            heard(
                &muted,
                2.1,
                2.9,
                0.5 * 0.5 / 2f64.sqrt(),
                0.5 * 0.25 / 2f64.sqrt(),
            ),
            json!({"path": "the pre-fader send taps before the mute"}),
        ),
        join(
            heard(&plain, 4.1, 4.9, 0.0, 0.0),
            json!({"path": "no send: silent while the return is soloed"}),
        ),
    ];
    p.document.tracks = vec![panned, muted, plain, ret];
    Fixture {
        name: "return-solo",
        project: p,
        expected: json!({
            "what": "The return is soloed in the document; each source sounds alone in its own seconds, and the master's RMS per output channel over each window is within 0.5 dB of these (6.2): the return plays what is sent to it and none of its senders' own outputs; a post-fader send takes the signal after the pan (a mono tone, hard left, equal power), a pre-fader send before the mute (a stereo tone, left 0.5 and right 0.25).",
            "tolerance_db": 0.5,
            "heard": rows,
        }),
    }
}

/// folder-notes (Level 1): a folder's notes given to the instruments inside it, layered, a folder
/// inside it included, beside a member's own note (7.1); each member's render holds the notes it
/// is given, so an edit to the folder's notes stales all of them and one to a member's own note
/// only that member's (7.7).
fn folder_notes(ids: &mut Ids) -> Fixture {
    let mut p = Project::new(generator());
    p.document.dependencies.push(example_dependency(
        MISSING,
        "Missing synth",
        "missing-synth",
    ));
    let member = |ids: &mut Ids, name: &str| {
        let mut t = Track::new(ids.next("trk"), name);
        t.devices
            .push(device(ids, "instrument", "Missing synth", MISSING));
        t
    };
    let layer_a = member(ids, "Layer A");
    let mut layer_b = member(ids, "Layer B");
    let layer_c = member(ids, "Layer C");
    let top = note(ids, 960, 420, 67, 0.8);
    let own = pattern(ids, "Top", SECOND, vec![top]);
    let own_id = own.id.clone();
    layer_b.patterns.push(own);
    layer_b.parts.push(part(ids, &own_id, 0, SECOND));
    let layers = [
        (layer_a.id.clone(), "Layer-A", vec![(60, 0), (64, 480)]),
        (
            layer_b.id.clone(),
            "Layer-B",
            vec![(60, 0), (64, 480), (67, 960)],
        ),
        (layer_c.id.clone(), "Layer-C", vec![(60, 0), (64, 480)]),
    ];
    let mut inner = Track::new(ids.next("trk"), "Inner");
    inner.children = vec![layer_c];
    let mut stack = Track::new(ids.next("trk"), "Stack");
    let chord = vec![note(ids, 0, 420, 60, 0.8), note(ids, 480, 420, 64, 0.8)];
    let chord = pattern(ids, "Chord", SECOND, chord);
    let chord_id = chord.id.clone();
    stack.patterns.push(chord);
    stack.parts.push(part(ids, &chord_id, 0, SECOND));
    stack.children = vec![layer_a, layer_b, inner];
    p.document.tracks.push(stack);
    // Each layer's render, without effects (its instrument alone), made with the document's
    // tree in place, so its fingerprint holds the folders' notes.
    let map = time::TempoMap::new(p.document.ppq, &p.document.tempo);
    let mut given = Vec::new();
    let mut fingerprints = serde_json::Map::new();
    for (id, label, notes) in &layers {
        let track = p.document.track(id).unwrap().clone();
        let file = format!("renders/{label}.wav");
        let (r, bytes) = track_render(
            &p.document,
            &track,
            &file,
            &format!("{}, without effects", track.name),
            render::without_effects(&track),
            (0, SECOND),
            0.3,
        );
        fingerprints.insert(file.clone(), json!(r.fingerprint));
        p.document.track_mut(id).unwrap().renders.push(r);
        p.add_file(&file, bytes);
        let rows: Vec<Value> = notes
            .iter()
            .map(|&(pitch, tick)| {
                json!({"pitch": pitch, "tick": tick, "seconds": map.seconds_at(tick as f64),
                    "sample_48000": map.samples_at(tick as f64, 48_000)})
            })
            .collect();
        given.push(json!({"track": id.as_str(), "name": track.name,
            "device": track.devices[0].id.as_str(), "notes": rows}));
    }
    let stale = |a: bool, b: bool, c: bool| json!({"renders/Layer-A.wav": a, "renders/Layer-B.wav": b, "renders/Layer-C.wav": c});
    Fixture {
        name: "folder-notes",
        project: p,
        expected: json!({
            "what": "Stack, a folder, holds a chord's two notes, and three tracks with an instrument of a plugin no one has (fictitious): Layer A, Layer B with a note of its own, and Layer C inside Inner, a folder inside Stack. Each instrument is given the folder's notes with its track's own, as the table lists (7.1), and each layer carries a current render of its instrument alone, whose fingerprint holds the folders' notes (7.7): an edit to the folder's notes stales all three renders, one to Layer B's own note only its own. The fingerprints are test vectors.",
            "given": given,
            "fingerprints": fingerprints,
            "folder_note_edit": {"velocity": 0.5, "stale": stale(true, true, true)},
            "own_note_edit": {"velocity": 0.5, "stale": stale(false, true, false)},
        }),
    }
}

/// folder-zones (Level 1): a folder's notes reach its members through their zones (6.12): Kick and
/// Snare a key each, transposed to pitch 60, in choke group 1; Hat a key and velocities from 0.5;
/// Bass a range an octave down, and a note of its own its zone never filters. The notes each
/// instrument is given and the chokes are worked out by `tutti::play`; Hat carries a render whose
/// fingerprint holds its zone (7.7).
fn folder_zones(ids: &mut Ids) -> Fixture {
    let mut p = Project::new(generator());
    p.document.dependencies.push(example_dependency(
        MISSING,
        "Missing synth",
        "missing-synth",
    ));
    let member = |ids: &mut Ids, name: &str, zone: Zone| {
        let mut t = Track::new(ids.next("trk"), name);
        t.devices
            .push(device(ids, "instrument", "Missing synth", MISSING));
        t.zone = Some(zone);
        t
    };
    let zone = |keys: [u8; 2], transpose: i32, choke: u8| Zone {
        keys,
        transpose,
        choke,
        ..Zone::default()
    };
    let kick = member(ids, "Kick", zone([36, 36], 24, 1));
    let snare = member(ids, "Snare", zone([38, 38], 22, 1));
    let hat = member(
        ids,
        "Hat",
        Zone {
            velocities: [0.5, 1.0],
            ..zone([42, 42], 18, 0)
        },
    );
    let mut bass = member(ids, "Bass", zone([48, 72], -12, 0));
    let low = note(ids, 3360, 240, 45, 0.8);
    let own = pattern(ids, "Low", 2 * SECOND, vec![low]);
    let own_id = own.id.clone();
    bass.patterns.push(own);
    bass.parts.push(part(ids, &own_id, 0, 2 * SECOND));
    let mut kit = Track::new(ids.next("trk"), "Kit");
    let beat = vec![
        note(ids, 0, 960, 36, 0.8),
        note(ids, 480, 240, 38, 0.8),
        note(ids, 960, 240, 42, 0.4),
        note(ids, 1440, 240, 42, 0.9),
        note(ids, 1920, 480, 36, 0.8),
        note(ids, 1920, 480, 38, 0.8),
        note(ids, 2400, 960, 52, 0.8),
    ];
    let beat = pattern(ids, "Beat", 2 * SECOND, beat);
    let beat_id = beat.id.clone();
    kit.patterns.push(beat);
    kit.parts.push(part(ids, &beat_id, 0, 2 * SECOND));
    kit.children = vec![kick, snare, hat, bass];
    p.document.tracks.push(kit);
    // Hat's render, its instrument alone, its fingerprint holding its zone.
    let hat_id = p.document.tracks[0].children[2].id.clone();
    let track = p.document.track(&hat_id).unwrap().clone();
    let file = "renders/Hat.wav".to_owned();
    let (r, bytes) = track_render(
        &p.document,
        &track,
        &file,
        "Hat, without effects",
        render::without_effects(&track),
        (0, 2 * SECOND),
        0.3,
    );
    let fingerprint = r.fingerprint.clone();
    p.document.track_mut(&hat_id).unwrap().renders.push(r);
    p.add_file(&file, bytes);
    let map = time::TempoMap::new(p.document.ppq, &p.document.tempo);
    let at = |tick: i64| {
        (
            map.seconds_at(tick as f64),
            map.samples_at(tick as f64, 48_000),
        )
    };
    let mut given = Vec::new();
    for member in &p.document.tracks[0].children {
        let rows: Vec<Value> = tutti::play::reaching(&p.document, member)
            .iter()
            .map(|n| {
                let (seconds, sample) = at(n.at);
                json!({"pitch": n.pitch, "tick": n.at, "end": n.end, "velocity": n.velocity,
                    "seconds": seconds, "sample_48000": sample})
            })
            .collect();
        given.push(json!({"track": member.id.as_str(), "name": member.name,
            "device": member.devices[0].id.as_str(), "notes": rows}));
    }
    let chokes: Vec<Value> = tutti::play::chokes(&p.document)
        .iter()
        .map(|c| {
            let name = &p.document.track(&c.track).unwrap().name;
            let (seconds, sample) = at(c.at);
            json!({"track": c.track.as_str(), "name": name, "event": c.event.as_str(),
                "pitch": c.pitch, "tick": c.at, "seconds": seconds, "sample_48000": sample})
        })
        .collect();
    Fixture {
        name: "folder-zones",
        project: p,
        expected: json!({
            "what": "Kit, a folder, holds a beat, and four members with an instrument of a plugin no one has (fictitious), each with a zone (6.12): Kick receives key 36 and Snare key 38, each transposed to pitch 60, both in choke group 1; Hat receives key 42 at velocities from 0.5, transposed to 60; Bass receives keys 48 to 72 an octave down, and plays a note of its own its zone never filters. Each instrument is given the notes the table lists. At tick 480 Snare's note chokes Kick's, sounding since 0; at 1920 Kick and Snare start together and neither chokes the other; Hat's soft note at 960 never reaches it. Hat carries a render whose fingerprint holds its zone (7.7): an edit to its zone stales it. The fingerprint is a test vector.",
            "given": given,
            "chokes": chokes,
            "fingerprints": {file.clone(): fingerprint},
            "zone_edit": {"track": hat_id.as_str(), "velocities": [0.3, 1.0], "stale": {file: true}},
        }),
    }
}

// --- the Level 2 fixtures ------------------------------------------------------------------------

/// The document a fixture's folder holds, as written.
fn written(folder: &Path, title: &str) -> Document {
    tutti::read(&fs::read(folder.join(format!("{title}.tutti"))).unwrap()).unwrap()
}

/// everything: every feature (the every-feature example's project, with ids of its own), and
/// what a round trip keeps of it.
fn everything(folder: &Path, ids: &mut Ids) {
    write_project(folder, "Everything", every_feature(ids));
    let doc = written(folder, "Everything");
    let shared: Vec<Value> = tutti_schema::shared_patterns(&doc)
        .into_iter()
        .map(|(pattern, parts)| json!({"pattern": pattern, "parts": parts}))
        .collect();
    write_json(
        &folder.join("expected.json"),
        &json!({
            "what": "Every feature of the format. Read, written back by another program, read again: equal (3.1) to what was read, generator left out; every id kept; each pattern several parts play still one pattern; the files index complete and valid; README.md written by the new writer; the required extension kept, a reader that lacks it writing the project all the same, preserving (8.1, 8.3).",
            "equal": true,
            "ids": tutti_schema::ids_of(&doc),
            "shared_patterns": shared,
            "files": doc.files.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(),
            "extensions_required": doc.extensions_required,
            "readme": "README.md",
        }),
    );
}

/// merge-different-tracks: a project, two branches each editing one track, and their merge.
fn merge_different_tracks(folder: &Path, ids: &mut Ids) {
    let title = "Merge-different-tracks";
    let mut p = Project::new(generator());
    let mut drums = Track::new(ids.next("trk"), "Drums");
    let beat: Vec<Event> = [
        (0, 36, 0.9),
        (480, 42, 0.5),
        (960, 38, 0.85),
        (1440, 42, 0.5),
        (1920, 36, 0.9),
        (2400, 42, 0.5),
        (2880, 38, 0.85),
        (3360, 42, 0.5),
    ]
    .iter()
    .map(|&(at, pitch, velocity)| note(ids, at, 120, pitch, velocity))
    .collect();
    let beat = pattern(ids, "Beat", 3840, beat);
    let beat_id = beat.id.clone();
    drums.patterns.push(beat);
    for at in [0, 3840] {
        drums.parts.push(part(ids, &beat_id, at, 3840));
    }
    let mut bass = Track::new(ids.next("trk"), "Bass");
    let line: Vec<Event> = [45u8, 45, 52, 48]
        .iter()
        .enumerate()
        .map(|(i, &pitch)| note(ids, i as i64 * 960, 840, pitch, 0.8))
        .collect();
    let line = pattern(ids, "Line", 3840, line);
    let line_id = line.id.clone();
    bass.patterns.push(line);
    for at in [0, 3840] {
        bass.parts.push(part(ids, &line_id, at, 3840));
    }
    let (drums_id, bass_id) = (drums.id.clone(), bass.id.clone());
    p.document.tracks = vec![drums, bass];
    write_project(folder, title, p);
    let base = written(folder, title);

    // The drums branch: the first kick softer, a ghost snare added, the drums' fader down a bit.
    let kick_id = base.track(&drums_id).unwrap().patterns[0].events[0]
        .id()
        .to_owned();
    let ghost = note(ids, 3600, 120, 38, 0.4);
    let drums_edit = |doc: &mut Document| {
        let t = doc.track_mut(&drums_id).unwrap();
        if let Event::Note(n) = &mut t.patterns[0].events[0] {
            n.velocity = 0.7;
        }
        t.patterns[0].events.push(ghost.clone());
        t.channel.gain = 0.8;
    };
    // The bass branch: the third note down a tone, the second part moved, a part added.
    let bass_note_id = base.track(&bass_id).unwrap().patterns[0].events[2]
        .id()
        .to_owned();
    let moved_id = base.track(&bass_id).unwrap().parts[1].id.clone();
    let added = part(ids, &line_id, 11520, 3840);
    let bass_edit = |doc: &mut Document| {
        let t = doc.track_mut(&bass_id).unwrap();
        if let Event::Note(n) = &mut t.patterns[0].events[2] {
            n.pitch = 50;
        }
        t.parts[1].at = 7680;
        t.parts.push(added.clone());
    };
    let branch = |edits: &[&dyn Fn(&mut Document)]| {
        let mut doc = base.clone();
        for edit in edits {
            edit(&mut doc);
        }
        doc.normalise();
        write(&doc)
    };
    let branches = folder.join("branches");
    fs::create_dir_all(&branches).unwrap();
    write_text(&branches.join("drums.tutti"), &branch(&[&drums_edit]));
    write_text(&branches.join("bass.tutti"), &branch(&[&bass_edit]));
    write_text(
        &branches.join("merged.tutti"),
        &branch(&[&drums_edit, &bass_edit]),
    );
    let set = |id: &str, key: &str, from: Value, value: Value| json!({"op": "set", "id": id, "key": key, "from": from, "value": value});
    let add = |id: &str, key: &str, value: Value| json!({"op": "add", "id": id, "key": key, "value": value});
    write_json(
        &folder.join("expected.json"),
        &json!({
            "what": "Two branches of this project, each one writer's edit of one track (the drums on one, the bass on the other; what either adds has a new id), both in the pretty form: git merges them without a conflict, this document their base, and the result is the document with both edits, valid. A Level 2 writer that makes these edits to this project, each from the base, writes documents that merge the same way. An edit: `set` puts `value` at `key` (keys with `/` between) in the object with the id, where `from` was (absent: the default); `add` appends `value` to the array at `key` in the object with the id.",
            "base": format!("{title}.tutti"),
            "branches": [
                {"name": "drums", "document": "branches/drums.tutti", "edits": [
                    set(&kick_id, "velocity", json!(0.9), json!(0.7)),
                    add(beat_id.as_str(), "events", serde_json::to_value(&ghost).unwrap()),
                    set(drums_id.as_str(), "channel/gain", json!(1.0), json!(0.8)),
                ]},
                {"name": "bass", "document": "branches/bass.tutti", "edits": [
                    set(&bass_note_id, "pitch", json!(52), json!(50)),
                    set(moved_id.as_str(), "at", json!(3840), json!(7680)),
                    add(bass_id.as_str(), "parts", serde_json::to_value(&added).unwrap()),
                ]},
            ],
            "merged": "branches/merged.tutti",
            "git": format!("git merge-file -p branches/drums.tutti {title}.tutti branches/bass.tutti"),
        }),
    );
}
