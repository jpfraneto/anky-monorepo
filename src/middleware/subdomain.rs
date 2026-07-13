use axum::extract::Request;
use axum::middleware::Next;
use axum::response::{IntoResponse, Redirect, Response};

/// Middleware that intercepts requests to pitch.anky.app, mirror.anky.app,
/// and ankycoin.com and serves the appropriate content.
pub async fn pitch_subdomain(req: Request, next: Next) -> Response {
    let host = req
        .headers()
        .get("host")
        .and_then(|h| h.to_str().ok())
        .unwrap_or("");

    // mirror.anky.app — Farcaster miniapp (public mirror)
    if host == "mirror.anky.app" || host == "www.mirror.anky.app" {
        let path = req.uri().path();

        // Farcaster manifest — use mirror-specific manifest
        if path == "/.well-known/farcaster.json" {
            let json = include_str!("../../static/mirror-farcaster.json");
            return (
                [(axum::http::header::CONTENT_TYPE, "application/json")],
                json,
            )
                .into_response();
        }

        // Serve static assets, API routes, and special endpoints normally
        if path.starts_with("/static/")
            || path.starts_with("/data/")
            || path.starts_with("/favicon")
            || path.starts_with("/assets/")
            || path.starts_with("/api/")
            || path == "/test"
            || path == "/image.png"
            || path == "/splash.png"
        {
            return next.run(req).await;
        }

        // Everything else gets the miniapp. Keep this uncached: Warpcast/Cloudflare can
        // otherwise hold an old inline template while the release binary is already new.
        let html = include_str!("../../templates/mirror_miniapp.html");
        // Per-mirror share URLs (?a=<artifact_id>) unfurl as launchable cards:
        // swap the default fc:miniapp embed for one pointing at that mirror's OG image.
        let html = match req
            .uri()
            .query()
            .and_then(|q| {
                q.split('&')
                    .find(|p| p.starts_with("a="))
                    .map(|p| p.trim_start_matches("a=").to_string())
            })
            .filter(|id| {
                !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            }) {
            Some(artifact_id) => {
                let meta = format!(
                    "<meta name=\"fc:miniapp\" content='{{\"version\":\"1\",\"imageUrl\":\"https://mirror.anky.app/api/og/{id}.png\",\"button\":{{\"title\":\"get my mirror\",\"action\":{{\"type\":\"launch_miniapp\",\"name\":\"anky mirror\",\"url\":\"https://mirror.anky.app/?a={id}\",\"splashImageUrl\":\"https://mirror.anky.app/assets/ui/seal_medallion.png\",\"splashBackgroundColor\":\"#120e1c\"}}}}}}' />",
                    id = artifact_id
                );
                let start = html.find("<!--FC_EMBED_META-->");
                let end = html.find("<!--/FC_EMBED_META-->");
                match (start, end) {
                    (Some(s), Some(e)) if e > s => {
                        format!(
                            "{}{}{}",
                            &html[..s],
                            meta,
                            &html[e + "<!--/FC_EMBED_META-->".len()..]
                        )
                    }
                    _ => html.to_string(),
                }
            }
            None => html.to_string(),
        };
        return (
            [
                (axum::http::header::CONTENT_TYPE, "text/html; charset=utf-8"),
                (
                    axum::http::header::CACHE_CONTROL,
                    "no-store, no-cache, must-revalidate, max-age=0",
                ),
                (axum::http::header::PRAGMA, "no-cache"),
                (axum::http::header::EXPIRES, "0"),
                (
                    axum::http::header::HeaderName::from_static("x-anky-mirror-version"),
                    "lazure-continuity-1",
                ),
            ],
            html,
        )
            .into_response();
    }

    // ankycoin.com — browser landing page only (no miniapp)
    if host == "ankycoin.com" || host == "www.ankycoin.com" {
        let path = req.uri().path();

        // Farcaster manifest (legacy — keep for existing frame references)
        if path == "/.well-known/farcaster.json" {
            let json = include_str!("../../static/ankycoin-farcaster.json");
            return (
                [(axum::http::header::CONTENT_TYPE, "application/json")],
                json,
            )
                .into_response();
        }

        // Serve static assets, API routes, and special endpoints normally
        if path.starts_with("/static/")
            || path.starts_with("/data/")
            || path.starts_with("/favicon")
            || path.starts_with("/api/")
            || path == "/image.png"
            || path == "/splash.png"
        {
            return next.run(req).await;
        }

        // Everything else gets the landing page (browser-only, no miniapp)
        let html = include_str!("../../templates/ankycoin_landing.html");
        return axum::response::Html(html).into_response();
    }

    if host == "newlanding.anky.app" || host == "www.newlanding.anky.app" {
        let path = req.uri().path();

        if path.starts_with("/newlanding")
            || path.starts_with("/static/")
            || path.starts_with("/data/")
            || path.starts_with("/api/")
            || path.starts_with("/mobile")
            || path.starts_with("/favicon")
            || path.starts_with("/.well-known/")
            || path == "/sw.js"
            || path == "/health"
            || path == "/api/health"
            || path == "/image.png"
            || path == "/splash.png"
        {
            return next.run(req).await;
        }

        let html = crate::routes::pages::load_newlanding_html().await;
        return axum::response::Html(html).into_response();
    }

    if host.starts_with("pitch.anky.app") {
        // For the PDF route itself, let it through
        if req.uri().path() == "/pitch-deck.pdf" {
            return next.run(req).await;
        }
        // Everything else on pitch.anky.app redirects to the PDF
        return Redirect::temporary("/pitch-deck.pdf").into_response();
    }

    next.run(req).await
}
