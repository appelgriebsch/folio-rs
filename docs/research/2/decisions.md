# Decisions — Kobo delivery (research round 2)

Date: 2026-12-30

Settled in grilling on 2026-12-30. Facts they rely on are in
`kobo-push-channels.md`. The implementation plan is in
`implementation-plan.md`. Vocabulary: root `GLOSSARY.md`.

## Target devices

**Chosen:** Kobo Clara Colour and Kobo Elipsa 2E, stock firmware, no device
modification.

**Why:** Both models have the stock beta browser with reported working EPUB
downloads, firmware well above the 4.18 Dropbox threshold, and both appear in
Cobalt's tested matrix should a device app ever become a separate project.

## Delivery approach

**Chosen:** A **reading list** on the existing Cloudflare Worker. Two new
capability endpoints plus a render-on-tap endpoint; the existing
`sourceUrl` endpoint stays unchanged.

**Why:** It reuses the existing pipeline, needs no device modification, and
moves all typing to the phone keyboard. The worker already answers with the
MIME type and `Content-Disposition` the stock browser accepts.

**Rejected:** Pairing-code push (the send.djazz.se pattern) — more state and
a brute-forceable code surface than a saved list. Cloud push (Dropbox API or
Kobo Cloud email) — new credentials and external dependencies, and Kobo Cloud
requires a paid Stack subscription plus sending mail as the user. Device
modification (Cobalt app, NickelMenu, KOReader OPDS) — unsupported by
Rakuten, separate project scope, deferred.

## Authentication

**Chosen:** Separate **capability URL** tokens for the **add URL** (phone,
may save) and the **list URL** (Kobo, may read and delete only). Tokens are
worker secrets, compared in constant time, never logged.

**Why:** The stock Kobo browser cannot send Authorization headers, so
header-based auth is impossible on the device. Separate tokens mean a leaked
list URL cannot be abused to make the worker fetch arbitrary URLs.

**Rejected:** Cloudflare Access — the Kobo browser cannot complete the login
flow. One shared token — a leaked list URL would grant save rights. No auth —
the worker is already an open fetcher; saved state without auth is readable
and writable by anyone.

## Storage and retention

**Chosen:** One Cloudflare KV binding. Each entry holds the source URL, an
optional display title, and the save time; entries expire after 30 days
(TTL), the list caps at 50 entries, and each row on the list page carries a
delete link.

**Why:** KV is the platform's standard key-value store and needs no new
dependency. A TTL gives automatic cleanup; the cap bounds the page size on a
slow e-ink browser.

**Rejected:** Keep-until-deleted — no cleanup path. No persistence — puts
the typing burden back on the e-ink keyboard.

## Render timing

**Chosen:** Render on tap. The read endpoint runs the existing folio pipeline
when the entry is tapped and returns the EPUB; no EPUB bytes are stored.

**Why:** Smallest change, no byte storage, no stale content. The trade-off
(a few seconds of waiting in the old browser) is accepted.

**Rejected:** Pre-render at save time into KV or R2 — faster on e-ink but
adds byte storage, size limits, and stale-content questions.

## Scope

**Chosen:** The list offers EPUB only. A `kepub` flag changes the download
file name to `.kepub.epub` so Kobo uses its faster WebKit rendering path and
tracks reading statistics. Kobo-specific metadata markup is out of scope. A
custom on-device app is deferred to a separate decision.

**Why:** PDF does not reflow on e-ink, so it has no place on the device list.
The KEPUB file-name convention is a small, documented change with a real
reading-experience payoff (kobolabs/epub-spec).

**Rejected:** Including the custom app in this plan — much larger scope,
AGPL-licensed platform, device support matrix. Keeping PDF on the list —
no reflow on e-ink.
