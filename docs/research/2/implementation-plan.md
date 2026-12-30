# Kobo reading list — implementation plan

Date: 2026-12-30

Decisions: `decisions.md`. Facts: `kobo-push-channels.md`. Vocabulary: root
`GLOSSARY.md` (terms used verbatim below).

## Summary

Add a **reading list** to the existing folio Cloudflare Worker. The user
saves article URLs from a phone or computer through the **add URL**; the Kobo
opens the **list URL** (one short bookmarked address) and shows a plain-HTML
page of saved articles; tapping an entry renders the EPUB on demand through
the existing pipeline and the stock browser downloads it into the library. A
`kepub` flag names the download `.kepub.epub` so Kobo uses its faster WebKit
rendering path. No device modification. Target devices: Kobo Clara Colour and
Kobo Elipsa 2E, stock firmware.

## Experts consulted

Consultation ran in-process (this session has no subagent runtime); each
domain lens was applied from its definition file, first pass and focused
second pass.

- **Rust** — table domain file. Routes fit the existing workers-rs `Router`;
  KV through the worker crate's binding support; typed config at startup;
  constant-time token compare; unit tests in the crate.
- **CI/CD** — table domain file. KV namespace provisioning, secrets through
  `wrangler secret`, pinned wrangler, rollback via prior deployment.
- **Security** — table domain file. Capability tokens, SSRF validation
  reuse, HTML escaping, CSP, rate-limit recommendation. Findings folded into
  the Security notes section.
- **Web frontend** — table domain file. Semantic HTML, platform form
  submission, no JavaScript requirement, old-WebKit compatibility, escaping.
- **UI/UX** — `ui-ux-expert` skill, Step 4b review. See Review notes.

No repo-defined experts (no root `AGENTS.md`). No unmatched technologies.

## Components and milestones

### M1 — Config, KV binding, tokens

- `worker/wrangler.toml`: KV binding `LIST` (namespace id from
  `wrangler kv namespace create LIST`).
- Secrets `ADD_TOKEN` and `LIST_TOKEN`: 32 random bytes each, base64url,
  set with `wrangler secret put`. Never in the repo, never logged.
- Worker loads both secrets into typed config at startup and rejects
  requests before accepting work when either is missing.
- Constant-time token comparison helper, with unit tests (equal, unequal,
  different length).

### M2 — Add URL (phone or computer)

- `GET /add?token=<add token>` returns a minimal HTML form: `sourceUrl`
  field, optional `title` field, hidden token field. No JavaScript.
- `POST /add` (form-encoded `token`, `sourceUrl`, `title`):
  - Token check (constant-time); failure answers `403` with a generic page.
  - URL validated with `folio_rs::service::require_public_http_url`; the
    same validation the existing endpoint uses. Failure answers `400`.
  - Stores a **reading list** entry in KV: random key, JSON value
    `{"url", "title", "savedAt"}`, 30-day TTL. When `title` is empty, the
    display title derives from the URL (host + path); no extra fetch at save
    time.
  - Cap of 50 entries: beyond the cap, the oldest entry is evicted.
  - Dedupe on save: saving a URL that is already on the **reading list**
    replaces the existing entry (new title, new save time, moves to newest)
    instead of adding a duplicate row.
  - Answers a small confirmation page naming the saved title, with a link
    back to the form ("Save another").

### M3 — List URL (Kobo)

- `GET /list?token=<list token>` returns one plain-HTML page: entries newest
  first, as a semantic `<ul>` of links; each row shows the escaped display
  title as a full-width, underlined link to the read URL (link text is the
  title, meaningful out of context), the host in small text, and a delete
  link whose accessible name names the entry ("Delete <title>"). Long titles
  wrap; they are never truncated. Empty state: a short "No saved articles"
  page. No JavaScript; minimal inline CSS that old WebKit parses (single
  column, block layout, no grid, no flex-gap, no custom properties);
  high-contrast black on white, no gray text; tap targets at least 44px;
  no images, so page weight stays tiny and e-ink refreshes stay rare.
- `GET /delete?token=<list token>&id=<key>` deletes the entry and answers
  `303` back to the list. Trade-off recorded: delete is a GET link because
  authority comes from the token in the URL, not from cookies, so there is
  no ambient authority to ride (no CSRF surface); a crawler without the
  token gets `403`.

### M4 — Read endpoint (Kobo)

- `GET /read?token=<list token>&id=<key>&kepub=0|1`:
  - Token check; missing or expired entry answers `410` with an HTML page
    ("This entry has expired. Save it again from your phone.").
  - Re-validates the stored URL with `require_public_http_url` (defense in
    depth, cheap).
  - Runs the existing folio pipeline (the same code path as the current `/`
    handler), EPUB only, and returns `Content-Type: application/epub+zip`
    with `Content-Disposition: attachment; filename="<slug>.epub"`, or
    `"<slug>.kepub.epub"` when `kepub=1`.
- The existing `GET /` `sourceUrl` endpoint stays unchanged.

### M5 — Docs and runbook

- `worker/README.md`: the new endpoints, the token model, KV provisioning,
  secrets, bookmark setup (phone bookmark for the **add URL**, Kobo
  favourites for the **list URL**), 30-day retention, the 50-entry cap.
- Root `README.md`: one short section pointing at the worker docs.
- Runbook: provision KV, set both secrets, deploy, verify `/health`,
  bookmark both URLs. Rollback: redeploy the prior version; **reading list**
  data stays in KV untouched.

## Data flows

1. Save: phone → `GET /add` (form) → `POST /add` → validate → KV put
   (30-day TTL).
2. List: Kobo → `GET /list?token=…` → KV list → HTML page.
3. Download: Kobo → `GET /read?token=…&id=…` → KV get → validate → folio
   pipeline → EPUB bytes → stock browser download → book appears in the
   library.
4. Delete: Kobo → `GET /delete?token=…&id=…` → KV delete → `303` → list.

## Interfaces

- KV value JSON: `{"url": "<absolute http(s) URL>", "title": "<display
  title>", "savedAt": "<RFC 3339>"}`.
- All browser-facing answers are small HTML pages with proper status codes
  (`400`, `403`, `404`, `410`, `502`); the Kobo browser renders HTML, not
  JSON. Every error page names the problem in plain language and carries a
  "Back to list" link, so the next state grows out of the control the user
  just used. A `502` on read says the article could not be fetched and
  suggests saving it again.
- Query parameters exactly as named in M2–M4.

## Test strategy

- Unit tests in the worker crate: constant-time compare, display-title
  derivation, HTML escaping, kepub file-name selection, entry JSON
  round-trip.
- Handler tests behind a KV trait boundary: add (bad token, non-public URL,
  cap eviction), list (empty state, newest-first order, a title containing
  `<script>` is escaped), read (expired entry, `kepub=1` file name), delete.
- CI: the existing `cargo test --locked` job also runs the worker crate
  tests.
- On-device acceptance: save from the phone, open the **list URL** on the
  Clara Colour and the Elipsa 2E, download one entry, confirm the book
  appears in the library; confirm the **KEPUB** variant tracks reading
  statistics.

## Security notes

- Tokens are secrets, compared in constant time, never logged; failures
  answer a generic `403`.
- SSRF: save and read both validate with `require_public_http_url`;
  redirect and image targets remain constrained by Cloudflare's fetch path
  (the existing `ponytail:` note in `worker/README.md` stands).
- HTML: every interpolated value is escaped. CSP on all new pages:
  `default-src 'none'; script-src 'none'; style-src 'unsafe-inline';
  form-action 'self'; base-uri 'none'`. The inline style block is kept for
  old-WebKit compatibility; there is no script anywhere.
- Rate limiting: recommend a Cloudflare rate-limiting rule on `/add`,
  `/read`, and `/delete` (dashboard change, documented in the runbook).
- The new tokens do not widen the existing unauthenticated `/` fetch
  endpoint; that endpoint's exposure is unchanged and already documented.

## Risks

- Stock-browser download behaviour varies by model and firmware; accepted
  for the two named models, verified on-device before rollout.
- Render-on-tap makes the e-ink browser wait a few seconds per download;
  accepted in `decisions.md`.
- KV list reads can be eventually consistent; a just-saved entry may take a
  moment to appear. Noted in the docs.
- **Capability URL**s live in bookmarks and browser sync; a leaked **list
  URL** grants read and delete only, not save. Noted in the docs.

## Rollout

1. Provision the KV namespace and both secrets; deploy.
2. Verify `/health`, then the **add URL** from the phone.
3. On-device acceptance pass on both models (M5 test strategy).
4. Rollback path: redeploy the prior worker version; KV data is untouched.

## Review notes

### Step 4a — domain-expert review (Consultant, in-process)

Applied the rust, ci-cd, security, and web-frontend lenses to this plan,
first pass and focused second pass. Changes made because of the review:

- Second pass (security): the first draft had one shared token; split into
  separate **add URL** and **list URL** tokens so a leaked device URL cannot
  submit arbitrary fetches. (Also settled in grilling.)
- Second pass (security): added re-validation of the stored URL on read
  (defense in depth) and the generic `403` wording.
- Second pass (rust): config load at startup rejects missing secrets before
  accepting work, instead of failing per request.
- Second pass (ci-cd): rollback path named (prior deployment, KV
  untouched); secrets through `wrangler secret`, never in the repo.
- Second pass (web-frontend): CSP added; delete-as-GET trade-off recorded
  explicitly instead of left implicit.
- CVE lookup on the bill of materials: not run for this plan (no new
  third-party dependency is added; the worker crate's existing dependencies
  are unchanged). Recorded as `not checked`.

### Step 4b — UI/UX review

Reviewed with the `ui-ux-expert` skill (Consulting mode) against
progressive enhancement, mobile-first layout, accessibility, interaction
states, and realistic flows with edge cases. Resolved design system: none —
plain semantic HTML constrained by the stock Kobo browser. The skill's
shadcn default is explicitly rejected: a Tailwind/Radix build step cannot
run on the old Kobo WebKit, and the constraint of the device overrides the
default. Changes made because of the review:

- M2: dedupe on save (re-saving a URL replaces its entry) so the list stays
  clean; confirmation page offers "Save another".
- M3: semantic `<ul>` markup; full-width underlined title links (link text
  meaningful out of context); delete link accessible name names the entry;
  long titles wrap, never truncate; high-contrast black on white, no gray
  text (e-ink legibility, WCAG AA and beyond); single-column narrow-first
  layout; no images.
- Interfaces: every error page gets plain-language wording and a "Back to
  list" link; the `502` read error suggests saving again.
- Flows checked: save → list → download → library; delete → `303` back to
  list (one e-ink refresh, accepted); expired entry → `410` with recovery
  instructions; render failure → `502` with recovery instructions; empty
  list; duplicate save; wrong token → generic `403`.
- Not checked: real on-device rendering of the pages (no Kobo hardware in
  this session); old-WebKit CSS support is verified on-device in the
  acceptance pass, not here.

## T-shirt size

**M.** Per-criterion justifications:

1. **Very complex — no.** Three small routes, one KV binding, one token
   helper, one entry struct. No new abstractions beyond those.
2. **Spans multiple areas of responsibility — no.** Every change lives in
   the single existing worker service: routes, one binding, two small HTML
   responses, config, docs. No new subsystem or ownership area. Borderline
   call: KV is new infrastructure, but it is one binding inside the same
   service, not a separate area.
3. **Deep refactoring — no.** The existing `/` handler and the folio
   pipeline are reused unchanged.
4. **Exceeds a typical context window — no.** One session holds the worker
   crate, its tests, and the docs.

**Verdict: M** → Phase 5 creates exactly ONE GitHub Issue containing the
whole plan.
