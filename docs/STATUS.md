# Pica status

State: 2026-12-20, version 0.1.2-dev. The first Rust release (0.1.1) was
withdrawn; the 1:1 port of the Qt UI and feature set is in progress (see
PLAN.md section 0). Reference screens from the Qt app in the FinnOS VM are in
docs/reference/.

This page records what was checked for the 0.1.1 tree and what was not. It
replaces the Qt prototype notes; the old status text stays in the FinnOS
`feat/pica` branch.

## Checked here

| Check | How | Result |
| --- | --- | --- |
| Unit tests | `cargo test --offline` on the rebuild host | 55 passed, 0 failed |
| Release build | `cargo build --release --offline` | binary at `target/release/finn-pica`, prints `finn-pica 0.1.1` |
| Preview screens | `scripts/screenshots.sh` with the app running on X11 | six PNGs in `docs/screenshots`, each window 1160x720 |
| Archive | `scripts/package.sh` with the publisher key | `.finnapp` verified with `finn-sdk verify` |
| Install | `scripts/install.sh` into a temporary `XDG_DATA_HOME` | bundle, registry line and desktop file written, binary starts with `--version` |
| Uninstall | `scripts/install.sh --uninstall` | bundle, registry line and desktop file removed |

The unit tests cover:

- block parsing and lossless round trip (free HTML, nested blocks, unknown
  blocks, malformed JSON, unclosed blocks, footnotes, note ids, separators)
- editing padding: paragraph, heading, flat list, quote with citation
- image credit line and the checklist rules (required and hint fields,
  gallery handling, featured image credit)
- WordPress parsing: site URL rules, basic auth header, site info, user
  capabilities, post payload with marker slug, error mapping, terms
- draft store: atomic save and load, file mode 0600, no password field, site
  URL matching
- sync decisions: create, update, conflict, read-only, conflict copy,
  baseline update
- taxonomy text conversion and topic filter labels

## Not checked here

- A live WordPress site. The REST client was compiled and its parsing was
  unit tested, but no request went to a real WordPress install from the
  rebuild host.
- The dev VM or real FinnOS hardware. The app ran on the host desktop under
  X11. The finn-ui shell (Wayland, preferences, window controls) was verified
  in FinnOS for the system apps, not again for Pica.
- The Store install path in FinnOS. The curated entry and the download
  handling in the store controller are prepared separately and need the
  FinnOS review plus one run on the dev VM with the real archive.

## Known limits of 0.1.1

These are honest gaps, not hidden bugs:

- Block text is edited as plain text. A block whose stored inner markup has
  inline tags (`<strong>`, links, highlight) loses that markup when its text
  is changed; untouched blocks keep their markup because the raw source is
  written back. Phase 2 adds the inline formatting toolbar.
- List blocks with nested list-item child blocks are read-only. Flat legacy
  lists (`<li>` items inside the list block) are editable.
- Quote and pull quote display their paragraphs as lines; the citation lives
  in the `citation` attribute and is re-added on save.
- Draft rules for links: only `https` sites, with `http` allowed for
  loopback addresses so the local WordPress test bed works.
- The screenshot screens use fixed demo data (`preview.rs`); they never
  touch the network or the draft directory.
- The app writes drafts under `$XDG_DATA_HOME/finn/pica/drafts`. There is no
  settings file yet.
