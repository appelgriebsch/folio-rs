# Worker Preview topology research

Date: 2026-12-30

Scope: PR #24 at `82c80cfcdba62c2a3f7768bda5fbbbe8b96d8903`, `main` at
`4063977f7bb4939cd1e09b5b36230f4046cec30d`, and the first-party `bica`
reference at `08bdecb6bb904c083f21447b9ce70b3b77887424`.

This file records facts and options. It does not record the user's design
decisions or approve a deployment.

## Current folio configuration

`worker/wrangler.toml` currently defines three configuration surfaces:

| Surface | Worker or purpose | Rate-limit namespace | LIST KV namespace |
| --- | --- | --- | --- |
| Top level | `folio`; local development and an accidental deploy target | `1001` | `REPLACE_WITH_LIST_NAMESPACE_ID` |
| `[env.staging]` | Separate persistent Worker `folio-staging` | `1002` | `REPLACE_WITH_STAGING_LIST_NAMESPACE_ID` |
| `[env.production]` | Separate persistent Worker `folio` | `1003` | `REPLACE_WITH_PRODUCTION_LIST_NAMESPACE_ID` |

Every surface has a `BROWSER` binding. The deploy workflow uses
`wrangler deploy --env staging` and `wrangler deploy --env production`.
PR #24 therefore does not currently implement the requested `bica` model of
one production Worker with staging as a Preview.

PR #24's CI jobs both pass at head `82c80cf`. The latest `main` Deploy run,
`52788376443`, failed before any Cloudflare deploy because both jobs had an
empty `CLOUDFLARE_API_TOKEN`. Its staging and production jobs started in
parallel; the production job has no `needs: staging` dependency. Both jobs
also repeat the same Rust and Wasm build.

Sources:

- `worker/wrangler.toml` and `.github/workflows/deploy.yml` at the revisions
  above.
- [Failed main Deploy run 52788376443](https://github.com/appelgriebsch/folio-rs/actions/runs/52788376443).
- [PR #24](https://github.com/appelgriebsch/folio-rs/pull/24).

## Cloudflare Preview facts

Official Cloudflare documentation establishes these facts:

1. A Worker Preview runs under an existing Worker and has its own URL,
   variables, secrets, bindings, and observability. `wrangler preview`
   creates or updates the named Preview; `wrangler deploy` deploys
   production.
2. Worker Previews require Wrangler 4.135.0 or later. Folio pins 4.158.0.
3. Previews do not inherit production settings. Required bindings must be
   repeated in the applicable `previews` block.
4. KV data is shared when two surfaces use the same namespace ID. A Preview
   needs a different KV namespace ID for isolation. Rate limiting likewise
   needs a different `namespace_id` for isolation.
5. Browser is an API binding. It can be declared under `previews` when the
   code reads it from `env`; no separate staging Browser resource is needed.
6. Production routes and Cron Triggers target production, not Previews.
   Folio has no cron or Durable Object migration to preserve.
7. Preview URLs are public by default. A `workers.dev` Preview URL receives
   `X-Robots-Tag: noindex`; custom-domain Preview URLs do not receive that
   automatic header.
8. Each Preview retains at most 100 deployments. The oldest deployment is
   deleted when the limit is reached.
9. Production and Preview `workers.dev` URLs are configured separately.
   Current documentation says to set `preview_urls = true` explicitly and
   run `wrangler deploy`. If no setting exists, its initial value depends on
   `workers_dev`. `bica` additionally found that a parent Worker needs a
   `workers.dev` subdomain before a Preview can receive a URL.
10. Wrangler environments create separately named persistent Workers.
    Previews can be nested under an environment, for example
    `[env.production.previews...]`, and every Preview command must use the
    same `--env` value.

Sources:

- [Worker Previews](https://developers.cloudflare.com/workers/previews/)
- [Preview configuration](https://developers.cloudflare.com/workers/previews/configuration/)
- [Resources and isolation](https://developers.cloudflare.com/workers/previews/resources/)
- [Preview custom domains and URLs](https://developers.cloudflare.com/workers/previews/custom-domains/)
- [Compare Preview, Version URL, and environment workflows](https://developers.cloudflare.com/workers/previews/compare-workflows/)
- [Wrangler environments](https://developers.cloudflare.com/workers/wrangler/environments/)

## Wrangler 4.158.0 checks

The installed pinned CLI was inspected directly; no deploy command ran.

- `wrangler preview --help` supports `--env`, `--worker-name`, `--name`,
  `--json`, and `--secrets-file`.
- The secrets file accepts JSON or dotenv. The CLI warns that dotenv values
  expand `$VAR` and `${VAR}` and that process environment values override
  file values. JSON avoids that expansion behavior.
- `wrangler preview secret put` and `preview secret bulk` create a new
  Preview deployment. Preview Base secrets apply only when a Preview is
  created; later Base changes do not update an active Preview.
- Direct inspection of Wrangler 4.158.0's `cli.js` shows that a later
  `wrangler preview` deployment marks existing `secret_text` bindings as
  `inherit` when they are omitted. Existing Preview secrets therefore survive
  later code deployments. Folio can keep its application tokens in
  Cloudflare instead of copying them into GitHub.
- Cloudflare's official GitHub Actions example reads the Preview URL from
  `.preview.urls[0]` in the JSON output. The `bica` canary recorded the same
  nested schema and a separate `deployment.id`.
- `wrangler preview` has no dry-run option. CI can validate configuration and
  use a real non-production canary, but must not claim a Preview dry-run.
- A local production dry-run could not start because the previous local
  packaging attempt left no `build/worker/shim.mjs`. This was not a
  configuration validation result.

Sources:

- [Wrangler Workers commands](https://developers.cloudflare.com/workers/wrangler/commands/workers/)
- [Cloudflare Preview CI examples](https://developers.cloudflare.com/workers/previews/examples/)
- [Preview secrets configuration](https://developers.cloudflare.com/workers/previews/configuration/)
- Direct `wrangler 4.158.0 preview --help`, `preview secret put --help`, and
  `preview secret bulk --help` output collected on 2026-12-30.
- Direct inspection of Wrangler 4.158.0's bundled `cli.js`, particularly
  `assemblePreviewDeploymentSettings`, collected on 2026-12-30.

## First-party bica reference

`bica` uses one persistent production Worker named `bica` and one dedicated
Preview named `staging` under it. Its expected Preview hostname is
`staging-bica.appelgriebsch.workers.dev`. The old persistent `bica-staging`
Worker was retired only after a parallel release and explicit cutover.

The `bica` configuration uses an inert top-level `bica-inert`, an explicit
`[env.production]` named `bica`, and `[env.production.previews...]` bindings.
Its Deploy workflow builds one stage-neutral artifact, deploys that artifact
to the staging Preview, smoke-tests it, and promotes the same artifact to
production after approval. Production has a separate GitHub environment and
credentials.

The `bica` rollout used these gates:

1. A disposable canary Worker and Preview proved the topology, JSON output,
   secrets handling, and token permissions before production changes.
2. The old and new staging surfaces ran in parallel for one release.
3. The old staging URL was disabled only after explicit approval.
4. Old resource deletion required separate approval.

Folio already names its production Worker `folio`. It does not need `bica`'s
production rename, custom-domain move, cron move, D1 migration, or Durable
Object cutover.

Sources:

- [`bica` ADR 0054](https://github.com/appelgriebsch/bica/blob/main/docs/adr/0054-staging-worker-preview.md)
- [`bica` ADR 0055](https://github.com/appelgriebsch/bica/blob/main/docs/adr/0055-production-worker-bica.md)
- [`bica` Cloudflare Worker runbook](https://github.com/appelgriebsch/bica/blob/main/docs/cloudflare-workers.md)
- [`bica` EPIC #392](https://github.com/appelgriebsch/bica/issues/392)
- [`bica` canary #393](https://github.com/appelgriebsch/bica/issues/393)
- [`bica` parallel Preview #396](https://github.com/appelgriebsch/bica/issues/396)
- [`bica` workflow switch #397](https://github.com/appelgriebsch/bica/issues/397)
- [`bica` cutover #398](https://github.com/appelgriebsch/bica/issues/398)
- [`bica` Preview URL fix #410](https://github.com/appelgriebsch/bica/pull/410)

## Options for folio

### Option A — Reuse the bica layout

Use an inert top-level `folio-inert`, keep `[env.production]` named `folio`,
and add `[env.production.previews...]`. Move local-development bindings to a
separate local Wrangler config. Deploy staging with
`wrangler preview --env production --worker-name folio --name staging --json`.

Benefits: proven first-party pattern; an accidental top-level deploy does not
target the production Worker; explicit production and Preview settings.
Costs: a local config file and more Wrangler blocks than the official minimal
layout.

### Option B — Top-level production with top-level Previews

Keep production bindings at the top level under the name `folio`, add a
top-level `previews` block, and remove both named Wrangler environments.
Deploy production without `--env` and staging with `wrangler preview`.

Benefits: fewest configuration blocks and closest to Cloudflare's basic
example. Costs: an accidental top-level deploy targets production; this does
not reuse `bica`'s inert-deploy safeguard.

### Option C — Keep separate persistent Workers

Retain `[env.staging]` and `[env.production]`.

Benefits: no staging hostname or rollout change. Costs: does not satisfy the
user's requested `bica`-style topology and keeps duplicate configuration.

## Code and workflow simplification findings

- `worker/src/lib.rs` and `worker/src/reading_list.rs` each define a
  constant-time string comparison. The reading-list version includes the
  length difference and iterates over the expected value; the lib version
  returns early when lengths differ. Consolidate only with equal, unequal,
  and different-length tests for both bearer and capability-token callers.
- Five reading-list adapters repeat optional-config extraction and query-map
  parsing. A small query helper may help, but a larger route abstraction is
  not justified unless it preserves the existing HTML 500 and rate-limit
  behavior exactly.
- `ReadingListResponse::cache_control` ignores `self` and always returns
  `no-store`. A constant in the response adapter can remove that method
  without changing behavior.
- The installed `worker` crate has no UUID helper. Its `Date` display format
  is not the ISO output currently stored in `savedAt`; keep the existing
  `js_sys::Date::to_iso_string` path rather than changing stored timestamps
  during a topology cleanup.
- A minimal build-once artifact can reuse `bica`'s promotion idea without
  copying its rollback, rename-barrier, D1, or Durable Object machinery.
  Production must at least gain `needs: staging`; current `main` does not
  wait for staging.
- The current workflow-level `cancel-in-progress: true` can cancel a running
  deploy. Any workflow revision should use deliberate per-job concurrency
  rather than copying that setting unchanged.
- The non-atomic stored-cap behavior and string comparison of internally
  generated ISO `savedAt` values are existing reading-list limitations, not
  reasons to redesign storage during the Preview change.

## Consultant screening

Mode: Consultant. Corpus: the PR #24 changeset, current `main` deployment
files, and the named `bica` reference files. Revision: current workspace at
`82c80cf`, with `origin/main` at `4063977`. Glossary: root `GLOSSARY.md`;
use **reading list**, **add URL**, **list URL**, **capability URL**, and
**KEPUB** verbatim. No root `AGENTS.md` or repo-defined experts exist.

Technology inventory:

- CI/CD: matched — `.github/workflows/*`, `worker/wrangler.toml`, KV, and
  Cloudflare deployment configuration.
- Rust: matched — `Cargo.toml`, `Cargo.lock`, and `worker/src/*.rs`.
- Security: matched — capability tokens, secrets, network exposure, and CI
  cloud permissions change.
- Web frontend: matched — `reading_list.rs` contains the reading list HTML
  and CSS, although the proposed infrastructure work does not change them.
- UI/UX design: matched — the **add URL** and **list URL** flows exist in the
  corpus; no visual or flow redesign is proposed.
- Bun, GIS, observability, PostgreSQL, Python, Spring Cloud, and Swift: not
  matched by the screening corpus.

No expert available for Kobo hardware acceptance. To add one, create an
`## Expert: <id>` section in `AGENTS.md` at the repository root. Hardware
acceptance remains a separate real-device check.

First-pass recommendations:

- CI/CD: prefer the explicit `bica` layout, add `needs: staging`, preflight
  credentials before building, use structured Preview JSON, add config
  tests, and use deliberate per-job concurrency. A minimal build-once
  artifact is useful but separable from the correctness fixes.
- Rust: consolidate the two token comparisons with tests. Do not add a route
  framework or redesign KV storage during this infrastructure change.
- Security: keep staging KV, rate limiting, and secrets separate from
  production; keep application tokens in Cloudflare; use a canary and a
  parallel cutover; never print credentials or delete the old Worker without
  approval.
- Web frontend and UI/UX: preserve the existing semantic HTML, escaping,
  CSP, 44px targets, and **capability URL** flows. The infrastructure plan
  needs no visual redesign. The new staging origin requires new **add URL**
  and **list URL** bookmarks.

Focused second-pass findings:

- The new Preview hostname changes every stored staging **capability URL**.
  Old and new staging share KV and rate limiting during parallel operation,
  so smoke tests must run sequentially and bookmark migration must be
  explicit.
- Enabling `workers_dev` on the parent can expose a production
  `workers.dev` URL as well as the Preview URL. Verify the existing remote
  setting and document the exposure before deployment.
- An inert top level still needs a usable local-development config. Folio's
  `/health` always returns `ok`, so documentation must not claim that health
  proves the top level is inert.
- Existing Preview secrets are inherited by later deployments. Copying all
  application tokens into GitHub is therefore unnecessary unless the user
  explicitly wants CI-managed rotation.
- Independent children and a CVE lookup were unavailable. No dependency
  change is proposed; this is a review gap, not a clean CVE result.

## Verification limits

No Cloudflare account connector is available in this session. The live
Cloudflare dashboard, account subdomain, remote Worker settings, secret
names, and real namespace IDs were not inspected. No Preview or production
deployment ran. No Kobo hardware acceptance ran. Independent specialist
children were unavailable; the domain checklists were applied in-process.
