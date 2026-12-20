<p align="center">
  <img src="assets/icons/pica.svg" width="96" height="96" alt="Pica app icon">
</p>

<h1 align="center">Pica</h1>

<p align="center">A writing app for editorial teams that publish with WordPress. Native on FinnOS.</p>

<p align="center">
  <a href="https://github.com/oskar26/pica/actions/workflows/ci.yml"><img src="https://github.com/oskar26/pica/actions/workflows/ci.yml/badge.svg" alt="Build status"></a>
  <a href="https://github.com/oskar26/pica/releases"><img src="https://img.shields.io/github/v/release/oskar26/pica?label=release" alt="Latest release"></a>
  <img src="https://img.shields.io/badge/license-MIT-blue" alt="MIT license">
  <a href="https://github.com/Finn-Technologies/FinnOS"><img src="https://img.shields.io/badge/FinnOS-native%20app-0066DB" alt="FinnOS native app"></a>
</p>

![Pica editor with article list, block cards and sync badge](docs/screenshots/pica-editor.png)

## What Pica does

Pica is a desktop writing app for redactions that work with a self-hosted
WordPress site. The writer signs in with an application password, writes in
Gutenberg blocks, sets authors, categories, featured image and image credits,
and hands the article in for review. WordPress stays the only source of truth.

Version 1 never publishes. "Submit" sets the article to pending review, and a
published article opens read-only.

- Sign in with your own WordPress account over HTTPS. The application
  password stays in memory for the session and is cleared on sign-out.
- Article list with search and status filters (all, drafts, pending,
  published, local only).
- Block editor that keeps every untouched block byte for byte, including
  blocks it cannot edit.
- Details pane for excerpt, categories, tags, authors, featured image and the
  image credit line ("Foto: Name / Herkunft, Lizenz").
- Local drafts as JSON files under `~/.local/share/finn/pica/drafts` (mode
  0600, atomic writes). Autosave about 2 s after typing stops, upload about
  30 s after typing stops, Ctrl+S for both at once.
- Conflict check before every upload. If the article changed online, Pica
  stops and offers "save mine as a copy" or "load the online version".
- Checklist before submitting. Required: title, author, category, featured
  image, image credits. Hints: alt text, excerpt, sources.
- German source language, English when the system locale starts with `en` or
  with `--lang en`.

## Screenshots

All screenshots were captured inside the FinnOS virtual machine (`finnos`,
real Wayland session, wallpaper behind the window) with
`scripts/vm-test.sh <screen>`.

| Editor with toolbar | Block inserter |
| --- | --- |
| ![Editor](docs/screenshots/pica-editor.png) | ![Inserter](docs/screenshots/pica-inserter.png) |
| **Image and credit dialog** | **Media picker** |
| ![Image dialog](docs/screenshots/pica-imageblock.png) | ![Media picker](docs/screenshots/pica-imagepick.png) |
| **Post panel** | **Offline drafts overview** |
| ![Post panel](docs/screenshots/pica-details.png) | ![Offline](docs/screenshots/pica-offline.png) |
| **Online change conflict** | **Export dialog** |
| ![Conflict](docs/screenshots/pica-conflict.png) | ![Export](docs/screenshots/pica-export.png) |
| **Notes tab** | **Revisions with diff** |
| ![Notes](docs/screenshots/pica-notes.png) | ![Revisions](docs/screenshots/pica-revisions.png) |
| **Read only view** | **Login card** |
| ![Read only](docs/screenshots/pica-readonly.png) | ![Login](docs/screenshots/pica-login.png) |
| **Checklist and featured image picker** | **Status list (15 statuses)** |
| ![Checklist media](docs/screenshots/pica-checklistmedia.png) | ![Statuses](docs/screenshots/pica-statuses15.png) |

The reference screenshots of the old Qt app live in `docs/reference/`; each
new screenshot has the same preview screen name. A browsable gallery is in
`docs/gallery.html`. Live VM screenshots against the local WordPress test bed
are `docs/screenshots/pica-live-login.png`, `pica-live-main.png` and
`pica-live-saved.png`.

## Status of the rebuild

This repository is the Rust rebuild of Pica on `finn-ui` (GTK 3 and Cairo
glass windows). The earlier Qt 6 prototype lives in the FinnOS feature branch
`feat/pica`; its UI is the design target for this port, and screenshots of it
from the FinnOS VM are kept in `docs/reference/`. The first Rust cut (0.1.1)
was a provisional design and its release was withdrawn. No release is
published until the parity list in [docs/STATUS.md](docs/STATUS.md) is closed.

Works in 0.1.1:

| Area | State |
| --- | --- |
| Block core | Lossless parser and serializer for Gutenberg block markup. Untouched and locked blocks are written back byte for byte. |
| Editable blocks | Paragraph, heading H2 to H4, flat list, quote, pull quote, verse, preformatted, code, divider, spacer. Insert, reorder and delete. |
| Locked blocks | Image, gallery, table, details, embed, button, more, columns, group, cover, custom HTML, shortcodes and plugin blocks show a text preview and a lock badge; their source is never rewritten. |
| WordPress REST | Site discovery, capabilities, list and load posts, create draft, update, submit as pending, categories, tags, authors. |
| Drafts and sync | Local JSON drafts, autosave timer, upload timer, marker slug `pica-<local id>` to avoid duplicate drafts after a lost response, conflict detection via `modified_gmt`. |
| Checklist | Required and hint fields as above, configurable in the rules struct. |
| UI | Glass window 1160x720, sidebar list, block cards, details pane, conflict bar, login view, dark and light theme from FinnUI preferences. |
| Tests | Unit tests for blocks, credits, validation, WordPress parsing, draft storage and sync decisions. |

Not in 0.1.1 yet (phase 2, listed in [PLAN.md](PLAN.md)):

- Inline formatting. Each editable block is edited as plain text, so editing a
  paragraph that carried `<strong>` or a link writes back plain text. Block
  attributes stay intact.
- Media library, featured image picker and upload, image block credit editor,
  sources dialog that edits footnotes and the source list.
- Native editors for table, details, gallery, video, audio, file, media with
  text, embed, button and more.
- Revisions and the lectorate comparison, block notes, PublishPress Authors,
  Statuses and Series, and DOCX, ODT and PDF export.
- Signed aarch64 release artifacts. The source builds on ARM; releases are
  x86_64 for now.
- The curated Store entry in FinnOS is prepared as a pull request and is not
  merged yet.

## Install

### From the FinnOS Store

No release is published at the moment. The Store entry described in
[PLAN.md](PLAN.md) section 5.3 is withdrawn until the 1:1 port is done.

### By hand, from a local build

Build the archive with `scripts/package.sh` and install it with
`scripts/install.sh dist/pica-<version>-x86_64.finnapp`. The installer writes
only under `~/.local/share/finn/apps` and `~/.local/share/applications`; it
needs no root and verifies the archive against
[keys/oskar.pub.pem](keys/oskar.pub.pem) before it unpacks anything. To remove
Pica again:

```sh
scripts/install.sh --uninstall
```

## Build from source

Needs a recent stable Rust toolchain, `pkg-config` and the GTK 3 development
files (`gtk+-3.0`). On Debian or Ubuntu: `sudo apt install libgtk-3-dev
pkg-config`.

```sh
scripts/build.sh            # cargo build --release --offline
scripts/test.sh             # unit tests
scripts/vm-test.sh editor   # build, deploy into the finnos VM, capture screenshot
scripts/package.sh --unsigned   # unsigned development archive in dist/
scripts/package.sh --key <private.pem> --pubkey keys/oskar.pub.pem
```

The crate depends on `finn-ui` from
[FinnOS-SDK](https://github.com/Finn-Technologies/FinnOS-SDK) at the revision
pinned in `rust/apps/pica/Cargo.toml` (currently `2a9e4ff`, the pin from
`components.lock`). A clean clone therefore builds without a FinnOS checkout.

Run the app without installing:

```sh
./target/release/finn-pica
./target/release/finn-pica --version
./target/release/finn-pica --preview editor --screenshot /tmp/pica.png
```

## Keyboard shortcuts

| Keys | Action |
| --- | --- |
| Ctrl+N | New article |
| Ctrl+S | Save locally and upload |
| Ctrl+F | Focus search |
| Tab | Move through buttons, fields, block cards and window controls |

## Repository layout

```
Cargo.toml                  workspace, member rust/apps/pica
rust/apps/pica/src/
  blocks.rs                 lossless Gutenberg parser, serializer, inserter kinds
  article.rs                article model, image credit line, checklist
  wp.rs                     WordPress REST client over ureq
  store.rs                  local draft JSON files, site matching
  sync.rs                   upload decisions, conflict copies
  i18n.rs                   German and English messages
  theme.rs                  app CSS from FinnUI preferences
  preview.rs                demo state for --preview
  ui/                       glass window, sidebar, editor, details, login
assets/                     app icon and bundled Fixel Display font
docs/                       screenshots, status document, logos
keys/                       publisher public key
scripts/                    build, test, screenshots, package, install
tools/finn-sdk              FinnOS packaging and verification CLI (from FinnOS, MIT)
```

## Built for FinnOS

<p>
  <a href="https://github.com/Finn-Technologies/FinnOS">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="docs/assets/finnos-logo-light.svg">
      <img src="docs/assets/finnos-logo-dark.svg" width="56" height="56" alt="FinnOS logo">
    </picture>
  </a>
</p>

Pica is built for [FinnOS](https://github.com/Finn-Technologies/FinnOS), the
desktop Linux system with its own compositor, shell and Rust UI SDK. It uses
the same glass window, sidebar, card and preference components as the FinnOS
system apps. It is a third-party app: not part of the OS image, not in
`assets/apps.registry`, and not built by the FinnOS root Makefile.

Pica is made by [Oskar](https://github.com/oskar26). The app itself stays
neutral: the name and icon of the newspaper come from its own WordPress site,
and "By Oskar" appears in the info area only.

## License and credits

MIT, see [LICENSE](LICENSE). Third-party notices (Fixel Display font,
FinnOS-SDK, finn-sdk) are in [CREDITS.md](CREDITS.md). The rebuild plan and
the Store integration steps are in [PLAN.md](PLAN.md); the current verified
state is in [docs/STATUS.md](docs/STATUS.md).
