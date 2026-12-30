# 0003. Render the EPUB on tap rather than pre-rendering at save time

- **Status**: Accepted
- **Date**: 2026-12-30
- **Deciders**: the operator, with the solution-engineer planning session
- **Supersedes**: none
- **Related issues**: #23

## Context

Once an article URL is saved, the EPUB can be produced either when the
entry is saved (pre-render, store the bytes in KV or R2, tap downloads
instantly) or when the entry is tapped on the Kobo (render on demand
through the existing pipeline). Pre-rendering is faster on the slow e-ink
browser but adds byte storage, size limits, and stale content when the
article changes. Rendering on tap reuses the exact code path of the
existing `sourceUrl` endpoint and stores only URLs and titles.

## Decision

Render on tap. The read endpoint runs the existing folio pipeline when the
entry is tapped and returns the EPUB; no EPUB bytes are stored.

## Options Considered

| Option | Pros | Cons |
| --- | --- | --- |
| Render on tap (chosen) | Smallest change; no byte storage; never stale; reuses the existing pipeline unchanged | The old Kobo browser waits a few seconds per download; worker CPU time limits apply per render |
| Pre-render at save time | Instant download on e-ink; save-time failures surface on the phone | Byte storage in KV or R2 with size caps; stored copies go stale; roughly doubles the storage and failure-handling code |

## Consequences

The e-ink user waits a few seconds per download, which the operator
accepted. Worker CPU time limits on very large articles remain a risk and
are verified in the on-device acceptance pass. Revisit this decision if
the wait proves unacceptable on the target models; pre-rendering at save
time is the designated alternative and needs no change to the list or token
model (0001, 0002).
