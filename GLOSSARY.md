# Glossary — folio-rs

Vocabulary for the Kobo delivery and Worker deployment contexts
(`docs/research/2/` and `docs/research/3/`). The file says what a term **is**,
never how the code implements it.

## Reading list

The set of article URLs saved in the worker's storage, shown newest first.
The **list URL** renders it as one plain-HTML page. Entries expire after 30
days.

_Avoid_: queue, wishlist, reading queue.

## Add URL

The **capability URL**, bookmarked on the phone or computer, whose token
permits saving article URLs to the **reading list**. Opens a small form.

_Avoid_: submit endpoint, capture URL.

## List URL

The **capability URL**, saved in the Kobo browser's favourites, whose token
permits reading the **reading list** and deleting entries, but not adding
them.

_Avoid_: Kobo URL, device URL, view URL.

## Capability URL

A URL whose high-entropy token grants access without a login flow. Required
on every device-facing endpoint because the stock Kobo browser cannot send
Authorization headers.

_Avoid_: magic link (implies email), signed URL (implies a signature
scheme).

## Production Worker

The persistent Cloudflare Worker that serves production traffic and parents
any **Worker Previews**.

_Avoid_: production environment (ambiguous between Cloudflare and GitHub).

## Worker Preview

A named non-production deployment under an existing Cloudflare **production
Worker**, with its own URL, secrets, and bindings. It is not a separate
persistent Worker or a Version URL.

_Avoid_: preview worker, version URL, Pages preview.

## Staging

The non-production surface used to validate a release before production. In
folio, **staging** is a dedicated **Worker Preview**, not a separate
persistent Worker.

_Avoid_: staging Worker (implies a separate persistent Worker).

## KEPUB

Kobo's EPUB flavour. A file named `.kepub.epub` triggers Kobo's WebKit
rendering path with faster page turns and reading statistics, per
kobolabs/epub-spec. Folio's KEPUB variant changes the file name; Kobo-specific
metadata markup is out of scope.

_Avoid_: Kobo format (ambiguous), kepub metadata (the out-of-scope part).
