# Changelog of the spec

Each version is a folder, `spec/<version>/`, frozen once declared; after that only an
`ERRATA.md` beside it. The next version is drafted in its own folder and marked draft until it is
declared.

## 1.0 (draft, begun 2026-10-20)

The first version: the folder, the document, identity, time, the model, extensions and
versioning, robustness, conformance.

- 2026-12-17: an audio piece's `speed` (5.5, 6.7): its file played that many times as fast as
  recorded, its pitch following, a record played fast or a sampler's tune, the piece kept in its
  place and length in ticks, the stretch making up the rest (newDAWn's owner: "we will need that
  in newdawn anyways"). A Level 0 reader may play it at its own pitch, saying so.
- 2026-12-11: a note's `modulations` (6.7) reach any parameter of its track, the channel's and
  the sends included: per note where the instrument can take it, otherwise as one value the
  latest note sets, held through its release; a note with `audio` may carry them. A curve's
  points gain `curvature`, a bend of a `linear` segment (the master's points too), and `spread`,
  a value drawn anew each time the note plays (newDAWn's owner, 2026-12-11; conformance
  `note-modulations` extended).
- 2026-12-10: a note's `modulations` (6.7): per-note parameter modulation, each entry a promoted
  name or a device's parameter and a curve of plain offsets for that note alone, at most one a
  parameter as it resolves; a parameter it can't reach modulates nothing (newDAWn's owner: "Every
  note really should have its own modulation"; conformance `note-modulations`). A note's `volume`
  expression is a linear gain, 1 as played.

- 2026-11-24: automation lives in patterns (6.8; newDAWn's owner: "should automations not be
  pattern based too? Then they can follow the patterns"): a `param` event (6.7) carries a
  `target` (a device's parameter, the channel's gain, pan or mute, a send) or a promoted name,
  and a `curve`, hold or linear; a part sets a target from its first event of it to its end, the
  target's own value elsewhere, and two parts of one track MUST NOT set one target at once; a
  pattern's `automation` (6.5) marks one of `param` events alone; the master's `automation`
  (6.3), its gain over the song; a render's fingerprint counts a `param` event by its target
  (7.7). The track's automation lanes, their `aut` prefix and their rules are gone (conformance
  `automation` rewritten).
- 2026-11-24: a plugin's document (7.9), ARA's archive kept for the whole project: the
  document's `plugin_documents`, each entry its factory, its plugins, its archive id and its
  sidecar of the new state kind `ara` (7.4); what a document covers, the persistent ids a host
  gives its sources and modifications, an archive a host cannot restore kept and written back
  unchanged; a render of a covered track holding what the plugin played, its fingerprint the
  archive and the covering device (7.7) (newDAWn's ARA hosting, the owner, 2026-11-23: "Add it
  to tutti").
- 2026-11-05: a part's `fade_in` and `fade_out` (6.6), shaped as a piece's, a gain over its
  audio pieces whose `outside` ticks sound past the part's edge, so parts butted at a cut
  crossfade; Level 0 plays them (conformance `part-fades`).
- 2026-11-04: a folder member's `zone` (6.12): the keys and velocities of the folder's notes it
  receives, a transpose, and a choke group among the folder's members; 7.1 and 7.7 follow it.
  "Sorted by" a string is text order (4).
