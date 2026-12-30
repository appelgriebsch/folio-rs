# 0005. Deploy directly to the Production Worker

- **Status**: Accepted
- **Date**: 2026-12-30
- **Deciders**: the repository owner, with the solution-engineer planning session
- **Supersedes**: [ADR 0004](0004-dedicated-staging-worker-preview.md)
- **Related issues**: #29

## Context

[ADR 0004](0004-dedicated-staging-worker-preview.md) selected a dedicated
**Staging** **Worker Preview**. That model provided preproduction validation
without a second persistent Worker.

PR #28 has merged the test-gated deployment workflow. The owner now accepts
direct **Production Worker** releases for this private-use tool. The release
process must retain test gates, production approval, smoke tests, and rollback.
Local development and the existing **capability URL** model must remain
unchanged.

The owner selected repository cleanup without Cloudflare resource deletion.
Existing **Staging** resources were not inspected during this decision.

## Decision

Deploy directly to the **Production Worker** named `folio` through GitHub
Actions after the root and Worker tests pass and production approval is
granted. Remove the dedicated **Staging** **Worker Preview** from active
repository configuration and procedures. Keep `folio-local` unchanged.

## Options Considered

| Option | Pros | Cons |
| --- | --- | --- |
| Direct Actions releases (chosen) | Keeps consistent test, approval, deployment, and smoke-test automation. Removes the **Staging** stage. | Removes preproduction validation. |
| Manual CLI-only releases | Removes deployment workflow code. | Removes consistent automation gates. |
| Only bypass the **Staging** job | Makes the smallest workflow edit. | Leaves stale configuration and procedures. |
| Automatic deployment without approval | Makes releases faster. | Removes a safety gate selected by the owner. |

## Consequences

- The implementation must change production to `needs: [test, worker]` and
  remove the `staging` job.
- Pushes to `main` and manual workflow dispatch remain valid release triggers.
- Production approval, target-wide concurrency, fail-fast shell behavior, and
  smoke tests remain required.
- Application interfaces, **add URL**, **list URL**, and **capability URL**
  behavior do not change.
- Production bindings and the `folio-local` configuration do not change.
- Direct releases remove preproduction validation. A defective release can
  reach production before smoke tests detect it. Rollback remains manual.
- Existing Cloudflare **Staging** resources receive no new deployments.
  Repository cleanup does not disable their URLs or delete their KV data or
  secrets. Separate approval is required for any disablement or deletion.
- No live deployment or Cloudflare resource deletion is authorized by this
  record.
- Revisit this decision if preproduction validation, per-PR Previews,
  custom-domain or Access-protected URLs, build-once promotion, or broader use
  becomes a requirement.

## References

- [ADR 0004](0004-dedicated-staging-worker-preview.md)
- [Worker Preview research](../research/3/worker-previews.md)
- [Confirmed Preview decisions](../research/3/decisions.md)
- [Issue #29](https://github.com/appelgriebsch/folio-rs/issues/29)
- [PR #28](https://github.com/appelgriebsch/folio-rs/pull/28)
