# folio-worker

The `folio` pipeline as a Cloudflare Worker: article EPUB or PDF downloads,
plus a token-protected reading list for a stock Kobo browser.

## API

```
GET  /?sourceUrl=<article url>[&format=epub]   -> EPUB download (public, rate limited)
POST /          {"sourceUrl": "<article url>"} -> EPUB download (public, rate limited)
GET  /pdf?sourceUrl=<article url>              -> PDF download (bearer auth, rate limited)
POST /pdf       {"sourceUrl": "<article url>"} -> PDF download (bearer auth, rate limited)
GET  /health    -> "ok" (open)

GET  /add?token=<add token>
POST /add      form fields: token, sourceUrl, title (optional)
GET  /list?token=<list token>
GET  /read?token=<list token>&id=<key>&kepub=0|1
GET  /delete?token=<list token>&id=<key>
```

- `sourceUrl` is required and must be a public `http` or `https` URL:
  loopback, link-local (including `169.254.169.254`), private, CGNAT, and
  other non-public IP ranges, plus `localhost`-style names, are rejected with
  `400`.
- EPUB is generated on `/` and defaults to `format=epub`; asking for
  `format=pdf` on `/` answers `400` and points at `/pdf`.
- The `/pdf` route requires `Authorization: Bearer <token>` with the
  `FOLIO_API_TOKEN` Worker secret. A missing or wrong token answers `401`
  before any fetching or rendering; the secret missing entirely answers
  `500`.
- The generate routes check `GENERATE_LIMIT` per client IP and answer `429`
  when over the limit. A missing binding or a failed check answers `500`.
  The add, read, and delete reading-list routes use the same binding and
  return HTML errors. `/list` and `/health` are not rate limited.
- Success on the generate routes: `200` with the file body, `Content-Type` of
  `application/epub+zip` or `application/pdf`, and
  `Content-Disposition: attachment; filename="<ascii-slug>.<ext>";
  filename*=UTF-8''<percent-encoded-slug>.<ext>` (RFC 5987).
- Generate-route errors are JSON `{"error": "..."}`. Reading-list errors are
  small HTML pages. Every reading-list response sends
  `Cache-Control: no-store`.
- `/add` saves a public HTTP(S) article URL without fetching it. An empty
  title becomes the host and path. Saving the same URL again replaces its
  title and save time. The submitted and normalized URLs must each be at
  most 2,048 bytes. The final display title, including a derived title, must
  be at most 1,000 bytes. Longer inputs get `400` before KV access.
- Entries expire after 30 days. The list URL shows at most 50 unique entries,
  newest first, and evicts the oldest entry when a new entry exceeds the cap.
- `/list` read links use `kepub=1`, which names the download `.kepub.epub`.
  Use `kepub=0` for a regular `.epub` name.
- `/read` renders the EPUB on tap through the same pipeline and host policy
  as `/`. Missing or expired entries answer `410`.
- `/delete` answers `303` back to the list. Delete uses GET because the
  capability token in the URL is the authority; there is no cookie-based
  ambient authority.

EPUB is built entirely inside the Worker from the same pipeline as the CLI
(reader view, sanitized article, embedded images, generated cover). PDF is
rendered from the composed article by the account's
[Browser Rendering](https://developers.cloudflare.com/browser-rendering/)
binding (`BROWSER` in `wrangler.toml`), because the CLI's printpdf renderer
does not compile to WebAssembly. The article images are inlined as data URIs,
so the headless browser makes no network requests of its own.

## Build and deploy

### Build

```sh
cd worker
cargo install worker-build --locked --version 0.1.14
cargo install wasm-bindgen-cli --locked --version 0.2.130
export WASM_BINDGEN_BIN="$HOME/.cargo/bin/wasm-bindgen"
worker-build --release
```

The build writes `build/index.js`, `build/index_bg.wasm`, and
`build/worker/shim.mjs`. Develop locally with
`npx wrangler@4.158.0 dev` after configuring the bindings and secrets below.

### Provision the reading list

1. Create one KV namespace for local development and one for each deploy
  environment. Run each command with the account for that environment:

   ```sh
   npx wrangler@4.158.0 kv namespace create LIST
   npx wrangler@4.158.0 kv namespace create LIST_STAGING
   npx wrangler@4.158.0 kv namespace create LIST_PRODUCTION
   ```

   Copy the IDs into `wrangler.toml`, replacing
   `REPLACE_WITH_LIST_NAMESPACE_ID`,
   `REPLACE_WITH_STAGING_LIST_NAMESPACE_ID`, and
   `REPLACE_WITH_PRODUCTION_LIST_NAMESPACE_ID`. The deploy workflow stops
   while any placeholder remains.

2. Generate two independent random 32-byte base64url values per environment.
   For example, run this command once for each token:

   ```sh
   openssl rand -base64 32 | tr '+/' '-_' | tr -d '='
   ```

   Set the values with the matching commands. The prompt hides each value:

   ```sh
   npx wrangler@4.158.0 secret put ADD_TOKEN --env staging
   npx wrangler@4.158.0 secret put LIST_TOKEN --env staging
   npx wrangler@4.158.0 secret put ADD_TOKEN --env production
   npx wrangler@4.158.0 secret put LIST_TOKEN --env production
   ```

   Set `FOLIO_API_TOKEN` separately for `/pdf` as described below. Never
   commit any token or print it in worker logs.

3. Build and deploy with `worker-build --release` and
   `npx wrangler@4.158.0 deploy --env staging` or
   `npx wrangler@4.158.0 deploy --env production`.

4. Open `https://<worker-host>/health`. It returns `ok` and stays open.
   Reading-list routes answer HTML `500` when their tokens or KV binding are
   missing. This does not change the existing generate-route behavior.

### Deploy (GitHub Actions)

`.github/workflows/deploy.yml` runs **only on pushes to main** — never from
PRs — so Cloudflare credentials are never exposed to PR CI (`ci.yml` has no
tokens either).

- **Staging** (`environment: staging`, no approval): builds the wasm bundle
  with pinned `worker-build` 0.1.14 + `wasm-bindgen` 0.2.130, deploys
  `wrangler deploy --env staging` (Worker `folio-staging`), then smokes the
  deployed URL: `GET /health` = 200 `ok`, invalid list and read capability
  tokens = 403, `format=pdf` on `/` = 400, `POST /pdf` without a bearer =
  401, and an EPUB generate of a fixed public URL (200 or 422).
- **Production** (`environment: production`, required reviewer approval):
  same build, `wrangler deploy --env production` (Worker `folio`).

Secrets are environment-scoped and **not shared across envs**: set
`STAGING_CLOUDFLARE_API_TOKEN` + `STAGING_CLOUDFLARE_ACCOUNT_ID` on the
`staging` GitHub environment and `PRODUCTION_CLOUDFLARE_API_TOKEN` +
`PRODUCTION_CLOUDFLARE_ACCOUNT_ID` on `production`. `wrangler` is pinned to
4.158.0 in the workflow, and the GitHub Actions are SHA-pinned like in
`ci.yml`.

`FOLIO_API_TOKEN`, `ADD_TOKEN`, and `LIST_TOKEN` are per-env Worker secrets.
Set all three in staging and production before deploying. Rotating a token
means updating the Worker secret and any stored bookmark together.
`wrangler.toml` defines `[env.staging]` / `[env.production]` with the
`BROWSER` binding, a per-env `GENERATE_LIMIT` rate-limit namespace, and a
per-env `LIST` KV namespace.

### Bookmark the capability URLs

- Phone or computer: bookmark `https://<worker-host>/add?token=<add-token>`.
  This **add URL** opens the save form and may save articles only.
- Kobo: add `https://<worker-host>/list?token=<list-token>` to favourites.
  This **list URL** may read and delete entries only.

Keep both URLs private. Bookmarks, history, and browser sync can disclose
them. Rotating a secret invalidates the old bookmarks. KV list reads are
eventually consistent, so a new entry can take a moment to appear.
Concurrent saves can temporarily leave duplicate or extra keys in KV. The
list URL still shows at most 50 unique entries. Saving the same URL again
removes its older duplicates; the 30-day TTL removes remaining keys.

### Rollback and rate limiting

Redeploy the prior worker version to roll back. The reading-list data stays
in KV and is not deleted. `GENERATE_LIMIT` covers `/`, `/pdf`, `/add`,
`/read`, and `/delete` at 10 requests per 60 seconds per client IP. `/list`
and `/health` are not rate limited; keep the list URL private and add a
Cloudflare rule for it if the deployment needs one.

## Notes

- The Worker makes outbound requests to `sourceUrl` and to the article's
  images; set the `User-Agent` expectation of the target sites accordingly.
  `sourceUrl` is validated with `folio_rs::service::require_public_http_url`,
  which rejects loopback, link-local, private, and other non-public hosts.
- Host policy: `sourceUrl` and, on the Worker path, every redirect end
  target plus every image/cover URL must be public hosts. This includes
  articles rendered through `/read`. A denied host answers `400`. The check
  inspects the URL's host literal, not the IP it resolves to at fetch time;
  Cloudflare's fetch path remains the boundary for DNS-based targets.
- The existing `/` EPUB route is public behind the rate limit, and `/pdf`
  uses bearer auth. Reading-list routes use separate capability URLs: a
  leaked add URL grants save only, and a leaked list URL grants read and
  delete only. Do not expose the outbound fetcher broadly without
  Cloudflare Access, WAF, or similar in front.
- Browser Rendering requires the Browser Rendering product on the account;
  without the binding, `format=pdf` answers `501`. Browser calls are raced
  against a 30 s timeout and the rendered PDF is capped at 32 MiB.
- Worker CPU time limits apply to cover-image processing on very large
  share images; the same 4 MiB image cap as the CLI is enforced.
