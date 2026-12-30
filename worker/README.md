# folio-worker

The `folio` pipeline as a Cloudflare Worker: article EPUB or PDF downloads,
plus a token-protected reading list for a stock Kobo browser.

## API

```
GET  /?sourceUrl=<article url>&format=epub|pdf
POST /         {"sourceUrl": "<article url>", "format": "epub" | "pdf"}
GET  /health    -> "ok"

GET  /add?token=<add token>
POST /add      form fields: token, sourceUrl, title (optional)
GET  /list?token=<list token>
GET  /read?token=<list token>&id=<key>&kepub=0|1
GET  /delete?token=<list token>&id=<key>
```

- `sourceUrl` is required and must be a public `http` or `https` URL:
  loopback, link-local (including `169.254.169.254`), private, CGNAT, and
  other non-public IP ranges, plus `localhost`-style names, are rejected with
  `400`. `format` defaults to `epub`.
- Success: `200` with the file body, `Content-Type` of
  `application/epub+zip` or `application/pdf`, and
  `Content-Disposition: attachment; filename="<ascii-slug>.<ext>";
  filename*=UTF-8''<percent-encoded-slug>.<ext>` (RFC 5987).
- Errors from `/` are JSON `{"error": "..."}` with a status: `400` bad
  parameters, `422` no article text, no title, or no usable file name on the
  page, `502` fetch or render failure, `501` PDF requested without the Browser
  Rendering binding, `500` anything else. Reading-list errors are small HTML
  pages.
- Every reading-list response sends `Cache-Control: no-store`.
- `/add` saves a public HTTP(S) article URL without fetching it. An empty
  title becomes the host and path. Saving the same URL again replaces its
  title and save time. The submitted and normalized URLs must each be at
  most 2,048 bytes. The final display title, including a derived title, must
  be at most 1,000 bytes. Longer inputs get `400` before KV access.
- Entries expire after 30 days. The list holds 50 entries and evicts the
  oldest entry when a new entry exceeds the cap.
- `/list` shows entries newest first. Its read links use `kepub=1`, which
  names the download `.kepub.epub`. Use `kepub=0` for a regular `.epub` name.
- `/read` renders the EPUB on tap through the same pipeline as `/`. Missing
  or expired entries answer `410`.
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

### Provision and deploy

1. Create the KV namespace and copy its ID into `wrangler.toml` as the `LIST`
   binding's `id`, replacing `REPLACE_WITH_LIST_NAMESPACE_ID`:

   ```sh
   cd worker
   npx wrangler@4.177.0 kv namespace create LIST
   ```

2. Generate two independent random 32-byte base64url values. For example,
   run this command once for each token:

   ```sh
   openssl rand -base64 32 | tr '+/' '-_' | tr -d '='
   ```

   Set each value with the matching command. The prompt hides the value:

   ```sh
   npx wrangler@4.177.0 secret put ADD_TOKEN
   npx wrangler@4.177.0 secret put LIST_TOKEN
   ```

   Never commit either token or print it in worker logs.

3. Build and deploy:

   ```sh
   cargo install worker-build   # or: npm install -g worker-build
   worker-build --release       # writes build/worker/shim.js + the wasm bundle
   npx wrangler@4.177.0 deploy          # uses wrangler.toml
   ```

4. Open `https://<worker-host>/health`. It returns `ok`. Startup rejects
   requests with `500` when either secret or the `LIST` binding is missing.

Develop locally with `npx wrangler@4.177.0 dev` after configuring the same binding
and secrets for the local environment.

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
in KV and is not deleted. Add a Cloudflare rate-limiting rule for `/add`,
`/read`, and `/delete` before exposing the worker broadly.

## Notes

- The Worker makes outbound requests to `sourceUrl` and to the article's
  images; set the `User-Agent` expectation of the target sites accordingly.
  `sourceUrl` is validated with `folio_rs::service::require_public_http_url`,
  which rejects loopback, link-local, private, and other non-public hosts.
- The existing `/` fetch endpoint remains unauthenticated. Redirect or image
  targets are only constrained by Cloudflare's fetch path. It is an outbound
  fetcher by design; do not expose it broadly without Cloudflare Access, WAF,
  or similar in front. The new reading-list routes use capability tokens,
  but rate limiting is still recommended.
- Browser Rendering requires the Browser Rendering product on the account;
  without the binding, `format=pdf` answers `501`. Browser calls are raced
  against a 30 s timeout and the rendered PDF is capped at 32 MiB.
- Worker CPU time limits apply to cover-image processing on very large
  share images; the same 4 MiB image cap as the CLI is enforced.
