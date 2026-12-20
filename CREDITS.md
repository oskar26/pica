# Credits and third-party notices

Pica is licensed under the MIT License, see [LICENSE](LICENSE).

## Fixel Display font (`assets/fonts/FixelDisplay/*.otf`)

- Upstream: Fixel Display v1.211 (AlfaBravo and MacPaw), https://macpaw.com/ , https://alfabravo.design/
- Authors: Kyrylo Tkachov, Marchela Mozhyna, Serhii Makarenko, Maria Weinstein, Zakhar Kryvoshyya
- License: SIL Open Font License, Version 1.1

```text
Copyright (c) 2023 MacPaw Inc. (Authors: Alfabravo + MacPaw)

This Font Software is licensed under the SIL Open Font License, Version 1.1.
This license is available with a FAQ at: http://scripts.sil.org/OFL
```

The font is bundled so the app and its preview screenshots render with the
same typeface on machines that do not have FinnOS fonts installed.

## FinnOS-SDK (`finn-ui` crate)

Pica depends on `finn-ui` from https://github.com/Finn-Technologies/FinnOS-SDK
at the revision pinned in `rust/apps/pica/Cargo.toml`. FinnOS is MIT licensed,
Copyright (c) 2026 The FinnOS contributors.

## finn-sdk CLI (`tools/finn-sdk`)

Copied from the FinnOS repository (`tools/finn-sdk`) to package, sign and
verify `.finnapp` archives without a FinnOS checkout. MIT licensed, Copyright
(c) 2026 The FinnOS contributors.

## FinnOS logo (`docs/assets/finnos-logo-*.svg`)

From the FinnOS repository (`assets/icons/shell`). MIT licensed, Copyright (c)
2026 The FinnOS contributors.

## VOX ICARI mark (`docs/assets/vox-icari-logo.png`, `docs/assets/vox-icari.svg`)

Wordmark and wing mark of VOX ICARI, https://vox-icari.de/ , used in the
README to name the publisher. Not covered by the MIT license of the code.

## Rust crates

`gtk`, `glib`, `gio`, `cairo`, `pango`, `serde`, `serde_json`, `ureq`,
`rustls`, `base64`, `url` and their transitive dependencies, each under its
own license as listed in `Cargo.lock` and on crates.io.
