# 0001. Serve the Kobo reading list from the folio worker

- **Status**: Accepted
- **Date**: 2026-12-30
- **Deciders**: the operator, with the solution-engineer planning session
- **Supersedes**: none
- **Related issues**: #23

## Context

The objective is to push web articles to Rakuten Kobo e-ink readers (Clara
Colour, Elipsa 2E). The stock browser is old and limited, so invoking a
long URL with query parameters on the device keyboard is the core friction.
The worker already returns EPUB downloads the stock browser accepts
(`application/epub+zip`, `Content-Disposition: attachment`). Options
considered: a reading list saved on the worker; a pairing-code push like
send.djazz.se; a server-side push into official cloud channels (Dropbox
folder via the Dropbox API, or Kobo Cloud email, which needs a paid Stack
subscription and mail sent as the user); a custom on-device app (Cobalt
Rust SDK, NickelMenu command, KOReader OPDS), which Rakuten does not
support. Facts and sources: `docs/research/2/kobo-push-channels.md`.

## Decision

Add a reading list to the existing folio Cloudflare Worker: save article
URLs from a phone or computer through one bookmarked add URL, and let the
Kobo open one short bookmarked list URL that shows a plain-HTML page whose
entries download the EPUB through the existing pipeline. No device
modification.

## Options Considered

| Option | Pros | Cons |
| --- | --- | --- |
| Reading list on the worker (chosen) | Reuses the existing pipeline; no device modification; all typing moves to the phone keyboard; small change | Needs server-side state (KV) and capability tokens |
| Pairing-code push | No saved state between sessions | More moving parts (code state, expiry); 4-character codes are brute-forceable; more code than the list |
| Cloud push (Dropbox API, Kobo Cloud email) | Zero device browser use | New credentials and external dependencies; Kobo Cloud needs paid Stack and mail sent as the user |
| Custom on-device app (Cobalt, NickelMenu, KOReader) | Best long-term device integration | Unsupported by Rakuten; one-time USB install with brick risk; a separate, much larger project; deferred |

## Consequences

Typing moves off the device, which was the main friction. The worker gains
state (KV) and new public endpoints, which raises the security bar (see
0002). A custom device app remains possible later and would reuse the same
pipeline; revisit if the stock browser proves too unreliable on the target
models. Storage retention (30-day TTL, 50-entry cap) is configuration, not
part of this decision, and can change without revisiting it.
