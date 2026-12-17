# tutti 1.0 (draft)

**An open audio project format.** This is the normative text of version 1.0. *Draft*: it is
being written, and nothing in it is declared until this heading loses the word. The words MUST,
MUST NOT, SHOULD and MAY are used as in RFC 2119. A *reader* is any program that opens a project;
a *writer* is any program that saves one; most programs are both.

Companion texts in this folder: `conformance.md` (what a reader and a writer each must do, and
the levels a program may claim), `extensions.md` (vendor namespaces and the registry) and
`README.template.md` (the README every writer puts in a project folder). The JSON Schema is
`schema/1.0/tutti.schema.json` in the repository; the reference implementation is the `tutti`
crate; the research the design rests on is `docs/research.md`.

## 1. What a project is

A project is a **plain folder** holding **one JSON document**, `<Name>.tutti`, and **every file
the project uses**: the audio it plays, the states of the plugins it hosts, the renders it may
carry. Nothing in a project refers to a file outside its folder, except the plugins it names,
which are installed, and whatever those plugins load by themselves.

A project is for any audio work a program edits on a timeline: a song, a podcast, a film cue, a
sound design session, a live set. The format calls it a project throughout.

The five rules a project keeps:

1. **One project per folder**, the document at the top, exactly one `.tutti` file.
2. **Audio is never renamed and never overwritten**; the project knows each file by its SHA-256.
3. **Hashes are identity**: a plugin state, a render and an audio file are named and found by
   their content.
4. **Nothing refers outside the folder.**
5. **Unknown data is kept**: a reader never refuses a project for data it doesn't understand, and
   a writer writes that data back.

## 2. The folder

```
My-Project/
├─ My-Project.tutti            the document: the whole project, JSON
├─ README.md                   what this folder is, from README.template.md
├─ audio/                      every sound the project plays
├─ plugins/states/<sha256>.<kind>   plugin states, content-addressed
├─ plugins/files/<device id>/       a plugin's own files, any kind, in its own tree (7.8)
├─ renders/                    bounces the project carries so it plays without its plugins
├─ analysis/                   results an application keeps beside the audio (reserved name)
└─ private/<namespace>/        one program's own files: its versions, its journal, its lock (2.3)
```

### 2.1 Names

- Folder names are fixed, lower case and English, as above, but a program's folder under
  `private/`, which is its namespace (2.3).
- Every file name a writer gives keeps to the characters `A-Z a-z 0-9 - _` and one `.` before
  the extension: it MUST match `^[A-Za-z0-9_-]{1,120}\.[A-Za-z0-9]{1,8}$`. Names are unique
  ignoring case within a folder.
- The document's name is the project's title in file form (the same characters), and renaming
  the folder changes nothing inside. A reader opens the one `.tutti` file at the top whatever its
  name; two or more is an error (3.1).

### 2.2 References

A reference inside the document is a bare file name in a fixed folder, never a path:
`audio/<name>` for audio, `plugins/states/<sha256>.<kind>` for states, `renders/<name>` for
renders. A reader resolves a reference inside the folder only, without following links (9).

### 2.3 Private folders

A program that keeps files of its own in a project, files that are its and not the project's
(its kept versions, its exports, what it has set aside, its journal, its lock, its caches),
keeps them in **its own folder, `private/<namespace>/`**, named by its namespace exactly as its
`extensions` are (8.1): newDAWn's is `private/dk.mxm.newdawn/`. Every program that writes the
project has a folder of its own, so two programs never meet in one, and none needs to know
another's.

- A program writes only inside its own folder, and nothing at the top of `private/`. What it
  keeps there, and how it lays it out, is its own.
- A program MUST NOT write, rename or delete anything in another namespace's folder, and
  ignores every folder there but its own.
- Nothing in the document refers into `private/`, and nothing there changes how the project
  sounds: the document is the whole project without it. Data another program should read goes
  in the document, under the program's `extensions` (8.1).
- `private/` stays where the project is: a copy and a project as one file (2.5) leave it out.

A reader reads only the document, `audio/`, `plugins/`, `renders/` and `analysis/`.

### 2.4 README.md

Every writer puts a `README.md` at the top of the folder, from `README.template.md`, filling in
the title and the generator: what the folder is, the layout, the five rules, the time model in
three sentences with the tempo formula and two worked values, and the spec, schema and
agent-guide URLs. It is about 2 kB, the first thing a person or an agent reads, and enough to
reconstruct the project if the URLs are ever dead. A writer MAY also copy the spec, the schema
and the agent guide into `spec/` at the top of the folder (an *archive*; `conformance.md`).

### 2.5 One file: `<Name>.tutti.zip`

A project is a folder. To send one, or to hand one over where a folder cannot be (a mail, an
API, a browser), it travels as **one zip file named `<Name>.tutti.zip`**: the folder, zipped
as follows. A writer that makes one and a reader that opens one keep these rules:

- Every entry is a file of the project under its path relative to the folder
  (`My-Project.tutti`, `audio/Drum-loop.wav`), `/` between the parts, no folder entries
  needed. `private/` (2.3) is left out: the zip is a hand-off, as a copy is. A reader skips an
  entry under it if one is present, after checking its name as any other's.
- **The document is the first entry and is stored, not compressed**, so a reader learns what
  the file is from its first entry alone.
- An entry's name MUST be a relative path of plain parts: no absolute path, no drive, no `.`
  or `..` part, no empty part, no `\`, no control character; and no entry is a link. A reader
  refuses the whole file on one such name, before writing anything: it is an attack, not a
  mistake.
- **A reader trusts no declared length.** It reads an entry up to the length it declares and
  refuses the file when more or less comes; an indexed file's declared length MUST equal its
  `bytes` in the index (3.4); any other entry's (the document's, the README's, an analysis
  or plugin file's) MUST be within a limit the reader states, this version's reference
  reader's being 2^30 bytes.
- Unpacking makes the folder named by the file's stem (`My-Project` from
  `My-Project.tutti.zip`) beside the file, refusing one that holds a document already, and
  the result is a project folder as this section says, on which `check` holds.

## 3. The document

### 3.1 JSON

The document is **I-JSON** (RFC 7493): UTF-8 without a byte-order mark, valid per RFC 8259, no
duplicate keys in any object (a reader MUST refuse duplicates), every number finite (no `NaN`
or `Infinity`), every integer within ±2^53, every string valid Unicode. A reader accepts any
whitespace and any key order.

Two canonical forms exist, both exact:

- **The pretty form** is what a writer emits on disk: UTF-8, LF line endings, one final LF,
  two-space indentation, no minification; in every object the known keys in the order this
  text lists them, then unknown keys sorted by UTF-16 code units; an array of scalars on one
  line; an array of objects one element per line, each element written compactly on its one
  line (one space after each `:` and `,`, so an event, a point, a part, a send, a `files` entry
  each take one line), except the elements of `tracks`, `children`, `patterns` and `devices`,
  which hold arrays of their own and are written multi-line; an empty object or
  array as `{}` or `[]`; numbers and strings rendered as JCS renders them
  (ECMAScript's Number-to-string, JCS's string escaping); a key whose value is its default left
  out, except a required key (4). Two writers given the same project produce the same bytes.
  An array this text says is *sorted by* a string (an id, a file, a parameter's `id` or
  `param`) is in that string's order as text, by UTF-16 code units as keys are, never as a
  number: a CLAP parameter `"1317489605"` comes before `"3530753"`.
- **JCS** (RFC 8785, the JSON Canonicalization Scheme) is what **equality and fingerprints** are
  over: keys sorted by UTF-16 code units, no whitespace, ECMAScript number rendering, JCS string
  escaping. Two documents are *equal* when their JCS bytes are equal after defaults are applied
  (4) and `generator` is left out: it names the last program that wrote the document (3.2), so
  it changes whenever another program writes the same project back. A *fingerprint* is the
  SHA-256 of JCS bytes.

A project folder with two or more `.tutti` files at the top is invalid; a reader reports both
names and opens neither.

### 3.2 The manifest

The document's first keys are its manifest, so a program that opens it learns in the first lines
what it is and where the rules are.

| Key | Type | Required | Meaning |
|---|---|---|---|
| `format` | string | yes | Always `"tutti"`. |
| `version` | string | yes | The spec version this document follows, `major.minor`: `"1.0"`. |
| `min_version` | string | no (default `"<major>.0"`) | The lowest minor of this major that plays the document correctly (8.3). |
| `about` | string | no | One sentence for a stranger. Writers SHOULD write the sentence in 3.3. |
| `spec` | string (URL) | no | Where this version's normative text is; SHOULD be written. |
| `schema` | string (URL) | no | Where this version's JSON Schema is; SHOULD be written. |
| `generator` | object | yes | The last program that wrote the document: `name` (required), `version`, `url`. |
| `extensions_used` | array of string | no (default `[]`) | Every extension namespace that appears anywhere in the document (8.1). |
| `extensions_required` | array of string | no (default `[]`) | The subset without which the project does not sound right (8.1). |
| `files` | array of object | no (default `[]`) | An index of the files the project refers to (3.4). |
| `dependencies` | array of object | no (default `[]`) | What the project needs beyond its folder (3.5). |
| `metadata` | object | no (default `{}`) | `title`, `artist`, `album`, `year`, `genre`, `comment`, `copyright`, `created` (an ISO 8601 date, set once), all strings, all optional. No modification time: it would change on every save for nothing. |

### 3.3 The `about` sentence

> An open audio project (tutti 1.0): this folder holds every file it uses. Time is integer
> ticks, 'ppq' per quarter note, placed in seconds by 'tempo'. Audio is placed by (frame, tick)
> points. Keep what you don't understand.

### 3.4 The files index

`files` lists every file in `audio/`, `plugins/states/` and `renders/` that the project refers
to, one entry each: `path` (the reference as in 2.2), `sha256` (64 lower-case hexadecimal
digits), `bytes` (the file's length). It is an *index*: it lets a program check a folder is
complete (every path present) and valid (every hash matches) without reading the model, zip a
project, or clean a folder. The references in the model are authoritative; a disagreement between
them and the index is reported, never fatal. The index is sorted by `path`.

### 3.5 Dependencies

`dependencies` says what the project needs that is not in its folder: one entry per distinct
plugin id any device uses, and (reserved for a later minor version) per content pack a plugin
loads from outside. **The format declares; a program resolves.**

| Key | Type | Required | Meaning |
|---|---|---|---|
| `id` | string | yes | The plugin id, in the scheme form of 7.2 (`clap:dk.mxm.mxm-mono-01`). |
| `kind` | string | yes | `plugin`; `content` is reserved. |
| `name` | string | yes | The plugin's name as it shows itself. |
| `vendor` | string | no | As the plugin declares it (CLAP's descriptor, VST3's factory). |
| `version` | string | no | The plugin version the project was saved with. |
| `url` | string | no | Where to get it, as the plugin declares it (CLAP `url`, VST3 factory `url`). |
| `repository` | string | no | A git URL, when known, so a future program can rebuild the plugin. |
| `commit` | string | no | The commit the plugin was built from, when known. |
| `license` | string | no | An SPDX identifier. |
| `formats` | array of string | no | The ABIs the plugin ships as: `clap`, `vst3`, `au`, `lv2`, `vst2`. |
| `platforms` | array of string | no | `windows`, `macos`, `linux`, `web`. |

A writer that hosts a plugin fills its entry from what the plugin declares; a reader that lacks a
plugin shows its entry (7.6). Entries are sorted by `id`.

### 3.6 The rest of the document

After the manifest, in this order:

| Key | Type | Required | Meaning |
|---|---|---|---|
| `ppq` | integer | yes | Ticks per quarter note, 1 to 2^20. 960 is recommended. |
| `tempo` | array of tempo point | yes | The tempo map (5.2); at least one point, the first at tick 0. |
| `meter` | array of meter point | yes | The meter map (5.3); at least one point, the first at tick 0. |
| `key` | array of key point | no (default `[]`) | The key map (5.4). |
| `markers` | array of marker | no (default `[]`) | Named points and sections (6.9). |
| `range` | object or null | no (default `null`) | The span the user marks on the timeline: `start`, `end` (ticks, start < end), `loop` (default `false`). Playback loops over it when `loop` is `true`; an export of a span covers it. |
| `master` | object | no (default: its defaults) | The master channel and its devices (6.3). |
| `tracks` | array of track | no (default `[]`) | The top-level tracks in display order (6.1). |
| `scenes` | array of scene | no (default `[]`) | The clip launcher's scenes (6.10). |
| `plugin_documents` | array of plugin document | no (default `[]`) | What plugins keep for the whole project, ARA's archives (7.9). |
| `extensions` | object | no (default `{}`) | Vendor data on the document (8.1). |

## 4. Defaults and what is written

Every key below has a type and, unless required, a **default**. A reader treats an absent key as
its default. A writer in the pretty form **leaves out a key whose value is its default**, and
always writes a required key. Equality (3.1) is judged after defaults are applied, so a document
with a default written out and one without are equal.

Every enumeration names a **fallback**: the value a reader uses when it meets a value it does
not know. A reader keeps the unknown value as read (8.2) and plays the fallback.

## 5. Identity and time

### 5.1 Ids

An id is an opaque string matching `^[A-Za-z0-9_-]{1,64}$`, **unique across the whole document
and every kind of object**. References are by id, in a key named for the target, never by array
index. An id never changes on copy, move, rename or save, and a reader never invents a new id for
an object that had one.

Writers SHOULD use a kind prefix and a ULID: `trk_01JB2K7Q9M3F5A7Y9R2E4W6N`, with the prefixes
`trk` (track), `pat` (pattern), `prt` (part), `evt` (event), `dev` (device), `mrk` (marker),
`scn` (scene). Two projects, or two branches of one, then never collide,
so a merge needs no counter. A reader keeps every id it read whatever its form; it uses its own
form only for objects it creates. The id `master` is reserved for the master channel (6.3).

Ids are required on every identified object: tracks, patterns, parts, events, devices, markers
and scenes. Points (tempo, meter, key, the master's automation, expression, map) have no ids;
their time orders them.

**An id names one object.** *Transfer* keeps ids: a track copied into another project, or a
project opened from a branch or an archive, carries its ids unchanged. *Duplication* makes new
objects: a duplicated part, pattern or track inside a project gets fresh ids (a duplicated part
still points at the shared pattern). A transfer into a project that already holds an id is a
duplication of the clashing objects, and a reader reports it.

A reference to an id that is not in the document is *dangling*: a reader reports it and treats
the target as missing; it is never fatal.

### 5.2 Musical time and the tempo map

Musical time is an **integer count of ticks**, `ppq` per quarter note. Every position and length
in the document is in ticks: notes, parts, automation, markers, the tempo, meter and key points.
Seconds are never stored; they are derived through the tempo map. Nothing derivable is stored,
except the `files` index, which is declared an index. Ticks are within 0 to 2^40.

The tempo map is `tempo: [{at, bpm, curve}, …]`, **strictly increasing in `at`**, the first point
at tick 0. `bpm` is a number above 0 and at most 1000. `curve` says how the tempo runs from this
point to the next: `"hold"` (constant until the next point; the default) or `"linear"` (bpm a
linear function of ticks); after the last point the tempo holds, and before tick 0 the first
tempo holds. Fallback for an unknown `curve`: `linear`.

**The integration rule is normative.** For a segment from tick `a` at `A` bpm to tick `b` at `B`
bpm, with `k = (B − A) / (b − a)` and `t` a tick in `[a, b]`, the seconds from `a` to `t` are:

- hold, or `A = B`: `s(t) = 60 · (t − a) / (ppq · A)`
- linear: `s(t) = 60 / (ppq · k) · ln((A + k · (t − a)) / A)`, whose inverse is
  `t = a + A · (exp(s · ppq · k / 60) − 1) / k`

The seconds at a tick are the sum of the whole segments before it plus the partial one it falls
in; the samples at a tick are `round_half_up(seconds · rate)` for the rate in use.

Rounding: IEEE binary64 throughout, no fused multiply-add; segment durations are computed once
per segment and summed in tick order. Two implementations MUST agree bit for bit on hold
segments and within one sample at any rate on linear segments (`ln` and `exp` differ across
maths libraries by an ulp). The conformance fixtures publish test vectors; one is: `ppq` 960,
`tempo` `[{at: 0, bpm: 120, curve: linear}, {at: 3840, bpm: 60}]`, at 48 000 Hz; beats 1 to 5
(ticks 960 to 4800) fall at samples 25638, 55235, 90241, 133084 and 181084 (seconds 0.534126,
1.150728, 1.880015, 2.772589, 3.772589). A mean-tempo shortcut gives 2.6667 s for beat 4, 106 ms
off: the rule exists so that no two readers disagree by that.

### 5.3 The meter map

`meter: [{at, numerator, denominator}, …]`, strictly increasing in `at`, the first at tick 0;
`numerator` 1 to 99, `denominator` a power of two from 1 to 128. Each point's tick is the start of
a bar; bar and beat numbers are derived from the map and from `ppq` (a beat is `4 · ppq /
denominator` ticks). A reader that only plays never needs them.

### 5.4 The key map

`key: [{at, tonic, scale}, …]`, strictly increasing in `at`. `tonic` is 0 to 11 (C is 0);
`scale` is one of `major`, `minor`, `harmonic_minor`, `melodic_minor`, `dorian`, `phrygian`,
`lydian`, `mixolydian`, `locrian`, `major_pentatonic`, `minor_pentatonic`, `blues`, `chromatic`,
or an object `{"custom": [semitones above the tonic, ascending, 0 first]}`. Fallback for an
unknown scale name: `chromatic`. The key reaches no playback: it is what an editor's steps and
shading follow. A pattern may carry its own key (6.5).

### 5.5 Audio placement

A piece of audio (6.7) is placed by a **map of (frame, tick) points** and a **bpm**:

- `map: [{frame, tick}, …]`, at least one point, **strictly increasing in both** `frame` and
  `tick`. `frame` is a frame of the audio file (a sample of each channel; frame 0 is the file's
  first); `tick` is a tick of the pattern the piece's note is in (negative ticks are allowed: a
  crop may leave frame 0 before the pattern's start).
- `bpm` is a number above 0 and at most 1000, or `null`.

Between two consecutive points the map is linear; a point belongs to the segment it starts.
Before the first point and after the last, the slope is `q = ppq · bpm / (60 · rate)` ticks per
frame, `rate` being the file's sample rate: **the material plays at its own speed at `bpm`**. So
the tick of frame `f` is `tick₀ + (f − frame₀) · q` outside the points, and the frame at a tick is
the map's inverse.

With `q` the map's slope (ticks per frame) where a piece plays and `B(t)` the project's bpm there
(5.2), the piece advances `ppq · B(t) / (60 · q)` source frames per output second; outside the
points that is `B(t) · rate / bpm` frames per second, or `B(t) / bpm` source frames per output
frame when the rates are equal. The pitch is kept: a reader stretches, it does not resample,
but by the piece's `speed` (below).

**Worked example.** A two-bar loop recorded at 95 bpm, 222 821 frames at 44 100 Hz, placed with
`map: [{frame: 0, tick: 0}]` and `bpm: 95` in a project at `ppq` 960: `q = 960 · 95 / (60 ·
44100) = 0.034467` ticks per frame, so the loop's last frame falls at tick 7 680, eight beats. In
a project at 87 bpm it advances 87/95 of a source frame per output frame, so its 5.053 s of
material last 5.517 s: stretched by 95/87, pitch kept. A one-point map and a bpm is exactly
"anchor and tempo"; a map with more points is a warp (Live's warp markers, DAWproject's warps):
between the points the material follows them, and beyond them it runs at `bpm`.

`bpm: null` (allowed with exactly one point) means **unwarped**: the piece's start follows the
grid (its tick), and its content plays at 1×, `rate` source frames per output second, whatever
the tempo does (at its `speed`, `rate · speed`).

**Speed.** A piece's `speed` (6.7), 1 unless it says otherwise, plays its file `speed` times as
fast as recorded, its pitch following, as a record played fast or a sampler's tune does: a reader
resamples the file by `speed`, so `2^(n/12)` raises it `n` semitones. The map and `bpm` place the
piece as above and are not changed by it: the piece keeps its place and its length in ticks, and
the stretch makes up the rest. It advances the same `B(t) · rate / bpm` source frames per output
second, of which `speed` is the resampling and `B(t) / (bpm · speed)` the stretch, so it plays
without a stretch where the project's tempo is `bpm · speed`. A reader that doesn't know `speed`
plays the piece in its place at its own pitch.

**Worked example.** The loop above at `speed` `2^(3/12)` ≈ 1.189207 still runs from tick 0 to
tick 7 680. In a project at 95 · 1.189207 ≈ 112.98 bpm it plays as a record does 1.189207 times
as fast, three semitones higher, no stretch: its 5.053 s of material last 4.249 s, eight beats
at that tempo. At 95 bpm it is three semitones higher and still lasts 5.053 s: the 4.249 s it
resamples to, stretched by 1.189207.

## 6. The model

### 6.1 Tracks

Tracks form a tree. The document's `tracks` holds the top-level tracks in display order; a track
with `children` is a **folder** whose channel is the group bus its children feed. A track *is*
its channel: there are no separate channel objects or ids.

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `id` | id | yes | | |
| `name` | string | no | `""` | |
| `color` | string | no | none | `#rrggbb`, lower case. |
| `children` | array of track | no | `[]` | A folder's tracks, in display order. |
| `channel` | object | no | its defaults | The mixer strip (6.2). |
| `devices` | array of device | no | `[]` | The device chain in signal order (7). |
| `parameters` | array of object | no | `[]` | Promoted parameters (6.8). |
| `drum_map` | array of object or null | no | `null` | `[{pitch, name}]`: a lane per drum, in display order (6.11). |
| `zone` | object or null | no | `null` | Which of its folder's notes this track receives, transposed by how much, and its choke group (6.12). |
| `patterns` | array of pattern | no | `[]` | The track's own patterns (6.5), sorted by id. |
| `parts` | array of part | no | `[]` | Where its patterns play (6.6), sorted by id. |
| `renders` | array of track render | no | `[]` | Renders of this track's chain over a range (7.7), sorted by file. |
| `slots` | array of slot | no | `[]` | Clip-launcher slots (6.10). |
| `extensions` | object | no | `{}` | (8.1) |

A track's patterns are its own: a part only plays a pattern of its own track, so a track object
is self-contained.

### 6.2 Channels, sends and routing

| Key | Type | Default | Meaning |
|---|---|---|---|
| `gain` | number ≥ 0 | `1.0` | Linear; `1.0` is 0 dB (dB = 20 · log10(gain)); `0` is silence. At most 1000. |
| `pan` | number −1 to 1 | `0.0` | Left to right. |
| `mute` | boolean | `false` | |
| `solo` | boolean | `false` | |
| `channels` | integer | `2` | `1` or `2`. |
| `destination` | id or null | `null` | Where the channel's output goes: `null` is the parent folder's channel, or `master` at the top; a track id; or `master`. |
| `sends` | array of send | `[]` | `{to (id, required), gain (default 1.0), pre_fader (default false), enabled (default true)}`, at most one per `to`, sorted by `to`. |

Routing MUST be a directed acyclic graph with `master` as its sink: a cycle through destinations
and sends is invalid (feedback is an extension's business). A *return* is a track without
patterns that receives sends. **A send** takes its track's chain output: a pre-fader send
(`pre_fader: true`) before the channel's `gain`, `pan` and `mute`, a post-fader send after them.
**Solo**: while any track is soloed, a track inside a soloed folder counts as soloed, and a
connection (a track into its folder, a `destination`, a send) carries sound only when it lies on
a path from a soloed track to the master or on a path into a soloed track; every other
connection is silent. So soloing a track keeps its folders and the returns it sends to, soloing
a folder keeps every track inside it, and soloing a return plays what is sent to it without its
senders' own outputs. **Pan law**: a mono source pans with equal power
(−3 dB at the centre); a stereo source pans as a balance (the far side attenuated, the near side
unchanged).

### 6.3 The master

`master` is the master channel: `gain`, `pan`, `mute` (as 6.2, no `solo`, no `destination`),
`devices` (7), `automation` and `extensions`. Its id is the reserved `master`.

**The master's `automation`** is its gain over the song, the one automation that isn't a
pattern's (6.8), as the master has no parts: `[{at, value, curve}]`, strictly increasing in `at`
(ticks of the song), `value` a linear gain, `curve` `hold` or `linear` (the default; fallback
`linear`), how the value runs to the next point, and `curvature` (6.7), bending a `linear` one. Its value at a tick: at a point's `at`, the
point's value; after a `hold` point, its value until the next point; after a `linear` point, the
straight line in ticks to the next point's value; before the first point the first point's value,
after the last point the last point's. With no points the master's gain is `gain`; with points,
the points' value stands for `gain`. Worked example: points `[{at: 0, value: 1, curve: hold},
{at: 1920, value: 0.5}, {at: 5760, value: 0.25}]` give 1 at tick 1919, 0.5 at 1920, 0.375 at
3840 and 0.25 from 5760 on.

### 6.4 Patterns and parts: the primitive

A **pattern** holds events; a **part** is a window on a pattern placed on a track's timeline.
Several parts may play one pattern, so editing the pattern changes all of them; a *clip* in a
clip-based program is a part whose pattern no other part uses, so such a program writes one
pattern per clip and loses nothing, and loses sharing only when it writes a shared pattern back
as separate ones (which it SHOULD NOT; `conformance.md`).

### 6.5 Pattern

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `id` | id | yes | | |
| `name` | string | no | `""` | |
| `length` | integer ticks | yes | | The pattern's own length. |
| `key` | object or null | no | `null` | `{tonic, scale}` as 5.4: this pattern's own key, in place of the map's. |
| `automation` | boolean | no | `false` | An automation pattern: it holds `param` events alone (6.8). |
| `events` | array of event | no | `[]` | Sorted by id. |
| `renders` | array of pattern render | no | `[]` | Renders of this pattern alone at one tempo (7.7), sorted by file. |
| `extensions` | object | no | `{}` | |

### 6.6 Part

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `id` | id | yes | | |
| `pattern` | id | yes | | A pattern of the same track. |
| `at` | integer ticks | yes | | Where the part starts on the track. |
| `length` | integer ticks | yes | | How long it plays, above 0. |
| `offset` | integer ticks | no | `0` | The pattern tick heard at the part's start. |
| `loop` | object or null | no | `null` | `{start, end}` in pattern ticks, `start < end`: the pattern plays from `offset`, and on reaching `end` continues from `start`, for the part's length. `null` plays once. |
| `mute` | boolean | no | `false` | |
| `fade_in` | object or null | no | `null` | A fade over the part's audio, shaped as a piece's (6.7): `{length (ticks), outside (ticks, default 0), shape}`, its first `outside` ticks before the part's start. |
| `fade_out` | object or null | no | `null` | Likewise at the part's end, its last `outside` ticks after it. |
| `name` | string or null | no | `null` | A name shown in place of the pattern's. |
| `extensions` | object | no | `{}` | |

Resizing a part changes how much of the pattern plays; it never changes the pattern. Parts may
overlap on a track; all of them play, and their sound sums.

**A part's fades** are a gain over what its audio pieces sound, multiplied with their own gain and
fades; notes that sound an instrument are not faded. Where a part's fade-in and fade-out overlap, as
they may in a short part, their gains multiply too. A fade-in rises from silence `outside` ticks
before the part's start to full `length − outside` ticks after it; a fade-out falls from full
`length − outside` ticks before the part's end to silence `outside` ticks after it; each `shape` as
a piece's fade. **Over a fade's `outside` ticks the part sounds past its edge**, in its audio
pieces' files as far as their frames go (a handle), as a piece's own fade's `outside` does: over a
fade-in's, each audio piece the part's start cuts or starts at sounds from that many ticks before
the start, the frames before it in its file; over a fade-out's, each audio piece the part's end cuts
or ends at plays on past the end. So two parts butted at a cut, on one track or on two, crossfade. A
looped part fades at its own start and end, never at each repetition. `0 ≤ outside ≤ length`, and a
fade's inside, `length − outside`, fits in the part.

> Example: at 120 bpm and `ppq` 960, a part from tick 0 to 3840 (two seconds) with
> `fade_out: {length: 1920, outside: 960}` falls from full at tick 2880 (1.5 s) to silence at tick
> 4800 (2.5 s): half a second of it after the part's end, where the piece it cuts plays on. A part
> butted after it at tick 3840 with `fade_in: {length: 1920, outside: 960}`, linear too, rises
> over the same ticks, so the two crossfade.

**A note sounds for as long as its part lasts.** A part sounds each note of its pattern for the
note's whole `length`, also past the pattern's own `length`, and ends a note still sounding when
the part ends, at the part's end; but where the part's own `fade_out` has an `outside`, an audio
piece the part's end cuts or ends at plays on past it over that `outside` (below). So a part made
longer than its pattern lets the pattern's last note ring on, and a part made shorter cuts it. Worked example: a pattern two beats long holds a
note at beat 1 lasting two beats; a part of 2.5 beats plays it from beat 1 to 2.5, a part of four
beats from beat 1 to 3 (`conformance/l0/part-end`).

### 6.7 Events

Every event carries `type`, `id` and `at` (pattern ticks, 0 or more). Fallback for an unknown
`type`: keep the object whole, play nothing.

**`note`**

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `length` | integer ticks | yes | | Above 0. |
| `pitch` | integer 0 to 127 | yes | | MIDI note number; 60 is middle C. |
| `velocity` | number 0 to 1 | yes | | |
| `release` | number 0 to 1 | no | `0.5` | Release velocity. |
| `expressions` | object | no | none | Per-note curves, each `[{at, value, curve, curvature, spread}]` with `at` relative to the note's start: `pitch` (semitones, any sign), `pressure`, `timbre`, `volume`, `pan` (0 to 1, `pan` −1 to 1). `volume` is a linear gain, 1 leaving the note as played. `curve` as 6.8; `curvature` and `spread` below. |
| `modulations` | array | no | `[]` | Per-note parameter modulation (below): `[{param \| target, points}]`. |
| `audio` | object | no | none | An audio piece (below): the note sounds frames of a file instead of the track's instrument. |

**A note's modulations** offset parameters of its track while the note plays. Each entry names
one parameter as a `param` event does (below, 6.8), with exactly one of `param`, a promoted name on
the track, and `target`: a device's parameter, the channel's `gain`, `pan` or `mute`, or a send.
Its `points` are a curve as `expressions`' are, `at` relative to the note's start, each `value` a
plain offset added to the parameter's value, of either sign, never normalized, in the units 6.8
gives the target; a reader keeps the sum within the parameter's range. A note carries at most one
entry for a parameter, the parameter as it resolves (6.8). How the offset is applied:

- **Per note**, when the parameter belongs to the instrument that plays the note and the
  instrument can modulate it per note (a CLAP host's polyphonic modulation): the offset reaches
  that note's voice alone, the instrument's other notes untouched.
- **As one value**, for every other parameter (an effect's, the channel's, a send's, or an
  instrument's that it can't modulate per note): the track keeps one offset for the parameter,
  and **the note that started last** among those modulating it sets it, with its curve. Of notes
  starting at one tick, the later in the pattern's `events` leads. After its end the leading note
  holds its last value **through its release**, until another note modulating the parameter
  starts or the note's voice ends, as far as the reader knows it (a reader that can't know holds
  it to the note's end); then the offset is 0.

A note with `audio` (below) may carry modulations, applied as one value; it carries no
`expressions`. Fallback: an entry whose parameter resolves to nothing is kept and modulates
nothing; the note plays.

**A curve's points bend and spread.** A point of `expressions` or `modulations` may carry:

- `curvature`, a number −1 to 1, default 0: bends a `linear` segment from the point to the next.
  At `t`, 0 to 1 of the way along it in ticks, the value is `a + (b − a) · f(t)`, with
  `f(t) = (e^(k·t) − 1) / (e^k − 1)` and `k = 6 · curvature`; `f(t) = t` at curvature 0. A
  positive curvature starts slow and ends fast, a negative one the other way round. A `hold`
  segment ignores it. Worked example: from 0 to 1 over 960 ticks at curvature 0.5 (`k = 3`), the
  value at tick 480 is `(e^1.5 − 1) / (e^3 − 1)` ≈ 0.1824.
- `spread`, a number 0 or above, in the curve's units, default 0: each time the note plays, the
  point's value is drawn anew within `value ± spread`, then kept within the curve's domain, and
  the curve runs through the drawn values. How it's drawn is the reader's; a reader that plays
  the project twice the same way should draw the same values, so a render repeats.

The master's points (6.3) take `curvature` as these do; a `spread` there is kept and ignored.

A note without `audio` sounds from the track's instrument (7.1). A note with `audio` sounds
frames of a file: `at` and `length` are the **window** in the pattern during which it sounds, and
the file's frames are placed by the map (5.5); frames that fall outside the window are not
heard, but for a fade's handle (below). Its `pitch` is informational (the row it is drawn on), its
`velocity` applies as a gain of `velocity` (so `1.0` plays as recorded).

The audio piece:

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `file` | string | yes | | `audio/<name>` (2.2). |
| `sha256` | string | yes | | The file's SHA-256, 64 lower-case hex digits. |
| `sample_rate` | integer | yes | | The file's rate, 1 to 2^24. |
| `channels` | integer | yes | | 1 to 256. |
| `frames` | integer | yes | | The file's length in frames. |
| `name` | string | no | the file name | The name it was imported with. |
| `from` | integer | yes | | The first frame that sounds. |
| `to` | integer | yes | | One past the last frame that sounds; `from < to ≤ frames`. |
| `map` | array of point | yes | | `[{frame, tick}, …]` (5.5). |
| `bpm` | number or null | yes | | (5.5) |
| `gain` | number ≥ 0 | no | `1.0` | Linear. |
| `polarity` | boolean | no | `false` | `true` inverts the signal. |
| `channel_mode` | string | no | `as_recorded` | `as_recorded`, `swap`, `mono` (both summed to each side), `left`, `right`. Fallback: `as_recorded`. |
| `fade_in` | object or null | no | `null` | `{length (ticks), outside (ticks, default 0), shape}`: a fade whose first `outside` ticks lie before the piece's start, in the file beyond `from` (a handle), so two pieces butted at a cut crossfade. `shape`: `linear`, `equal_power`, `s_curve`; fallback `linear`. |
| `fade_out` | object or null | no | `null` | Likewise at the end. |
| `reverse` | boolean | no | `false` | Plays the file backwards: `from`, `to` and the map's frames then count the file reversed, frame `k` being the file's `frames − 1 − k`. |
| `speed` | number 1/16 to 16 | no | `1.0` | Plays the file `speed` times as fast as recorded, its pitch following, the piece kept in its place (5.5): `2^(n/12)` raises it `n` semitones. Fallback: played at its own pitch, in its place. |
| `extensions` | object | no | `{}` | |

The file's facts (`sample_rate`, `channels`, `frames`, `sha256`) are written inline so a reader
knows what the piece means without opening the file; a file that disagrees with them is a replaced
file, and the reader reports it.

**`chord`**

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `length` | integer ticks | yes | | |
| `root` | integer 0 to 11 | yes | | |
| `quality` | string | yes | | `maj`, `min`, `dim`, `aug`, `maj7`, `min7`, `7`, `min7b5`, `dim7`, `sus2`, `sus4`, `6`, `min6`, `9`, `maj9`, `min9`, `add9`, `11`, `13`, `5`. Fallback: play `notes`. |
| `bass` | integer 0 to 11 or null | no | `null` | A slash chord's bass. |
| `symbol` | string | no | none | As typed, `Cmaj7`. |
| `notes` | array of integer 0 to 127 | yes | | The voicing to play, at least one note. |
| `velocity` | number 0 to 1 | no | `0.8` | |

A chord carries its meaning *and* its rendered voicing, so a reader without a chord engine
sounds the right thing. This is the rule for every event that carries musical meaning: it also
carries what a reader plays if it understands nothing else.

**`param`**

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `param` | string | one of `param` and `target` | | A promoted parameter's name on the track (6.8). An unknown name is kept and ignored. |
| `target` | object | one of `param` and `target` | | What it sets, as 6.8 names a target. |
| `value` | number | yes | | The plain value (6.8); never normalized. |
| `curve` | string | no | `hold` | How the value runs to the next `param` event of the same target in the pattern: `hold` or `linear`. Fallback: `linear`. |

A parameter event sets its target at a point in the pattern, with or without a note. Exactly one
of `param` and `target` is present: `param` for a promoted parameter, `target` for anything else
6.8 names. A pattern's `param` events are its automation (6.8).

### 6.8 Parameters and automation

A track's `parameters` promotes device parameters under short names:
`[{name (string, required), device (id, required), param (string, required)}]`, `param` being
the device parameter's id as in 7.3. Names are unique within the track. A pattern's `param`
events may use the name, so a plugin swap is one re-pointing.

**Automation lives in patterns**: a pattern's `param` events (6.7) are its automation, and a part
places it in the song, so a part moved, copied, looped or shared takes its automation along. The
master's gain alone is automated outside a pattern (6.3).

**What a `param` event sets** is a promoted parameter, by its `param` name, or its `target`, one
of: `{"device": id, "param": string}`, a device's parameter by its id as in 7.3; `{"channel":
"gain" | "pan" | "mute"}`, the track's channel (6.2); `{"channel": "send", "to": id}`, a send's
gain. **What it sets is taken as it resolves**: a promoted name and a device target that reach
the same device parameter are one target. A target that resolves to nothing is dangling (5.1). **Values are plain**, never
normalized: a device parameter's as `value` in its `params` entry (7.3), since a plugin's
mapping between the two is its own and a CLAP host has no normalized value to write; `gain` is
linear, `pan` −1 to 1, `mute` is muted at 0.5 and above, a send's value is its gain.

**A pattern's automation of a target** at a pattern tick: at one of its events' `at`, that event's
value; after a `hold` event, its value until the next event of that target; after a `linear` one,
the straight line in ticks to the next event's value. A `linear` event with no next event of
that target in the pattern holds its value.

**A part sets a target from its first event of that target to the part's end**: its *span*. In
the span the target has the pattern's automation at the pattern tick the part plays there (its
`offset` and its `loop`, 6.6); across a loop's repetitions the last event of one holds until the
next one's first. The span starts at the part's first event inside its window, an event before
`offset` or after the part's end not counting. **An event exactly at the part's end ends the
segment running to it**: a `linear` ramp reaches its value at the part's end. **Everywhere else
the target has its own value**: a device parameter the value 7.3 gives it, the channel's
controls and a send their values in the channel (6.2). Worked example: a pattern 3840 ticks
long holds, for `{"channel": "gain"}`, `{at: 960, value: 1, curve: hold}`, `{at: 1920, value:
0.5, curve: linear}` and `{at: 2880, value: 0.25}`. A part playing it at tick 7680 for 3840
ticks sets the gain from 8640: 1 to 9599, 0.5 at 9600, 0.375 at 10080, 0.25 from 10560; from
11520, the part's end, the channel's own gain. The same part 7680 ticks long, looping the
pattern (`loop` `{start: 0, end: 3840}`), sets it from 8640 to 15360: 0.25 holds from 10560 to
12479, the second repetition's first event at 12480 giving 1 again.

**Two parts of one track MUST NOT set one target at once**: a writer keeps their spans of a target
apart, the target as it resolves. A reader that finds two overlapping plays, where they overlap,
the part that starts later, of two starting together the one whose id sorts later, and keeps both
and writes them back.

**An automation pattern** (6.5's `automation`) holds `param` events alone, and its parts are
automation parts, the ride across a verse or the whole song: a writer keeps it so, and a program
shows its parts apart from the track's other parts. A reader that finds another event in one
keeps it and plays it as in any pattern.

### 6.9 Markers

`markers: [{id, at, name, kind, length}]`, sorted by id: `kind` is `marker` (a point; the
default) or `section` (a range: `length` in ticks, required then, so a program can name the
second verse). Fallback for an unknown kind: `marker`.

### 6.10 Scenes and slots

A clip launcher is optional. The document's `scenes` lists `[{id, name}]` in order; a track's
`slots` lists `[{scene (id), pattern (id of its own pattern), loop (as 6.6, default: the whole
pattern)}]`, at most one per scene. A reader without a launcher ignores them and keeps them.

### 6.11 Drum maps

A `drum_map` names a track's drum lanes: `[{pitch (0 to 127), name (string)}]` in display
order. It changes no note; a note's pitch picks its lane. An empty name means "as the instrument
names the key, else the General MIDI name".

### 6.12 Zones

A folder's member says, in its `zone`, which of the folder's notes it receives and what it does
with them, so a folder plays like a drum kit, a key per member, while each member plays
chromatically on its own track.

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `keys` | `[low, high]`, integers 0 to 127 | no | `[0, 127]` | The pitches it receives, both ends in. |
| `velocities` | `[low, high]`, numbers 0 to 1 | no | `[0, 1]` | The velocities it receives, both ends in. |
| `transpose` | integer −127 to 127 | no | `0` | Semitones added to a received note's pitch. |
| `choke` | integer 0 to 16 | no | `0` | Its choke group among its folder's members; 0 is none. |
| `extensions` | object | no | `{}` | (8.1) |

`low` is at most `high` in both. A zone with every key at its default is the same as none.

- **What it receives.** A note of the folder's (its own, and what the folder itself receives,
  after the folder's note effects; 7.1) reaches the member when its pitch is in `keys` and its
  velocity in `velocities`, and arrives with `transpose` added to its pitch; a pitch taken past 0
  or 127 is dropped. The note keeps its time, length, velocity, release, expressions and modulations. The
  member's own notes never pass its zone. Down a tree, each member's zone filters what its
  folder passes on, so a note from two folders up passes both zones, both transposes added.
- **Choke**, worked out from the notes alone, so every reader gets the same:
  - a member's notes are those that play on it, its own and those it receives, as its
    instruments are given them, after any note effect on the way (so where there is one, only a
    player hosting it can work its chokes out; 7.7 says what a render's fingerprint holds then);
    a member folder's, every note that plays on an instrument inside it;
  - a note sounds at tick *t* when it starts at or before *t* and ends after *t*: a note ending
    at *t* is over;
  - at each tick *t* where a note starts on a member in choke group *n* (not 0), every note
    sounding on the folder's **other** members in group *n* that started **before** *t* is
    choked at *t*: its voice stops at once, without its release (in CLAP, `CLAP_EVENT_NOTE_CHOKE`).
    Notes starting at the same tick never choke each other. A note is choked once, at the
    first such tick, and is then over;
  - a member folder in a choke group is choked whole, every instrument inside it; its own
    members' groups work the same among themselves. Choke never reaches past one folder's
    members, and members in different groups, or in none, never choke each other.
- **What a player sends** at a choke is the choke, then at once a note off for the same note: a
  plugin that choked ignores the note off, and one that can't be choked ends the note there, its
  release sounding. A choked note's own later note off is not sent. **At one sample**, in this
  order: parameter changes; note offs; chokes, each with its note off; note ons; within each, by
  the note's start, then the track's place in the document (depth first), then the note's id.
- **A zone on a track that is no folder's member** receives nothing and chokes nothing; a reader
  warns of it and keeps it, so a track put back into a folder has its zone again.

Worked example: a folder Kit holds a note at tick 0, pitch 36, 960 long, and one at tick 480,
pitch 38, 240 long. Its member Kick has `{"keys": [36, 36], "transpose": 24, "choke": 1}`, its
member Snare `{"keys": [38, 38], "transpose": 22, "choke": 1}`. Kick plays pitch 60 from 0, Snare
pitch 60 from 480, and at 480 Kick's note, sounding since 0, is choked
(`conformance/l1/folder-zones`).

## 7. Devices, states and dependencies

### 7.1 The chain

`devices` is one ordered list per track and on the master. Each device has a `role`:
`instrument`, `note_effect`, `audio_effect` or `analyzer` (fallback `audio_effect`, bypassed).
Notes flow through the note effects into the instrument, in list order; audio flows through the
audio effects in list order; an analyzer passes audio through unchanged.

**A folder's notes.** A folder passes its notes, and the notes it receives, through its note
effects to each of its members, each through its `zone` when it has one (6.12); a track plays its
own notes and those it receives. Notes here
are those without `audio` (6.7): an audio piece sounds on the track that holds it. Notes that
reach no instrument sound nowhere. So the notes of a folder holding two instrument tracks play
on both, layered, and reach the instruments of a folder inside it too.

**Arriving audio.** Audio a track receives from other tracks (its members, a `destination`,
sends) is summed into its chain after its instruments and before its first audio effect; on a
track without an instrument, at the start of its audio effects.

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `id` | id | yes | | |
| `role` | string | yes | | As above. |
| `name` | string | no | `""` | For display when the plugin is missing. |
| `plugin` | string | yes | | The plugin id in scheme form (7.2). |
| `aliases` | array of object | no | `[]` | `[{plugin, state_compatible (default false)}]`: the same plugin in other formats. |
| `state` | object or null | no | `null` | `{sha256, kind}`: the sidecar (7.4). |
| `params` | array of object | no | `[]` | The parameter snapshot (7.3), sorted by `id`. |
| `overrides` | array of object | no | `[]` | `[{param, value}]` applied after the state (7.5), sorted by `param`. |
| `enabled` | boolean | no | `true` | `false` bypasses the device. |
| `extensions` | object | no | `{}` | |

### 7.2 Plugin ids

One string, scheme first: `clap:<CLAP id>`; `vst3:<class id, 32 upper-case hex digits>`;
`au:<type>/<subtype>/<manufacturer>` (four-character codes); `lv2:<URI>`; `vst2:<decimal id>`;
`builtin:<vendor>:<name>` for a program's own device. An `aliases` entry names the same plugin
reachable through another scheme; `state_compatible: true` says its state bytes are the same (a
clap-wrapper build's VST3 chunk is its CLAP state).

### 7.3 The parameter snapshot

`params` is a readable snapshot of every parameter at save time, so that a stranger, or the same
plugin in another format, can set it up without the state:

| Key | Type | Required | Meaning |
|---|---|---|---|
| `id` | string | yes | The parameter's id in its plugin (a CLAP or VST3 id as decimal text, an LV2 symbol). |
| `name` | string | no | |
| `value` | number | yes | The plain value, authoritative. |
| `normalized` | number 0 to 1 | no | An independent fallback for a host that only takes normalized values; the mapping between the two is the plugin's, so neither is derived from the other. |
| `min`, `max` | number | no | The plain range. |
| `unit` | string | no | `linear`, `normalized`, `percent`, `decibel`, `hertz`, `semitones`, `seconds`, `beats`, `bpm`, `bool`, `enum`, `other` (the fallback). |
| `text` | string | no | The plugin's own reading, `"218 Hz"`. |

Writers that host the plugin SHOULD write every parameter.

### 7.4 States

A device's state is a sidecar file `plugins/states/<sha256>.<kind>`, named by the SHA-256 of its
content, so an unchanged state is never written twice and a state is found by its hash. `kind`
names the bytes' convention: `clap` (the raw stream `clap.state` saves), `vstpreset` (Steinberg's
container, which carries the class id and the component and controller chunks), `fxp`, `aupreset`
(a property list), `lv2` (a state bundle's Turtle, reserved), `ara` (an ARA plugin's document
archive, a plugin document's and never a device's, 7.9). A state of kind `K` MUST be fed only
to a plugin reached through `K`'s own ABI, or through an alias marked `state_compatible`, and an
`ara` state only to its entry's document; anything else is garbage, usually silently.

A plugin's own files, beyond its state, are its device's folder, `plugins/files/<device id>/`
(7.8).

### 7.5 Authority, in order

1. A loadable `state` is the truth.
2. `params` is a snapshot of it, used only when the state can't be loaded: missing, or a kind the
   reached ABI can't take.
3. `overrides` apply after whichever was used: `[{param (the id as in 7.3), value (plain),
   normalized (optional)}]`. They are the only place a reader that could not load the plugin
   writes an edit.

### 7.6 A missing plugin

A reader that cannot load a device's plugin:

1. keeps the device object, its state file and its snapshot untouched, and the state file
   stays referred to; so does the entry of a plugin document whose plugin it is (7.9), and its
   archive;
2. plays the track, where a current track render covers the time, from that render, when it
   stands in (7.7) for that device and for every other device of the track it cannot load, and
   runs the devices after the render's last itself; where no track render does, it MAY play a
   part from a current pattern render of its pattern that stands in likewise (7.7); and
   otherwise bypasses an effect, and plays an instrument as silence;
3. tells the user by name, from the device's `dependencies` entry (vendor, version, where to
   get it);
4. writes any edit it makes to that device only into `overrides`.

Among the renders that would do, a reader SHOULD take the one that stands in for the fewest
devices: the more of the chain it runs itself, the more of the user's edits it plays.

### 7.7 Renders

A render is audio the project carries of what some of a track's devices made: so that the
project plays where its plugins are missing, and so that a stem handed over with the project
says what is in it. There are two kinds: a **track render**, in the track's `renders`, over a
range of its timeline; and a **pattern render**, in a pattern's `renders`, of that pattern alone
at one tempo. Both are files in `renders/` (2.2).

**What is in a render.** `devices` lists the devices whose processing is in the file, in the
chain's order when it was made; every other device of the track was bypassed for it. Each
device's own state, `enabled` among it, stays where it always is, on the device. The two lists a
program usually makes:

- **without effects**: the track's enabled note effects and instruments;
- **with effects**: its enabled note effects, instruments and audio effects.

Neither lists a disabled device, an analyzer (it passes audio unchanged) or a device of a role
this version does not know (7.1 bypasses it). Any other list is valid, and `[]` lists none: the
track's audio pieces as placed, its notes sounding nowhere. A render is always **pre-fader**: the
chain's output before the channel's gain, pan and mute and before any send, never including
what other tracks feed it. A track render includes the notes its track receives from its
folders (7.1). A piece a plugin document covers is in every render as the plugin plays it
(7.9), whichever devices the render lists: the plugin plays it as the track's source, as an
instrument plays notes. A folder track's render and a return's are out of 1.0: their inputs come from
other tracks. So is a pattern render of a folder's pattern, whose notes play on its members.

**Standing in.** A render *stands in* for the devices it lists when they are the first devices
of the chain in **signal order**: the note effects in list order, then the instruments in list
order, then the audio effects in list order, disabled devices, analyzers and devices of an
unknown role left out; and, on a track with an enabled instrument, when they include every
enabled instrument, since what comes out before the instruments is notes and a render is audio.
Without effects and with effects both stand in. A render of an instrument and a reverb without
the equaliser between them does not: it is for listening and export, and a reader never plays it
in place of the chain. A reader plays a render that stands in instead of the devices it lists,
and runs the devices after them itself (7.6).

**A track render** covers `from` to `to`, absolute ticks on the track. Its frame 0 is the sample
at `from` (5.2, at the file's rate), and it holds the track through the listed devices as when
playback starts at `from`: the devices at rest, a note held across `from` sounding from it.
The patterns' automation (6.8) of a listed device applies; their automation of the channel
and the sends does not. **The file
is exactly the range**: `frames` is the sample at `to` minus the sample at `from`, and whatever
still sounds at `to` is cut; a tail is a longer range. A program that renders a project's tracks
to hand the project over SHOULD render them over the whole song, from tick 0 to past the end of
its last part with room for what rings on, every track over the same span so they line up; the
document's `range` (3.6) is for exports, not for the project's own renders.

**A pattern render** holds the pattern alone, as one part at tick 0 playing it once from pattern
tick `from` to `to`, the tempo map replaced by one point at `bpm` and the document's meter map
kept, through the listed devices from rest. The pattern's own automation of the listed devices
applies, as one part playing it sets it (6.8); of the channel and the sends it does not. Tick `t` falls at sample
`round_half_up(60 · (t − from) / (ppq · bpm) · rate)` (5.2's hold rule), and `frames` is that
sample for `t = to`: the file is exactly the pattern's range, and what rings past `to` is cut.
*Worked example*: `ppq` 960, a one-bar 4/4 pattern (3840 ticks) rendered from 0 to 3840 at
120 bpm and 48 000 Hz: `to` falls at `60 · 3840 / (960 · 120) · 48000` = sample 96 000, so the
file is 96 000 frames, 2 seconds.

A reader MAY play a part from a current pattern render that stands in and holds every pattern
tick the part plays (all within `from` to `to`): it places the render as an audio piece (5.5),
`map: [{frame: 0, tick: from}]` with the render's `bpm`, and plays the frames of the ticks the
part plays, stretched to the project's tempo with the pitch kept; a loop goes from its `end`
straight on at its `start`. **A part with a fade** is played from a pattern render only when its
pattern holds no note that sounds an instrument and the render holds no device (`devices: []`, so
nothing processed the audio a fade would come before), the render then holding the ticks its fades'
`outside`s reach too, and its fades a gain over the render as over a piece (6.6); a render mixes
the instrument's notes with the audio, and a part's fades fade its audio alone.

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `file` | string | yes | | `renders/<name>` (2.2). No two renders of the document name the same file: a file is one render, and two renders of the same sound are two files. |
| `sha256` | string | yes | | The file's SHA-256, 64 lower-case hex digits. |
| `name` | string | no | `""` | A label for people: "Bass, with effects". |
| `sample_rate` | integer | yes | | The file's rate, 1 to 2^24. |
| `channels` | integer | yes | | 1 to 256. |
| `frames` | integer | yes | | The file's length in frames, at least 1: exactly the range, as above. |
| `devices` | array of id | yes | | The devices whose processing is in the file, each at most once. An id that names no device of the track is dangling (5.1). |
| `from` | integer ticks | yes | | Where the render starts: on the track, or in the pattern. |
| `to` | integer ticks | yes | | Where it ends, after `from`. |
| `bpm` | number | a pattern render's only, required | | The one tempo the pattern was played at, as 5.2 bounds a tempo. |
| `fingerprint` | string | yes | | Below. |
| `extensions` | object | no | `{}` | (8.1) |

As for an audio piece, the file's facts are written inline so a reader knows what a render is
without opening it; a file that disagrees with them is a replaced file, and the reader reports
it.

**The fingerprint** is the SHA-256 of the JCS bytes of one descriptor object, each object in it
as the pretty form has it (a key at its default left out, 4). For a track render:

```json
{"track": <the track, reduced>, "from": <from>, "to": <to>,
 "ppq": <ppq>, "tempo": <the tempo map>, "meter": <the meter map>, "key": <the key map>}
```

with one key more for a track inside folders whose notes can reach it (7.1): `"folders"`, the
folders above it that hold patterns or enabled note effects, the outermost first, each reduced
as the track is (below), its enabled note effects standing for the listed devices; and, below the
outermost of them, every folder with a zone (6.12), as it changes what passes. A zone is kept
only where it changes what reaches the track: the outermost folder's and, with no such folder,
the track's own are left out, as is a zone at its defaults. With no such folder the key is left
out, so moving a track into or out of folders that hold no notes never changes a fingerprint;
and one key more for a track another member can choke (6.12: at a folder on its path, its member
on that path in a choke group with others): where no enabled note effect stands on the track's
path or inside those members, `"chokes"`, each choke on its notes as
`{"event": <its note's id>, "pitch": <pitch>, "start": <its note's start>, "at": <the tick>}`, in
the order 6.12 gives them, left out when there is none, so a change to another member that
changes when its notes stop stales it, and one that doesn't, doesn't; where one does, what plays
on those members can't be worked out from the document, and the key is `"choke_members"`
instead: those members, the outermost folder's first, each folder's in its order, each with
every track inside it as `children`, reduced as a track is with its enabled note effects and
instruments standing for the listed devices; and one key more for a track a plugin document
covers (7.9): `"document"`, `{"api": <its api>, "factory": <its factory>, "archive": <its
state's sha256>, "track": <the track the covering device is on, reduced (below) as for a render
listing that device alone>}`, wherever the covering device is, on the track or on a folder above
it, so an edit the plugin keeps in its document, or a change to that device or its automation,
stales the render; the whole archive is in it, so an edit anywhere in the
document stales every render the document covers. A track no document covers has no such key;

and for a pattern render:

```json
{"track": <the track, reduced, without "patterns" and "parts">,
 "pattern": <the pattern, reduced>, "from": <from>, "to": <to>, "bpm": <bpm>,
 "ppq": <ppq>, "meter": <the meter map>, "key": <the key map>}
```

with `"document"` as a track render has it, for a track a plugin document covers;

The track, *reduced*, is the track object without what the file cannot depend on:

- without `renders`, `children`, `name`, `color`, `drum_map` and `slots`;
- its `channel` without `gain`, `pan`, `mute`, `solo`, `destination` and `sends`, which act after
  the render's tap, and left out when nothing else is in it but its defaults;
- its `devices` only those the render lists, in the track's order, each without `name`;
- its `parameters` only those whose device is one of them;
- each pattern *reduced*: without `renders` and `name`, its `param` events only those whose
  target is a parameter of a listed device, directly (`{"device", "param"}`) or through a kept
  parameter's name, never one of the channel or a send; each part without `name`.

Every other key stays, keys this version does not know included, so that what a later version
adds to a track still counts. The meter and key maps are in it because a plugin may read both
through its host (a time signature, a key), and a render made against one may sound different
against another. So changing an effect that is not in a render, the fader, the track's name or
another render leaves a render current; changing a listed device, its order, its `enabled`, the
notes, the notes its folders give it or the tempo does not. A render whose fingerprint no longer
matches is *stale*: a reader may still play it, but says so.

### 7.8 A plugin's own files

What a plugin needs beyond its state to sound the same on another machine, a sample, an
image, a wavetable, a whole library, of any kind, lives in its device's own folder,
`plugins/files/<device id>/`, laid out as the plugin likes: **nested paths are allowed**, so a
state that refers to its files by relative path keeps working. The rules:

- **Safety, required.** A path inside the folder is relative, `/` between the parts, no empty
  part, no `.` or `..`, no `\\`, no control character, and no link in place of a file or
  folder; an index entry breaking this is an error (9), and a reader resolves nothing through
  it.
- **Portability, advised.** Every part SHOULD keep to the file-name characters (2.1); a part
  outside them, a plugin's own Unicode name say, is written all the same, and `check` warns
  that it may not travel to every file system.
- **Every file is in the index** (3.4), under `plugins/files/<device id>/<path>`; the index is
  what makes the project complete, and what a copy carries. The index names the device
  whose files they are: when the device goes, its entries go from the index; the folder is
  the writing program's to remove, as audio is (it never deletes on another's behalf).
- **Duplicating a device copies its folder** under the new id; a transfer of a track (5.1)
  carries its devices' folders.

How a plugin's outside files get into the folder is the host's and the plugin's business, not
the format's: CLAP's resource-directory extension lets a host give a plugin its folder and ask
it to collect what it uses; a plugin without such an extension keeps absolute paths in its
state, and its project travels only as far as those paths. A writer SHOULD say which it got.

### 7.9 A plugin's document

Some plugins keep data for the whole project rather than for one device. **ARA** (Celemony's
Audio Random Access, version 2.0 and later) is the one this version knows: through it a plugin,
a pitch editor say, reads the project's recordings and keeps its edits of them, in one archive
per plugin per project that every device of that plugin shares. `plugin_documents` lists them,
one entry per plugin, sorted by `factory`:

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `api` | string | yes | | `ara`. An entry of an API this version does not know is kept whole and written back (8.2), and covers nothing. |
| `factory` | string | yes | | The ARA factory's `factoryID`. At most one entry per `api` and `factory`. |
| `plugins` | array of string | yes | | The plugin ids (7.2) whose devices work through the document, at least one, sorted, each at most once and in no other entry of the same `api`. |
| `archive` | string | yes | | The `documentArchiveID` the archive was written with. |
| `name` | string | no | `""` | The plugin's `plugInName`, to show when it is missing. |
| `version` | string | no | `""` | The factory's `version` when the archive was written. |
| `state` | object | yes | | `{sha256, kind}`, kind `ara`: the sidecar `plugins/states/<sha256>.ara` (7.4), the bytes the plugin's `storeObjectsToArchive` wrote, whole. |
| `extensions` | object | no | `{}` | (8.1) |

**What a document covers.** A device is the document's whose `plugins` lists the device's own
`plugin`, else the first of its `aliases` that an entry lists. On each track, the first enabled device that is any
document's covers the track's audio pieces (6.7) and those of every track inside it, unless a
track nearer the pieces has such a device of its own: the nearest wins. Any other device of a
document on the track is a plain device, and a disabled one covers nothing. The covering device
plays the covered pieces in place of them, as the track's source, before the chain's audio
effects; at its own place in the chain it passes its audio through. Each covered piece keeps its
gain, polarity, channel mode, fades and its part's fades (5.5, 6.6), applied to what the plugin
plays for it. A reader that does not bind plugins to their documents, or lacks the plugin, plays
the covered pieces as placed, and says so.

**Persistent ids.** An archive names the objects it holds by the persistent ids its host gave
them, so a host restoring it gives each the same:

- an **audio source**, one recording file: its SHA-256 (3.4), 64 lower-case hexadecimal digits;
- an **audio modification**, the pieces of one pattern (6.5) playing one recording, which share
  their edits as they share the pattern: `<pattern id>:<sha256>`.

*Worked example*: pattern `pat-01` holds two pieces of `audio/Lead.wav`, whose SHA-256 is
`9f86d0…0a08` (64 digits), and is played by three parts. The document holds one source,
`9f86d0…0a08`, and one modification, `pat-01:9f86d0…0a08`: the three parts and both pieces share
the plugin's edits. A copy of the pattern, `pat-02`, is a modification of its own,
`pat-02:9f86d0…0a08`; a host MAY start it from `pat-01`'s (ARA's `cloneAudioModification`) so the
edits carry over.

**Reading.** A host restores an entry's archive (`restoreObjectsFromArchive`) after making the
document's sources and modifications with these ids, before binding a device to it. An archive
the host cannot restore is **kept as read, with its file, and written back unchanged** for as
long as the project is open, never stored over: one whose plugin is missing; one whose `archive`
the plugin neither writes nor lists among those it reads (`compatibleDocumentArchiveIDs`); one
the plugin refuses. A program that cannot read it never loses the plugin's edits.

**Writing.** A host stores each document it holds (`storeObjectsToArchive`, outside an edit) at
every save, the bytes a new sidecar and the entry's `archive`, `name` and `version` the
factory's; a store that fails keeps the entry as it was. An entry stays while the project carries
it, whatever devices remain, since an undo may bring one back: a program removes it only on
purpose.

## 8. Extensions, unknown data and versions

### 8.1 Extensions

Every object with an `extensions` key may carry vendor data under it:
`"extensions": {"<namespace>": <any JSON value>}`, the namespace a reverse-DNS name matching
`^[a-z0-9]+(\.[a-z0-9-]+)+$` (`dk.mxm.newdawn`). The document's `extensions_used` lists every
namespace that appears anywhere in it; `extensions_required` lists those without which the
project does not sound right. **A required extension's data MUST leave a core fallback**: the
object it extends plays acceptably without it. The registry of known namespaces, and how an
extension is adopted into the core, are in `extensions.md`. There is no free-form `extras`: one
container, namespaced.

A reader that lacks a required extension opens the project, says by name what it cannot honour,
plays the fallbacks, and preserves everything.

### 8.2 Preservation

**Preservation is structural, not byte for byte.** A writer re-emits every `extensions` value and
every key it does not know, as the same JSON value, on the same object (found by id, or by its
place under its parent when it has no id), whatever the formatting. An object of an unknown
`type` or `kind` is kept whole. Data belonging to an object the user deleted goes with it. A
reader never refuses a project for data it does not understand. A checker may note a key it does
not know, since a misspelt key reads the same way, but never as an error.

### 8.3 Versions

`version` is `major.minor`. A **minor** version only adds: a new optional key with a stated
default, a new value of an enumeration with its stated fallback, an extension adopted into the
core. A **major** version may change a meaning, a type, a default or add a required key; it is a
new format with a converter. A key is never removed within a major version, only deprecated.

A reader opens any minor of its major, keeping what it does not know. It MUST refuse a higher
major by name, with the document's `spec` URL. A higher `min_version` within its major means the
document plays correctly only from that minor on: the reader opens it **read-only** (play, render
and export allowed; nothing written back) and says why. `extensions_required` has the same
effect on a reader that lacks one of them, but for the right to write: it may write, preserving.

## 9. Robustness

What a reader MUST check, and what is invalid:

- File references match 2.1 and resolve inside the folder without following links; a link in
  place of a file or folder the reader reads is refused; another program's folder under
  `private/` is never traversed (2.3). A device's own file (7.8) is indexed under a safe
  relative path, or it is invalid.
- `bytes` in the index is verified against the file, never used to allocate; audio is never read
  whole on trust of the document.
- Ids are unique across the document; every reference resolves to an object of the expected
  kind (a dangling one is reported, 5.1); the track tree is a tree; routing is acyclic (6.2).
- JSON is I-JSON (3.1): duplicate keys, `NaN`, `Infinity`, an integer beyond ±2^53, a number
  outside its bounds, a tick beyond 2^40, a negative gain, a map or point list not strictly
  increasing, are each invalid, named by their JSON pointer.
- A hash that does not match plays silence for that file and warns; it never deletes.
- A project as one file (2.5) is refused whole on an entry name that is not a relative path
  of plain parts, on a link, or on a length that is not what the entry declares; nothing is
  written outside the folder being made, and nothing written stays on a refusal.

The conformance fixtures include hostile projects for each of these (`conformance.md`).

## 10. Reading and writing, in short

A **reader**: opens the one `.tutti` file; checks 3.1 and 9; applies defaults (4); resolves ids;
keeps everything it does not know, and a plugin document it cannot restore (7.9); plays what it
can, telling the user what it does not honour (a missing plugin, a required extension, a feature
above its level); never deletes.

A **writer**: emits the pretty form (3.1) with defaults left out (4); keeps every id it read and
gives its new objects ids of its own form (5.1); writes every file it refers to inside the folder
before the document that refers to it, and the document last, to a temporary name renamed into
place; fills `files`, `dependencies`, `extensions_used` and `generator`; writes `README.md`;
re-emits what it did not understand (8.2).
