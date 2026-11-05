# Changelog of the spec

Each version is a folder, `spec/<version>/`, frozen once declared; after that only an
`ERRATA.md` beside it. The next version is drafted in its own folder and marked draft until it is
declared.

## 1.0 (draft, begun 2026-10-20)

The first version: the folder, the document, identity, time, the model, extensions and
versioning, robustness, conformance.

- 2026-11-05: a part's `fade_in` and `fade_out` (6.6), shaped as a piece's, a gain over its
  audio pieces whose `outside` ticks sound past the part's edge, so parts butted at a cut
  crossfade; Level 0 plays them (conformance `part-fades`).
- 2026-11-04: a folder member's `zone` (6.12): the keys and velocities of the folder's notes it
  receives, a transpose, and a choke group among the folder's members; 7.1 and 7.7 follow it.
  "Sorted by" a string is text order (4).
