use crate::error::AppError;
use crate::state::AppState;
use axum::extract::State;
use axum::response::sse::{Event, Sse};
use axum::response::{Html, Json};
use futures::stream::Stream;
use serde_json::json;
use std::convert::Infallible;

const MIRROR_MAX_SUPPLY: i64 = 888;
const MIRROR_IMAGE_ESTIMATE_USD: f64 = 0.04;
const MIRROR_FULL_PRICE_ETH: f64 = 0.0037;

pub async fn dashboard(State(state): State<AppState>) -> Result<Html<String>, AppError> {
    let gpu = state.gpu_status.read().await;

    // Load recent summaries for initial render
    let summaries: Vec<serde_json::Value> = {
        let db = crate::db::conn(&state.db)?;
        let mut stmt = db
            .prepare(
                "SELECT id, created_at, period_start, period_end, summary
             FROM system_summaries
             ORDER BY created_at DESC
             LIMIT 20",
            )
            .unwrap_or_else(|_| panic!("summaries query"));
        let rows = stmt
            .query_map(crate::params![], |row| {
                Ok(serde_json::json!({
                    "id": row.get::<_, String>(0)?,
                    "created_at": row.get::<_, String>(1)?,
                    "period_start": row.get::<_, String>(2)?,
                    "period_end": row.get::<_, String>(3)?,
                    "summary": row.get::<_, String>(4)?,
                }))
            })
            .unwrap_or_else(|_| panic!("summaries query_map"));
        rows.filter_map(|r| r.ok()).collect()
    };

    let mut ctx = tera::Context::new();
    ctx.insert("gpu_status", &gpu.to_string());
    ctx.insert("summaries", &summaries);
    ctx.insert("mirror_stats", &build_mirror_stats(&state)?);
    let html = state.tera.render("dashboard.html", &ctx)?;
    Ok(Html(html))
}

fn count_i64(conn: &crate::db::Connection, sql: &str) -> i64 {
    conn.query_row(sql, crate::params![], |row| row.get::<_, i64>(0))
        .unwrap_or(0)
}

fn sum_f64(conn: &crate::db::Connection, sql: &str) -> f64 {
    conn.query_row(sql, crate::params![], |row| row.get::<_, f64>(0))
        .unwrap_or(0.0)
}

fn build_mirror_stats(state: &AppState) -> Result<serde_json::Value, AppError> {
    let db = crate::db::conn(&state.db)?;

    let reflections_total = count_i64(&db, "SELECT COUNT(*) FROM mirror_text_reflections");
    let artifacts_total = count_i64(&db, "SELECT COUNT(*) FROM mirror_artifacts");
    let artifacts_ready = count_i64(
        &db,
        "SELECT COUNT(*) FROM mirror_artifacts WHERE image_path IS NOT NULL",
    );
    let unique_fids = count_i64(
        &db,
        "SELECT COUNT(DISTINCT fid) FROM mirror_text_reflections",
    );
    let notifications = count_i64(&db, "SELECT COUNT(*) FROM farcaster_notification_tokens");
    let minted_total = crate::db::queries::count_minted_mirrors(&db).unwrap_or(0);
    let remaining = (MIRROR_MAX_SUPPLY - minted_total).max(0);

    let tracked_image_cost = sum_f64(
        &db,
        "SELECT COALESCE(SUM(cost_usd), 0) FROM cost_records WHERE service = 'openai_image' AND model = 'gpt-image-2' AND related_id IN (SELECT id FROM mirror_artifacts)",
    );
    let tracked_total_cost = sum_f64(&db, "SELECT COALESCE(SUM(cost_usd), 0) FROM cost_records");
    let tracked_revenue_usd = sum_f64(&db, "SELECT COALESCE(SUM(amount_usd), 0) FROM generation_records WHERE status IN ('completed', 'complete', 'paid', 'success')");
    let untracked_ready_images = count_i64(
        &db,
        "SELECT COUNT(*) FROM mirror_artifacts a WHERE a.image_path IS NOT NULL AND NOT EXISTS (SELECT 1 FROM cost_records c WHERE c.related_id = a.id AND c.service = 'openai_image')",
    );
    let estimated_untracked_image_cost = untracked_ready_images as f64 * MIRROR_IMAGE_ESTIMATE_USD;
    let estimated_total_mirror_image_cost = tracked_image_cost + estimated_untracked_image_cost;
    let estimated_mirror_revenue_eth = minted_total as f64 * MIRROR_FULL_PRICE_ETH;

    let recent_artifacts: Vec<serde_json::Value> = {
        let mut stmt = db.prepare(
            "SELECT a.id, a.fid, COALESCE(t.username, ''), a.image_model, a.image_path, a.created_at,
                    COALESCE((SELECT SUM(c.cost_usd) FROM cost_records c WHERE c.related_id = a.id), 0)
             FROM mirror_artifacts a
             LEFT JOIN mirror_text_reflections t ON t.id = a.reflection_id
             ORDER BY a.created_at DESC
             LIMIT 8",
        )?;
        let rows = stmt.query_map(crate::params![], |row| {
            Ok(json!({
                "id": row.get::<_, String>(0)?,
                "fid": row.get::<_, i64>(1)?,
                "username": row.get::<_, String>(2)?,
                "image_model": row.get::<_, Option<String>>(3)?,
                "image_path": row.get::<_, Option<String>>(4)?,
                "created_at": row.get::<_, String>(5)?,
                "cost_usd": row.get::<_, f64>(6)?,
            }))
        })?;
        rows.filter_map(|r| r.ok()).collect()
    };

    Ok(json!({
        "mirror": {
            "reflections_total": reflections_total,
            "artifacts_total": artifacts_total,
            "artifacts_ready": artifacts_ready,
            "unique_fids": unique_fids,
            "notifications_enabled": notifications,
            "minted_total": minted_total,
            "max_supply": MIRROR_MAX_SUPPLY,
            "remaining": remaining,
            "collection_fill_pct": if MIRROR_MAX_SUPPLY > 0 { (minted_total as f64 / MIRROR_MAX_SUPPLY as f64) * 100.0 } else { 0.0 },
        },
        "money": {
            "tracked_revenue_usd": tracked_revenue_usd,
            "tracked_total_cost_usd": tracked_total_cost,
            "tracked_mirror_image_cost_usd": tracked_image_cost,
            "estimated_untracked_mirror_image_cost_usd": estimated_untracked_image_cost,
            "estimated_total_mirror_image_cost_usd": estimated_total_mirror_image_cost,
            "untracked_ready_images": untracked_ready_images,
            "mirror_image_estimate_usd_each": MIRROR_IMAGE_ESTIMATE_USD,
            "estimated_mirror_revenue_eth_at_full_price": estimated_mirror_revenue_eth,
            "mirror_full_price_eth": MIRROR_FULL_PRICE_ETH,
        },
        "recent_artifacts": recent_artifacts,
    }))
}

/// GET /dashboard/stats — operator stats for miniapp/accounting widgets.
pub async fn dashboard_stats(
    State(state): State<AppState>,
) -> Result<Json<serde_json::Value>, AppError> {
    Ok(Json(build_mirror_stats(&state)?))
}

pub async fn dashboard_logs(
    State(state): State<AppState>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let mut rx = state.log_tx.subscribe();

    let stream = async_stream::stream! {
        loop {
            match rx.recv().await {
                Ok(entry) => {
                    let data = entry.to_sse_data();
                    yield Ok(Event::default().data(data));
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                    let msg = format!("[...skipped {} messages...]", n);
                    yield Ok(Event::default().data(msg));
                }
                Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
            }
        }
    };

    Sse::new(stream).keep_alive(
        axum::response::sse::KeepAlive::new()
            .interval(std::time::Duration::from_secs(15))
            .text("ping"),
    )
}

/// GET /dashboard/summaries — return recent system summaries as JSON
pub async fn dashboard_summaries(
    State(state): State<AppState>,
) -> Result<Json<Vec<serde_json::Value>>, AppError> {
    let summaries: Vec<serde_json::Value> = {
        let db = crate::db::conn(&state.db)?;
        let mut stmt = db.prepare(
            "SELECT id, created_at, period_start, period_end, summary
             FROM system_summaries
             ORDER BY created_at DESC
             LIMIT 20",
        )?;
        let rows = stmt.query_map(crate::params![], |row| {
            Ok(serde_json::json!({
                "id": row.get::<_, String>(0)?,
                "created_at": row.get::<_, String>(1)?,
                "period_start": row.get::<_, String>(2)?,
                "period_end": row.get::<_, String>(3)?,
                "summary": row.get::<_, String>(4)?,
            }))
        })?;
        rows.filter_map(|r| r.ok()).collect()
    };
    Ok(Json(summaries))
}

/// Generate a 30-minute system summary. Called by the background worker.
pub async fn generate_system_summary(state: &AppState) {
    let now = chrono::Utc::now();
    let thirty_min_ago = now - chrono::Duration::minutes(30);
    let period_start = thirty_min_ago.format("%Y-%m-%d %H:%M:%S").to_string();
    let period_end = now.format("%Y-%m-%d %H:%M:%S").to_string();

    // 1. Gather DB activity stats for the last 30 minutes
    let stats = {
        let Some(db) = crate::db::get_conn_logged(&state.db) else {
            return;
        };

        let writings: i32 = db
            .query_row(
                "SELECT COUNT(*) FROM writing_sessions WHERE created_at >= ?1",
                crate::params![period_start],
                |row| row.get(0),
            )
            .unwrap_or(0);

        let ankys: i32 = db
            .query_row(
                "SELECT COUNT(*) FROM writing_sessions WHERE created_at >= ?1 AND is_anky = 1",
                crate::params![period_start],
                |row| row.get(0),
            )
            .unwrap_or(0);

        let anky_images: i32 = db
            .query_row(
                "SELECT COUNT(*) FROM ankys WHERE created_at >= ?1",
                crate::params![period_start],
                |row| row.get(0),
            )
            .unwrap_or(0);

        let meditations: i32 = db
            .query_row(
                "SELECT COUNT(*) FROM personalized_meditations WHERE created_at >= ?1",
                crate::params![period_start],
                |row| row.get(0),
            )
            .unwrap_or(0);

        let breathwork: i32 = db
            .query_row(
                "SELECT COUNT(*) FROM personalized_breathwork WHERE created_at >= ?1",
                crate::params![period_start],
                |row| row.get(0),
            )
            .unwrap_or(0);

        let cuentacuentos: i32 = db
            .query_row(
                "SELECT COUNT(*) FROM cuentacuentos WHERE created_at >= ?1",
                crate::params![period_start],
                |row| row.get(0),
            )
            .unwrap_or(0);

        let new_users: i32 = db
            .query_row(
                "SELECT COUNT(*) FROM users WHERE created_at >= ?1",
                crate::params![period_start],
                |row| row.get(0),
            )
            .unwrap_or(0);

        let unique_writers: i32 = db
            .query_row(
                "SELECT COUNT(DISTINCT user_id) FROM writing_sessions WHERE created_at >= ?1",
                crate::params![period_start],
                |row| row.get(0),
            )
            .unwrap_or(0);

        let total_words: i64 = db
            .query_row(
                "SELECT COALESCE(SUM(word_count), 0) FROM writing_sessions WHERE created_at >= ?1",
                crate::params![period_start],
                |row| row.get(0),
            )
            .unwrap_or(0);

        let failed_ankys: i32 = db
            .query_row(
                "SELECT COUNT(*) FROM ankys WHERE status = 'failed' AND created_at >= ?1",
                crate::params![period_start],
                |row| row.get(0),
            )
            .unwrap_or(0);

        serde_json::json!({
            "writings": writings,
            "ankys": ankys,
            "anky_images": anky_images,
            "meditations": meditations,
            "breathwork": breathwork,
            "cuentacuentos": cuentacuentos,
            "new_users": new_users,
            "unique_writers": unique_writers,
            "total_words": total_words,
            "failed_ankys": failed_ankys,
        })
    };

    // 2. Drain recent log entries from the ring buffer
    let recent_logs: Vec<String> = {
        let mut history = state.log_history.lock().await;
        let cutoff = thirty_min_ago;
        // Take only entries from the last 30 minutes
        let logs: Vec<String> = history
            .iter()
            .filter(|e| e.timestamp >= cutoff)
            .map(|e| e.to_sse_data())
            .collect();
        // Remove entries older than 30 minutes
        while history.front().map_or(false, |e| e.timestamp < cutoff) {
            history.pop_front();
        }
        logs
    };

    // 3. Build a compact log digest (take first 100 + last 50 if too many)
    let log_digest = if recent_logs.len() <= 150 {
        recent_logs.join("\n")
    } else {
        let first: Vec<&str> = recent_logs.iter().take(100).map(|s| s.as_str()).collect();
        let last: Vec<&str> = recent_logs
            .iter()
            .skip(recent_logs.len() - 50)
            .map(|s| s.as_str())
            .collect();
        format!(
            "{}\n[...{} log lines omitted...]\n{}",
            first.join("\n"),
            recent_logs.len() - 150,
            last.join("\n")
        )
    };

    let raw_stats = serde_json::to_string_pretty(&stats).unwrap_or_default();

    // 4. Build summary with Ollama
    let prompt = format!(
        r#"You are Anky's system observer. Write a concise summary (3-8 sentences) of what happened in the last 30 minutes. Be specific about numbers. Note anything unusual (errors, failures, zero activity). If nothing happened, say so directly.

Activity stats ({} to {}):
{}

Recent log entries ({} total):
{}"#,
        period_start,
        period_end,
        raw_stats,
        recent_logs.len(),
        log_digest
    );

    let summary = match crate::services::claude::call_haiku(
        &state.config.anthropic_api_key,
        &prompt,
    )
    .await
    {
        Ok(text) => text.trim().to_string(),
        Err(e) => {
            tracing::warn!("System summary generation failed: {}", e);
            // Fall back to a raw stats summary
            format!(
                "Summary generation failed. Raw stats: {} writings, {} ankys, {} words, {} unique writers, {} new users.",
                stats["writings"], stats["ankys"], stats["total_words"],
                stats["unique_writers"], stats["new_users"]
            )
        }
    };

    // 5. Store in DB
    let id = uuid::Uuid::new_v4().to_string();
    {
        let Some(db) = crate::db::get_conn_logged(&state.db) else {
            return;
        };
        if let Err(e) = db.execute(
            "INSERT INTO system_summaries (id, period_start, period_end, raw_stats, summary)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            crate::params![id, period_start, period_end, raw_stats, summary],
        ) {
            tracing::error!("Failed to store system summary: {}", e);
            return;
        }
    }

    // 6. Broadcast to dashboard
    state.emit_log(
        "INFO",
        "summary",
        &format!("30-minute summary: {}", &summary[..100.min(summary.len())]),
    );

    tracing::info!(
        "System summary generated for {} to {}",
        period_start,
        period_end
    );
}
