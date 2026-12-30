# Decisions — Worker Preview topology (research round 3)

Date: 2026-12-30

Settled in grilling on 2026-12-30. Facts are in `worker-previews.md`.
Vocabulary: root `GLOSSARY.md`.

## Topology

**Chosen:** Reuse the `bica` layout. The top level is inert and named
`folio-inert`. `[env.production]` keeps the explicit name `folio`. The
dedicated **staging** surface is a **Worker Preview** named `staging` under
that **production Worker**, configured in `[env.production.previews]`.
Local-development bindings move to a separate local Wrangler config.

**Why:** One persistent Worker holds production and **staging**. An accidental
top-level deploy does not target the **production Worker**. Explicit settings
make the non-inheritance rule visible.

**Rejected:** Top-level production with top-level Previews — fewer blocks, but
an accidental top-level deploy targets production. Separate `folio-staging`
and `folio` Workers — does not implement the requested model.

## Bindings and URLs

**Chosen:** Production keeps `BROWSER`, `GENERATE_LIMIT` namespace `1003`, and
the production `LIST` KV namespace. The **Worker Preview** repeats `BROWSER`
and binds `GENERATE_LIMIT` namespace `1002` plus the staging `LIST` KV
namespace. The local config keeps namespace `1001` and the local `LIST`
namespace. No Preview routes or cron triggers are added.

**Chosen:** Allow public `workers.dev` URLs like `bica`: production at
`folio.<subdomain>.workers.dev` and **staging** at
`staging-folio.<subdomain>.workers.dev`. Set `workers_dev = true` and
`preview_urls = true` explicitly. The Preview receives automatic `noindex`.
Existing route protections and **capability URL** tokens remain unchanged.

**Rejected:** Preview-only public URLs after initial setup — requires live
setup and validation outside the approved scope.

## Deploy workflow

**Chosen:** Deploy **staging** with
`wrangler preview --env production --worker-name folio --name staging --json`.
Read the URL from structured JSON, not log scraping. Production uses
`wrangler deploy --env production` only after `needs: staging` and the existing
GitHub production approval.

**Chosen:** Targeted cleanup only. Preflight Cloudflare credentials before
building, use deliberate per-job concurrency that does not cancel running
deploys, consolidate the two constant-time token comparisons, and replace the
redundant `cache_control()` method with a constant. Add focused config and
workflow tests.

**Rejected for this PR:** Build-once artifacts, storage redesign, a larger
route abstraction, timestamp changes, and `bica`'s rollback, rename-barrier,
D1, or Durable Object machinery.

## Secrets

**Chosen:** Keep `FOLIO_API_TOKEN`, `ADD_TOKEN`, and `LIST_TOKEN` only in
Cloudflare. Bootstrap the **staging** **Worker Preview** secrets once with a
local JSON file or Preview secret commands. Later Preview deployments inherit
them; rotation uses Preview secret commands. Never print or commit values.

**Why:** Wrangler 4.158.0 preserves existing Preview secrets when later
deployments omit them. GitHub copies are unnecessary.

**Rejected:** GitHub-managed application tokens on every deploy — duplicates
secrets without a requested benefit. Preview Base secrets — affects future
Previews and does not update the active **staging** Preview.

## Rollout scope

**Chosen:** No canary, parallel cutover, old-Worker retirement, or bookmark
migration. Folio has not deployed to Cloudflare yet. Live provisioning and
deployment are outside this plan and are not executed by the implementation.
The Worker runbook will document the initial manual preflight without adding a
migration workstream.

## Architecture record

**Chosen:** Record the one-**production Worker** topology, dedicated
**staging** **Worker Preview**, and inert top-level safeguard in ADR 0004.
The owner approved Phase 6 on 2026-12-30. The record is
`docs/adr/0004-dedicated-staging-worker-preview.md`.
