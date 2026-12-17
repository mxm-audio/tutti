# Field reference (tutti 1.0)

**Generated** from `schema/1.0/tutti.schema.json` by `cargo run -p tutti-schema --bin fields`; a test fails when this file
differs from the generator's output. Edit the schema, not this file. The normative text is
`spec/1.0/tutti.md`; the bounds here are its.

## The document

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `format` | `"tutti"` | yes |  | Always "tutti". |
| `version` | `version` | yes |  | The spec version the document follows, major.minor. |
| `min_version` | `version` |  |  | The lowest minor of this major that plays the document correctly (spec 8.3). Default: the major's .0. |
| `about` | string |  |  | One sentence for a stranger (spec 3.3). |
| `spec` | string |  |  | Where this version's normative text is. |
| `schema` | string |  |  | Where this version's JSON Schema is. |
| `generator` | `generator` | yes |  |  |
| `extensions_used` | array of `namespace` |  | `[]` | Every extension namespace that appears anywhere in the document (spec 8.1). |
| `extensions_required` | array of `namespace` |  | `[]` | The subset without which the project does not sound right (spec 8.1). |
| `files` | array of `file_entry` |  | `[]` | The index of files the project refers to, sorted by path (spec 3.4). |
| `dependencies` | array of `dependency` |  | `[]` | What the project needs beyond its folder, sorted by id (spec 3.5). |
| `metadata` | `metadata` |  |  |  |
| `ppq` | integer, ≥ 1, ≤ 1048576 | yes |  | Ticks per quarter note; 960 recommended (spec 5.2). |
| `tempo` | array of `tempo_point` | yes |  | The tempo map, strictly increasing in at, the first point at 0 (spec 5.2). |
| `meter` | array of `meter_point` | yes |  | The meter map, strictly increasing in at, the first point at 0 (spec 5.3). |
| `key` | array of `key_point` |  | `[]` | The key map (spec 5.4). |
| `markers` | array of `marker` |  | `[]` | Named points and sections, sorted by id (spec 6.9). |
| `range` | null or `range` |  | `null` | The span the user marks on the timeline: looped over and exported (spec 3.6). |
| `master` | `master` |  |  |  |
| `tracks` | array of `track` |  | `[]` | The top-level tracks in display order (spec 6.1). |
| `scenes` | array of `scene` |  | `[]` | The clip launcher's scenes, in order (spec 6.10). |
| `plugin_documents` | array of `plugin_document` |  | `[]` | What plugins keep for the whole project, ARA's archives, sorted by factory (spec 7.9). |
| `extensions` | `extensions` |  |  |  |

## `generator`

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `name` | string | yes |  | The last program that wrote the document. |
| `version` | string |  |  |  |
| `url` | string |  |  |  |

## `file_entry`

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `path` | `index_path` | yes |  |  |
| `sha256` | `sha256` | yes |  |  |
| `bytes` | integer, ≥ 0 | yes |  |  |

## `dependency`

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `id` | string | yes |  | The plugin id in scheme form (spec 7.2). |
| `kind` | string | yes |  | plugin; content is reserved. |
| `name` | string | yes |  |  |
| `vendor` | string |  |  |  |
| `version` | string |  |  | The plugin version the project was saved with. |
| `url` | string |  |  | Where to get it, as the plugin declares it. |
| `repository` | string |  |  | A git URL, so a future program can rebuild the plugin. |
| `commit` | string |  |  |  |
| `license` | string |  |  | An SPDX identifier. |
| `formats` | array of string |  |  | clap, vst3, au, lv2, vst2. |
| `platforms` | array of string |  |  | windows, macos, linux, web. |

## `metadata`

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `title` | string |  |  |  |
| `artist` | string |  |  |  |
| `album` | string |  |  |  |
| `year` | string |  |  |  |
| `genre` | string |  |  |  |
| `comment` | string |  |  |  |
| `copyright` | string |  |  |  |
| `created` | string |  |  | An ISO 8601 date, set once. |

## `tempo_point`

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `at` | `ticks` | yes |  |  |
| `bpm` | `bpm` | yes |  |  |
| `curve` | `curve` |  | `"hold"` | How the tempo runs to the next point: hold (the default) or linear in ticks. |

## `meter_point`

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `at` | `ticks` | yes |  |  |
| `numerator` | integer, ≥ 1, ≤ 99 | yes |  |  |
| `denominator` | `1`, `2`, `4`, `8`, `16`, `32`, `64`, `128` | yes |  |  |

## `key_point`

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `at` | `ticks` | yes |  |  |
| `tonic` | `pitch_class` | yes |  |  |
| `scale` | `scale` | yes |  |  |

## `pattern_key`

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `tonic` | `pitch_class` | yes |  |  |
| `scale` | `scale` | yes |  |  |

## `marker`

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `id` | `id` | yes |  |  |
| `at` | `ticks` | yes |  |  |
| `name` | string |  | `""` |  |
| `kind` | string |  | `"marker"` | marker (a point) or section (a range with a length); an unknown kind reads as marker. |
| `length` | `ticks` |  |  | A section's length, required for a section. |
| `extensions` | `extensions` |  |  |  |

## `range`

The span the user marks on the timeline (spec 3.6).

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `start` | `ticks` | yes |  |  |
| `end` | `ticks` | yes |  |  |
| `loop` | boolean |  | `false` | Whether playback loops over the range. |

## `master`

The master channel (spec 6.3); its id is the reserved master.

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `gain` | `gain` |  | `1` |  |
| `pan` | `pan` |  | `0` |  |
| `mute` | boolean |  | `false` |  |
| `devices` | array of `device` |  | `[]` |  |
| `automation` | array of `point` |  | `[]` | The master's gain over the song, strictly increasing in at, ticks of the song (spec 6.3). |
| `extensions` | `extensions` |  |  |  |

## `track`

A track and its channel (spec 6.1); a track with children is a folder.

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `id` | `id` | yes |  |  |
| `name` | string |  | `""` |  |
| `color` | string, `^#[0-9a-f]{6}$` |  |  |  |
| `children` | array of `track` |  | `[]` |  |
| `channel` | `channel` |  |  |  |
| `devices` | array of `device` |  | `[]` | The chain in signal order (spec 7.1). |
| `parameters` | array of `promoted` |  | `[]` | Promoted parameters (spec 6.8). |
| `drum_map` | null or array of `lane` |  | `null` | A lane per drum in display order (spec 6.11). |
| `zone` | null or `zone` |  | `null` | Which of its folder's notes this track receives, transposed by how much, and its choke group (spec 6.12). |
| `patterns` | array of `pattern` |  | `[]` | The track's own patterns, sorted by id. |
| `parts` | array of `part` |  | `[]` | Where its patterns play, sorted by id. |
| `renders` | array of `render` |  | `[]` | Renders of this track's chain over a range, sorted by file (spec 7.7). |
| `slots` | array of `slot` |  | `[]` | Clip-launcher slots (spec 6.10). |
| `extensions` | `extensions` |  |  |  |

## `channel`

The mixer strip (spec 6.2).

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `gain` | `gain` |  | `1` |  |
| `pan` | `pan` |  | `0` |  |
| `mute` | boolean |  | `false` |  |
| `solo` | boolean |  | `false` |  |
| `channels` | `1`, `2` |  | `2` |  |
| `destination` | null or `id` |  | `null` | null: the parent folder's channel, or master at the top; a track id; or master. |
| `sends` | array of `send` |  | `[]` | At most one per destination, sorted by to. |

## `send`

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `to` | `id` | yes |  |  |
| `gain` | `gain` |  | `1` |  |
| `pre_fader` | boolean |  | `false` |  |
| `enabled` | boolean |  | `true` |  |

## `promoted`

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `name` | string | yes |  | The short name patterns and automation use. |
| `device` | `id` | yes |  |  |
| `param` | string | yes |  | The device parameter's id (spec 7.3). |

## `lane`

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `pitch` | `pitch` | yes |  |  |
| `name` | string |  | `""` |  |

## `zone`

A member's zone (spec 6.12): low is at most high in both ranges.

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `keys` | array of `pitch` |  | `[0, 127]` |  |
| `velocities` | array of number, ≥ 0, ≤ 1 |  | `[0, 1]` |  |
| `transpose` | integer, ≥ -127, ≤ 127 |  | `0` |  |
| `choke` | integer, ≥ 0, ≤ 16 |  | `0` |  |
| `extensions` | `extensions` |  |  |  |

## `device`

A device in a chain (spec 7.1).

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `id` | `id` | yes |  |  |
| `role` | string | yes |  | instrument, note_effect, audio_effect or analyzer; an unknown role reads as audio_effect, bypassed. |
| `name` | string |  | `""` |  |
| `plugin` | string | yes |  | The plugin id in scheme form: clap:, vst3:, au:, lv2:, vst2:, builtin: (spec 7.2). |
| `aliases` | array of `alias` |  | `[]` |  |
| `state` | null or `state_ref` |  | `null` |  |
| `params` | array of `param` |  | `[]` | The parameter snapshot, sorted by id (spec 7.3). |
| `overrides` | array of `override` |  | `[]` | Values applied after the state, sorted by param (spec 7.5). |
| `enabled` | boolean |  | `true` |  |
| `extensions` | `extensions` |  |  |  |

## `alias`

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `plugin` | string | yes |  |  |
| `state_compatible` | boolean |  | `false` | Whether the state bytes are the same through this alias. |

## `state_ref`

The sidecar plugins/states/<sha256>.<kind> (spec 7.4).

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `sha256` | `sha256` | yes |  |  |
| `kind` | string, `^[A-Za-z0-9]{1,8}$` | yes |  | clap, vstpreset, fxp, aupreset or lv2 for a device; ara for a plugin document. |

## `plugin_document`

A plugin's document of the whole project (spec 7.9).

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `api` | string | yes |  | ara; an unknown one is kept and covers nothing. |
| `factory` | string | yes |  | The ARA factory's factoryID. |
| `plugins` | array of string | yes |  | The plugin ids (spec 7.2) whose devices work through it, sorted. |
| `archive` | string | yes |  | The documentArchiveID the archive was written with. |
| `name` | string |  | `""` | The plugin's plugInName. |
| `version` | string |  | `""` | The factory's version when the archive was written. |
| `state` | `state_ref` | yes |  |  |
| `extensions` | `extensions` |  |  |  |

## `param`

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `id` | string | yes |  |  |
| `name` | string |  |  |  |
| `value` | number | yes |  | The plain value, authoritative. |
| `normalized` | `unit_interval` |  |  | An independent fallback for a host that only takes normalized values. |
| `min` | number |  |  |  |
| `max` | number |  |  |  |
| `unit` | string |  |  | linear, normalized, percent, decibel, hertz, semitones, seconds, beats, bpm, bool, enum, other. |
| `text` | string |  |  |  |

## `override`

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `param` | string | yes |  |  |
| `value` | number | yes |  |  |
| `normalized` | `unit_interval` |  |  |  |

## `render`

A track render: what the listed devices made of the track over a range of its timeline, pre-fader, exactly that long (spec 7.7).

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `file` | `reference` | yes |  | renders/<name>; no two renders of the document name the same file. |
| `sha256` | `sha256` | yes |  |  |
| `name` | string |  | `""` | A label for people. |
| `sample_rate` | integer, ≥ 1, ≤ 16777216 | yes |  |  |
| `channels` | integer, ≥ 1, ≤ 256 | yes |  |  |
| `frames` | integer, ≥ 1 | yes |  | The file's length: exactly the range. |
| `devices` | array of `id` | yes |  | The devices whose processing is in the file, in chain order; the track's others were bypassed. |
| `from` | `ticks` | yes |  | Absolute ticks on the track. |
| `to` | `ticks` | yes |  |  |
| `fingerprint` | `sha256` | yes |  | The SHA-256 of the JCS bytes of the descriptor the spec defines (7.7). |
| `extensions` | `extensions` |  |  |  |

## `pattern_render`

A pattern render: the pattern alone, once, at one tempo, through the listed devices, exactly that long (spec 7.7).

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `file` | `reference` | yes |  | renders/<name>; no two renders of the document name the same file. |
| `sha256` | `sha256` | yes |  |  |
| `name` | string |  | `""` | A label for people. |
| `sample_rate` | integer, ≥ 1, ≤ 16777216 | yes |  |  |
| `channels` | integer, ≥ 1, ≤ 256 | yes |  |  |
| `frames` | integer, ≥ 1 | yes |  | The file's length: exactly the range at bpm. |
| `devices` | array of `id` | yes |  | The devices whose processing is in the file, in chain order; the track's others were bypassed. |
| `from` | `ticks` | yes |  | Pattern ticks. |
| `to` | `ticks` | yes |  |  |
| `bpm` | `bpm` | yes |  | The one tempo the pattern was played at. |
| `fingerprint` | `sha256` | yes |  | The SHA-256 of the JCS bytes of the descriptor the spec defines (7.7). |
| `extensions` | `extensions` |  |  |  |

## `pattern`

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `id` | `id` | yes |  |  |
| `name` | string |  | `""` |  |
| `length` | integer, ≥ 1, ≤ 1099511627776 | yes |  |  |
| `key` | null or `pattern_key` |  | `null` |  |
| `automation` | boolean |  | `false` | An automation pattern: param events alone (spec 6.8). |
| `events` | array of `event` |  | `[]` | Sorted by id. |
| `renders` | array of `pattern_render` |  | `[]` | Renders of this pattern alone, sorted by file (spec 7.7). |
| `extensions` | `extensions` |  |  |  |

## `part`

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `id` | `id` | yes |  |  |
| `pattern` | `id` | yes |  | A pattern of the same track. |
| `at` | `ticks` | yes |  |  |
| `length` | integer, ≥ 1, ≤ 1099511627776 | yes |  |  |
| `offset` | `ticks` |  | `0` |  |
| `loop` | null or `loop_range` |  | `null` |  |
| `mute` | boolean |  | `false` |  |
| `fade_in` | null or `fade` |  | `null` | A fade over the part's audio pieces, its first outside ticks before the part's start. |
| `fade_out` | null or `fade` |  | `null` | A fade over the part's audio pieces, its last outside ticks after the part's end. |
| `name` | null or string |  | `null` |  |
| `extensions` | `extensions` |  |  |  |

## `loop_range`

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `start` | `ticks` | yes |  |  |
| `end` | `ticks` | yes |  |  |

## `event`

A note, a chord or a param (spec 6.7); an unknown type is kept whole and plays nothing.

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `type` | string | yes |  |  |
| `id` | `id` | yes |  |  |
| `at` | `ticks` | yes |  |  |

## `note`

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `length` | integer, ≥ 1, ≤ 1099511627776 | yes |  |  |
| `pitch` | `pitch` | yes |  |  |
| `velocity` | `unit_interval` | yes |  |  |
| `release` | `unit_interval` |  | `0.5` |  |
| `expressions` | `expressions` |  |  |  |
| `modulations` | array of `modulation` |  | `[]` |  |
| `audio` | `audio_piece` |  |  |  |
| `extensions` | `extensions` |  |  |  |

## `expressions`

Per-note curves, at relative to the note's start (spec 6.7).

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `pitch` | array of `point` |  | `[]` | Semitones, any sign. |
| `pressure` | array of `point` |  | `[]` |  |
| `timbre` | array of `point` |  | `[]` |  |
| `volume` | array of `point` |  | `[]` |  |
| `pan` | array of `point` |  | `[]` |  |

## `modulation`

A note's own modulation of a parameter of its track (spec 6.7): the parameter as a param event names it, and plain offsets added to it while the note plays, per note where the instrument can take it, else as one value the latest note sets; at relative to the note's start.

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `param` | string |  |  | A promoted parameter's name on the track. |
| `target` | `target` |  |  | A device's parameter, the channel's gain, pan or mute, or a send. |
| `points` | array of `point` | yes |  | Plain offsets, any sign; never normalized. |

## `point`

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `at` | `ticks` | yes |  |  |
| `value` | number | yes |  |  |
| `curve` | `curve` |  | `"linear"` |  |
| `curvature` | number, ≥ -1, ≤ 1 |  | `0` | Bends a linear segment to the next point (spec 6.7). |
| `spread` | number, ≥ 0 |  | `0` | A note's curves: the value is drawn anew within value ± spread each time the note plays (spec 6.7). |

## `audio_piece`

Frames of a file placed in a pattern (spec 5.5, 6.7).

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `file` | `reference` | yes |  |  |
| `sha256` | `sha256` | yes |  |  |
| `sample_rate` | integer, ≥ 1, ≤ 16777216 | yes |  |  |
| `channels` | integer, ≥ 1, ≤ 256 | yes |  |  |
| `frames` | integer, ≥ 0 | yes |  |  |
| `name` | string |  |  | The name it was imported with; default the file name. |
| `from` | integer, ≥ 0 | yes |  |  |
| `to` | integer, ≥ 1 | yes |  |  |
| `map` | array of `map_point` | yes |  | Strictly increasing in both frame and tick. |
| `bpm` | null or `bpm` | yes |  | The tempo the material plays at its own speed at; null (one point only) is unwarped. |
| `gain` | `gain` |  | `1` |  |
| `polarity` | boolean |  | `false` |  |
| `channel_mode` | string |  | `"as_recorded"` | as_recorded, swap, mono, left, right. |
| `fade_in` | null or `fade` |  | `null` |  |
| `fade_out` | null or `fade` |  | `null` |  |
| `reverse` | boolean |  | `false` |  |
| `speed` | number, ≥ 0.0625, ≤ 16 |  | `1` | How many times as fast as recorded the file plays, its pitch following (5.5): 2^(n/12) raises it n semitones. |
| `extensions` | `extensions` |  |  |  |

## `map_point`

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `frame` | integer, ≥ 0 | yes |  |  |
| `tick` | `signed_ticks` | yes |  |  |

## `fade`

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `length` | `ticks` | yes |  |  |
| `outside` | `ticks` |  | `0` | How much of the fade lies past the edge of what it fades, a piece's or a part's, heard in the file beyond the cut. |
| `shape` | string |  | `"linear"` | linear, equal_power, s_curve. |

## `chord`

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `length` | integer, ≥ 1, ≤ 1099511627776 | yes |  |  |
| `root` | `pitch_class` | yes |  |  |
| `quality` | string | yes |  | maj, min, dim, aug, maj7, min7, 7, min7b5, dim7, sus2, sus4, 6, min6, 9, maj9, min9, add9, 11, 13, 5; an unknown quality plays its notes. |
| `bass` | null or `pitch_class` |  | `null` |  |
| `symbol` | string |  |  |  |
| `notes` | array of `pitch` | yes |  | The voicing to play. |
| `velocity` | `unit_interval` |  | `0.8` |  |
| `extensions` | `extensions` |  |  |  |

## `param_event`

Exactly one of param and target (spec 6.7).

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `param` | string |  |  | A promoted parameter's name on the track. |
| `target` | `target` |  |  |  |
| `value` | number | yes |  | The plain value (spec 6.8); never normalized. |
| `curve` | `curve` |  | `"hold"` | How the value runs to the next param event of the same target in the pattern: hold (the default) or linear. |
| `extensions` | `extensions` |  |  |  |

## `target`

Exactly one of: device and param; channel (gain, pan, mute, or send with to) (spec 6.8).

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `device` | `id` |  |  |  |
| `param` | string |  |  |  |
| `channel` | string |  |  |  |
| `to` | `id` |  |  |  |

## `scene`

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `id` | `id` | yes |  |  |
| `name` | string |  | `""` |  |
| `extensions` | `extensions` |  |  |  |

## `slot`

| Key | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `scene` | `id` | yes |  |  |
| `pattern` | `id` | yes |  | A pattern of the same track. |
| `loop` | null or `loop_range` |  | `null` |  |

