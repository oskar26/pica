# Pica rebuild plan

Status: 2026-12-20 (0.1.2-dev, 1:1 port in progress; see section 0). Rewrite of the Pica WordPress writing app from Qt 6 / C++ /
QML onto Rust and the FinnOS Rust UI SDK (`finn-ui`). The plan ends with how the
app reaches FinnOS: its own repository, a release pipeline, and a verified
third-party entry in the Finn Store catalogue.


## 0. Current work: 1:1 port of the Qt app UI and full feature set

Decision 2026-12-20 (after first Rust build 0.1.1): the preliminary Rust UI is
not the target. The Rust rebuild must look and behave like the Qt 6 / QML app
from the FinnOS branch `feat/pica`, and it must carry every function. The
0.1.1 release and the Store pull request were withdrawn. Public releases stay
off until the parity milestone.

Ground truth for the look: screenshots of the Qt app rendered in the FinnOS
VM are kept in `docs/reference/` (18 preview screens: editor, inserter, image
dialog, image picker, details, notes, revisions, export, conflict, offline,
login, read-only, statuses, checklist and media, nested list, flat list).
All comparisons happen in the VM, not on the host desktop; new screenshots
for the README come from the VM run of the Rust binary.

Target design (from the reference screens):

- full-bleed FinnUI window 1280x800, light and dark themes, pastel glass tint
- three columns: left rail with site header, blue "Neuer Artikel" button,
  dark search field, status list with counts (Ideen, In Arbeit, Zur Prüfung,
  Freigeben, Veröffentlicht), article cards with badges, account footer
- header: save state dot with time and site/user line, status dropdown
  (workflow statuses including PublishPress statuses), Fokus, Vorschau,
  Exportieren, primary "Zur Prüfung einreichen"
- editor: title, byline, Gutenberg blocks with the floating selection
  toolbar (bold, italic, strikethrough, link, highlight, footnote and more),
  focus outline on the active block, "+" inserter button in the margin,
  block inserter dialog with search and categories, image blocks with
  caption, alt text, credit and the Bild und Nachweis dialog, locked plugin
  boxes, footnotes block, lists including nested lists, pull quote
- right panel with tabs Beitrag, Quellen, Prüfen, Notizen, Versionen:
  featured image with credit state, authors with reorder, categories, series,
  tags, excerpt, sources, checklist, block notes, revisions with diff and
  restore, workflow statuses, export dialog (DOCX, ODT, PDF)
- separate views: login card, offline drafts overview, read-only banner for
  published, classic and Elementor posts, conflict dialog with side-by-side
  comparison and "Online-Fassung laden" / "Meine Änderungen behalten"

Feature parity list to port from `apps/pica` (Qt branch `feat/pica`):

- block core: every block the Qt core parses, preserves and edits, including
  inline formats, footnotes, credits, validation and lectorate diffs
- WordPress REST: everything in the Qt `wp_client` (auth, discovery, posts,
  revisions, media upload and update, categories, tags, authors, statuses,
  series, notes, PublishPress Authors, submit, conflict and marker handling)
- local drafts, offline/conflict sync, export to DOCX, ODT and PDF
- German source strings with the complete English catalogue

VM test loop (reuse the existing harness in
`~/antigravity/finnos-pica-qt/tests/vm` or the copy in pica-qt-legacy):

1. build the Rust binary on the host (`cargo build --release`)
2. copy it into `~/VMs/shared/pica-vm` and run `pica-vm.sh deploy` style steps
3. launch it under the real FinnOS session (Wayland, finn-comp) via
   `systemd-run --user` as user `finn`
4. capture with `virsh screenshot` + crop, compare against
   `docs/reference/<screen>.png`
5. repeat for dark and light theme and for every preview screen

Milestones:

1. shell, window, theme tokens, sidebar, header, right panel tabs
2. editor canvas: blocks, selection toolbar, focus ring, inserter dialog
3. right panel: Beitrag, Quellen, Prüfen, Notizen, Versionen, Export
4. dialogs: Bild und Nachweis, media picker, link, conflict, export
5. list/offline/login/read-only views
6. engine parity: revisions, notes, media upload, statuses/series/authors,
   export writers, lectorate diff
7. VM screenshot check for every screen, then release and Store entry again

## 1. Why the rebuild

The Qt app in FinnOS `feat/pica` (`182b6f41`) proved the product rules: lossless
Gutenberg block handling, application password sign-in, offline drafts with
conflict detection, review submit, export. It also carried the costs of the old
stack: a 240 KB controller, 43 QML files, a private copy of about 15 000 lines
of C++ engine code inside the FinnOS tree, and the Qt FinnUI toolkit that the
system apps are leaving behind.

FinnOS apps now ship as standalone Rust crates on `finn-ui` (GTK 3, Cairo glass
windows, live dark and light preferences). The 12 system apps, the shell and
Settings already work this way. Pica follows them.

## 2. What stays the same

These are product rules from the concept, not implementation details:

- WordPress is the only source of truth. The app keeps local drafts and upload
  intent; it never merges two sources.
- Untouched blocks are written back byte for byte. Blocks the app cannot edit
  (columns, group, cover, shortcodes, plugin blocks) stay locked boxes whose
  source is never rewritten.
- Version 1 does not publish. Submit sets the status to pending review.
  Published articles open read-only.
- The application password lives in memory only, until FinnOS has a keyring
  for apps. Signing out clears it.
- The UI is neutral. Name and icon of the newspaper come from its own site.
  "By Oskar" appears only in the info dialog.
- German source language with an English message table.

## 3. Architecture

One binary crate, `finn-pica`, in a workspace that matches the standalone
FinnOS app repositories (`Finn-Terminal`, `Finn-Notes`, ...). The engine is
plain modules with unit tests; GTK lives only in `ui`.

| Module | Job | Tested without GTK |
| --- | --- | --- |
| `blocks` | Lossless Gutenberg parser, serializer, block registry, text edits | yes |
| `article` | Article model, validation checklist, image credit line | yes |
| `wp` | WordPress REST client over HTTPS with application passwords | request and response parsing |
| `store` | Local draft JSON files, atomic writes, per-site draft binding | yes |
| `sync` | Upload decisions, conflict detection, idempotent create marker | yes |
| `theme` | App CSS from `finn_ui::preferences` dark, light and accent tokens | n/a |
| `ui` | Glass window, sidebar list, block editor, details pane, login, dialogs | headless preview run |
| `preview` | Deterministic demo state for `--preview` screenshots and docs | yes |

Dependencies: `gtk` 0.18, `finn-ui` (FinnOS-SDK), `serde`, `serde_json`,
`ureq` with rustls, `base64`, `url`. The FinnOS-SDK revision is pinned in
`Cargo.toml` the same way the other standalone app repos pin it; the current
pin is `2a9e4ff87b98748e522dbe8480180e9daff70399` from `components.lock`.

### 3.1 Block core

The parser is a port of `feat/pica`'s `core/block_parser.cpp`: every block keeps
its exact source substring (`raw`), attributes as a JSON object, inner HTML and
child blocks, plus a synthetic `#free` entry for HTML between blocks. Delimiter
errors keep the affected text as free or locked material, so a malformed post is
never shortened.

Serialization follows the Qt core:

- a block that was not edited (or is locked) emits `raw` unchanged;
- an edited supported block is rebuilt with the same markup rules as
  `core/block_serializer.cpp` for paragraph, heading, list, list-item, quote,
  pullquote, verse, preformatted, code, separator and spacer;
- attributes are written compact, with the `core/` prefix dropped again, as
  Gutenberg writes them.

Editable text formats in this rebuild: paragraph, heading (H2 to H4), list and
list-item, quote, pullquote, verse, preformatted, code, separator, spacer.
Everything else stays locked, which is the same boundary the concept draws.

### 3.2 WordPress client

`ureq` with rustls. Basic auth with `user:application-password` per request, no
cookie jar. `http://` is accepted only for loopback addresses (local test bed).

Endpoints used in this rebuild: `GET /wp-json/` (discovery: name, url, icon,
application password support), `GET /wp/v2/users/me?context=edit` (capabilities),
`GET /wp/v2/posts` and `/posts/<id>` with `context=edit`, `POST /wp/v2/posts`
(create draft with marker slug `pica-<local-id>`), `PATCH /wp/v2/posts/<id>`,
`GET /wp/v2/categories`, `GET /wp/v2/tags`, `GET /wp/v2/users`. Media upload,
revisions, notes and PublishPress endpoints move to phase 2.

### 3.3 Drafts and sync

Draft records match the Qt fields (local id, remote id, site url, title,
excerpt, content, categories, tags, authors, featured media, status,
`last_remote_modified` baseline, pending flag, conflict copy flag). Files are
written atomically (temp file, rename) under
`$XDG_DATA_HOME/finn/pica/drafts` with mode 0600. No credentials in the file.

Upload rules from the concept: local save about 2 s after typing stops, upload
about 30 s after typing stops, on Ctrl+S and on submit. Before uploading, the
client compares the remote `modified_gmt` with the stored baseline. If the
remote changed, the app stops and offers "save mine as a copy" or "load the
online version". A create whose response was lost is recovered by looking up
the marker slug before retrying.

### 3.4 UI (finn-ui glass, v6 "Clarity layers")

One `GlassWindow` (1160x720, radius 18, tint 0.76) with:

- left `GlassSidebar` (280 px): site header with icon and name, search field,
  status filters (Drafts, Pending, Published), article list with title, status
  badge and pending marker, new article button;
- main column: header with document title, sync badge, actions (Preview,
  Check, Save, Submit for review) and `WindowControlsPill`; title entry; block
  list where each block is a glass card with block type label, editor,
  move and delete buttons; locked blocks show a lock and their source;
  block inserter menu; inline conflict bar;
- right details pane (280 px, toggleable): excerpt, categories, tags, authors,
  featured media id, and the checklist with required and advisory items;
- status bar: local save state, upload state, account, language;
- login view replaces the editor while signed out: site URL, username,
  application password, sign-in button, site preview.

Keyboard: Ctrl+N new article, Ctrl+S save and upload, Ctrl+F list search,
Ctrl+P preview, Esc closes dialogs. Every interactive control is a GTK button
or entry, reachable with Tab.

Info dialog shows version, license and "By Oskar".

## 4. Phases

Phase 1, this rebuild:

- Rust workspace, crate, theme, glass UI as above
- block core, article validation, WordPress client (auth, list, load, save,
  submit, terms, authors), draft store, sync decisions
- login, article list, block editor with the editable block set, details and
  checklist, conflict bar, offline badge
- unit tests for blocks, credits, validation, wp parsing, store, sync
- `--preview <screen> --screenshot <path>` for README images and CI checks
- CI, release workflow, .finnapp archive, installer script, README

Phase 2, parity with the Qt app:

- native editors for image (alt, caption, credit), table, details, gallery,
  video, audio, file, media-text, embed, button, more
- media picker and featured image upload, media library
- sources dialog driving footnotes and the sources list
- revisions and lectorate diff
- DOCX, ODT and PDF export
- block notes and PublishPress Authors, Statuses, Series
- English catalogue completeness pass

Phase 3, delivery:

- verified third-party entry in the Finn Store (see section 5)
- signed release pipeline proven on two tags

## 5. Integration into FinnOS

### 5.1 Repository

`github.com/oskar26/pica`, layout like `Finn-Terminal`:

```
Cargo.toml                     workspace, members ["rust/apps/pica"]
rust/apps/pica/                crate, modules, tests
assets/fonts/FixelDisplay/     OFL font used by the UI
assets/icons/pica.svg          app icon
finn-app.json                  finnapp-v1 manifest
scripts/                       build, test, package, install
.github/workflows/             ci.yml, release.yml
```

The crate depends on FinnOS-SDK by git revision, so a clean clone builds
without a FinnOS checkout. Updating the pin is a single line plus
`cargo update`.

### 5.2 CI and releases

`ci.yml` on push and pull request: Ubuntu runner, GTK 3 dev packages and Rust,
`cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`, release build,
offscreen preview screenshot as an artifact.

`release.yml` on `v*` tags: build release binary, package
`pica-<version>-x86_64.finnapp` (finnapp-v1 archive: `bin/finn-pica`,
`share/icons/pica.svg`, `share/finn/apps/pica/LICENSE`, manifest) with the
`finn-sdk` CLI, sign the manifest with the repository Ed25519 key stored as a
GitHub secret, verify with the public key committed at `keys/oskar.pub.pem`,
and publish a GitHub release with:

- `pica-<version>-x86_64.finnapp`
- `pica-<version>-x86_64.finnapp.sha256`
- `pica-<version>-x86_64.tar.gz` (plain binary plus icon and README)
- `oskar.pub.pem` and `SHA256SUMS`

The same archive installs by hand (scripts/install.sh, no root, writes only
under `~/.local/share/finn/apps` and `~/.local/share/applications`) and by the
Store.

### 5.3 Verified third-party entry in the Store

The Qt and Rust FinnOS stacks both install native apps as finnapp-v1 archives.
The payload format is independent of the toolkit: a Rust binary that links GTK
3 (present in the FinnOS base image) needs no bundled runtime. So the release
archive above is the Store artifact.

Changes in FinnOS (`apps/store`, a PR to `Finn-Technologies/FinnOS`; the apps
scope belongs to Abhi, so it goes through the coordination board and review):

1. `curated_catalog.cpp`: a third-party section with the Pica entry. `developer`
   and `verified_source` are "Oskar", `verified = true`, `curated = true`,
   ecosystem Native, category Productivity, `download_url` and `sha256` pinned
   to the exact release archive, measured `size_label`, `accent_hex` from the
   publisher palette (`#7546d7`), permissions Wayland and Network.
2. `assets/icons/apps/pica.svg`: the icon ships in the OS so the catalogue row
   renders before any download.
3. `store_controller.cpp`: for a native curated item with `download_url`, the
   Install button downloads the archive (existing `downloadFileFast`), checks
   the pinned SHA-256, verifies the Ed25519 signature against the publisher key
   pinned in the Store source, unpacks the finnapp-v1 archive to a temporary
   directory, builds the legacy user bundle (`manifest.conf`, binary, icon) and
   calls the existing `install_finnapp`. Uninstall already goes through
   `finn-session` and removes the same bundle. Store reload shows it as
   installed.
4. `tests/unit/test_store.cpp`: checks the catalogue entry, the archive
   unpack and the bundle staging against the real release archive and a fixture.

The Store claims "Verified" only for what it can check: the archive hash in the
catalogue (shipped inside the signed OS image) and the publisher signature from
the key pinned in the same source. Updating Pica means a new FinnOS commit with
the new hash and URL, which is the review gate a verified entry should have.

### 5.4 What stays with FinnOS

Pica is not added to `assets/apps.registry`, not built by the root Makefile
and not part of the ISO payload. It reaches users as a Store catalogue entry
and a personal repository, which is what "third party" means here.

## 6. Risks and open points

- Feature parity: phase 1 lacks export, revisions, notes, media library and the
  rich block editors. The README and the Store description say so.
- The Ed25519 key that signs releases belongs to Oskar and lives only in
  GitHub secrets and an offline copy; loss of the key means a new key and a
  new Store pin.
- The Store download path is new code in the store controller. It is unit
  tested headless and must be checked once on the dev VM with the real archive.
- Name check for "Pica" (DPMA, EUIPO, USPTO, domains) is still open from the
  concept. The repo name and app id stay `pica` until that check is done.
- aarch64 builds are not in the release workflow. The source builds on ARM
  (the Qt app was tested there); publishing an ARM artifact is a phase 3 item.
