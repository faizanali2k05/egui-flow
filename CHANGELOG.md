# Changelog

## 0.1.1

- Add structural graph validation with typed diagnostics for inconsistent IDs,
  duplicate ports, invalid geometry, invalid edge endpoints, and ID counters.
- Validate JSON import and export; add a configurable JSON input byte limit.
- Add deterministic topological ordering with cycle reporting, while retaining
  support for cyclic graphs.
- Preserve edges between copied nodes on paste, remap stable identifiers, and
  record paste and deletion as single undoable operations.
- Prune stale selections after graph changes and make Graph::default() use
  the same identifier allocation as Graph::new().
- Set the minimum serde_json version to 1.0.157 to address
  RUSTSEC-2026-0649, RUSTSEC-2026-0650 and RUSTSEC-2026-0659; refresh
  locked Serde versions and pin-project-lite.
- Add regression tests and check builds with persistence disabled.

## 0.1.0 - 2026-10-11

- Initial release of the data-first egui node editor model and widget.
