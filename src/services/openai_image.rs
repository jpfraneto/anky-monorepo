use anyhow::Result;
use base64::Engine;
use serde::Deserialize;
use serde_json::json;
use std::path::{Path, PathBuf};

#[derive(Debug, Deserialize)]
struct OpenAiImagesResponse {
    data: Vec<OpenAiImageData>,
}

#[derive(Debug, Deserialize)]
struct OpenAiImageData {
    b64_json: String,
    #[allow(dead_code)]
    revised_prompt: Option<String>,
}

#[derive(Debug)]
pub struct ImageResult {
    pub base64: String,
    pub revised_prompt: Option<String>,
}

pub const MIRROR_COUCH_SEED_PATH: &str = "assets/mirror/couch_seed.png";
pub const MIRROR_ANKY_REFERENCE_PATH: &str = "assets/mirror/anky_reference.png";
pub const MIRROR_PFP_CACHE_DIR: &str = "data/mirror-pfps";

fn env_flag(name: &str) -> bool {
    matches!(
        std::env::var(name)
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str(),
        "1" | "true" | "yes" | "on"
    )
}

fn cloud_image_allowed() -> bool {
    env_flag("ANKY_ALLOW_CLOUD_IMAGE") || env_flag("ANKY_ALLOW_CLOUD_AI")
}

fn cloud_vision_allowed() -> bool {
    env_flag("ANKY_ALLOW_CLOUD_VISION") || env_flag("ANKY_ALLOW_CLOUD_AI")
}

/// Reference frames for Anky's visual identity.
/// Keep this list small: GPT Image 2 processes reference images at high fidelity.
pub fn load_anky_reference_paths(root: &Path) -> Vec<PathBuf> {
    ["anky-1.png", "anky-2.png", "anky-3.png"]
        .iter()
        .map(|name| root.join("static/references").join(name))
        .filter(|path| {
            if path.exists() {
                true
            } else {
                tracing::warn!("Anky reference image missing: {}", path.display());
                false
            }
        })
        .collect()
}

/// Canonical mirror references: Anky identity and couch seed stage.
/// The raw user PFP must not be passed into final image generation; it is analyzed
/// separately into text-only symbolic cues.
/// Source URLs for stable local assets:
/// - couch seed: https://arweave.net/oV5fuxou2MhNn8dfNoZRET1rCE_9w0YdIqNfkQs3QOE
/// - Anky reference: https://arweave.net/nlT1XueZUELnkhydK2rymI7YuNSeEAXbgQHGSFJRsPM
pub fn load_mirror_reference_paths(root: &Path) -> Vec<PathBuf> {
    // 1. canonical Anky identity
    // 2. couch seed as soft universe anchor only — never a composition lock
    let paths = vec![
        root.join(MIRROR_ANKY_REFERENCE_PATH),
        root.join(MIRROR_COUCH_SEED_PATH),
    ];

    paths
        .into_iter()
        .filter(|path| {
            if path.exists() {
                true
            } else {
                tracing::warn!("Mirror reference image missing: {}", path.display());
                false
            }
        })
        .collect()
}

pub async fn download_reference_image_to_cache(url: &str, output_path: &Path) -> Result<()> {
    if url.trim().is_empty() {
        anyhow::bail!("empty reference image URL");
    }
    if output_path.exists() && output_path.metadata()?.len() > 0 {
        return Ok(());
    }
    if let Some(parent) = output_path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(45))
        .build()?;
    let resp = client
        .get(url)
        .header("user-agent", "anky-runtime/1.0")
        .send()
        .await?;
    if !resp.status().is_success() {
        anyhow::bail!(
            "failed to download reference image {}: {}",
            url,
            resp.status()
        );
    }
    let bytes = resp.bytes().await?;
    std::fs::write(output_path, bytes)?;
    Ok(())
}

/// Generate a new Anky image using GPT Image 2 with Anky reference images.
/// This uses the Image API edits endpoint because reference images are inputs.
pub async fn generate_anky_with_references(
    api_key: &str,
    prompt: &str,
    reference_paths: &[PathBuf],
) -> Result<ImageResult> {
    if !cloud_image_allowed() {
        anyhow::bail!("OpenAI image generation disabled: set ANKY_ALLOW_CLOUD_IMAGE=true to permit paid cloud image generation");
    }
    if api_key.trim().is_empty() {
        anyhow::bail!("OPENAI_API_KEY is not configured");
    }
    if reference_paths.is_empty() {
        anyhow::bail!("no Anky reference images available");
    }

    let mut form = reqwest::multipart::Form::new()
        .text("model", "gpt-image-2")
        .text("prompt", prompt.to_string())
        .text("size", "1024x1024")
        .text("quality", "medium")
        .text("output_format", "png");

    for path in reference_paths.iter().take(3) {
        let bytes = std::fs::read(path)?;
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("anky-reference.png")
            .to_string();
        let part = reqwest::multipart::Part::bytes(bytes)
            .file_name(file_name)
            .mime_str("image/png")?;
        form = form.part("image[]", part);
    }

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(150))
        .build()?;

    let resp = client
        .post("https://api.openai.com/v1/images/edits")
        .bearer_auth(api_key)
        .multipart(form)
        .send()
        .await?;

    if !resp.status().is_success() {
        let status = resp.status();
        let request_id = resp
            .headers()
            .get("x-request-id")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();
        let body = resp.text().await.unwrap_or_default();
        anyhow::bail!(
            "OpenAI image API error {} request_id={} body={}",
            status,
            request_id,
            body.chars().take(1200).collect::<String>()
        );
    }

    let data: OpenAiImagesResponse = resp.json().await?;
    let first = data
        .data
        .into_iter()
        .next()
        .ok_or_else(|| anyhow::anyhow!("OpenAI image API returned no image"))?;

    Ok(ImageResult {
        base64: first.b64_json,
        revised_prompt: first.revised_prompt,
    })
}

pub async fn extract_pfp_cues_with_vision(
    api_key: &str,
    image_path: &Path,
    system_prompt: &str,
    user_prompt: &str,
) -> Result<serde_json::Value> {
    if !cloud_vision_allowed() {
        anyhow::bail!("OpenAI vision disabled: set ANKY_ALLOW_CLOUD_VISION=true to permit cheap cloud vision");
    }
    if api_key.trim().is_empty() {
        anyhow::bail!("OPENAI_API_KEY is not configured");
    }

    let bytes = std::fs::read(image_path)?;
    let mime = image::guess_format(&bytes)
        .ok()
        .and_then(|fmt| match fmt {
            image::ImageFormat::Png => Some("image/png"),
            image::ImageFormat::Jpeg => Some("image/jpeg"),
            image::ImageFormat::WebP => Some("image/webp"),
            image::ImageFormat::Gif => Some("image/gif"),
            _ => None,
        })
        .unwrap_or("image/png");
    let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
    let data_url = format!("data:{};base64,{}", mime, b64);

    let payload = json!({
        "model": "gpt-4o-mini",
        "temperature": 0.1,
        "response_format": { "type": "json_object" },
        "messages": [
            { "role": "system", "content": system_prompt },
            {
                "role": "user",
                "content": [
                    { "type": "text", "text": user_prompt },
                    { "type": "image_url", "image_url": { "url": data_url } }
                ]
            }
        ]
    });

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(90))
        .build()?;
    let resp = client
        .post("https://api.openai.com/v1/chat/completions")
        .bearer_auth(api_key)
        .json(&payload)
        .send()
        .await?;

    if !resp.status().is_success() {
        let status = resp.status();
        let request_id = resp
            .headers()
            .get("x-request-id")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();
        let body = resp.text().await.unwrap_or_default();
        anyhow::bail!(
            "OpenAI pfp cue extraction error {} request_id={} body={}",
            status,
            request_id,
            body.chars().take(1200).collect::<String>()
        );
    }

    let body: serde_json::Value = resp.json().await?;
    let content = body
        .pointer("/choices/0/message/content")
        .and_then(|v| v.as_str())
        .ok_or_else(|| anyhow::anyhow!("OpenAI pfp cue extraction returned no content"))?;
    let cues = serde_json::from_str::<serde_json::Value>(content.trim())?;
    Ok(cues)
}

fn image_data_url(path: &Path) -> Result<String> {
    let bytes = std::fs::read(path)?;
    let mime = image::guess_format(&bytes)
        .ok()
        .and_then(|fmt| match fmt {
            image::ImageFormat::Png => Some("image/png"),
            image::ImageFormat::Jpeg => Some("image/jpeg"),
            image::ImageFormat::WebP => Some("image/webp"),
            image::ImageFormat::Gif => Some("image/gif"),
            _ => None,
        })
        .unwrap_or("image/png");
    let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
    Ok(format!("data:{};base64,{}", mime, b64))
}

/// Cheap on-model check before an artifact goes ready: compares a generated
/// mirror image against the canonical Anky reference with a yes/no rubric.
/// An on-model boring image is worth more to the LoRA dataset than a gorgeous
/// off-model one.
pub async fn check_anky_on_model(
    api_key: &str,
    reference_path: &Path,
    generated_path: &Path,
) -> Result<serde_json::Value> {
    if !cloud_vision_allowed() {
        anyhow::bail!("OpenAI on-model check disabled: set ANKY_ALLOW_CLOUD_VISION=true to permit cheap cloud vision");
    }
    if api_key.trim().is_empty() {
        anyhow::bail!("OPENAI_API_KEY is not configured");
    }
    let reference_url = image_data_url(reference_path)?;
    let generated_url = image_data_url(generated_path)?;

    let system = "You are a character-consistency checker for a LoRA training dataset. The first image is the canonical Anky reference. The second image is a newly generated candidate. Judge ONLY the candidate. You are checking for CLEAR violations, not nitpicking: when a criterion is ambiguous or borderline, answer true. Return compact JSON only.";
    let user = "Answer this exact JSON rubric about the SECOND image: {\"skin_cobalt\": true/false (is the character's skin blue — cobalt/azure — like the reference? any blue tone counts), \"hair_purple_spirals\": true/false (purple spiral hair or headpiece like the reference? any purple spiral form counts), \"eyes_golden\": true/false (are the eyes a warm gold/amber/golden-brown tone? any warm brown-gold counts as true; also true if the eyes are closed or not clearly visible), \"no_legible_text\": true/false (false ONLY if the image contains clearly READABLE words, letters, or numerals a person could actually read, or an obvious brand logo or app interface; decorative glyphs, abstract symbols, dial ticks, blank paper, and unreadable markings all count as true), \"on_model\": true/false (true only if all four above are true), \"notes\": \"one short sentence on any violation, empty string if clean\"}";

    // gpt-4o (not -mini): mini systematically misjudged golden eyes and
    // flagged decorative glyphs as text, blocking on-model images.
    let payload = json!({
        "model": "gpt-4o",
        "temperature": 0.0,
        "response_format": { "type": "json_object" },
        "messages": [
            { "role": "system", "content": system },
            {
                "role": "user",
                "content": [
                    { "type": "text", "text": user },
                    { "type": "image_url", "image_url": { "url": reference_url } },
                    { "type": "image_url", "image_url": { "url": generated_url } }
                ]
            }
        ]
    });

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(90))
        .build()?;
    let resp = client
        .post("https://api.openai.com/v1/chat/completions")
        .bearer_auth(api_key)
        .json(&payload)
        .send()
        .await?;

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        anyhow::bail!(
            "OpenAI on-model check error {} body={}",
            status,
            body.chars().take(1200).collect::<String>()
        );
    }

    let body: serde_json::Value = resp.json().await?;
    let content = body
        .pointer("/choices/0/message/content")
        .and_then(|v| v.as_str())
        .ok_or_else(|| anyhow::anyhow!("OpenAI on-model check returned no content"))?;
    let verdict = serde_json::from_str::<serde_json::Value>(content.trim())?;
    Ok(verdict)
}

pub fn save_png(base64_data: &str, path: &Path) -> Result<()> {
    let bytes = base64::engine::general_purpose::STANDARD.decode(base64_data)?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, bytes)?;
    Ok(())
}
