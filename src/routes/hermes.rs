use axum::{
    body::{Body, Bytes},
    extract::{Path as AxumPath, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

use crate::state::AppState;

const BRIDGE_BASE: &str = "http://127.0.0.1:8891";

#[derive(Debug, Deserialize)]
pub struct HermesPromptRequest {
    pub prompt: String,
    #[serde(default)]
    pub mode: Option<String>,
    #[serde(default)]
    pub tag: Option<String>,
    #[serde(default)]
    pub system: Option<String>,
    #[serde(default)]
    pub max_tokens: Option<u32>,
    #[serde(default)]
    pub temperature: Option<f32>,
    #[serde(default)]
    pub allow_mutation: Option<bool>,
}

#[derive(Debug, Serialize)]
struct HermesError<'a> {
    ok: bool,
    error: &'a str,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct HermesTaskRecord {
    task_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    idempotency_key: Option<String>,
    status: String,
    mode: String,
    tag: String,
    prompt: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    response: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

fn task_store_dir() -> PathBuf {
    std::env::var("ANKY_HERMES_TASK_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("data/hermes-tasks"))
}

fn safe_idempotency_filename(key: &str) -> String {
    let digest = <sha2::Sha256 as sha2::Digest>::digest(key.as_bytes());
    format!("idem_{}.txt", hex::encode(digest))
}

fn task_file(dir: &Path, task_id: &str) -> PathBuf {
    dir.join(format!("{}.json", task_id))
}

fn read_task_record(dir: &Path, task_id: &str) -> Result<HermesTaskRecord, String> {
    let path = task_file(dir, task_id);
    let text = std::fs::read_to_string(path).map_err(|_| "task not found".to_string())?;
    serde_json::from_str(&text).map_err(|err| format!("invalid task record: {err}"))
}

fn write_task_record(dir: &Path, record: &HermesTaskRecord) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|err| format!("create task dir failed: {err}"))?;
    let text = serde_json::to_string_pretty(record)
        .map_err(|err| format!("serialize task failed: {err}"))?;
    std::fs::write(task_file(dir, &record.task_id), text)
        .map_err(|err| format!("write task failed: {err}"))
}

fn normalize_agent_tag(req: &HermesPromptRequest) -> String {
    let mut tag = req
        .tag
        .as_deref()
        .unwrap_or("FEATURE_IDEA")
        .trim()
        .to_ascii_uppercase();

    let mutating = matches!(tag.as_str(), "EVOLVE" | "BUG" | "CONFIG");
    if mutating && req.allow_mutation != Some(true) {
        tag = "FEATURE_IDEA".to_string();
    }
    tag
}

fn create_task_record(
    dir: &Path,
    idempotency_key: Option<&str>,
    req: &HermesPromptRequest,
) -> Result<HermesTaskRecord, String> {
    std::fs::create_dir_all(dir).map_err(|err| format!("create task dir failed: {err}"))?;

    if let Some(key) = idempotency_key.map(str::trim).filter(|key| !key.is_empty()) {
        let idempotency_path = dir.join(safe_idempotency_filename(key));
        if let Ok(task_id) = std::fs::read_to_string(&idempotency_path) {
            return read_task_record(dir, task_id.trim());
        }
    }

    let now = Utc::now();
    let task_id = format!("task_{}", uuid::Uuid::new_v4().simple());
    let record = HermesTaskRecord {
        task_id: task_id.clone(),
        idempotency_key: idempotency_key
            .map(str::trim)
            .filter(|key| !key.is_empty())
            .map(str::to_string),
        status: "queued".to_string(),
        mode: req.mode.as_deref().unwrap_or("agent").to_ascii_lowercase(),
        tag: normalize_agent_tag(req),
        prompt: req.prompt.clone(),
        response: None,
        error: None,
        created_at: now,
        updated_at: now,
    };
    write_task_record(dir, &record)?;

    if let Some(key) = record.idempotency_key.as_deref() {
        let idempotency_path = dir.join(safe_idempotency_filename(key));
        let _ = std::fs::write(idempotency_path, &task_id);
    }

    Ok(record)
}

fn task_poll_body(record: &HermesTaskRecord) -> Value {
    match record.status.as_str() {
        "done" => json!({
            "ok": true,
            "task_id": record.task_id,
            "status": "done",
            "response": record.response.clone().unwrap_or_default()
        }),
        "error" => json!({
            "ok": false,
            "task_id": record.task_id,
            "status": "error",
            "error": record.error.clone().unwrap_or_else(|| "task failed".to_string())
        }),
        status => json!({
            "ok": true,
            "task_id": record.task_id,
            "status": status
        }),
    }
}

async fn run_queued_task(dir: PathBuf, task_id: String) {
    let mut record = match read_task_record(&dir, &task_id) {
        Ok(record) => record,
        Err(err) => {
            tracing::error!("Hermes task {} disappeared before run: {}", task_id, err);
            return;
        }
    };

    if matches!(record.status.as_str(), "done" | "error") {
        return;
    }

    if record.status != "running" {
        record.status = "running".to_string();
        record.updated_at = Utc::now();
        if let Err(err) = write_task_record(&dir, &record) {
            tracing::error!("failed to mark Hermes task {} running: {}", task_id, err);
        }
    }

    let body = json!({
        "tag": record.tag,
        "content": record.prompt,
        "source_tweet_id": record.task_id,
        "author": "api:hermes.anky.app"
    });

    let result = reqwest::Client::new()
        .post(format!("{BRIDGE_BASE}/task"))
        .json(&body)
        .timeout(std::time::Duration::from_secs(260))
        .send()
        .await;

    let mut latest = read_task_record(&dir, &task_id).unwrap_or(record);
    latest.updated_at = Utc::now();

    match result {
        Ok(resp) => {
            let status = resp.status();
            let body = resp.json::<Value>().await.unwrap_or_else(|_| json!({}));
            if status.is_success() {
                latest.status = "done".to_string();
                latest.response = body
                    .get("summary")
                    .and_then(Value::as_str)
                    .map(str::to_string)
                    .or_else(|| Some(body.to_string()));
                latest.error = None;
            } else {
                latest.status = "error".to_string();
                latest.error = Some(format!("hermes bridge returned {}: {}", status, body));
            }
        }
        Err(err) => {
            latest.status = "error".to_string();
            latest.error = Some(format!("hermes bridge agent request failed: {err}"));
        }
    }

    if let Err(err) = write_task_record(&dir, &latest) {
        tracing::error!("failed to persist Hermes task {} result: {}", task_id, err);
    }
}

fn json_error(status: StatusCode, error: &'static str) -> (StatusCode, Json<Value>) {
    (status, Json(json!(HermesError { ok: false, error })))
}

fn authorized(headers: &HeaderMap) -> Result<(), (StatusCode, Json<Value>)> {
    let expected = std::env::var("ANKY_HERMES_API_TOKEN").unwrap_or_default();
    if expected.trim().is_empty() {
        return Err(json_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "ANKY_HERMES_API_TOKEN is not configured",
        ));
    }

    let bearer = headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|h| h.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "));
    let api_key = headers.get("x-api-key").and_then(|h| h.to_str().ok());

    if bearer == Some(expected.as_str()) || api_key == Some(expected.as_str()) {
        Ok(())
    } else {
        Err(json_error(StatusCode::UNAUTHORIZED, "unauthorized"))
    }
}

pub async fn health() -> Json<Value> {
    Json(json!({
        "ok": true,
        "service": "anky-hermes-api",
        "endpoints": [
            "POST /v1/chat/completions",
            "POST /prompt",
            "POST /api/prompt",
            "POST /v1/prompt",
            "POST /v1/tasks",
            "GET /v1/tasks/:task_id"
        ],
        "zdr": {
            "enabled": true,
            "scope": "OpenAI-compatible /v1/chat/completions proxy",
            "notes": "Requests are proxied directly to local llama.cpp. This route does not persist request bodies, response bodies, prompts, completions, or use them for training."
        }
    }))
}

pub async fn chat_completions(
    State(_state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if let Err(err) = authorized(&headers) {
        return err.into_response();
    }

    let content_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("application/json");

    let upstream = reqwest::Client::new()
        .post("http://127.0.0.1:8080/v1/chat/completions")
        .header(reqwest::header::CONTENT_TYPE, content_type)
        .body(body)
        .timeout(std::time::Duration::from_secs(900))
        .send()
        .await;

    let upstream = match upstream {
        Ok(resp) => resp,
        Err(err) => {
            tracing::warn!("poiesis llm upstream unavailable: {}", err);
            return json_error(StatusCode::BAD_GATEWAY, "poiesis llm upstream unavailable")
                .into_response();
        }
    };

    let status = StatusCode::from_u16(upstream.status().as_u16())
        .unwrap_or(StatusCode::BAD_GATEWAY);
    let mut builder = Response::builder()
        .status(status)
        .header(header::CACHE_CONTROL, "no-store");

    if let Some(content_type) = upstream.headers().get(reqwest::header::CONTENT_TYPE) {
        if let Ok(content_type) = content_type.to_str() {
            builder = builder.header(header::CONTENT_TYPE, content_type);
        }
    }

    builder
        .body(Body::from_stream(upstream.bytes_stream()))
        .unwrap_or_else(|_| json_error(StatusCode::BAD_GATEWAY, "poiesis llm response failed").into_response())
}

pub async fn create_task(
    State(_state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<HermesPromptRequest>,
) -> (StatusCode, Json<Value>) {
    if let Err(err) = authorized(&headers) {
        return err;
    }

    let prompt = req.prompt.trim();
    if prompt.is_empty() {
        return json_error(StatusCode::BAD_REQUEST, "prompt is required");
    }
    if prompt.len() > 24_000 {
        return json_error(StatusCode::PAYLOAD_TOO_LARGE, "prompt is too long");
    }

    let mode = req.mode.as_deref().unwrap_or("agent").to_ascii_lowercase();
    if mode != "agent" {
        return json_error(StatusCode::BAD_REQUEST, "mode must be 'agent'");
    }

    let idempotency_key = headers
        .get("idempotency-key")
        .and_then(|h| h.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let dir = task_store_dir();
    let record = match create_task_record(&dir, idempotency_key, &req) {
        Ok(record) => record,
        Err(err) => {
            tracing::error!("failed to create Hermes task: {}", err);
            return json_error(StatusCode::INTERNAL_SERVER_ERROR, "failed to create task");
        }
    };

    let response_status = record.status.clone();
    if record.status == "queued" && record.response.is_none() && record.error.is_none() {
        let mut running_record = record.clone();
        running_record.status = "running".to_string();
        running_record.updated_at = Utc::now();
        if let Err(err) = write_task_record(&dir, &running_record) {
            tracing::error!(
                "failed to mark Hermes task {} running: {}",
                running_record.task_id,
                err
            );
        }
        let task_id = record.task_id.clone();
        tokio::spawn(async move {
            run_queued_task(dir, task_id).await;
        });
    }

    (
        StatusCode::ACCEPTED,
        Json(json!({
            "ok": true,
            "task_id": record.task_id,
            "idempotency_key": record.idempotency_key,
            "status": response_status
        })),
    )
}

pub async fn get_task(
    State(_state): State<AppState>,
    headers: HeaderMap,
    AxumPath(task_id): AxumPath<String>,
) -> (StatusCode, Json<Value>) {
    if let Err(err) = authorized(&headers) {
        return err;
    }

    let dir = task_store_dir();
    match read_task_record(&dir, &task_id) {
        Ok(record) => (StatusCode::OK, Json(task_poll_body(&record))),
        Err(_) => json_error(StatusCode::NOT_FOUND, "task not found"),
    }
}

pub async fn prompt(
    State(_state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<HermesPromptRequest>,
) -> (StatusCode, Json<Value>) {
    if let Err(err) = authorized(&headers) {
        return err;
    }

    let prompt = req.prompt.trim();
    if prompt.is_empty() {
        return json_error(StatusCode::BAD_REQUEST, "prompt is required");
    }
    if prompt.len() > 24_000 {
        return json_error(StatusCode::PAYLOAD_TOO_LARGE, "prompt is too long");
    }

    let mode = req.mode.as_deref().unwrap_or("agent").to_ascii_lowercase();
    match mode.as_str() {
        "chat" => run_chat(req).await,
        "agent" => run_agent(req).await,
        _ => json_error(StatusCode::BAD_REQUEST, "mode must be 'agent' or 'chat'"),
    }
}

async fn run_chat(req: HermesPromptRequest) -> (StatusCode, Json<Value>) {
    let client = reqwest::Client::new();
    let mut messages = Vec::new();
    if let Some(system) = req
        .system
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        messages.push(json!({ "role": "system", "content": system }));
    } else {
        messages.push(json!({
            "role": "system",
            "content": "You are Anky/Hermes on poiesis. Be direct, useful, and concise. Never reveal secrets."
        }));
    }
    messages.push(json!({ "role": "user", "content": req.prompt }));

    let body = json!({
        "messages": messages,
        "max_tokens": req.max_tokens.unwrap_or(1200).min(4000),
        "temperature": req.temperature.unwrap_or(0.7),
    });

    match client
        .post(format!("{BRIDGE_BASE}/v1/chat/completions"))
        .json(&body)
        .timeout(std::time::Duration::from_secs(130))
        .send()
        .await
    {
        Ok(resp) => {
            let status = resp.status();
            let body = resp.json::<Value>().await.unwrap_or_else(|_| json!({}));
            (
                status,
                Json(json!({ "ok": status.is_success(), "mode": "chat", "response": body })),
            )
        }
        Err(_) => json_error(StatusCode::BAD_GATEWAY, "hermes bridge chat request failed"),
    }
}

async fn run_agent(req: HermesPromptRequest) -> (StatusCode, Json<Value>) {
    let mut tag = req
        .tag
        .as_deref()
        .unwrap_or("FEATURE_IDEA")
        .trim()
        .to_ascii_uppercase();

    let mutating = matches!(tag.as_str(), "EVOLVE" | "BUG" | "CONFIG");
    if mutating && req.allow_mutation != Some(true) {
        tag = "FEATURE_IDEA".to_string();
    }

    let body = json!({
        "tag": tag,
        "content": req.prompt,
        "source_tweet_id": "api-hermes-anky-app",
        "author": "api:hermes.anky.app"
    });

    let client = reqwest::Client::new();
    match client
        .post(format!("{BRIDGE_BASE}/task"))
        .json(&body)
        .timeout(std::time::Duration::from_secs(260))
        .send()
        .await
    {
        Ok(resp) => {
            let status = resp.status();
            let body = resp.json::<Value>().await.unwrap_or_else(|_| json!({}));
            (
                status,
                Json(json!({ "ok": status.is_success(), "mode": "agent", "response": body })),
            )
        }
        Err(_) => json_error(
            StatusCode::BAD_GATEWAY,
            "hermes bridge agent request failed",
        ),
    }
}

#[cfg(test)]
mod async_task_tests {
    use super::*;
    use std::path::PathBuf;

    fn test_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "anky-hermes-task-test-{}-{}",
            name,
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn idempotency_key_reuses_same_task_id() {
        let dir = test_dir("idempotency");
        let req = HermesPromptRequest {
            prompt: "research x402".to_string(),
            mode: Some("agent".to_string()),
            tag: Some("FEATURE_IDEA".to_string()),
            system: None,
            max_tokens: None,
            temperature: None,
            allow_mutation: None,
        };

        let first = create_task_record(&dir, Some("client-key-1"), &req).unwrap();
        let second = create_task_record(&dir, Some("client-key-1"), &req).unwrap();

        assert_eq!(first.task_id, second.task_id);
        assert_eq!(second.status, "queued");
    }

    #[test]
    fn completed_task_poll_response_contains_final_agent_output() {
        let dir = test_dir("done-response");
        let record = HermesTaskRecord {
            task_id: "task_testdone".to_string(),
            idempotency_key: Some("done-key".to_string()),
            status: "done".to_string(),
            mode: "agent".to_string(),
            tag: "FEATURE_IDEA".to_string(),
            prompt: "prompt".to_string(),
            response: Some("final agent output here".to_string()),
            error: None,
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        };
        write_task_record(&dir, &record).unwrap();

        let body = task_poll_body(&record);
        assert_eq!(body["ok"], true);
        assert_eq!(body["task_id"], "task_testdone");
        assert_eq!(body["status"], "done");
        assert_eq!(body["response"], "final agent output here");
    }
}
