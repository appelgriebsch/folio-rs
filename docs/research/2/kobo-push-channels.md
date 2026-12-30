# Kobo push channels — research notes

Date: 2026-12-30

Facts for the "get folio output onto a Rakuten Kobo e-reader" objective. Each
claim cites its source. Primary sources are Rakuten Kobo's own help pages and
blog, and the projects' own repositories and wikis. Community reports are
marked as such.

## Stock device, official Rakuten channels

### USB sideload

Every model mounts as a drive; an EPUB copied to the root appears in the
library. Source: Rakuten Kobo help, "Download books from your Kobo account to
export to another device or app",
https://help.kobo.com/hc/en-us/articles/360019527954 (2026-12-30).

### Stock web browser (beta feature)

- The web browser ships on every Kobo eReader as a beta feature. Source:
  Rakuten Kobo help, "About Beta Features",
  https://help.kobo.com/hc/en-us/articles/360017763733 (table lists Web
  Browser = Yes for every device row, 2026-12-30).
- The browser is old and limited. Community reports describe an old WebKit
  build (a MobileRead user-agent string reads `Mobile Safari/538.1 (Kobo
  Touch 0370/4.4.9344)`), no reliable JavaScript, and slow rendering.
  Sources: MobileRead forums "Kobo Developer's Corner" archive,
  https://mobileread8.rssing.com/chan-5369255/all_p37.html; r/kobo threads
  (community reports, not official).
- Downloads work only for file types the browser knows. A 2014 MobileRead
  thread found a PHP download page failed on a Kobo Aura until the
  `Content-Type` was `application/epub+zip`: "The Kobo browser will only
  download certain file types that it knows how to process." Source:
  https://www.mobileread.com/forums/showthread.php?t=243670 (community
  report).
- Community reports confirm direct EPUB downloads into the library on
  several models (Libra 2 named explicitly), with behaviour varying by model
  and firmware. Sources: r/kobo threads v17f5c, 1ki41rb, 1k3hjmo (community
  reports).
- The folio worker already answers with `Content-Type:
  application/epub+zip` and `Content-Disposition: attachment` (RFC 5987
  filename). Source: `worker/README.md` in this repository. So the worker's
  existing response shape is the one the stock browser accepts.

### Dropbox link

- Firmware 4.18 or higher. Link flow: Settings → Accounts → Dropbox on the
  eReader shows a 6-character code; entering it at kobo.com/dropbox on a
  phone or computer links the account. Files placed in the `Apps/Rakuten
  Kobo` folder of Dropbox download to the eReader on the next Sync.
  Sources: Rakuten Kobo help, "Add books to your eReader using Dropbox",
  https://help.kobo.com/hc/en-us/articles/360033830114; Kobo blog, "How to
  access Google Drive and Dropbox files on a Kobo eReader",
  https://www.kobo.com/blog/accessing-cloud-files-on-your-kobo-ereader
  (2026-12-30).
- Google Drive linking works the same way. Source: same Kobo blog post.

### Kobo Cloud email (Kobo Stack)

- With a paid Kobo Stack subscription, each account has a unique Kobo Cloud
  email address of the form `abc123xyz@cloud.kobo.com` (Kobo account →
  Books → Upload → Email). An EPUB or PDF attached to a mail sent to that
  address lands in Kobo Cloud and syncs to the eReader. The `From:` address
  must match the email used to log into Kobo. Source: Kobo blog, "How to
  email books to your Kobo", https://www.kobo.com/blog/how-to-email-books-to-your-kobo
  (2026-11-11).
- Consequence: a server could push a generated EPUB with zero device
  interaction, but only by sending mail as the user (their SMTP credentials
  or a transactional provider on their behalf), and only for Stack
  subscribers.

## Third-party services (pattern reference)

- send.djazz.se: opened in the e-reader browser it shows a 4-character key
  and a QR code; a phone opens the same page, enters the key, and uploads
  files (EPUB, PDF, others; up to 50 MB) or a URL; download links appear on
  the e-reader within seconds; files are deleted a few minutes after the
  browser session ends. Source: https://send.djazz.se/ (2026-12-30). This is
  the proven pairing-code pattern for pushing to a stock Kobo browser.

## Custom software on the device

Rakuten Kobo offers no official SDK or app program for eReader devices. The
routes below are all community projects. Source for the absence of an
official program: no official developer program exists in Rakuten's help or
developer pages; Cobalt states "Cobalt is not affiliated with Rakuten Kobo"
(https://github.com/Bandarlabs/Cobalt, 2026-12-30).

### KoboRoot.tgz injection vector

Kobo's own firmware-update mechanism executes a `KoboRoot.tgz` placed in the
`.kobo` folder when the device is ejected and restarts; the community uses
the same mechanism to install modifications, as root. Source: KOReader wiki,
"Installation on Kobo devices",
https://github.com/koreader/koreader/wiki/Installation-on-Kobo-devices
(2026-12-30).

### KOReader

- Open-source reader application; the full Kobo lineup is supported;
  install via KFMon or NickelMenu (both distributed as KoboRoot.tgz).
  Source: KOReader wiki, same URL as above.
- KOReader has built-in OPDS catalog support (add a catalog URL, browse and
  download from it). Sources: KOReader documentation referenced from
  https://www.bentasker.co.uk/posts/documentation/general/setting-up-koreader-on-a-kobo.html
  (community report of the menu path).

### NickelMenu

- Adds items to the stock Nickel menus; a menu item can spawn a shell
  command (`cmd_spawn`), for example a `wget` of a fixed URL straight into
  `/mnt/onboard`. Sources: KOReader wiki (config line format
  `menu_item:main:KOReader:cmd_spawn:quiet:exec /mnt/onboard/.adds/koreader/koreader.sh`);
  https://github.com/Bandarlabs/Cobalt README ("NickelMenu adds actions to
  Kobo's stock menu").

### Cobalt (BandarLabs/Cobalt)

- Community platform: launcher, app store, Rust SDK (`kobo-sdk` crate), a
  runtime that runs each app in its own restricted process, and a device
  simulator. AGPL-3.0. Not affiliated with Rakuten Kobo. Source:
  https://github.com/Bandarlabs/Cobalt README and
  https://bandarlabs.github.io/Cobalt/sdk.html (2026-12-30).
- Install once over USB; afterwards apps install, update, and uninstall over
  Wi-Fi; the stock reader stays as it was; Cobalt does not replace the boot
  chain and a restart returns to the stock reader. Source: same README.
- Device support: physically tested on Clara BW (N365, P365), Clara Colour,
  Clara HD, Clara 2E, Elipsa 2E, Libra 2, Libra Colour, Libra H2O, Nia, at
  the firmware listed in the support matrix; Kobo firmware 5.x is not
  supported. Source: https://github.com/Bandarlabs/Cobalt/docs/DEVICES.md
  (2026-12-30).
- Active development: 4,072 commits, release 0.3.92 dated 2026-12-28.
  Source: repository commit history (2026-12-30).
- Fit with folio-rs: the SDK is a Rust crate and apps are native ARM
  binaries, so a folio companion app could reuse the existing Rust pipeline
  or call the worker over the network.

## KEPUB

- Kobo's own EPUB flavour: naming a file `.kepub.epub` triggers Kobo's
  WebKit-based rendering path with faster page turns and reading statistics.
  Source: https://github.com/kobolabs/epub-spec (Kobo's own labs repository,
  2026-12-30). A folio output variant could adopt this convention.

## Implications for folio

1. The worker's existing download response is already browser-compatible;
   the open problem is invocation friction (typing a long URL with query
   parameters on an e-ink keyboard), not file delivery.
2. Friction reducers, strongest first by leverage:
   a. Move typing off the device: a short, bookmarkable entry URL that
      serves a plain-HTML (no JavaScript) reading list the user fills from a
      phone or computer.
   b. Pairing-code push, the send.djazz.se pattern: the e-reader shows a
      short code, the phone submits the article URL, the download appears on
      the e-reader.
   c. Server-side push into an official cloud channel (Dropbox folder via
      the Dropbox API, or Kobo Cloud email for Stack subscribers): zero
      device browser use, but new credentials and external dependencies.
   d. Device modification (Cobalt app, NickelMenu command item, KOReader
      OPDS): one-time USB install, then a menu tap; voids no warranty by
      itself but is unsupported by Rakuten and carries brick risk if done
      wrong.
3. Model and firmware determine which channels exist at all (Dropbox needs
   FW >= 4.18; Cobalt needs a supported firmware branch, not 5.x; browser
   download behaviour varies by model).
