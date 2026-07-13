use crate::error::AppError;
use crate::state::GpuJob;
use redis::AsyncCommands;
use serde::{Deserialize, Serialize};

const PRO_QUEUE: &str = "anky:jobs:pro";
const FREE_QUEUE: &str = "anky:jobs:free";
const DELAYED_ZSET: &str = "anky:jobs:delayed";
const REFLECTION_QUEUE: &str = "anky:jobs:reflection";
const REFLECTION_DELAYED_ZSET: &str = "anky:jobs:reflection:delayed";
const PROCESSING_SET: &str = "anky:jobs:processing";
const REFLECTION_PROCESSING_SET: &str = "anky:jobs:reflection:processing";
const JOB_STATE_PREFIX: &str = "anky:job:state";
const DEDUPE_PREFIX: &str = "anky:job:dedupe";
const PROCESSING_TTL_SECS: u64 = 60 * 60;
const STATE_TTL_SECS: u64 = 60 * 60 * 24 * 14;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct QueuedGpuJob {
    pub id: String,
    pub job: GpuJob,
    pub is_pro: bool,
    pub retry_count: u32,
    pub created_at: i64,
    pub last_error: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct QueuedReflectionJob {
    pub id: String,
    pub anky_id: String,
    pub user_id: Option<String>,
    pub retry_count: u32,
    pub created_at: i64,
    pub last_error: Option<String>,
}

async fn redis_conn(redis_url: &str) -> Result<redis::aio::MultiplexedConnection, AppError> {
    let client = redis::Client::open(redis_url)
        .map_err(|e| AppError::Internal(format!("Redis client error: {}", e)))?;
    client
        .get_multiplexed_async_connection()
        .await
        .map_err(|e| AppError::Internal(format!("Redis connect error: {}", e)))
}

fn processing_key(job_id: &str) -> String {
    format!("{}:{}", PROCESSING_SET, job_id)
}

fn reflection_processing_key(job_id: &str) -> String {
    format!("{}:{}", REFLECTION_PROCESSING_SET, job_id)
}

fn state_key(job_id: &str) -> String {
    format!("{}:{}", JOB_STATE_PREFIX, job_id)
}

fn dedupe_key(kind: &str, id: &str) -> String {
    format!("{}:{}:{}", DEDUPE_PREFIX, kind, id)
}

fn now_ts() -> i64 {
    chrono::Utc::now().timestamp()
}

fn backoff_seconds(retry_count: u32) -> i64 {
    // Forever retry, but without hammering providers/GPU.
    // 15s, 30s, 60s, 2m, 4m, then cap at 5m.
    let exp = 15_i64.saturating_mul(2_i64.saturating_pow(retry_count.min(5)));
    let jitter = (retry_count as i64 * 7) % 23;
    exp.min(300) + jitter
}

async fn mark_state(
    conn: &mut redis::aio::MultiplexedConnection,
    job_id: &str,
    status: &str,
    retry_count: u32,
    last_error: Option<&str>,
) -> Result<(), AppError> {
    let payload = serde_json::json!({
        "status": status,
        "retry_count": retry_count,
        "last_error": last_error,
        "updated_at": now_ts(),
    })
    .to_string();
    conn.set_ex::<_, _, ()>(state_key(job_id), payload, STATE_TTL_SECS)
        .await
        .map_err(|e| AppError::Internal(format!("Redis job state error: {}", e)))?;
    Ok(())
}

async fn enqueue_payload(
    conn: &mut redis::aio::MultiplexedConnection,
    payload: &str,
    is_pro: bool,
) -> Result<(), AppError> {
    let queue = if is_pro { PRO_QUEUE } else { FREE_QUEUE };
    conn.rpush::<_, _, ()>(queue, payload)
        .await
        .map_err(|e| AppError::Internal(format!("Redis push error: {}", e)))?;
    Ok(())
}

async fn enqueue_reflection_payload(
    conn: &mut redis::aio::MultiplexedConnection,
    payload: &str,
) -> Result<(), AppError> {
    conn.rpush::<_, _, ()>(REFLECTION_QUEUE, payload)
        .await
        .map_err(|e| AppError::Internal(format!("Redis reflection push error: {}", e)))?;
    Ok(())
}

pub async fn enqueue_job(redis_url: &str, job: &GpuJob, is_pro: bool) -> Result<String, AppError> {
    enqueue_job_internal(redis_url, job, is_pro, None).await
}

pub async fn enqueue_unique_job(
    redis_url: &str,
    job: &GpuJob,
    is_pro: bool,
    dedupe_id: &str,
) -> Result<String, AppError> {
    enqueue_job_internal(redis_url, job, is_pro, Some(dedupe_id)).await
}

async fn enqueue_job_internal(
    redis_url: &str,
    job: &GpuJob,
    is_pro: bool,
    dedupe_id: Option<&str>,
) -> Result<String, AppError> {
    let mut conn = redis_conn(redis_url).await?;
    let id = dedupe_id
        .map(|d| format!("gpu:{}", d))
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());

    if let Some(dedupe_id) = dedupe_id {
        let key = dedupe_key("gpu", dedupe_id);
        let inserted: bool = redis::cmd("SET")
            .arg(&key)
            .arg(&id)
            .arg("NX")
            .arg("EX")
            .arg(STATE_TTL_SECS as usize)
            .query_async(&mut conn)
            .await
            .unwrap_or(false);
        if !inserted {
            let existing: Option<String> = conn.get(&key).await.unwrap_or(None);
            return Ok(existing.unwrap_or(id));
        }
    }

    let queued = QueuedGpuJob {
        id: id.clone(),
        job: job.clone(),
        is_pro,
        retry_count: 0,
        created_at: now_ts(),
        last_error: None,
    };
    let payload = serde_json::to_string(&queued)
        .map_err(|e| AppError::Internal(format!("Job serialize error: {}", e)))?;
    enqueue_payload(&mut conn, &payload, queued.is_pro).await?;
    mark_state(&mut conn, &queued.id, "waiting", queued.retry_count, None).await?;
    Ok(queued.id)
}

pub async fn enqueue_reflection_job(
    redis_url: &str,
    anky_id: &str,
    user_id: Option<&str>,
) -> Result<String, AppError> {
    let mut conn = redis_conn(redis_url).await?;
    let id = format!("reflection:{}", anky_id);
    let key = dedupe_key("reflection", anky_id);
    let inserted: bool = redis::cmd("SET")
        .arg(&key)
        .arg(&id)
        .arg("NX")
        .arg("EX")
        .arg(STATE_TTL_SECS as usize)
        .query_async(&mut conn)
        .await
        .unwrap_or(false);
    if !inserted {
        let existing: Option<String> = conn.get(&key).await.unwrap_or(None);
        return Ok(existing.unwrap_or(id));
    }

    let queued = QueuedReflectionJob {
        id: id.clone(),
        anky_id: anky_id.to_string(),
        user_id: user_id.map(|s| s.to_string()),
        retry_count: 0,
        created_at: now_ts(),
        last_error: None,
    };
    let payload = serde_json::to_string(&queued)
        .map_err(|e| AppError::Internal(format!("Reflection job serialize error: {}", e)))?;
    enqueue_reflection_payload(&mut conn, &payload).await?;
    mark_state(&mut conn, &queued.id, "waiting", queued.retry_count, None).await?;
    Ok(queued.id)
}

pub async fn promote_delayed_jobs(redis_url: &str) -> Result<u32, AppError> {
    let mut conn = redis_conn(redis_url).await?;
    let mut promoted = 0u32;
    promoted += promote_delayed_set(&mut conn, DELAYED_ZSET, false).await?;
    promoted += promote_delayed_set(&mut conn, REFLECTION_DELAYED_ZSET, true).await?;
    Ok(promoted)
}

async fn promote_delayed_set(
    conn: &mut redis::aio::MultiplexedConnection,
    zset: &str,
    is_reflection: bool,
) -> Result<u32, AppError> {
    let due: Vec<String> = redis::cmd("ZRANGEBYSCORE")
        .arg(zset)
        .arg("-inf")
        .arg(now_ts())
        .arg("LIMIT")
        .arg(0)
        .arg(50)
        .query_async(conn)
        .await
        .unwrap_or_default();
    let mut count = 0u32;
    for payload in due {
        let removed: i32 = redis::cmd("ZREM")
            .arg(zset)
            .arg(&payload)
            .query_async(conn)
            .await
            .unwrap_or(0);
        if removed == 0 {
            continue;
        }
        if is_reflection {
            enqueue_reflection_payload(conn, &payload).await?;
        } else if let Ok(job) = serde_json::from_str::<QueuedGpuJob>(&payload) {
            enqueue_payload(conn, &payload, job.is_pro).await?;
        }
        count += 1;
    }
    Ok(count)
}

pub async fn dequeue_job(redis_url: &str) -> Result<Option<QueuedGpuJob>, AppError> {
    let mut conn = redis_conn(redis_url).await?;
    promote_delayed_set(&mut conn, DELAYED_ZSET, false)
        .await
        .ok();
    let payload: Option<String> = conn.lpop(PRO_QUEUE, None).await.unwrap_or(None);
    let payload = if let Some(payload) = payload {
        Some(payload)
    } else {
        conn.lpop(FREE_QUEUE, None).await.unwrap_or(None)
    };

    match payload {
        None => Ok(None),
        Some(payload) => {
            let job: QueuedGpuJob = serde_json::from_str(&payload)
                .map_err(|e| AppError::Internal(format!("Job deserialize error: {}", e)))?;
            conn.set_ex::<_, _, ()>(processing_key(&job.id), payload, PROCESSING_TTL_SECS)
                .await
                .map_err(|e| AppError::Internal(format!("Redis processing error: {}", e)))?;
            mark_state(
                &mut conn,
                &job.id,
                "active",
                job.retry_count,
                job.last_error.as_deref(),
            )
            .await?;
            Ok(Some(job))
        }
    }
}

pub async fn dequeue_reflection_job(
    redis_url: &str,
) -> Result<Option<QueuedReflectionJob>, AppError> {
    let mut conn = redis_conn(redis_url).await?;
    promote_delayed_set(&mut conn, REFLECTION_DELAYED_ZSET, true)
        .await
        .ok();
    let payload: Option<String> = conn.lpop(REFLECTION_QUEUE, None).await.unwrap_or(None);
    match payload {
        None => Ok(None),
        Some(payload) => {
            let job: QueuedReflectionJob = serde_json::from_str(&payload).map_err(|e| {
                AppError::Internal(format!("Reflection job deserialize error: {}", e))
            })?;
            conn.set_ex::<_, _, ()>(
                reflection_processing_key(&job.id),
                payload,
                PROCESSING_TTL_SECS,
            )
            .await
            .map_err(|e| AppError::Internal(format!("Redis reflection processing error: {}", e)))?;
            mark_state(
                &mut conn,
                &job.id,
                "active",
                job.retry_count,
                job.last_error.as_deref(),
            )
            .await?;
            Ok(Some(job))
        }
    }
}

pub async fn complete_job(redis_url: &str, job_id: &str) -> Result<(), AppError> {
    let mut conn = redis_conn(redis_url).await?;
    conn.del::<_, ()>(processing_key(job_id))
        .await
        .map_err(|e| AppError::Internal(format!("Redis complete error: {}", e)))?;
    mark_state(&mut conn, job_id, "completed", 0, None).await?;
    Ok(())
}

pub async fn complete_reflection_job(redis_url: &str, job_id: &str) -> Result<(), AppError> {
    let mut conn = redis_conn(redis_url).await?;
    conn.del::<_, ()>(reflection_processing_key(job_id))
        .await
        .map_err(|e| AppError::Internal(format!("Redis reflection complete error: {}", e)))?;
    mark_state(&mut conn, job_id, "completed", 0, None).await?;
    Ok(())
}

pub async fn retry_job(redis_url: &str, job: &QueuedGpuJob, error: &str) -> Result<i64, AppError> {
    let mut conn = redis_conn(redis_url).await?;
    let mut retry = job.clone();
    retry.retry_count = retry.retry_count.saturating_add(1);
    retry.last_error = Some(error.chars().take(500).collect());
    let delay = backoff_seconds(retry.retry_count);
    let due_at = now_ts() + delay;
    let payload = serde_json::to_string(&retry)
        .map_err(|e| AppError::Internal(format!("Job serialize error: {}", e)))?;
    conn.del::<_, ()>(processing_key(&job.id))
        .await
        .map_err(|e| AppError::Internal(format!("Redis retry cleanup error: {}", e)))?;
    redis::cmd("ZADD")
        .arg(DELAYED_ZSET)
        .arg(due_at)
        .arg(payload)
        .query_async::<_, ()>(&mut conn)
        .await
        .map_err(|e| AppError::Internal(format!("Redis retry schedule error: {}", e)))?;
    mark_state(
        &mut conn,
        &retry.id,
        "delayed",
        retry.retry_count,
        retry.last_error.as_deref(),
    )
    .await?;
    Ok(delay)
}

pub async fn retry_reflection_job(
    redis_url: &str,
    job: &QueuedReflectionJob,
    error: &str,
) -> Result<i64, AppError> {
    let mut conn = redis_conn(redis_url).await?;
    let mut retry = job.clone();
    retry.retry_count = retry.retry_count.saturating_add(1);
    retry.last_error = Some(error.chars().take(500).collect());
    let delay = backoff_seconds(retry.retry_count);
    let due_at = now_ts() + delay;
    let payload = serde_json::to_string(&retry)
        .map_err(|e| AppError::Internal(format!("Reflection job serialize error: {}", e)))?;
    conn.del::<_, ()>(reflection_processing_key(&job.id))
        .await
        .map_err(|e| AppError::Internal(format!("Redis reflection retry cleanup error: {}", e)))?;
    redis::cmd("ZADD")
        .arg(REFLECTION_DELAYED_ZSET)
        .arg(due_at)
        .arg(payload)
        .query_async::<_, ()>(&mut conn)
        .await
        .map_err(|e| AppError::Internal(format!("Redis reflection retry schedule error: {}", e)))?;
    mark_state(
        &mut conn,
        &retry.id,
        "delayed",
        retry.retry_count,
        retry.last_error.as_deref(),
    )
    .await?;
    Ok(delay)
}

/// On startup: re-queue any jobs that were processing when the server crashed.
pub async fn recover_processing_jobs(redis_url: &str) -> Result<u32, AppError> {
    let mut conn = redis_conn(redis_url).await?;
    let mut count = 0u32;

    let keys: Vec<String> = redis::cmd("KEYS")
        .arg(format!("{}:*", PROCESSING_SET))
        .query_async(&mut conn)
        .await
        .unwrap_or_default();

    for key in keys {
        let payload: Option<String> = conn.get(&key).await.unwrap_or(None);
        if let Some(payload) = payload {
            if let Ok(mut job) = serde_json::from_str::<QueuedGpuJob>(&payload) {
                job.retry_count = job.retry_count.saturating_add(1);
                if let Ok(requeued_payload) = serde_json::to_string(&job) {
                    let _ = enqueue_payload(&mut conn, &requeued_payload, job.is_pro).await;
                    let _ = mark_state(
                        &mut conn,
                        &job.id,
                        "waiting",
                        job.retry_count,
                        Some("recovered after worker restart"),
                    )
                    .await;
                    count += 1;
                }
            }
            conn.del::<_, ()>(&key).await.ok();
        }
    }

    let keys: Vec<String> = redis::cmd("KEYS")
        .arg(format!("{}:*", REFLECTION_PROCESSING_SET))
        .query_async(&mut conn)
        .await
        .unwrap_or_default();

    for key in keys {
        let payload: Option<String> = conn.get(&key).await.unwrap_or(None);
        if let Some(payload) = payload {
            if let Ok(mut job) = serde_json::from_str::<QueuedReflectionJob>(&payload) {
                job.retry_count = job.retry_count.saturating_add(1);
                if let Ok(requeued_payload) = serde_json::to_string(&job) {
                    let _ = enqueue_reflection_payload(&mut conn, &requeued_payload).await;
                    let _ = mark_state(
                        &mut conn,
                        &job.id,
                        "waiting",
                        job.retry_count,
                        Some("recovered after worker restart"),
                    )
                    .await;
                    count += 1;
                }
            }
            conn.del::<_, ()>(&key).await.ok();
        }
    }

    Ok(count)
}
