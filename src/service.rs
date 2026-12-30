//! Platform-neutral entry points for turning one article URL into EPUB bytes.
//!
//! The CLI writes the bytes to a file; the Cloudflare Worker returns them in
//! an HTTP response. PDF bytes are rendered by printpdf on native targets
//! only; on wasm32 the caller renders the composed XHTML with the Workers
//! Browser Rendering binding instead.

use crate::error::Error;
use crate::fetch;
use crate::format::Format;
use crate::publish;
use crate::slug::slug_from_title;
#[cfg(target_arch = "wasm32")]
use std::future::Future;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::JsFuture;

pub use crate::images::EmbeddedImage;
pub use crate::meta::PageMeta;
pub use crate::toc::Section;

/// One composed article: metadata plus every representation the formats need.
pub struct Composed {
    pub title: String,
    pub meta: PageMeta,
    /// EPUB XHTML document for the chapter.
    pub xhtml: String,
    /// Sanitized HTML with image hrefs, before the EPUB XHTML wrapper.
    pub anchored: String,
    pub images: Vec<EmbeddedImage>,
    pub outline: Vec<Section>,
    /// Absent for PDF. That format has no cover and does not fetch share images.
    pub(crate) cover: Option<crate::cover::Cover>,
}

/// A web request: which article, which format.
pub struct RenderRequest {
    pub url: String,
    pub format: Format,
    pub verbose: bool,
}

/// A finished file, ready to return or to write.
pub struct Rendered {
    pub bytes: Vec<u8>,
    pub file_name: String,
    pub title: String,
    pub format: Format,
}

pub fn require_http_url(raw: &str) -> Result<url::Url, Error> {
    let url = url::Url::parse(raw).map_err(|_| Error::Usage(format!("invalid url: {raw}")))?;
    if url.scheme() != "http" && url.scheme() != "https" {
        return Err(Error::Usage("url must use http or https".to_string()));
    }
    if url.host_str().is_none() {
        return Err(Error::Usage(format!("invalid url: {raw}")));
    }
    Ok(url)
}

/// `require_http_url` plus a host policy for public-facing services such as
/// the Cloudflare Worker: loopback, link-local (including the
/// 169.254.169.254 metadata address), private, CGNAT, multicast, unspecified,
/// or documentation IP ranges, and localhost-style domain names are rejected.
/// The private CLI keeps the looser `require_http_url`.
pub fn require_public_http_url(raw: &str) -> Result<url::Url, Error> {
    let url = require_http_url(raw)?;
    let host = url.host_str().unwrap_or_default();
    if !url.host().is_some_and(host_is_public) {
        return Err(Error::Usage(format!("url host is not public: {host}")));
    }
    Ok(url)
}

fn host_is_public(host: url::Host<&str>) -> bool {
    match host {
        url::Host::Domain(domain) => {
            let lower = domain.to_ascii_lowercase();
            let lower = lower.trim_end_matches('.');
            !lower.is_empty()
                && !(lower == "localhost"
                    || lower.ends_with(".localhost")
                    || lower.ends_with(".local")
                    || lower.ends_with(".internal")
                    || lower.ends_with(".home.arpa"))
        }
        url::Host::Ipv4(ip) => ipv4_is_public(ip),
        url::Host::Ipv6(ip) => ipv6_is_public(ip),
    }
}

const NON_PUBLIC_IPV4: &[(u32, u8)] = &[
    (0x0000_0000, 8),
    (0x0a00_0000, 8),
    (0x6440_0000, 10),
    (0x7f00_0000, 8),
    (0xa9fe_0000, 16),
    (0xac10_0000, 12),
    (0xc000_0000, 24),
    (0xc000_0200, 24),
    (0xc058_6300, 24),
    (0xc0a8_0000, 16),
    (0xc612_0000, 15),
    (0xc633_6400, 24),
    (0xcb00_7100, 24),
    (0xe000_0000, 4),
    (0xf000_0000, 4),
];

fn ipv4_is_public(ip: std::net::Ipv4Addr) -> bool {
    let address = u32::from(ip);
    !NON_PUBLIC_IPV4.iter().any(|(network, prefix)| {
        let mask = u32::MAX << (32 - u32::from(*prefix));
        address & mask == network & mask
    })
}

fn ipv6_is_public(ip: std::net::Ipv6Addr) -> bool {
    if ip.is_loopback() || ip.is_unspecified() || ip.is_multicast() {
        return false;
    }
    let segments = ip.segments();
    if segments[..6].iter().all(|&segment| segment == 0)
        || segments[0] & 0xffc0 == 0xfe80
        || segments[0] & 0xfe00 == 0xfc00
        || segments[0] & 0xffc0 == 0xfec0
        || segments[0] == 0x0100 && segments[1..4].iter().all(|&segment| segment == 0)
        || segments[0] == 0x0064 && segments[1] == 0xff9b && segments[2] == 1
        || segments[0] == 0x2001
            && (segments[1] == 0
                || segments[1] == 0x0db8
                || segments[1] & 0xfff0 == 0x0010
                || segments[1] & 0xfff0 == 0x0020
                || segments[1] == 2 && segments[2] == 0)
        || segments[0] == 0x2002
        || segments[0] == 0x3fff && segments[1] & 0xf000 == 0
        || segments[0] == 0x5f00
    {
        return false;
    }
    let mapped = segments[..5].iter().all(|&segment| segment == 0) && segments[5] == 0xffff;
    let nat64 = segments[0] == 0x0064
        && segments[1] == 0xff9b
        && segments[2..6].iter().all(|&segment| segment == 0);
    if mapped || nat64 {
        let embedded = std::net::Ipv4Addr::from([
            (segments[6] >> 8) as u8,
            segments[6] as u8,
            (segments[7] >> 8) as u8,
            segments[7] as u8,
        ]);
        return ipv4_is_public(embedded);
    }
    true
}

const COMPOSITION_TIMEOUT_MS: u32 = 60_000;

#[cfg(not(target_arch = "wasm32"))]
async fn bounded<F: std::future::Future>(future: F, millis: u32) -> Option<F::Output> {
    tokio::time::timeout(std::time::Duration::from_millis(u64::from(millis)), future)
        .await
        .ok()
}

#[cfg(target_arch = "wasm32")]
async fn bounded<F: Future>(future: F, millis: u32) -> Option<F::Output> {
    let timeout = JsFuture::from(timeout_promise(millis));
    futures_util::pin_mut!(future);
    futures_util::pin_mut!(timeout);
    match futures_util::future::select(future, timeout).await {
        futures_util::future::Either::Left((output, _)) => Some(output),
        futures_util::future::Either::Right(_) => None,
    }
}

#[cfg(target_arch = "wasm32")]
fn timeout_promise(millis: u32) -> js_sys::Promise {
    let global = js_sys::global();
    let Ok(set_timeout) =
        js_sys::Reflect::get(&global, &wasm_bindgen::JsValue::from_str("setTimeout"))
    else {
        return js_sys::Promise::new(&mut |_, _| {});
    };
    let set_timeout: &js_sys::Function = set_timeout.unchecked_ref();
    js_sys::Promise::new(&mut |_resolve, reject| {
        let reject: js_sys::Function = reject.unchecked_into();
        let on_elapsed = wasm_bindgen::closure::Closure::once_into_js(move || {
            let _ = reject.call1(
                &wasm_bindgen::JsValue::NULL,
                &wasm_bindgen::JsValue::from_str("composition timed out"),
            );
        });
        let _ = set_timeout.call2(&global, &on_elapsed, &wasm_bindgen::JsValue::from(millis));
    })
}

/// Fetch and compose the article without writing any file.
pub async fn compose_url(req: &RenderRequest) -> Result<Composed, Error> {
    let typed = require_http_url(&req.url)?;
    let result = bounded(compose_typed(req, typed), COMPOSITION_TIMEOUT_MS).await;
    match result {
        Some(result) => result,
        None => Err(Error::Fetch {
            url: req.url.clone(),
            reason: "composition timed out".to_string(),
        }),
    }
}

async fn compose_typed(req: &RenderRequest, typed: url::Url) -> Result<Composed, Error> {
    let http = fetch::client()?;
    let page = fetch::fetch_html(&http, &typed, req.verbose).await?;
    publish::choose_source(&http, &page, &typed, req.format, req.verbose).await
}

/// `<slug>.<ext>` for the article title, the same name the CLI writes.
pub fn file_name(title: &str, format: Format) -> Result<String, Error> {
    let slug = slug_from_title(title).ok_or(Error::BadSlug)?;
    Ok(format!("{slug}.{}", format.extension()))
}

/// Fetch the article and produce the whole file in memory.
pub async fn render(req: RenderRequest) -> Result<Rendered, Error> {
    let composed = compose_url(&req).await?;
    let file_name = file_name(&composed.title, req.format)?;
    let (title, bytes) = render_composed(composed, req.format).await?;
    Ok(Rendered {
        file_name,
        title,
        bytes,
        format: req.format,
    })
}

/// Render bytes for an already-composed article. The CLI uses this with an
/// explicit output path, where a title-based file name is never needed (and
/// must not fail the run for an unslugifiable title).
pub(crate) async fn render_composed(
    composed: Composed,
    format: Format,
) -> Result<(String, Vec<u8>), Error> {
    let title = composed.title.clone();
    let bytes = match format {
        Format::Epub => publish::epub_bytes(&composed)?,
        Format::Pdf => pdf_bytes(composed).await?,
    };
    Ok((title, bytes))
}

/// printpdf rendering is synchronous CPU work; keep it off the runtime thread.
#[cfg(not(target_arch = "wasm32"))]
async fn pdf_bytes(composed: Composed) -> Result<Vec<u8>, Error> {
    tokio::task::spawn_blocking(move || publish::pdf_bytes(&composed))
        .await
        .map_err(|err| Error::Unsupported(format!("pdf render task failed: {err}")))?
}

#[cfg(target_arch = "wasm32")]
async fn pdf_bytes(_composed: Composed) -> Result<Vec<u8>, Error> {
    Err(Error::Unsupported(
        "pdf is rendered by the worker's Browser Rendering binding".to_string(),
    ))
}

#[cfg(test)]
mod tests {
    use super::{bounded, file_name, require_public_http_url};
    use crate::Format;

    #[test]
    fn require_public_http_url_rejects_non_public_hosts() {
        for raw in [
            "http://127.0.0.1/x",
            "http://[::1]/x",
            "http://169.254.169.254/latest/meta-data",
            "http://10.0.0.5/x",
            "http://192.168.1.1/x",
            "http://172.16.0.1/x",
            "http://100.64.0.1/x",
            "http://0.0.0.0/x",
            "http://[fe80::1]/x",
            "http://[fc00::1]/x",
            "http://[::ffff:127.0.0.1]/x",
            "http://[64:ff9b::10.0.0.5]/x",
            "http://[100::1]/x",
            "http://[2001:2::1]/x",
            "http://[2002:7f00:1::]/x",
            "http://[fec0::1]/x",
            "http://[3fff::1]/x",
            "http://[5f00::1]/x",
            "http://[64:ff9b:1::1]/x",
            "http://localhost/x",
            "http://localhost./x",
            "http://foo.localhost/x",
            "http://foo.localhost./x",
            "http://printer.local/x",
            "http://printer.local./x",
            "http://nas.internal/x",
            "http://nas.internal./x",
            "http://0.0.0.1/x",
            "http://192.0.0.1/x",
            "http://192.88.99.1/x",
            "http://198.18.0.1/x",
            "http://198.19.255.255/x",
            "http://240.0.0.1/x",
            "http://255.255.255.254/x",
            "ftp://example.com/x",
            "file:///etc/passwd",
        ] {
            assert!(
                require_public_http_url(raw).is_err(),
                "{raw} must be rejected"
            );
        }
    }

    #[test]
    fn require_public_http_url_accepts_public_hosts() {
        for raw in [
            "https://example.com/article",
            "https://example.com./article",
            "http://8.8.8.8/x",
            "http://198.20.0.1/x",
            "http://223.255.255.255/x",
            "https://[2606:4700:4700::1111]/x",
        ] {
            assert!(
                require_public_http_url(raw).is_ok(),
                "{raw} must be accepted"
            );
        }
    }

    #[test]
    fn require_http_url_stays_loose_for_the_cli() {
        // The private CLI may fetch loopback/local test servers; only the
        // public Worker path applies `require_public_http_url`.
        for raw in ["http://127.0.0.1:8080/x", "http://localhost/x"] {
            assert!(
                super::require_http_url(raw).is_ok(),
                "{raw} must stay allowed"
            );
        }
        assert!(super::require_http_url("ftp://example.com/x").is_err());
    }

    #[tokio::test]
    async fn bounded_returns_timely_output() {
        assert_eq!(bounded(async { 7 }, 1_000).await, Some(7));
    }

    #[tokio::test]
    async fn bounded_cancels_the_future_on_timeout() {
        use std::cell::Cell;
        use std::rc::Rc;

        struct Cancelled(Rc<Cell<bool>>);

        impl Drop for Cancelled {
            fn drop(&mut self) {
                self.0.set(true);
            }
        }

        let cancelled = Rc::new(Cell::new(false));
        let flag = Rc::clone(&cancelled);
        let output = bounded(
            async move {
                let _guard = Cancelled(flag);
                tokio::time::sleep(std::time::Duration::from_secs(60)).await;
            },
            1,
        )
        .await;
        assert_eq!(output, None);
        assert!(cancelled.get());
    }

    #[test]
    fn file_name_slugs_the_title() {
        assert_eq!(
            file_name("Caf\u{e9} Story!", Format::Epub).unwrap(),
            "caf\u{e9}-story.epub"
        );
        assert!(file_name("!!!", Format::Pdf).is_err());
    }
}
