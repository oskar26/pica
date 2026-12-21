# Pica status

State: 2026-12-21, version 0.1.2-dev. The first Rust release (0.1.1) was
withdrawn; the 1:1 port of the Qt UI and feature set is feature-complete and
verified in the FinnOS VM (see PLAN.md section 0). Reference screens from the
Qt app are in docs/reference/, current captures in docs/screenshots/.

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
| VM preview screens | `scripts/vm-test.sh` for 16 screens | all 16 render real UI, 1620x1020 crops, vision-QA checked |
| Design comparison | side-by-side against `docs/reference/*.png` | two-row tab bar (3 + 2), three-column inserter, 960x520 image dialog, 760x580 media grid, 820x360 conflict dialog, notes composer, line diff revisions, read-only banner and offline actions match the Qt layout |
| Live engine | `finn-pica --selftest-live` in VM | 17/17 PASS (discover, sign-in, posts, notes, revisions, statuses, categories, media upload, draft, submit, export) |
| Live UI | `scripts/vm-live-test.sh` via QMP typing/click | login through UI, new draft "VM Live Test" created and saved as post #6384 |
| Archive | `scripts/package.sh` (0.1.1 run) | signed archive verifies with `finn-sdk verify` |

Implemented in this port:

- shell: 1600x1000 glass window, 220 px left rail, white editor canvas with
  centred 700 px measure, 300 px right rail with two-row tabs and a required
  counter on Prüfen; translucent blurred rails over the glass background;
  Fokus mode hides both rails
- branding: blue bird/document logo with transparent background in the left
  rail, login card and app icon (pica.svg)
- left rail: site tile/name/host, blue new-article button, dark search,
  five status groups with counts, article cards with badge, account footer
- header: save dot with state and time, site/user line, status dropdown,
  Fokus, Vorschau, Exportieren, blue "Zur Prüfung einreichen"
- editor: title, byline, selection toolbar (B, I, S | Link, Markieren,
  Fußnote | … overflow with super/sub, inline code, block move/delete);
  inline HTML round trip via character formats; image block with caption,
  credit state and warning; quote with citation; locked blocks stay verbatim;
  footnotes block; three-column block inserter (Text, Medien, Gliederung und
  Quellen) with search and keyboard hint; editable nested and flat lists with indentation; word/read-time line
- right rail: two-row tab bar (3 + 2) for Beitrag, Quellen, Prüfen, Notizen,
  Versionen; Beitrag (featured image with credit state, authors with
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

## Live test in the VM (WordPress test bed)

Project location: `~/antigravity/finn-os/pica` (legacy Qt sources and the
test bed compose file moved to `legacy-qt/`).

Run with `scripts/vm-live-test.sh` against the local WordPress test bed
(`pica-testbed`, WordPress 7.1.5 on port 8088). The finnos VM uses a passt
user network, so the guest reaches the host through gateway 192.168.178.1;
the guest proxy forwards 127.0.0.1:8088 there.

Verified through the real UI (QMP keyboard/mouse events, screenshots in
`docs/screenshots/pica-live-*.png`):

- login card fills `http://127.0.0.1:8088`, `pica_admin` and the
  application password, sign-in succeeds and the app loads "Pica Test Bed"
  with the live post counts (12 drafts, 1 pending, 2 published)
- the article list shows the WordPress posts; selecting one loads its
  content through the REST API
- Ctrl+N, typing a title and Ctrl+S created draft 6377 "VM Live Test" on
  the test bed (verified with the REST API from the host)

Engine self-test inside the VM (`finn-pica --selftest-live <url> <user> <pwfile>`):
17/17 checks passed against the live test bed: discover, sign-in, list-posts
(13 posts), get-post, create-note, resolve-note, list-revisions,
list-statuses (13), list-categories (5), upload-media (id 6378),
update-media, create-draft (id 6379), find-marker, submit-review (pending),
export docx/odt/pdf. Remember to start the test bed again with
`docker compose --project-name pica-testbed up -d` in
`legacy-qt/tests/wordpress` and recreate the guest proxy to the host gateway.

Not covered by the live run yet: media upload, notes, revision restore,
PublishPress statuses/series, conflict resolution and export files opened
in Office.

## Not checked here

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

## Design scale (validated 2026-12-21)

Radii: 6 px small inner controls, 8 px inputs/chips/rows, 9 px buttons, 10 px
inner cards/panels, 12 px content cards, 16 px modals/login card, 100 px pills.
Standard button height 32 px with 12 px horizontal padding; inputs 30 px with
10 px padding; modal padding 20 px; rail content padding 16 px. `cargo test`
checks the CSS radius whitelist and rejects off-scale paddings.
