# Third-party bill of materials

Direct dependencies from the root and Worker `Cargo.toml` / `Cargo.lock` files, plus the GitHub Actions used by the workflows and security-relevant transitive crates. OSV.dev was queried for all 409 unique locked crate versions on 2026-12-30. Only `bincode`, `chrono`, and `ttf-parser` returned advisories, all for unmaintained status. `ttf-parser` 0.25.1 is [RUSTSEC-2026-0192](https://rustsec.org/advisories/RUSTSEC-2026-0192); Andreas accepted it on 2026-11-02 because it comes in through `ab_glyph`, there is no CVE, and there is no maintained drop-in. `bincode` 1.3.3 is [RUSTSEC-2025-0141](https://rustsec.org/advisories/RUSTSEC-2025-0141); Andreas accepted it on 2026-11-05 because printpdf's `html` feature requires it through `azul-layout` → `hyphenation` 0.8.4, which is the latest release. `chrono` 0.4.45 is [RUSTSEC-2026-0543](https://rustsec.org/advisories/RUSTSEC-2026-0543) and comes in through `worker` 0.6.7; revisit it when the Worker dependency drops Chrono. Revisit all three when maintained replacements exist. No other advisory was reported. No CVE was found for the action refs below.

| Name | Version | License | Critical update | CVEs |
| --- | --- | --- | --- | --- |
| ab_glyph | 0.2.32 | Apache-2.0 | | none found |
| ab_glyph_rasterizer | 0.1.10 | Apache-2.0 | | none found |
| actions/checkout | v7 (v7.0.1, `3d3c42e5aac5ba805825da76410c181273ba90b1`) | MIT | | none found |
| allsorts-azul | 0.17.2 | MIT OR Apache-2.0 | | none found |
| ammonia | 4.2.7 | MIT OR Apache-2.0 | | none found |
| azul-core | 0.0.16 | MIT | | none found |
| azul-css | 0.0.16 | MIT | | none found |
| azul-layout | 0.0.16 | MIT | | none found |
| azul-simplecss | 0.2.3 | MPL-2.0 | weak copyleft; pulled by azul-css; accepted 2026-11-05 | none found |
| base64 | 0.22.1 (worker lock) | MIT OR Apache-2.0 | | none found |
| bincode | 1.3.3 | MIT | RUSTSEC-2025-0141 (unmaintained; accepted 2026-11-05, revisit when printpdf/hyphenation drops it) | none found |
| chrono | 0.4.45 (worker lock) | MIT OR Apache-2.0 | RUSTSEC-2026-0543 (unmaintained; revisit when worker drops it) | none found |
| clap | 4.6.7 | MIT OR Apache-2.0 | | none found |
| constant_time_eq | 0.6.2 | CC0-1.0 OR MIT-0 OR Apache-2.0 | | none found |
| ctrlc | 3.5.2 | MIT/Apache-2.0 | | none found |
| dom_query | 0.27.0 | MIT | | none found |
| dom_smoothie | 0.18.2 | MIT | | none found |
| dtolnay/rust-toolchain | stable | MIT | | none found |
| encoding_rs | 0.8.42 (root lock; 0.8.44 in worker lock) | (Apache-2.0 OR MIT) AND BSD-3-Clause | | none found |
| futures-util | 0.3.34 | MIT OR Apache-2.0 | | none found |
| getrandom | 0.4.3 | MIT OR Apache-2.0 | | none found |
| hyphenation | 0.8.4 | Apache-2.0 OR MIT | | none found |
| IBM Plex Serif | 2.0.0 (font 3.006) | OFL-1.1, Reserved Font Name "Plex" | | not checked |
| image | 0.25.10 | MIT OR Apache-2.0 | | none found |
| image-webp | 0.2.4 | MIT OR Apache-2.0 | | none found |
| js-sys | 0.3.106 (root lock; 0.3.107 in worker lock) | MIT OR Apache-2.0 | | none found |
| lopdf | 0.44.0 | MIT | | none found |
| owned_ttf_parser | 0.25.1 | Apache-2.0 | | none found |
| printpdf | 0.12.8 | MIT | | none found |
| quinn-proto | 0.11.19 | MIT OR Apache-2.0 | | none found |
| quinn-udp | 0.5.16 | MIT OR Apache-2.0 | | none found |
| rbook | 0.7.12 | Apache-2.0 | | none found |
| reqwest | 0.13.5 | MIT OR Apache-2.0 | | none found |
| rust-fontconfig | 5.0.2 | MIT | | none found |
| rustls | 0.23.46 | Apache-2.0 OR ISC OR MIT | | none found |
| rustls-webpki | 0.103.16 | ISC | | none found |
| serde | 1.0.229 | MIT OR Apache-2.0 | | none found |
| serde_json | 1.0.157 | MIT OR Apache-2.0 | | none found |
| thiserror | 2.0.21 | MIT OR Apache-2.0 | | none found |
| tokio | 1.53.3 (root lock; 1.54.1 in worker lock) | MIT | | none found |
| ttf-parser | 0.25.1 | MIT OR Apache-2.0 | RUSTSEC-2026-0192 (unmaintained; accepted 2026-11-02, revisit on replacement) | none found |
| unicode-linebreak | 0.1.5 | Apache-2.0 | | none found |
| unicode-normalization | 0.1.25 (root lock; 0.1.26 in worker lock) | MIT OR Apache-2.0 | | none found |
| url | 2.5.9 | MIT OR Apache-2.0 | | none found |
| wasm-bindgen | 0.2.129 (root lock; 0.2.130 in worker lock) | MIT OR Apache-2.0 | | none found |
| wasm-bindgen-futures | 0.4.79 (root lock; 0.4.80 in worker lock) | MIT OR Apache-2.0 | | none found |
| webpki-root-certs | 1.0.11 | CDLA-Permissive-2.0 | | none found |
| worker | 0.6.7 (worker lock; 0.8.x on crates.io) | Apache-2.0 | revisit 0.8.x; current worker pulls unmaintained chrono | none found |
| xmlparser | 0.13.6 | MIT OR Apache-2.0 | | none found |
| zip | 9.7.3 | MIT | | none found |

Rows for `printpdf` and the crates it pulls in (`allsorts-azul`, `azul-core`, `azul-css`, `azul-layout`, `azul-simplecss`, `hyphenation`, `lopdf`, `rust-fontconfig`) are the direct dependency plus the layout, font, and PDF crates. `xmlparser` is a dev-dependency. `tokio` is the native async runtime. The Worker crate has its own `worker/Cargo.lock`; its direct stack (`worker`, `wasm-bindgen`, `wasm-bindgen-futures`, `js-sys`, `base64`, `serde`, `serde_json`) is listed with worker-lock versions. Smaller transitive crates stay in the lock files.

`zip` 9.7.3 is the newest release compatible with the repository's Rust 1.88 MSRV; `zip` 9.10.1 requires Rust 1.89. Both lockfiles use `rbook` 0.7.12 and `zip` 9.7.3.

`azul-simplecss` 0.2.3 is MPL-2.0. `printpdf` reaches it through `azul-layout` → `azul-css`. MPL-2.0 is weak copyleft on that file, not MIT/Apache/BSD. Andreas accepted it on 2026-11-05: it is used unmodified from crates.io. `r-efi` 6.0.0 is MIT OR Apache-2.0 OR LGPL-2.1-or-later (the LGPL term is optional). `cssparser` and `selectors` (MPL-2.0) were already in the tree through `dom_query`.

IBM Plex Serif is the unmodified upstream files `IBMPlexSerif-Regular.ttf` (217332 bytes), `IBMPlexSerif-Italic.ttf` (227404 bytes), and `IBMPlexSerif-Bold.ttf` (220924 bytes). The implementation plan estimated about 161 KB for Bold; the 2.0.0 files are larger, and they were not subset or renamed.
