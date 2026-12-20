# Pica status

State: 2026-12-20, version 0.1.2-dev. The first Rust release (0.1.1) was
withdrawn; the 1:1 port of the Qt UI and feature set is in progress (see
PLAN.md section 0). Reference screens from the Qt app in the FinnOS VM are in
docs/reference/.

This page records what was checked for the 0.1.1 tree and what was not. It
replaces the Qt prototype notes; the old status text stays in the FinnOS
`feat/pica` branch.

## Checked here

All visual checks happen in the running `finnos` VM through
`scripts/vm-test.sh <screen>`. The script deploys the release binary into the
guest and captures the window with `virsh screenshot`.

| Check | How | Result |
| --- | --- | --- |
| Unit tests | `cargo test --offline` | 63 passed, 0 failed |
| Release build | `cargo build --release --offline` | binary prints `finn-pica 0.1.2-dev` |
| VM preview screens | `scripts/vm-test.sh` for 16 screens | all 16 render real UI, 1620x1020 crops |
| Design comparison | editor crop against `docs/reference/editor.png` | left rail 220, right rail 300, white canvas, blue buttons, dark search, toolbar match the reference layout |
| Archive | `scripts/package.sh` (0.1.1 run) | signed archive verifies with `finn-sdk verify` |

Implemented in this port:

- shell: 1600x1000 glass window, 220 px left rail, white editor canvas with
  centred 700 px measure, 300 px right rail with five tabs and a required
  counter on Prüfen; Fokus mode hides both rails
- left rail: site tile/name/host, blue new-article button, dark search,
  five status groups with counts, article cards with badge, account footer
- header: save dot with state and time, site/user line, status dropdown,
  Fokus, Vorschau, Exportieren, blue "Zur Prüfung einreichen"
- editor: title, byline, inline formatting toolbar (B, I, S, Link,
  Markieren, Code, Fußnote) plus move/delete; inline HTML round trip via
  character formats; image block with caption, credit state and warning;
  quote with citation; locked blocks stay verbatim; footnotes block; block
  inserter dialog with search and two groups; word/read-time line
- right rail: Beitrag (featured image with credit state, authors with
  reorder/remove, categories, series, tags with add/remove, excerpt),
  Quellen (source list toggle, add/edit sources, insert footnote marker),
  Prüfen (required/hint items, check and submit), Notizen (threaded notes
  with reply and resolve over the WordPress comments API), Versionen
  (revision list, word diff, restore)
- dialogs: Bild und Nachweis, media picker with upload, link, conflict with
  side-by-side comparison plus copy/online actions, export (DOCX, ODT, PDF,
  HTML), source editor, note composer, status picker, offline overview,
  login card, read-only banner
- engine: sources/featured credit/series/ppma meta in the REST payload,
  WordPress media/revisions/notes/statuses/series endpoints, ZIP-based
  DOCX/ODT writers, minimal PDF writer, word diff, 63 unit tests

## Not checked here

- Live WordPress round trips for media upload, notes, revisions, statuses
  and series. The requests compile and the parsers are unit tested, but no
  call went to a real WordPress install in this session.
- The Store install path and the FinnOS pull request; both are on hold until
  the parity list below is closed.
- Dark theme in the VM (the CSS follows the FinnUI dark preference; only the
  light theme was screenshotted).
- Opening exported DOCX/ODT/PDF files in Office or LibreOffice.

## Known limits of the current port

These are honest gaps, not hidden bugs:

- Inline formatting covers bold, italic, strikethrough, link, highlight,
  code, superscript and subscript via tags. Lines are edited per block; a
  paragraph split by Enter inside a block is not implemented.
- The image block shows a placeholder with file name instead of loading the
  remote thumbnail.
- Table, gallery, details, video, audio, file, media-text, embed, button and
  more blocks stay locked boxes, as in the Qt reference.
- PDF export is a plain text layout without images; DOCX and ODT are text
  documents with heading/quote/code styles.
- Footnote markers are superscript numbers; WordPress core footnote markup
  (`data-fn` UUID links) is not generated yet.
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
