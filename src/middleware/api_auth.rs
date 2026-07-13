use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::middleware::Next;
use axum::response::{IntoResponse, Json, Response};
use serde_json::json;

use crate::db::queries;
use crate::state::AppState;

pub async fn require_api_key(
    State(state): State<AppState>,
    mut req: Request,
    next: Next,
) -> Response {
    let api_key = req
        .headers()
        .get("X-API-Key")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());

    let api_key = match api_key {
        Some(k) if k.starts_with("anky_") && k.len() == 37 => k,
        _ => {
            return (
                StatusCode::UNAUTHORIZED,
                Json(json!({
                    "error": "missing or invalid API key",
                    "hint": "set X-API-Key header with your anky_ key. get one at https://poiesis.anky.app/api/v1/register"
                })),
            )
                .into_response();
        }
    };

    // Validate key exists and is active
    let db = match crate::db::conn(&state.db) {
        Ok(db) => db,
        Err(e) => {
            tracing::error!("database pool error: {}", e);
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": "database unavailable" })),
            )
                .into_response();
        }
    };
    match queries::get_api_key(&db, &api_key) {
        Ok(Some(key_record)) if key_record.is_active => {
            req.extensions_mut().insert(ApiKeyInfo { key: api_key });
            drop(db);
            next.run(req).await
        }
        _ => (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "invalid API key" })),
        )
            .into_response(),
    }
}

#[derive(Clone, Debug)]
pub struct ApiKeyInfo {
    pub key: String,
}

/// Non-rejecting API key middleware. If a valid key is present, injects ApiKeyInfo
/// into request extensions. If no key or invalid key, continues without it.
pub async fn optional_api_key(
    State(state): State<AppState>,
    mut req: Request,
    next: Next,
) -> Response {
    let api_key = req
        .headers()
        .get("X-API-Key")
        .and_then(|v| v.to_str().ok())
        .filter(|s| s.starts_with("anky_") && s.len() == 37)
        .map(|s| s.to_string());

    if let Some(key) = api_key {
        let db = match crate::db::conn(&state.db) {
            Ok(db) => db,
            Err(e) => {
                tracing::error!("database pool error: {}", e);
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(json!({ "error": "database unavailable" })),
                )
                    .into_response();
            }
        };
        if let Ok(Some(key_record)) = queries::get_api_key(&db, &key) {
            if key_record.is_active {
                req.extensions_mut().insert(ApiKeyInfo { key });
            }
        }
        drop(db);
    }

    next.run(req).await
}
