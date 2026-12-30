# 0002. Capability-URL tokens for device-facing endpoints

- **Status**: Accepted
- **Date**: 2026-12-30
- **Deciders**: the operator, with the solution-engineer planning session
- **Supersedes**: none
- **Related issues**: #23

## Context

The new add, list, read, and delete endpoints need access control. The
stock Kobo browser cannot send Authorization headers and cannot complete a
Cloudflare Access login flow, so header-based auth and Access are impossible
on the device. The worker is already an unauthenticated outbound fetcher
(documented in `worker/README.md`); adding saved-URL state without auth
would let anyone read and fill the list, and a single shared token would
let anyone who learns the device URL submit arbitrary URLs for the worker
to fetch.

## Decision

Protect every new endpoint with a high-entropy token in the URL (a
capability URL), stored as a worker secret and compared in constant time.
Use two independent tokens: the add URL (phone, may save) and the list URL
(Kobo, may read and delete only). Never log tokens; answer failures with a
generic `403`.

## Options Considered

| Option | Pros | Cons |
| --- | --- | --- |
| Separate add and list capability tokens (chosen) | A leaked device URL cannot submit arbitrary fetches; works on the stock browser; no login flow | Tokens live in bookmarks and browser sync; URL tokens can leak via history or shared links |
| One shared token | Simpler setup | The list URL lives on the device; leaking it grants save rights and turns the worker into an open proxy |
| Cloudflare Access | Strong, centralised auth | The Kobo browser cannot complete the login flow; device-facing pages would break |
| No auth | Nothing to manage | Anyone can read and write the list; unacceptable on an already-open fetcher |

## Consequences

Device-facing endpoints become bookmarkable capability URLs, which is the
only auth model the stock browser supports. A leaked list URL grants read
and delete, not save; a leaked add URL grants save only. Tokens must be
rotatable by re-setting the secrets, which invalidates old bookmarks
(accepted operational cost). Rate limiting in front of the worker is
recommended separately and does not change this decision.
