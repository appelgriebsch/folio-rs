# 0004. Use one production Worker with a dedicated staging Worker Preview

- **Status**: Superseded by [ADR 0005](0005-direct-production-releases.md)
- **Date**: 2026-12-30
- **Deciders**: the repository owner, with the solution-engineer planning session
- **Supersedes**: none
- **Related issues**: #25, #26, #27

## Context

PR #24 currently defines separate `folio-staging` and `folio` Workers. The
owner asked for the `bica` model instead: one persistent Worker for production
and staging, with staging deployed as a Preview.

Cloudflare Worker Previews run under an existing Worker with separate URLs,
variables, secrets, bindings, and observability. They do not inherit production
settings. KV and rate limiting remain shared unless the Preview binds separate
resources. Preview URLs are public by default; `workers.dev` Preview URLs
include `X-Robots-Tag: noindex`. Production routes and Cron Triggers do not
target Previews.

The latest `main` deployment also showed that production could start without
waiting for staging and that missing credentials were detected only after the
build. Folio has not deployed to Cloudflare yet, so no migration, parallel
cutover, or old-Worker retirement is needed.

The decision must reduce persistent Worker duplication without weakening
staging isolation, production approval, local development, or the existing
**capability URL** model.

## Decision

Use one persistent **production Worker** named `folio`, an inert top-level
`folio-inert`, and a separate `wrangler.local.toml` for local development.
Deploy the dedicated **staging** **Worker Preview** named `staging` from
`[env.production.previews]` with staging-only bindings and secrets; deploy
production only after staging succeeds and the required approval is given.

## Options Considered

| Option | Pros | Cons |
| --- | --- | --- |
| Inert top level and production-environment Previews (chosen) | One persistent Worker; explicit settings; an accidental top-level deploy does not target production; matches the proven `bica` pattern | Requires a separate local config and more Wrangler blocks; enables public `workers.dev` URLs |
| Top-level production with top-level Previews | Fewest configuration blocks; closest to Cloudflare's basic example | An accidental top-level deploy targets production |
| Separate persistent staging and production Workers | No staging hostname change; familiar deployment and rollback | Duplicates configuration and does not implement the requested model |

## Consequences

- Production uses `BROWSER`, `GENERATE_LIMIT` namespace `1003`, the production
  `LIST` KV namespace, and production secrets. The Preview explicitly repeats
  `BROWSER` and uses namespace `1002`, the staging `LIST` KV namespace, and
  Preview secrets. Local development uses namespace `1001` and local `LIST`.
- Production is available at `folio.<subdomain>.workers.dev`; staging is
  available at `staging-folio.<subdomain>.workers.dev` with automatic
  `noindex`. The owner accepted both public URLs. Existing route controls and
  **capability URL** tokens remain required.
- `FOLIO_API_TOKEN`, `ADD_TOKEN`, and `LIST_TOKEN` stay only in Cloudflare. The
  first Preview receives them through a local JSON secrets file. Later
  deployments inherit them; rotation uses Preview secret commands and creates
  a new deployment.
- Staging uses structured Preview JSON and smoke checks. Production has
  `needs: staging`, retains its GitHub approval, and runs health and
  negative-authentication smokes. Credentials are checked before building and
  running deploys are not cancelled.
- Staging and production still build separately. The workflow orders them but
  does not prove artifact identity. Build-once artifacts remain a separate
  decision.
- An accidental top-level deploy targets `folio-inert`, not `folio`. `/health`
  always returns `ok`, so health does not prove that the inert target is
  unused.
- Missing Preview bindings or secrets can pass CI and fail only at runtime.
  Initial provisioning must verify the rate-limit IDs, secret names, Preview
  URL, `noindex`, and route smokes. A parent without a `workers.dev` subdomain
  can produce a Preview without a URL and needs the documented recovery path.
- Preview history is capped at 100 deployments. KV data is not rolled back
  with code. Manual dispatch and long-lived Cloudflare tokens remain existing
  risks; the production GitHub environment must stay restricted to `main`
  with required review.
- No live Cloudflare or Kobo validation is included in this decision. Revisit
  the topology if per-PR Previews, custom-domain or Access-protected URLs, or
  build-once promotion become requirements.

## References

- [Cloudflare Worker Previews](https://developers.cloudflare.com/workers/previews/)
- [Preview configuration](https://developers.cloudflare.com/workers/previews/configuration/)
- [Resources and isolation](https://developers.cloudflare.com/workers/previews/resources/)
- [Preview URLs and custom domains](https://developers.cloudflare.com/workers/previews/custom-domains/)
- [Research findings](../research/3/worker-previews.md)
- [Confirmed decisions](../research/3/decisions.md)
- [`bica` ADR 0054](https://github.com/appelgriebsch/bica/blob/main/docs/adr/0054-staging-worker-preview.md)
