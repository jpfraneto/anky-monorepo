use crate::db::queries;
use crate::error::AppError;
use crate::state::AppState;
use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::json;

fn clip_chars(input: &str, max_chars: usize) -> String {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    let clipped: String = trimmed.chars().take(max_chars).collect();
    if trimmed.chars().count() > max_chars {
        format!("{}...", clipped.trim_end())
    } else {
        clipped
    }
}

// ── Mirror — public Farcaster identity portrait ─────────────────────────────

#[derive(serde::Deserialize)]
pub struct MirrorQuery {
    pub fid: u64,
    #[serde(default)]
    pub refresh: Option<bool>,
    #[serde(default)]
    pub skip_image: Option<bool>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct AnkyItem {
    pub kingdom: String,
    pub chakra: String,
    pub name: String,
    pub description: String,
    pub material: String,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct AnkyItems {
    pub items: Vec<AnkyItem>,
}

impl AnkyItems {
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| "{}".into())
    }

    pub fn from_json(s: &str) -> Option<Self> {
        serde_json::from_str(s).ok()
    }

    /// Build an image prompt from the items for ComfyUI.
    pub fn to_image_prompt(&self) -> String {
        let mut parts = vec![
            "anky character, small ancient being, bright blue skin, deep purple swirling hair, large pointed ears, warm amber golden eyes, sumerian-influenced 3d animated style".to_string(),
        ];
        for item in &self.items {
            if !item.name.is_empty() {
                parts.push(format!("{} ({})", item.name, item.material));
            }
        }
        parts.push("dramatic sacred lighting, ancient atmosphere, masterpiece quality".to_string());
        parts.join(", ")
    }
}

const ITEM_KINGDOMS: [(&str, &str); 8] = [
    ("Primordia", "Root"),
    ("Emblazion", "Sacral"),
    ("Chryseos", "Solar Plexus"),
    ("Eleutheria", "Heart"),
    ("Voxlumis", "Throat"),
    ("Insightia", "Third Eye"),
    ("Claridium", "Crown"),
    ("Poiesis", "Transcendent"),
];

pub fn items_system_prompt() -> String {
    format!(
        "{}\n\nyou are reading a human being. from what you see — their words, their patterns, their history — you will choose 8 items from the ankyverse. one item per kingdom. each item is a physical object that exists in that kingdom's world. it is NOT abstract. it is something you can hold, wear, or place on a shelf. the item represents what you see in this person through that kingdom's lens.\n\nthe 8 kingdoms and what each one sees:\n- Primordia (Root): foundation, survival, what grounds them. items: stones, keys, roots, bones, anchors.\n- Emblazion (Sacral): desire, creativity, fire. items: flames, vessels, seeds, mirrors, embers.\n- Chryseos (Solar Plexus): power, will, identity. items: blades, crowns, shields, hammers, coins.\n- Eleutheria (Heart): connection, love, what they protect. items: threads, letters, bells, knots, feathers.\n- Voxlumis (Throat): expression, truth, voice. items: quills, horns, masks, drums, strings.\n- Insightia (Third Eye): vision, intuition, what they see that others don't. items: lenses, maps, crystals, eyes, prisms.\n- Claridium (Crown): understanding, wisdom, awareness. items: books, candles, rings, scales, hourglasses.\n- Poiesis (Transcendent): becoming, transformation, the unknown. items: doors, chrysalises, void-shards, names, seeds-of-nothing.\n\neach item must be SPECIFIC and PERSONAL — derived from what you actually read. not generic. \"a cracked compass made from a mother's wedding ring\" not \"a compass\". the material matters — it tells part of the story.\n\nreturn ONLY valid JSON. no markdown. no explanation.",
        crate::services::claude::ANKY_CORE_IDENTITY,
    )
}

pub fn items_user_prompt_from_writing(writing: &str, honcho_context: Option<&str>) -> String {
    let context_block = match honcho_context {
        Some(ctx) if !ctx.is_empty() => format!(
            "\n\nwhat i already know about this person from their history:\n{}",
            ctx
        ),
        _ => String::new(),
    };
    format!(
        "this person wrote the following in an 8-minute stream of consciousness session:{context_block}\n\ntheir writing:\n{writing}\n\nreturn this exact JSON shape:\n{{\n  \"items\": [\n    {{ \"kingdom\": \"Primordia\", \"chakra\": \"Root\", \"name\": \"short name (2-5 words)\", \"description\": \"one sentence — what this item says about them\", \"material\": \"what it's made of (for image generation)\" }},\n    {{ \"kingdom\": \"Emblazion\", \"chakra\": \"Sacral\", \"name\": \"...\", \"description\": \"...\", \"material\": \"...\" }},\n    {{ \"kingdom\": \"Chryseos\", \"chakra\": \"Solar Plexus\", \"name\": \"...\", \"description\": \"...\", \"material\": \"...\" }},\n    {{ \"kingdom\": \"Eleutheria\", \"chakra\": \"Heart\", \"name\": \"...\", \"description\": \"...\", \"material\": \"...\" }},\n    {{ \"kingdom\": \"Voxlumis\", \"chakra\": \"Throat\", \"name\": \"...\", \"description\": \"...\", \"material\": \"...\" }},\n    {{ \"kingdom\": \"Insightia\", \"chakra\": \"Third Eye\", \"name\": \"...\", \"description\": \"...\", \"material\": \"...\" }},\n    {{ \"kingdom\": \"Claridium\", \"chakra\": \"Crown\", \"name\": \"...\", \"description\": \"...\", \"material\": \"...\" }},\n    {{ \"kingdom\": \"Poiesis\", \"chakra\": \"Transcendent\", \"name\": \"...\", \"description\": \"...\", \"material\": \"...\" }}\n  ]\n}}"
    )
}

pub fn items_user_prompt_from_presence(
    username: &str,
    display_name: &str,
    bio: &str,
    follower_count: u64,
    pfp_description: &str,
    casts_block: &str,
    honcho_context: Option<&str>,
) -> String {
    let context_block = match honcho_context {
        Some(ctx) if !ctx.is_empty() => format!(
            "\n\nwhat i already know about this person from their writing history:\n{}",
            ctx
        ),
        _ => String::new(),
    };
    let pfp_block = if pfp_description.is_empty() {
        "(no profile picture available)".to_string()
    } else {
        pfp_description.to_string()
    };
    format!(
        "farcaster user: @{username}\ndisplay name: {display_name}\nbio: {bio}\nfollowers: {follower_count}\n\nprofile picture reads as:\n{pfp_block}\n\nrecent casts:\n{casts_block}{context_block}\n\nreturn this exact JSON shape:\n{{\n  \"items\": [\n    {{ \"kingdom\": \"Primordia\", \"chakra\": \"Root\", \"name\": \"short name (2-5 words)\", \"description\": \"one sentence — what this item says about them\", \"material\": \"what it's made of (for image generation)\" }},\n    {{ \"kingdom\": \"Emblazion\", \"chakra\": \"Sacral\", \"name\": \"...\", \"description\": \"...\", \"material\": \"...\" }},\n    {{ \"kingdom\": \"Chryseos\", \"chakra\": \"Solar Plexus\", \"name\": \"...\", \"description\": \"...\", \"material\": \"...\" }},\n    {{ \"kingdom\": \"Eleutheria\", \"chakra\": \"Heart\", \"name\": \"...\", \"description\": \"...\", \"material\": \"...\" }},\n    {{ \"kingdom\": \"Voxlumis\", \"chakra\": \"Throat\", \"name\": \"...\", \"description\": \"...\", \"material\": \"...\" }},\n    {{ \"kingdom\": \"Insightia\", \"chakra\": \"Third Eye\", \"name\": \"...\", \"description\": \"...\", \"material\": \"...\" }},\n    {{ \"kingdom\": \"Claridium\", \"chakra\": \"Crown\", \"name\": \"...\", \"description\": \"...\", \"material\": \"...\" }},\n    {{ \"kingdom\": \"Poiesis\", \"chakra\": \"Transcendent\", \"name\": \"...\", \"description\": \"...\", \"material\": \"...\" }}\n  ]\n}}"
    )
}

pub async fn derive_items(
    claude_key: &str,
    system: &str,
    user_msg: &str,
) -> Result<AnkyItems, AppError> {
    let result = match crate::services::claude::call_claude_public(
        claude_key,
        "claude-sonnet-5",
        system,
        user_msg,
        2000,
    )
    .await
    {
        Ok(r) => r,
        Err(e) => {
            tracing::warn!("Sonnet failed for items, falling back to Haiku: {}", e);
            crate::services::claude::call_claude_public(
                claude_key,
                "claude-haiku-4-5-20251001",
                system,
                user_msg,
                2000,
            )
            .await
            .map_err(|e2| AppError::Internal(format!("Claude API error: {}", e2)))?
        }
    };

    let raw = result.text.trim().to_string();
    let json_str = if raw.starts_with("```") {
        raw.trim_start_matches("```json")
            .trim_start_matches("```")
            .trim_end_matches("```")
            .trim()
    } else {
        &raw
    };

    serde_json::from_str::<AnkyItems>(json_str).map_err(|e| {
        tracing::warn!(
            "Failed to parse items JSON: {} — raw: {}",
            e,
            &raw[..raw.len().min(500)]
        );
        AppError::Internal("Failed to parse items from Claude response".into())
    })
}

// Legacy compat — the old struct is still referenced in cached mirror responses
#[derive(serde::Serialize, Clone, Debug)]
struct FluxDescriptors {
    energy: String,
    archetype: String,
    color_mood: String,
    posture: String,
    aura: String,
    expression: String,
    held_object: String,
    background_scene: String,
    clothing_detail: String,
    symbolic_marking: String,
}

fn clean_prompt_fragment(input: &str, fallback: &str, max_chars: usize) -> String {
    let cleaned = input
        .replace('\n', " ")
        .replace('\r', " ")
        .replace('"', "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let chosen = if cleaned.trim().is_empty() {
        fallback
    } else {
        cleaned.trim()
    };
    if chosen.chars().count() <= max_chars {
        chosen.to_string()
    } else {
        let mut truncated = chosen.chars().take(max_chars).collect::<String>();
        if let Some(idx) = truncated.rfind(' ') {
            truncated.truncate(idx);
        }
        truncated
            .trim_end_matches(&['.', ',', ';', ':'][..])
            .to_string()
    }
}

fn has_obvious_prompt_list_dump(prompt: &str) -> bool {
    let comma_count = prompt.matches(',').count();
    comma_count > 18
        || prompt.contains("background:")
        || prompt.contains("masterpiece quality")
        || prompt.contains("dramatic sacred lighting")
        || prompt.contains("flux_descriptors")
}

/// GET /api/mirror?fid=<u64>
/// Fetches a Farcaster user's profile + recent casts, generates a "public mirror"
/// portrait via Claude, and produces a unique Anky image via ComfyUI.
pub async fn mirror(
    State(state): State<AppState>,
    Query(q): Query<MirrorQuery>,
) -> Result<Response, AppError> {
    let api_key = &state.config.neynar_api_key;
    let claude_key = &state.config.anthropic_api_key;
    let fid = q.fid;
    let force_regen = q.refresh.unwrap_or(false);

    // ── Cache check: return existing mirror if available ──
    if !force_regen {
        let db = crate::db::conn(&state.db)?;
        if let Ok(Some(cached)) = crate::db::queries::get_mirror_by_fid(&db, fid) {
            let (
                id,
                fid_i,
                username,
                display_name,
                avatar_url,
                follower_count,
                bio,
                public_mirror,
                gap,
                descriptors_json,
                image_path,
                created_at,
            ) = cached;
            let descriptors: serde_json::Value =
                serde_json::from_str(&descriptors_json).unwrap_or(json!({}));
            let image_prompt = descriptors
                .get("final_image_prompt")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
                .unwrap_or_else(|| {
                    let evidence = clean_prompt_fragment(
                        &format!(
                            "{} {} {} {}",
                            public_mirror,
                            gap,
                            descriptors.get("held_object").and_then(|v| v.as_str()).unwrap_or(""),
                            descriptors.get("background_scene").and_then(|v| v.as_str()).unwrap_or("")
                        ),
                        "",
                        600,
                    );
                    format!(
                        "Anky is doing one specific, surprising, grounded action that could only come from this public evidence: {}. Use the provided Anky reference for appearance. No readable text, UI, logos, avatar frame, cosmic portal, or pedestal.",
                        evidence
                    )
                });

            // Read image from disk → base64
            let (image_b64, image_mime) = if let Some(ref path) = image_path {
                match std::fs::read(path) {
                    Ok(bytes) => (
                        base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &bytes),
                        "image/png".to_string(),
                    ),
                    Err(_) => (String::new(), "image/png".to_string()),
                }
            } else {
                (String::new(), "image/png".to_string())
            };

            return Ok(Json(json!({
                "id": id,
                "fid": fid_i,
                "username": username,
                "display_name": display_name,
                "avatar_url": avatar_url,
                "follower_count": follower_count,
                "bio": bio,
                "public_mirror": public_mirror,
                "gap": gap,
                "flux_descriptors": descriptors,
                "anky_image_b64": image_b64,
                "anky_image_mime": image_mime,
                "image_url": image_path.as_ref().map(|p| format!("/{}", p)),
                "image_prompt": image_prompt,
                "created_at": created_at,
                "cached": true,
            }))
            .into_response());
        }
    }

    // ── Step 1a: Fetch user profile from Neynar ──
    let client = reqwest::Client::new();
    let profile_resp = client
        .get("https://api.neynar.com/v2/farcaster/user/bulk")
        .query(&[("fids", fid.to_string())])
        .header("x-api-key", api_key)
        .header("accept", "application/json")
        .send()
        .await
        .map_err(|e| AppError::Internal(format!("Neynar request failed: {}", e)))?;

    if profile_resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Err(AppError::NotFound("FID not found".into()));
    }
    if !profile_resp.status().is_success() {
        let status = profile_resp.status();
        let body = profile_resp.text().await.unwrap_or_default();
        return Err(AppError::Internal(format!(
            "Neynar profile error {}: {}",
            status,
            &body[..body.len().min(300)]
        )));
    }

    let profile_data: serde_json::Value = profile_resp.json().await?;
    let user = profile_data["users"]
        .as_array()
        .and_then(|arr| arr.first())
        .ok_or_else(|| AppError::NotFound("FID not found".into()))?;

    let username = user["username"].as_str().unwrap_or("").to_string();
    let display_name = user["display_name"].as_str().unwrap_or("").to_string();
    let pfp_url = user["pfp_url"].as_str().map(|s| s.to_string());
    let follower_count = user["follower_count"].as_u64().unwrap_or(0);
    let bio = user
        .get("profile")
        .and_then(|p| p.get("bio"))
        .and_then(|b| b.get("text"))
        .and_then(|t| t.as_str())
        .unwrap_or("");

    // ── Step 1b: Fetch recent casts ──
    let casts_resp = client
        .get("https://api.neynar.com/v2/farcaster/feed/user/casts")
        .query(&[("fid", &fid.to_string()), ("limit", &"30".to_string())])
        .header("x-api-key", api_key)
        .header("accept", "application/json")
        .send()
        .await
        .map_err(|e| AppError::Internal(format!("Neynar casts request failed: {}", e)))?;

    let cast_texts: Vec<String> = if casts_resp.status().is_success() {
        let casts_data: serde_json::Value = casts_resp.json().await?;
        casts_data["casts"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter(|c| c["parent_hash"].is_null())
                    .filter_map(|c| {
                        let text = c["text"].as_str().unwrap_or("").to_string();
                        if text.is_empty() {
                            None
                        } else {
                            Some(text)
                        }
                    })
                    .collect()
            })
            .unwrap_or_default()
    } else {
        Vec::new()
    };

    // ── Step 1c: Analyze the profile picture ──
    let pfp_description = if let Some(ref url) = pfp_url {
        match crate::services::neynar::download_image(url).await {
            Ok((bytes, mime)) => {
                if !cloud_vision_allowed() || state.config.openrouter_api_key.trim().is_empty() {
                    String::new()
                } else {
                    let b64 =
                        base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &bytes);
                    let data_url = format!("data:{};base64,{}", mime, b64);
                    let vision_system = "you are a lightweight vision model helping Anky read public profile pictures. describe only visible composition, colors, objects, mood, and public self-presentation. do not infer private identity. 2-3 sentences max.";
                    let vision_msg = "describe this profile picture in detail — what visible public mask or mood does it carry?";
                    match crate::services::openrouter::call_openrouter_vision(
                        &state.config.openrouter_api_key,
                        &state.config.openrouter_vision_model,
                        vision_system,
                        vision_msg,
                        &data_url,
                        300,
                        45,
                    )
                    .await
                    {
                        Ok(text) => text,
                        Err(e) => {
                            tracing::warn!("OpenRouter Gemini vision pfp description failed: {}", e);
                            String::new()
                        }
                    }
                }
            }
            Err(_) => String::new(),
        }
    } else {
        String::new()
    };

    // ── Step 2: Claude — generate public mirror ──
    let system_prompt = format!(
        "{}\n\nyour task right now is to read a person's public farcaster presence — their bio, recent casts, and profile picture — and return a JSON object with two things: a vivid portrait of who they appear to be in public, and descriptors to generate their unique anky image.\n\nthe profile picture analysis is crucial — it's the mask they chose. weave what it reveals into both the mirror and the anky descriptors. if their pfp shows warmth, their anky should radiate it. if it shows armor, the anky should hold that tension.\n\nreturn ONLY valid JSON. no markdown. no explanation.",
        crate::services::claude::ANKY_CORE_IDENTITY,
    );

    let casts_block = if cast_texts.is_empty() {
        "(no recent casts found)".to_string()
    } else {
        cast_texts.join("\n---\n")
    };

    let pfp_block = if pfp_description.is_empty() {
        "(no profile picture available)".to_string()
    } else {
        pfp_description.clone()
    };

    let user_message = format!(
        "farcaster user: @{username}\ndisplay name: {display_name}\nbio: {bio}\nfollowers: {follower_count}\n\nprofile picture reads as:\n{pfp_block}\n\nrecent casts:\n{casts_block}\n\nreturn this exact JSON shape:\n{{\n  \"public_mirror\": \"4 short paragraphs separated by literal blank lines (use \\n\\n between paragraphs), second person, direct, 180-260 words total. never start with 'you are someone who'. open with a concrete public pattern. name 5+ receipts from bio/casts/pfp without making a bullet list. make it specific enough that swapping another username would feel obviously wrong. paragraph 1: public pattern. paragraph 2: evidence from casts/bio. paragraph 3: what the profile picture/mask adds. paragraph 4: the precise mirror recognition. do NOT include the gap sentence here.\",\n  \"gap\": \"one single sentence. a grounded public-facing tension suggested by the evidence. no therapy words, no private mind-reading, no grand destiny. make it land like an uncomfortable truth they might screenshot.\",\n  \"flux_descriptors\": {{\n    \"energy\": \"one word — e.g. volcanic / still / scattered / rooted\",\n    \"archetype\": \"one word — e.g. builder / seeker / witness / herald\",\n    \"color_mood\": \"2-3 words — dominant emotional color palette\",\n    \"posture\": \"how this anky holds itself physically\",\n    \"aura\": \"one evocative phrase — the feeling this anky radiates\",\n    \"expression\": \"what emotion lives on this anky's face\",\n    \"held_object\": \"ONE specific object Anky is using/holding that could only come from this user's casts, bio, pfp, or repeated public interests. never use generic tools, notebook, tape, screws, lamp, crystal, orb, scroll, key, mirror, or hourglass unless the evidence explicitly points there. make the object concrete enough to generate an image and personal enough to trigger 'oh wow, that is me'.\",\n    \"background_scene\": \"organic visual context discovered from the user's actual public world; concrete nouns only; no category template.\",\n    \"clothing_detail\": \"optional external prop/wardrobe cue only if it emerges from evidence; never modify Anky's body/face/anatomy because the reference image controls appearance.\",\n    \"symbolic_marking\": \"optional small external motif from their public identity/casts/pfp; no readable text, no logos, no generic glow/rune/sigil.\"\n  }},\n  \"final_image_prompt\": \"a detailed image prompt, 90-150 words. this is the fun part: translate this user's public randomness into one surprising grounded image of Anky doing something. the action, object, setting, props, mood, and visual metaphor must all emerge organically from bio/casts/pfp/public_mirror/gap. do not use templates, categories, stock rooms, generic props, or predictable symbolic objects. do not describe Anky's appearance because a reference image is provided. start with 'Anky is ...'. make it specific enough that this person thinks: oh wow, that is me. include no readable text, no UI, no logos, no avatar frame, no cosmic portal, no pedestal.\"\n}}",
    );

    // Try Sonnet → Haiku → OpenRouter fallback chain
    let claude_result = match crate::services::claude::call_claude_public(
        claude_key,
        "claude-sonnet-5",
        &system_prompt,
        &user_message,
        2000,
    )
    .await
    {
        Ok(r) => r,
        Err(e) => {
            tracing::warn!("Sonnet failed for mirror, falling back to Haiku: {}", e);
            match crate::services::claude::call_claude_public(
                claude_key,
                "claude-haiku-4-5-20251001",
                &system_prompt,
                &user_message,
                2000,
            )
            .await
            {
                Ok(r) => r,
                Err(e2) => {
                    tracing::warn!("Haiku also failed, trying OpenRouter: {}", e2);
                    if state.config.openrouter_api_key.is_empty() {
                        return Err(AppError::Internal(format!("Claude API error: {}", e2)));
                    }
                    let or_text = crate::services::openrouter::call_openrouter(
                        &state.config.openrouter_api_key,
                        &state.config.openrouter_anky_model,
                        &system_prompt,
                        &user_message,
                        2000,
                        120,
                    )
                    .await
                    .map_err(|e3| {
                        AppError::Internal(format!(
                            "All LLM providers failed. Claude: {}. OpenRouter: {}",
                            e2, e3
                        ))
                    })?;
                    crate::services::claude::ClaudeResult {
                        text: or_text,
                        input_tokens: 0,
                        output_tokens: 0,
                    }
                }
            }
        }
    };

    let raw_text = claude_result.text.trim().to_string();

    // Try to parse JSON — strip markdown fences if present
    let json_str = if raw_text.starts_with("```") {
        raw_text
            .trim_start_matches("```json")
            .trim_start_matches("```")
            .trim_end_matches("```")
            .trim()
    } else {
        &raw_text
    };

    let parsed: serde_json::Value = match serde_json::from_str(json_str) {
        Ok(v) => v,
        Err(_) => {
            return Ok((
                axum::http::StatusCode::UNPROCESSABLE_ENTITY,
                Json(json!({
                    "error": "parse_failed",
                    "raw": raw_text,
                })),
            )
                .into_response());
        }
    };

    let public_mirror = parsed["public_mirror"].as_str().unwrap_or("").to_string();
    let gap = parsed["gap"].as_str().unwrap_or("").to_string();
    let fd = &parsed["flux_descriptors"];
    let descriptors = FluxDescriptors {
        energy: fd["energy"].as_str().unwrap_or("rooted").to_string(),
        archetype: fd["archetype"].as_str().unwrap_or("seeker").to_string(),
        color_mood: fd["color_mood"]
            .as_str()
            .unwrap_or("deep indigo")
            .to_string(),
        posture: fd["posture"]
            .as_str()
            .unwrap_or("grounded, eyes forward")
            .to_string(),
        aura: fd["aura"].as_str().unwrap_or("quiet intensity").to_string(),
        expression: fd["expression"]
            .as_str()
            .unwrap_or("calm curiosity")
            .to_string(),
        held_object: fd["held_object"].as_str().unwrap_or("").to_string(),
        background_scene: fd["background_scene"].as_str().unwrap_or("").to_string(),
        clothing_detail: fd["clothing_detail"].as_str().unwrap_or("").to_string(),
        symbolic_marking: fd["symbolic_marking"].as_str().unwrap_or("").to_string(),
    };

    // ── Step 2b: Derive 8 kingdom items ──
    let items = {
        let items_system = items_system_prompt();
        let items_user = items_user_prompt_from_presence(
            &username,
            &display_name,
            bio,
            follower_count,
            &pfp_description,
            &casts_block,
            None, // TODO: look up Honcho context if user is linked
        );
        match derive_items(claude_key, &items_system, &items_user).await {
            Ok(items) => Some(items),
            Err(e) => {
                tracing::warn!("Failed to derive items for mirror fid={}: {}", fid, e);
                None
            }
        }
    };

    // ── Step 3: Organic final image prompt emitted by the mirror read ──
    let image_prompt = parsed["final_image_prompt"]
        .as_str()
        .map(|s| clean_prompt_fragment(s, "", 1200))
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| {
            let evidence = clean_prompt_fragment(
                &format!("{} {} {} {}", public_mirror, gap, descriptors.held_object, descriptors.background_scene),
                "",
                600,
            );
            format!(
                "Anky is doing one specific, surprising, grounded action that could only come from this public evidence: {}. Use the provided Anky reference for appearance. No readable text, UI, logos, avatar frame, cosmic portal, or pedestal.",
                evidence
            )
        });
    tracing::info!(
        fid = fid,
        username = %username,
        image_prompt = %image_prompt,
        "mirror organic image prompt prepared"
    );

    let descriptors_json = serde_json::to_string(&json!({
        "energy": &descriptors.energy,
        "archetype": &descriptors.archetype,
        "color_mood": &descriptors.color_mood,
        "posture": &descriptors.posture,
        "aura": &descriptors.aura,
        "expression": &descriptors.expression,
        "held_object": &descriptors.held_object,
        "background_scene": &descriptors.background_scene,
        "clothing_detail": &descriptors.clothing_detail,
        "symbolic_marking": &descriptors.symbolic_marking,
        "final_image_prompt": &image_prompt,
    }))
    .unwrap_or_default();

    if q.skip_image.unwrap_or(false) {
        let mirror_id = uuid::Uuid::new_v4().to_string();
        let items_json_str = items.as_ref().map(|i| i.to_json());
        {
            let db = crate::db::conn(&state.db)?;
            let _ = crate::db::queries::insert_mirror(
                &db,
                &mirror_id,
                fid,
                &username,
                &display_name,
                pfp_url.as_deref(),
                follower_count,
                bio,
                &public_mirror,
                &gap,
                &descriptors_json,
                None,
            );
            if let Some(ref ij) = items_json_str {
                let _ = crate::db::queries::set_mirror_items(&db, &mirror_id, ij);
            }
        }
        return Ok(Json(json!({
            "id": mirror_id,
            "fid": fid,
            "username": username,
            "display_name": display_name,
            "avatar_url": pfp_url,
            "follower_count": follower_count,
            "bio": bio,
            "public_mirror": public_mirror,
            "gap": gap,
            "flux_descriptors": descriptors,
            "items": items,
            "image_url": null,
            "image_prompt": image_prompt,
            "image_pending": true,
            "cached": false,
        }))
        .into_response());
    }

    let image_bytes = match tokio::time::timeout(
        std::time::Duration::from_secs(120),
        crate::services::comfyui::generate_image(&image_prompt),
    )
    .await
    {
        Ok(Ok(bytes)) => bytes,
        Ok(Err(e)) => {
            return Err(AppError::Internal(format!(
                "Image generation failed: {}",
                e
            )));
        }
        Err(_) => {
            return Ok((
                axum::http::StatusCode::GATEWAY_TIMEOUT,
                Json(json!({ "error": "Image generation timed out" })),
            )
                .into_response());
        }
    };

    let image_b64 =
        base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &image_bytes);

    // ── Persist to DB + disk ──
    let mirror_id = uuid::Uuid::new_v4().to_string();
    let image_dir = "data/mirrors";
    let _ = std::fs::create_dir_all(image_dir);
    let image_path = format!("{}/{}.png", image_dir, mirror_id);
    let _ = std::fs::write(&image_path, &image_bytes);

    let items_json_str = items.as_ref().map(|i| i.to_json());

    {
        let db = crate::db::conn(&state.db)?;
        let _ = crate::db::queries::insert_mirror(
            &db,
            &mirror_id,
            fid,
            &username,
            &display_name,
            pfp_url.as_deref(),
            follower_count,
            bio,
            &public_mirror,
            &gap,
            &descriptors_json,
            Some(&image_path),
        );
        // Store items if derived
        if let Some(ref ij) = items_json_str {
            let _ = crate::db::queries::set_mirror_items(&db, &mirror_id, ij);
        }
    }

    Ok(Json(json!({
        "id": mirror_id,
        "fid": fid,
        "username": username,
        "display_name": display_name,
        "avatar_url": pfp_url,
        "follower_count": follower_count,
        "bio": bio,
        "public_mirror": public_mirror,
        "gap": gap,
        "flux_descriptors": {
            "energy": descriptors.energy,
            "archetype": descriptors.archetype,
            "color_mood": descriptors.color_mood,
            "posture": descriptors.posture,
            "aura": descriptors.aura,
            "expression": descriptors.expression,
            "held_object": descriptors.held_object,
            "background_scene": descriptors.background_scene,
            "clothing_detail": descriptors.clothing_detail,
            "symbolic_marking": descriptors.symbolic_marking,
        },
        "items": items,
        "anky_image_b64": image_b64,
        "anky_image_mime": "image/png",
        "image_url": format!("/{}", image_path),
        "image_prompt": image_prompt,
    }))
    .into_response())
}

/// GET /image.png — serves the latest mirror image with PFP overlay composited.
/// Used as the Farcaster frame image for ankycoin.com.
pub async fn mirror_latest_image(State(state): State<AppState>) -> Result<Response, AppError> {
    use ab_glyph::{FontRef, PxScale};
    use image::{Rgba, RgbaImage};
    use imageproc::drawing::draw_text_mut;

    let width = 1200u32;
    let height = 630u32;
    let mut canvas = RgbaImage::from_pixel(width, height, Rgba([0, 0, 0, 255]));

    // Subtle purple glow gradient in center
    for y in 0..height {
        for x in 0..width {
            let cx = (x as f32 - width as f32 / 2.0) / (width as f32 / 2.0);
            let cy = (y as f32 - height as f32 * 0.4) / (height as f32 / 2.0);
            let dist = (cx * cx + cy * cy).sqrt();
            let glow = (1.0 - dist).max(0.0).powf(3.0);
            let r = (glow * 30.0) as u8;
            let g = (glow * 10.0) as u8;
            let b = (glow * 50.0) as u8;
            if r > 0 || g > 0 || b > 0 {
                canvas.put_pixel(x, y, Rgba([r, g, b, 255]));
            }
        }
    }

    let font_data = include_bytes!("../../static/fonts/Righteous-Regular.ttf");
    let font = match FontRef::try_from_slice(font_data) {
        Ok(f) => f,
        Err(_) => {
            let fallback = include_bytes!("../../static/anky-collection.png");
            return Ok((
                [
                    (axum::http::header::CONTENT_TYPE, "image/png"),
                    (axum::http::header::CACHE_CONTROL, "public, max-age=60"),
                ],
                fallback.to_vec(),
            )
                .into_response());
        }
    };

    // "ANKY" — big, center-top
    let anky_scale = PxScale::from(180.0);
    let anky_text = "ANKY";
    let anky_w = text_width(anky_text, &font, anky_scale);
    let anky_x = ((width as f32 - anky_w) / 2.0) as i32;
    draw_text_mut(
        &mut canvas,
        Rgba([255, 255, 255, 255]),
        anky_x,
        140,
        anky_scale,
        &font,
        anky_text,
    );

    // "the game" — smaller, below ANKY
    let sub_scale = PxScale::from(48.0);
    let sub_text = "the game";
    let sub_w = text_width(sub_text, &font, sub_scale);
    let sub_x = ((width as f32 - sub_w) / 2.0) as i32;
    draw_text_mut(
        &mut canvas,
        Rgba([179, 102, 255, 200]),
        sub_x,
        330,
        sub_scale,
        &font,
        sub_text,
    );

    // Get supply count
    let minted = {
        let db = crate::db::conn(&state.db).ok();
        db.and_then(|d| queries::count_minted_mirrors(&d).ok())
            .unwrap_or(0)
    };
    let counter_text = format!("{}/{}", minted, MAX_MIRROR_SUPPLY);
    let counter_scale = PxScale::from(28.0);
    let counter_w = text_width(&counter_text, &font, counter_scale);
    let counter_x = (width as f32 - counter_w - 40.0) as i32;
    draw_text_mut(
        &mut canvas,
        Rgba([179, 102, 255, 140]),
        counter_x,
        560,
        counter_scale,
        &font,
        &counter_text,
    );

    // "participants" label
    let label_scale = PxScale::from(18.0);
    let label_text = "participants";
    let label_w = text_width(label_text, &font, label_scale);
    let label_x = (width as f32 - label_w - 40.0) as i32;
    draw_text_mut(
        &mut canvas,
        Rgba([232, 224, 208, 80]),
        label_x,
        592,
        label_scale,
        &font,
        label_text,
    );

    let img = image::DynamicImage::ImageRgba8(canvas);
    let mut buf = std::io::Cursor::new(Vec::new());
    img.write_to(&mut buf, image::ImageFormat::Png)
        .map_err(|e| AppError::Internal(format!("image encode: {}", e)))?;

    Ok((
        [
            (axum::http::header::CONTENT_TYPE, "image/png"),
            (axum::http::header::CACHE_CONTROL, "public, max-age=60"),
        ],
        buf.into_inner(),
    )
        .into_response())
}

/// Estimate text width in pixels for centering.
fn text_width(text: &str, font: &ab_glyph::FontRef, scale: ab_glyph::PxScale) -> f32 {
    use ab_glyph::{Font, ScaleFont};
    let scaled = font.as_scaled(scale);
    text.chars()
        .map(|c| scaled.h_advance(font.glyph_id(c)))
        .sum()
}

/// Composite a circular PFP in the bottom-right corner of the Anky image.
async fn composite_pfp_overlay(base_png: &[u8], pfp_url: &str) -> anyhow::Result<Vec<u8>> {
    use image::{DynamicImage, GenericImageView, ImageFormat, RgbaImage};

    let mut base = image::load_from_memory(base_png)?;
    let (bw, bh) = base.dimensions();

    // Download PFP
    let pfp_resp = reqwest::get(pfp_url).await?;
    if !pfp_resp.status().is_success() {
        anyhow::bail!("pfp download failed");
    }
    let pfp_bytes = pfp_resp.bytes().await?;
    let pfp = image::load_from_memory(&pfp_bytes)?;

    // Size: ~12% of image width
    let pfp_size = (bw as f32 * 0.12) as u32;
    let pfp_resized = pfp.resize_exact(pfp_size, pfp_size, image::imageops::FilterType::Lanczos3);

    // Create circular mask
    let mut circular = RgbaImage::new(pfp_size, pfp_size);
    let center = pfp_size as f32 / 2.0;
    let radius = center;
    for y in 0..pfp_size {
        for x in 0..pfp_size {
            let dx = x as f32 - center;
            let dy = y as f32 - center;
            if dx * dx + dy * dy <= radius * radius {
                circular.put_pixel(x, y, pfp_resized.get_pixel(x, y));
            }
        }
    }

    // Draw gold border ring (2px)
    let border_w = 3u32;
    let outer_r = radius;
    let inner_r = radius - border_w as f32;
    let gold = image::Rgba([212, 168, 67, 200]);
    for y in 0..pfp_size {
        for x in 0..pfp_size {
            let dx = x as f32 - center;
            let dy = y as f32 - center;
            let dist_sq = dx * dx + dy * dy;
            if dist_sq <= outer_r * outer_r && dist_sq > inner_r * inner_r {
                circular.put_pixel(x, y, gold);
            }
        }
    }

    // Position: bottom-right with padding
    let pad = (bw as f32 * 0.03) as u32;
    let x_pos = bw - pfp_size - pad;
    let y_pos = bh - pfp_size - pad;

    image::imageops::overlay(
        &mut base,
        &DynamicImage::ImageRgba8(circular),
        x_pos as i64,
        y_pos as i64,
    );

    let mut out = std::io::Cursor::new(Vec::new());
    base.write_to(&mut out, ImageFormat::Png)?;
    Ok(out.into_inner())
}

/// GET /api/mirror/gallery?limit=50&offset=0
/// Returns all generated mirrors (without full b64 image — uses image_url instead).
pub async fn mirror_gallery(
    State(state): State<AppState>,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> Result<Response, AppError> {
    let limit: u32 = params
        .get("limit")
        .and_then(|v| v.parse().ok())
        .unwrap_or(50)
        .min(100);
    let offset: u32 = params
        .get("offset")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);

    let db = crate::db::conn(&state.db)?;
    let mut stmt = db.prepare(
        "SELECT a.id, a.reflection_id, a.fid, a.image_path, a.created_at::text,
                t.username, t.display_name, t.avatar_url, t.share_text, t.reflection_json
         FROM mirror_artifacts a
         JOIN mirror_text_reflections t ON t.id = a.reflection_id
         WHERE a.status = 'ready' AND a.image_path IS NOT NULL
         ORDER BY a.created_at DESC
         LIMIT ?1 OFFSET ?2",
    )?;
    let rows = stmt.query_map(crate::params![limit, offset], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, i64>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, String>(4)?,
            row.get::<_, String>(5)?,
            row.get::<_, String>(6)?,
            row.get::<_, Option<String>>(7)?,
            row.get::<_, String>(8)?,
            row.get::<_, String>(9)?,
        ))
    })?;
    let mirrors = rows
        .filter_map(|r| r.ok())
        .map(
            |(
                artifact_id,
                reflection_id,
                fid,
                image_path,
                created_at,
                username,
                display_name,
                avatar_url,
                share_text,
                reflection_json,
            )| {
                let reflection: serde_json::Value =
                    serde_json::from_str(&reflection_json).unwrap_or_else(|_| json!({}));
                let title = reflection
                    .get("mirror_title")
                    .or_else(|| reflection.get("title"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("public mirror");
                let excerpt = reflection
                    .get("one_line")
                    .or_else(|| reflection.get("public_pattern"))
                    .and_then(|v| v.as_str())
                    .unwrap_or(&share_text);
                json!({
                    "artifact_id": artifact_id,
                    "reflection_id": reflection_id,
                    "fid": fid,
                    "username": username,
                    "display_name": display_name,
                    "avatar_url": avatar_url,
                    "image_url": mirror_public_url(&image_path),
                    "title": title,
                    "excerpt": excerpt,
                    "share_text": share_text,
                    "detail_url": format!("https://mirror.anky.app/?artifact={}", artifact_id),
                    "created_at": created_at,
                })
            },
        )
        .collect::<Vec<_>>();

    Ok(Json(json!({ "mirrors": mirrors })).into_response())
}

/// POST /api/mirror/chat
/// Chat with a mirror's anky — the anky speaks from the mirror context.
pub async fn mirror_chat(
    State(state): State<AppState>,
    Json(body): Json<serde_json::Value>,
) -> Result<Json<serde_json::Value>, AppError> {
    let mirror_id = body["mirror_id"]
        .as_str()
        .ok_or_else(|| AppError::BadRequest("mirror_id required".into()))?;
    let message = body["message"]
        .as_str()
        .ok_or_else(|| AppError::BadRequest("message required".into()))?
        .trim();
    if message.is_empty() || message.len() > 2000 {
        return Err(AppError::BadRequest("message must be 1-2000 chars".into()));
    }

    // Load mirror from DB
    let (public_mirror, username, descriptors_json, bio) = {
        let db = crate::db::conn(&state.db)?;
        let mut stmt = db
            .prepare(
                "SELECT public_mirror, username, flux_descriptors_json, bio FROM mirrors WHERE id = ?1",
            )
            .map_err(|e| AppError::Internal(format!("DB error: {}", e)))?;
        let mut rows = stmt
            .query_map(crate::params![mirror_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                ))
            })
            .map_err(|e| AppError::Internal(format!("DB error: {}", e)))?;
        rows.next()
            .and_then(|r| r.ok())
            .ok_or_else(|| AppError::NotFound("mirror not found".into()))?
    };

    let system = format!(
        "{}\n\nyou are the anky that was summoned for @{}. you know this person. here is what you saw when you looked at their public self:\n\n{}\n\ntheir bio: {}\n\ntheir flux descriptors: {}\n\nyou speak to them directly, in second person. you are warm but honest. you see through the performance to what's underneath. keep responses short — 2-4 sentences. you are not a therapist. you are a mirror that talks back.",
        crate::services::claude::ANKY_CORE_IDENTITY,
        username,
        public_mirror,
        bio,
        descriptors_json,
    );

    // Support multi-turn: body.history is optional array of {role, content}
    let history = body["history"].as_array().cloned().unwrap_or_default();

    let mut messages: Vec<crate::services::ollama::OllamaChatMessage> = Vec::new();
    messages.push(crate::services::ollama::OllamaChatMessage {
        role: "system".into(),
        content: system,
    });
    for msg in &history {
        let role = msg["role"].as_str().unwrap_or("user");
        let content = msg["content"].as_str().unwrap_or("");
        if !content.is_empty() {
            messages.push(crate::services::ollama::OllamaChatMessage {
                role: role.to_string(),
                content: content.to_string(),
            });
        }
    }
    messages.push(crate::services::ollama::OllamaChatMessage {
        role: "user".into(),
        content: message.to_string(),
    });

    let reply = crate::services::claude::chat_haiku(&state.config.anthropic_api_key, messages)
        .await
        .map_err(|e| AppError::Internal(format!("Claude error: {}", e)))?;

    Ok(Json(json!({
        "reply": reply,
    })))
}

// ─── Solana Mirror Minting (Sojourn 9) ──────────────────────────────────────

const KINGDOMS: [(&str, &str); 8] = [
    ("Primordia", "Root"),
    ("Emblazion", "Sacral"),
    ("Chryseos", "Solar Plexus"),
    ("Eleutheria", "Heart"),
    ("Voxlumis", "Throat"),
    ("Insightia", "Third Eye"),
    ("Claridium", "Crown"),
    ("Poiesis", "Transcendent"),
];

const MAX_MIRROR_SUPPLY: i64 = 3456;

fn kingdom_from_fid(fid: u64) -> (i32, &'static str, &'static str) {
    let idx = (fid % 8) as usize;
    (idx as i32, KINGDOMS[idx].0, KINGDOMS[idx].1)
}

fn kingdom_from_address(address: &str) -> (i32, &'static str, &'static str) {
    use sha2::{Digest, Sha256};
    let hash = Sha256::digest(address.as_bytes());
    let val = u64::from_le_bytes(hash[..8].try_into().unwrap());
    let idx = (val % 8) as usize;
    (idx as i32, KINGDOMS[idx].0, KINGDOMS[idx].1)
}

/// POST /api/mirror/solana-mint — mint a mirror cNFT on Solana via Bubblegum.
/// Body: { "mirror_id": "uuid", "recipient": "solana-pubkey" }
pub async fn solana_mint_mirror(
    State(state): State<AppState>,
    Json(body): Json<serde_json::Value>,
) -> Result<Json<serde_json::Value>, AppError> {
    let mirror_id = body["mirror_id"]
        .as_str()
        .ok_or_else(|| AppError::BadRequest("mirror_id required".into()))?;
    let recipient = body["recipient"]
        .as_str()
        .ok_or_else(|| AppError::BadRequest("recipient address required".into()))?;

    if state.config.solana_mint_worker_url.is_empty() {
        return Err(AppError::Internal(
            "solana mint worker not configured".into(),
        ));
    }

    // Look up mirror and validate
    let (fid, username) = {
        let db = crate::db::conn(&state.db)?;
        let mut stmt = db
            .prepare("SELECT fid, username, solana_mint_tx FROM mirrors WHERE id = ?1")
            .map_err(|e| AppError::Internal(format!("DB: {}", e)))?;
        let row = stmt
            .query_row(crate::params![mirror_id], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<String>>(2)?,
                ))
            })
            .map_err(|_| AppError::NotFound("mirror not found".into()))?;

        if row.2.is_some() {
            return Err(AppError::BadRequest("mirror already minted".into()));
        }
        (row.0 as u64, row.1)
    };

    // Check duplicates and supply
    {
        let db = crate::db::conn(&state.db)?;
        if queries::has_fid_minted(&db, fid)
            .map_err(|e| AppError::Internal(format!("DB: {}", e)))?
        {
            return Err(AppError::BadRequest("this fid already has a mirror".into()));
        }
        if queries::has_solana_address_minted(&db, recipient)
            .map_err(|e| AppError::Internal(format!("DB: {}", e)))?
        {
            return Err(AppError::BadRequest(
                "this address already has a mirror".into(),
            ));
        }
        let minted = queries::count_minted_mirrors(&db)
            .map_err(|e| AppError::Internal(format!("DB: {}", e)))?;
        if minted >= MAX_MIRROR_SUPPLY {
            return Err(AppError::BadRequest(
                "all 3456 mirrors have been claimed".into(),
            ));
        }
    }

    let (kingdom_id, kingdom_name, _chakra) = kingdom_from_fid(fid);
    let metadata_uri = format!("https://ankycoin.com/api/mirror/metadata/{}", mirror_id);
    let name = if username.is_empty() {
        format!("Anky Mirror #{}", fid)
    } else {
        format!("Anky Mirror — @{}", username)
    };

    // Call Cloudflare Worker to mint
    let client = reqwest::Client::new();
    let worker_resp = client
        .post(format!("{}/mint", state.config.solana_mint_worker_url))
        .header(
            "Authorization",
            format!("Bearer {}", state.config.solana_mint_worker_secret),
        )
        .json(&json!({
            "mirror_id": mirror_id,
            "recipient": recipient,
            "name": name,
            "uri": metadata_uri,
            "kingdom": kingdom_id,
            "symbol": "ANKY",
        }))
        .send()
        .await
        .map_err(|e| AppError::Internal(format!("mint worker request failed: {}", e)))?;

    if !worker_resp.status().is_success() {
        let err_text = worker_resp.text().await.unwrap_or_default();
        return Err(AppError::Internal(format!(
            "mint worker error: {}",
            err_text
        )));
    }

    let mint_result: serde_json::Value = worker_resp
        .json()
        .await
        .map_err(|e| AppError::Internal(format!("mint worker response parse: {}", e)))?;

    let tx_signature = mint_result["signature"].as_str().unwrap_or("");

    // Update DB
    {
        let db = crate::db::conn(&state.db)?;
        queries::set_mirror_minted(
            &db,
            mirror_id,
            tx_signature,
            recipient,
            mint_result["asset_id"].as_str(),
            kingdom_id,
            kingdom_name,
        )
        .map_err(|e| AppError::Internal(format!("DB: {}", e)))?;
    }

    Ok(Json(json!({
        "success": true,
        "kingdom": kingdom_name,
        "kingdom_chakra": _chakra,
        "kingdom_id": kingdom_id,
        "tx_signature": tx_signature,
        "mirror_id": mirror_id,
    })))
}

/// POST /api/mirror/raw-mint — mint a mirror from a writing session (iOS app path).
/// Body: { "writing_session_id": "uuid", "recipient": "solana-pubkey" }
/// The writing must be a real anky (8+ minutes). Items are derived from the writing + Honcho context.
pub async fn raw_mint_mirror(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<serde_json::Value>,
) -> Result<Json<serde_json::Value>, AppError> {
    let writing_session_id = body["writing_session_id"]
        .as_str()
        .ok_or_else(|| AppError::BadRequest("writing_session_id required".into()))?;
    let recipient = body["recipient"]
        .as_str()
        .ok_or_else(|| AppError::BadRequest("recipient solana address required".into()))?;

    if state.config.solana_mint_worker_url.is_empty() {
        return Err(AppError::Internal(
            "solana mint worker not configured".into(),
        ));
    }

    // Auth: require bearer session
    let user_id = crate::routes::swift::bearer_auth(&state, &headers).await?;

    // Validate writing session is a real anky
    let writing_content = {
        let db = crate::db::conn(&state.db)?;
        let mut stmt = db
            .prepare("SELECT content, is_anky, user_id FROM writing_sessions WHERE id = ?1")
            .map_err(|e| AppError::Internal(format!("DB: {}", e)))?;
        let row = stmt
            .query_row(crate::params![writing_session_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i32>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })
            .map_err(|_| AppError::NotFound("writing session not found".into()))?;

        if row.1 == 0 {
            return Err(AppError::BadRequest(
                "only real ankys (8+ minutes) can be minted".into(),
            ));
        }
        if row.2 != user_id {
            return Err(AppError::BadRequest(
                "this writing session belongs to another user".into(),
            ));
        }
        row.0
    };

    // Check supply + address uniqueness
    {
        let db = crate::db::conn(&state.db)?;
        if queries::has_solana_address_minted(&db, recipient)
            .map_err(|e| AppError::Internal(format!("DB: {}", e)))?
        {
            return Err(AppError::BadRequest(
                "this address already has a mirror".into(),
            ));
        }
        let minted = queries::count_minted_mirrors(&db)
            .map_err(|e| AppError::Internal(format!("DB: {}", e)))?;
        if minted >= MAX_MIRROR_SUPPLY {
            return Err(AppError::BadRequest(
                "all 3456 mirrors have been claimed".into(),
            ));
        }
        // Check if user already has a minted mirror
        if queries::has_user_minted(&db, &user_id)
            .map_err(|e| AppError::Internal(format!("DB: {}", e)))?
        {
            return Err(AppError::BadRequest(
                "you already have a minted mirror".into(),
            ));
        }
    }

    // Get Honcho context for this user
    let honcho_context = if crate::services::honcho::is_configured(&state.config) {
        crate::services::honcho::get_peer_context(
            &state.config.honcho_api_key,
            &state.config.honcho_workspace_id,
            &user_id,
        )
        .await
        .unwrap_or(None)
    } else {
        None
    };

    // Derive 8 kingdom items from writing + Honcho context
    let items_system = items_system_prompt();
    let items_user = items_user_prompt_from_writing(&writing_content, honcho_context.as_deref());
    let items = derive_items(&state.config.anthropic_api_key, &items_system, &items_user)
        .await
        .map_err(|e| AppError::Internal(format!("Item derivation failed: {}", e)))?;

    // Generate image from items
    let image_prompt = items.to_image_prompt();
    let image_bytes = match tokio::time::timeout(
        std::time::Duration::from_secs(120),
        crate::services::comfyui::generate_image(&image_prompt),
    )
    .await
    {
        Ok(Ok(bytes)) => bytes,
        Ok(Err(e)) => {
            return Err(AppError::Internal(format!(
                "Image generation failed: {}",
                e
            )));
        }
        Err(_) => {
            return Err(AppError::Internal("Image generation timed out".into()));
        }
    };

    // Persist mirror + image
    let mirror_id = uuid::Uuid::new_v4().to_string();
    let image_dir = "data/mirrors";
    let _ = std::fs::create_dir_all(image_dir);
    let image_path = format!("{}/{}.png", image_dir, mirror_id);
    let _ = std::fs::write(&image_path, &image_bytes);

    let (kingdom_id, kingdom_name, _chakra) = kingdom_from_address(recipient);

    {
        let db = crate::db::conn(&state.db)?;
        queries::insert_raw_mirror(&db, &mirror_id, &user_id, recipient)
            .map_err(|e| AppError::Internal(format!("DB: {}", e)))?;
        let _ = queries::set_mirror_items(&db, &mirror_id, &items.to_json());
        let _ = db.execute(
            "UPDATE mirrors SET image_path = ?1 WHERE id = ?2",
            crate::params![image_path, mirror_id],
        );
    }

    // Call Cloudflare Worker to mint
    let metadata_uri = format!("https://ankycoin.com/api/mirror/metadata/{}", mirror_id);
    let name = format!("Anky Mirror — raw");

    let client = reqwest::Client::new();
    let worker_resp = client
        .post(format!("{}/mint", state.config.solana_mint_worker_url))
        .header(
            "Authorization",
            format!("Bearer {}", state.config.solana_mint_worker_secret),
        )
        .json(&json!({
            "mirror_id": mirror_id,
            "recipient": recipient,
            "name": name,
            "uri": metadata_uri,
            "kingdom": kingdom_id,
            "symbol": "ANKY",
        }))
        .send()
        .await
        .map_err(|e| AppError::Internal(format!("mint worker request failed: {}", e)))?;

    if !worker_resp.status().is_success() {
        let err_text = worker_resp.text().await.unwrap_or_default();
        return Err(AppError::Internal(format!(
            "mint worker error: {}",
            err_text
        )));
    }

    let mint_result: serde_json::Value = worker_resp
        .json()
        .await
        .map_err(|e| AppError::Internal(format!("mint worker response parse: {}", e)))?;

    let tx_signature = mint_result["signature"].as_str().unwrap_or("");

    // Update DB with mint result
    {
        let db = crate::db::conn(&state.db)?;
        queries::set_mirror_minted(
            &db,
            &mirror_id,
            tx_signature,
            recipient,
            mint_result["asset_id"].as_str(),
            kingdom_id,
            kingdom_name,
        )
        .map_err(|e| AppError::Internal(format!("DB: {}", e)))?;
    }

    Ok(Json(json!({
        "success": true,
        "mirror_id": mirror_id,
        "kingdom": kingdom_name,
        "kingdom_chakra": _chakra,
        "kingdom_id": kingdom_id,
        "tx_signature": tx_signature,
        "items": items,
        "image_url": format!("/{}", image_path),
    })))
}

/// GET /api/mirror/supply — current mint count.
pub async fn mirror_supply(
    State(state): State<AppState>,
) -> Result<Json<serde_json::Value>, AppError> {
    let db = crate::db::conn(&state.db)?;
    let minted =
        queries::count_minted_mirrors(&db).map_err(|e| AppError::Internal(format!("DB: {}", e)))?;
    Ok(Json(json!({
        "minted": minted,
        "max_supply": MAX_MIRROR_SUPPLY,
        "remaining": MAX_MIRROR_SUPPLY - minted,
    })))
}

/// GET /api/mirror/collection-metadata — Metaplex-compatible collection JSON.
pub async fn mirror_collection_metadata(State(state): State<AppState>) -> Json<serde_json::Value> {
    let authority = &state.config.solana_authority_pubkey;
    Json(json!({
        "name": "Anky Sojourn 9",
        "symbol": "ANKY",
        "description": "3,456 mirrors for the 9th sojourn. each one reflects a human who showed up to write. the cost is presence.",
        "image": "https://ankycoin.com/static/anky-collection.png",
        "external_url": "https://ankycoin.com",
        "seller_fee_basis_points": 0,
        "properties": {
            "category": "image",
            "creators": [{
                "address": authority,
                "verified": true,
                "share": 100
            }]
        }
    }))
}

/// GET /api/mirror/metadata/{id} — Metaplex-compatible metadata JSON for a mirror cNFT.
pub async fn mirror_metadata(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, AppError> {
    let db = crate::db::conn(&state.db)?;
    let mirror = queries::get_mirror_full(&db, &id)
        .map_err(|e| AppError::Internal(format!("DB: {}", e)))?
        .ok_or_else(|| AppError::NotFound("mirror not found".into()))?;

    let (
        _id,
        fid,
        username,
        _display_name,
        _avatar_url,
        _follower_count,
        _bio,
        public_mirror,
        _gap,
        _descriptors_json,
        image_path,
        _created_at,
        _solana_mint_tx,
        _solana_recipient,
        kingdom,
        kingdom_name,
        mirror_type,
        _user_id,
    ) = mirror;

    let is_raw = mirror_type == "raw";

    let image_url = image_path
        .as_deref()
        .map(|p| {
            if p.starts_with("http") {
                p.to_string()
            } else {
                format!("https://ankycoin.com/{}", p)
            }
        })
        .unwrap_or_else(|| "https://ankycoin.com/static/anky-default.png".to_string());

    // Load items from DB
    let items_json_str = queries::get_mirror_items(&db, &id)
        .map_err(|e| AppError::Internal(format!("DB: {}", e)))?;
    let items: Option<AnkyItems> = items_json_str.as_deref().and_then(AnkyItems::from_json);

    let description = if is_raw && items.is_none() {
        "this mirror has not yet reflected".to_string()
    } else if is_raw {
        "a mirror born from writing. the cost was presence.".to_string()
    } else {
        public_mirror
    };

    let name = if is_raw {
        "Anky Mirror — raw".to_string()
    } else if username.is_empty() {
        format!("Anky Mirror #{}", fid)
    } else {
        format!("Anky Mirror — @{}", username)
    };

    let mut attributes = vec![json!({
        "trait_type": "Mirror Type",
        "value": if is_raw { "Raw" } else { "Public" },
    })];

    if let Some(kn) = &kingdom_name {
        attributes.push(json!({ "trait_type": "Kingdom", "value": kn }));
    }
    if let Some(ki) = kingdom {
        if ki < 8 {
            attributes.push(json!({ "trait_type": "Chakra", "value": KINGDOMS[ki as usize].1 }));
        }
    }

    attributes.push(json!({ "trait_type": "Sojourn", "value": 9 }));

    if is_raw {
        if let Some(ref recipient) = _solana_recipient {
            attributes.push(json!({ "trait_type": "Writer", "value": recipient }));
        }
    } else {
        attributes.push(json!({ "trait_type": "FID", "value": fid }));
        if !username.is_empty() {
            attributes.push(json!({ "trait_type": "Username", "value": username }));
        }
    }

    // Add kingdom items as attributes
    if let Some(ref items) = items {
        for item in &items.items {
            attributes.push(json!({
                "trait_type": format!("{} Item", item.kingdom),
                "value": item.name,
            }));
        }
    }

    // Add sealed session hash if one exists for this writing-born mirror
    if is_raw {
        if let Some(ref uid) = _user_id {
            if let Some(hash) = super::sealed::get_latest_session_hash_by_user(&db, uid) {
                attributes.push(json!({ "trait_type": "session_hash", "value": hash }));
            }
        }
    }

    let external_url = if is_raw {
        "https://anky.app".to_string()
    } else {
        format!("https://ankycoin.com/?fid={}", fid)
    };

    Ok(Json(json!({
        "name": name,
        "symbol": "ANKY",
        "description": description,
        "image": image_url,
        "external_url": external_url,
        "seller_fee_basis_points": 0,
        "attributes": attributes,
        "properties": {
            "category": "image",
            "files": [{
                "uri": image_url,
                "type": "image/png",
            }],
            "creators": [{
                "address": state.config.solana_authority_pubkey,
                "verified": true,
                "share": 100,
            }],
        },
    })))
}

// ── Reflection-first Anky Mirrors miniapp pipeline ─────────────────────────

const MIRROR_REFLECTION_PROMPT_VERSION: i64 = 6;
const MIRROR_REFLECTION_SCHEMA_VERSION: i64 = 3;
const MIRROR_PFP_CUES_PROMPT_VERSION: i64 = 3;
const MIRROR_PFP_CUES_SCHEMA_VERSION: i64 = 2;
const MIRROR_IMAGE_PROMPT_VERSION: i64 = 3;
const MIRROR_ARTIFACT_SCHEMA_VERSION: i64 = 3;
const MIRROR_REFERENCE_SET_VERSION: i64 = 1;
const MIRROR_COUCH_SEED_VERSION: i64 = 1;
const MIRROR_ANKY_REFERENCE_VERSION: i64 = 1;
const MIRROR_IMAGE_PROVIDER: &str = "comfyui";
const MIRROR_IMAGE_MODEL: &str = "local-flux-lora";
const MIRROR_ARTIFACT_COST_ESTIMATE_USD: f64 = 0.0;

fn env_flag(name: &str) -> bool {
    matches!(
        std::env::var(name)
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str(),
        "1" | "true" | "yes" | "on"
    )
}

fn cloud_vision_allowed() -> bool {
    env_flag("ANKY_ALLOW_CLOUD_VISION") || env_flag("ANKY_ALLOW_CLOUD_AI")
}

fn cloud_image_allowed() -> bool {
    env_flag("ANKY_ALLOW_CLOUD_IMAGE") || env_flag("ANKY_ALLOW_CLOUD_AI")
}

fn image_file_data_url(path: &std::path::Path) -> Result<String, AppError> {
    let bytes = std::fs::read(path)
        .map_err(|e| AppError::Internal(format!("vision image read failed: {}", e)))?;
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
    let b64 = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &bytes);
    Ok(format!("data:{};base64,{}", mime, b64))
}
const MIRROR_TEXT_MODEL: &str = "claude-sonnet-5";

/// Canonical Anky identity block — byte-identical prefix of every mirror image
/// prompt. Locked morphology is a LoRA-dataset requirement, not an aesthetic
/// preference: 888 minted images become the training set.
const ANKY_IMAGE_IDENTITY_BLOCK: &str = "Anky is a small blue mythic humanoid figure with cobalt/azure skin, large golden-brown expressive eyes, pointed ears, purple spiral hair/headpiece, gold ornaments, subtle geometric markings, and a calm mischievous presence. Match the attached Anky reference image exactly for skin tone, hair, eyes, face structure, and body proportions.";

/// Canonical constraint block — byte-identical suffix of every mirror image prompt.
const MIRROR_IMAGE_CONSTRAINT_BLOCK: &str = "Hard constraints: Anky's morphology is locked — cobalt/azure skin, purple spiral hair, golden-brown eyes, face structure and body exactly as the reference; PFP cues may influence environment, palette, props, accessories, and mood only, never Anky's body. Do not copy the user's PFP directly; do not recreate faces, avatars, logos, copyrighted images, or exact PFP composition; do not generate a literal portrait of the user. Absolutely no rendered text anywhere in the image: no legible characters, letters, numbers, words, captions, signage, code, or handwriting; no app interfaces, UI, browser windows, or screens showing readable content; no brand marks or logos. Ban generic mystical mirror/chamber imagery, cosmic portals, tarot symmetry, and text-heavy poster layouts. Anky must remain recognizable as Anky, tangible and physical, not a random elf, human child, mascot costume, flat icon, or generic fantasy spirit.";

/// Approved camera/lighting recipes: (key, camera/framing, lighting).
/// Across 888 images the LoRA needs pose/environment/lighting variety, or it
/// learns one scene instead of one character. Recipe A is the old hardcoded one.
const CAMERA_RECIPES: [(&str, &str, &str); 4] = [
    (
        "A",
        "three-quarter cinematic medium shot at desk height, 35mm lens feeling, foreground object slightly out of focus, Anky sharp in the middle ground, background readable but not poster-flat",
        "naturalistic practical-light mix with one cool overhead source, soft shadows, tactile dust and fingerprints visible",
    ),
    (
        "B",
        "low-angle wide shot, 24mm lens feeling, Anky small but central against a tall environment, strong leading lines, deep depth of field",
        "late golden-hour sunlight raking sideways through the scene, long warm shadows, atmospheric haze catching the light",
    ),
    (
        "C",
        "overhead top-down composition looking straight down at Anky working amid arranged objects, flat-lay energy but with true depth and cast shadows",
        "single warm lamp pooling light in the center, edges falling into soft darkness, paper and material textures emphasized",
    ),
    (
        "D",
        "close medium shot at Anky's eye level, 50mm lens feeling, shallow depth of field, background bokeh with concrete recognizable shapes",
        "cool window light from one side against a warm interior practical on the other, gentle rim light on Anky's silhouette",
    ),
];

/// Kingdom accent palettes, indexed like KINGDOMS. Deterministic per fid: gives
/// lore coherence and a controlled variety axis for the LoRA dataset.
const KINGDOM_ACCENTS: [&str; 8] = [
    "ember red and iron",
    "molten orange and fired clay",
    "golden yellow and brass",
    "verdant green and moss",
    "cerulean and hammered silver",
    "indigo and moonstone",
    "violet-white and clear quartz",
    "iridescent opal and void-black",
];

fn camera_recipe(key: &str) -> (&'static str, &'static str, &'static str) {
    CAMERA_RECIPES
        .iter()
        .find(|(k, _, _)| *k == key)
        .copied()
        .unwrap_or(CAMERA_RECIPES[0])
}

fn kingdom_genesis(fid: u64) -> (serde_json::Value, &'static str) {
    let (idx, name, chakra) = kingdom_from_fid(fid);
    let accent = KINGDOM_ACCENTS[(idx as usize).min(7)];
    (
        json!({
            "frame": "public mask, not private soul",
            "ritual": "reflection first, artifact second",
            "safety": "all claims must be public-evidence based",
            "kingdom": {
                "name": name,
                "chakra": chakra,
                "accent_palette": accent,
                "note": "let this kingdom quietly color word choice and the artifact's accent palette; never name the kingdom in user-facing text"
            }
        }),
        accent,
    )
}

#[derive(Debug, Clone)]
struct MirrorTextRow {
    id: String,
    fid: i64,
    username: String,
    display_name: String,
    avatar_url: Option<String>,
    follower_count: i64,
    bio: String,
    cast_count: i64,
    corpus_hash: String,
    reflection_json: String,
    share_text: String,
    pfp_hash: Option<String>,
    evidence_ledger_json: String,
    signal_map_json: String,
    pfp_cues_json: String,
}

fn mirror_image_model() -> String {
    std::env::var("ANKY_LOCAL_IMAGE_MODEL").unwrap_or_else(|_| MIRROR_IMAGE_MODEL.to_string())
}

fn mirror_generation_disabled() -> bool {
    std::env::var("MIRROR_IMAGE_GENERATION_DISABLED")
        .map(|v| matches!(v.to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on"))
        .unwrap_or(false)
}

fn mirror_daily_generation_limit() -> i64 {
    std::env::var("MIRROR_DAILY_GENERATION_LIMIT")
        .ok()
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(3)
        .max(0)
}

#[derive(Debug, Clone)]
struct MirrorArtifactState {
    id: String,
    status: String,
    image_path: Option<String>,
    failure_reason: Option<String>,
    generation_attempts: i64,
    retry_eligible: bool,
    created_at: Option<String>,
    updated_at: Option<String>,
}

impl MirrorArtifactState {
    fn response(
        &self,
        reflection_id: &str,
        fid: u64,
        corpus_hash: &str,
        cached: bool,
    ) -> serde_json::Value {
        json!({
            "id": self.id,
            "artifact_id": self.id,
            "reflection_id": reflection_id,
            "fid": fid,
            "corpus_hash": corpus_hash,
            "status": self.status,
            "image_url": self.image_path.as_ref().map(|p| mirror_public_url(p)),
            "failure_reason": self.failure_reason,
            "retry_eligible": self.retry_eligible,
            "generation_attempts": self.generation_attempts,
            "created_at": self.created_at,
            "updated_at": self.updated_at,
            "cached": cached,
        })
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("0x{}", hex::encode(hasher.finalize()))
}

fn strip_json_fences_local(raw: &str) -> &str {
    let trimmed = raw.trim();
    if trimmed.starts_with("```") {
        trimmed
            .trim_start_matches("```json")
            .trim_start_matches("```")
            .trim_end_matches("```")
            .trim()
    } else {
        trimmed
    }
}

fn mirror_public_url(path: &str) -> String {
    if path.starts_with("http://") || path.starts_with("https://") || path.starts_with('/') {
        path.to_string()
    } else {
        format!("/{}", path)
    }
}

fn pfp_cue_system_prompt() -> &'static str {
    "You extract text-only symbolic cues from a Farcaster profile picture for an Anky mirror. Return compact JSON only. The final image generator will NOT receive this image; a fixed reference image controls the Anky character's appearance. Morphology invariant: nothing you output may be used to change Anky's skin tone, hair, eyes, face structure, or body — do not describe the subject's hair color, skin tone, facial features, or body at all. Cues may only influence: environment, palette, props, accessories, and mood. Do not identify people. Do not recreate faces, logos, exact characters, copyrighted imagery, or exact composition."
}

fn pfp_cue_user_prompt() -> &'static str {
    "Return JSON: {\"palette\":[\"2-4 color/mood cues\"],\"composition\":[\"1-3 composition cues\"],\"mood\":[\"1-3 mood cues\"],\"symbolic_echoes\":[\"1-4 object/symbol cues\"],\"materials\":[\"1-4 texture/material cues\"],\"prop_echoes\":[\"0-3 wearable or holdable props visible in the image that Anky could carry or wear WITHOUT changing its body — e.g. tortoiseshell glasses, a knit beanie, a chain necklace; empty array if none\"],\"do_not_copy\":[\"faces\",\"hair\",\"skin tone\",\"body\",\"logos\",\"exact avatar\",\"exact composition\"]}. Keep it compact and text-only."
}

async fn fetch_mirror_corpus(
    state: &AppState,
    fid: u64,
) -> Result<
    (
        crate::services::mirror_signal::PublicCorpusSnapshot,
        serde_json::Value,
    ),
    AppError,
> {
    let api_key = &state.config.neynar_api_key;
    if api_key.trim().is_empty() {
        return Err(AppError::Internal(
            "NEYNAR_API_KEY is not configured".into(),
        ));
    }
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(45))
        .build()
        .map_err(|e| AppError::Internal(format!("http client: {}", e)))?;
    let profile_resp = client
        .get("https://api.neynar.com/v2/farcaster/user/bulk")
        .query(&[("fids", fid.to_string())])
        .header("x-api-key", api_key)
        .header("accept", "application/json")
        .send()
        .await
        .map_err(|e| AppError::Internal(format!("Neynar profile request failed: {}", e)))?;
    if !profile_resp.status().is_success() {
        let status = profile_resp.status();
        let body = profile_resp.text().await.unwrap_or_default();
        return Err(AppError::Internal(format!(
            "Neynar profile error {}: {}",
            status,
            body.chars().take(300).collect::<String>()
        )));
    }
    let profile_data: serde_json::Value = profile_resp.json().await?;
    let user = profile_data["users"]
        .as_array()
        .and_then(|arr| arr.first())
        .cloned()
        .ok_or_else(|| AppError::NotFound("FID not found".into()))?;
    let identity = crate::services::mirror_signal::identity_from_neynar_user(fid, &user);
    let casts_resp = client
        .get("https://api.neynar.com/v2/farcaster/feed/user/casts")
        .query(&[("fid", fid.to_string()), ("limit", "50".to_string())])
        .header("x-api-key", api_key)
        .header("accept", "application/json")
        .send()
        .await
        .map_err(|e| AppError::Internal(format!("Neynar casts request failed: {}", e)))?;
    let casts: Vec<serde_json::Value> = if casts_resp.status().is_success() {
        let casts_data: serde_json::Value = casts_resp.json().await?;
        casts_data["casts"].as_array().cloned().unwrap_or_default()
    } else {
        Vec::new()
    };
    let top_level = casts
        .iter()
        .filter(|c| c.get("parent_hash").map(|v| v.is_null()).unwrap_or(true))
        .cloned()
        .collect::<Vec<_>>();
    let replies = casts
        .iter()
        .filter(|c| !c.get("parent_hash").map(|v| v.is_null()).unwrap_or(true))
        .cloned()
        .collect::<Vec<_>>();
    let mut popular = casts.clone();
    popular.sort_by_key(|c| {
        std::cmp::Reverse(
            c.get("reactions")
                .and_then(|r| r.get("likes_count"))
                .and_then(|v| v.as_u64())
                .unwrap_or(0),
        )
    });
    let buckets = vec![
        crate::services::mirror_signal::CorpusBucket {
            name: "recent_top_level".into(),
            fetched: true,
            note: None,
            receipts: crate::services::mirror_signal::receipts_from_casts(
                "recent_top_level",
                &top_level,
                24,
            ),
        },
        crate::services::mirror_signal::CorpusBucket {
            name: "recent_replies".into(),
            fetched: true,
            note: None,
            receipts: crate::services::mirror_signal::receipts_from_casts(
                "recent_replies",
                &replies,
                12,
            ),
        },
        crate::services::mirror_signal::CorpusBucket {
            name: "popular_casts".into(),
            fetched: true,
            note: Some("recent casts sorted by visible likes when available".into()),
            receipts: crate::services::mirror_signal::receipts_from_casts(
                "popular_casts",
                &popular,
                8,
            ),
        },
    ];
    let snapshot = crate::services::mirror_signal::build_snapshot(identity, buckets);
    let corpus_json = serde_json::to_value(&snapshot).unwrap_or_else(|_| json!({}));
    Ok((snapshot, corpus_json))
}

async fn get_or_create_pfp_cues(
    state: &AppState,
    pfp_url: Option<&str>,
) -> Result<(Option<String>, serde_json::Value), AppError> {
    let Some(url) = pfp_url.filter(|u| !u.trim().is_empty()) else {
        return Ok((
            None,
            json!({"palette":["inky black","soft cobalt"],"composition":["center-weighted public mask with empty space around it"],"mood":["signal still forming"],"symbolic_echoes":[],"materials":["matte black","soft glow"],"prop_echoes":[],"do_not_copy":["faces","hair","skin tone","body","logos","exact avatar","exact composition"]}),
        ));
    };
    let (bytes, mime) = crate::services::neynar::download_image(url)
        .await
        .map_err(|e| AppError::Internal(format!("pfp download failed: {}", e)))?;
    let pfp_hash = sha256_hex(&bytes);
    {
        let db = crate::db::conn(&state.db)?;
        if let Some(cached) = crate::db::queries::get_mirror_pfp_cues(
            &db,
            &pfp_hash,
            MIRROR_PFP_CUES_PROMPT_VERSION,
            MIRROR_PFP_CUES_SCHEMA_VERSION,
        )? {
            let cues = serde_json::from_str(&cached).unwrap_or_else(|_| json!({}));
            return Ok((Some(pfp_hash), cues));
        }
    }
    let image_dir = std::path::Path::new(crate::services::openai_image::MIRROR_PFP_CACHE_DIR);
    std::fs::create_dir_all(image_dir)
        .map_err(|e| AppError::Internal(format!("pfp cache mkdir: {}", e)))?;
    let image_path = image_dir.join(format!("{}.img", pfp_hash.trim_start_matches("0x")));
    std::fs::write(&image_path, &bytes)
        .map_err(|e| AppError::Internal(format!("pfp cache write: {}", e)))?;
    let cues = if cloud_vision_allowed() && !state.config.openrouter_api_key.trim().is_empty() {
        let b64 = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &bytes);
        let data_url = format!("data:{};base64,{}", mime, b64);
        match crate::services::openrouter::call_openrouter_vision_json(
            &state.config.openrouter_api_key,
            &state.config.openrouter_vision_model,
            pfp_cue_system_prompt(),
            pfp_cue_user_prompt(),
            &data_url,
            700,
            60,
        )
        .await
        {
            Ok(v) => v,
            Err(e) => {
                tracing::warn!("OpenRouter Gemini pfp cue extraction failed for {}: {}", pfp_hash, e);
                json!({"palette":["borrow the avatar's dominant palette softly"],"composition":["echo the avatar mood without copying it"],"mood":["public mask, not private self"],"symbolic_echoes":[],"materials":["soft glow","physical texture"],"prop_echoes":[],"do_not_copy":["faces","hair","skin tone","body","logos","exact avatar","exact composition"]})
            }
        }
    } else {
        json!({"palette":["borrow the avatar's dominant palette softly"],"composition":["echo the avatar mood without copying it"],"mood":["public mask, not private self"],"symbolic_echoes":[],"materials":["soft glow","physical texture"],"prop_echoes":[],"do_not_copy":["faces","hair","skin tone","body","logos","exact avatar","exact composition"]})
    };
    let cues_json = serde_json::to_string(&cues).unwrap_or_else(|_| "{}".into());
    {
        let db = crate::db::conn(&state.db)?;
        crate::db::queries::upsert_mirror_pfp_cues(
            &db,
            &pfp_hash,
            MIRROR_PFP_CUES_PROMPT_VERSION,
            MIRROR_PFP_CUES_SCHEMA_VERSION,
            &cues_json,
            Some(&state.config.openrouter_vision_model),
        )?;
    }
    Ok((Some(pfp_hash), cues))
}

fn reflection_response_from_row(
    row: MirrorTextRow,
    ready_artifact: Option<(String, Option<String>, String)>,
    include_debug: bool,
) -> serde_json::Value {
    let reflection: serde_json::Value =
        serde_json::from_str(&row.reflection_json).unwrap_or_else(|_| json!({}));
    let image_url = ready_artifact
        .as_ref()
        .and_then(|(_, path, _)| path.as_ref().map(|p| mirror_public_url(p)));
    let mut out = json!({
        "reflection_id": row.id,
        "fid": row.fid,
        "target_fid": row.fid,
        "corpus_hash": row.corpus_hash,
        "public_mirror": reflection.get("full_markdown_reflection").or_else(|| reflection.get("public_pattern")).and_then(|v| v.as_str()).unwrap_or(""),
        "share_text": row.share_text,
        "artifact_status": ready_artifact.as_ref().map(|(_, _, status)| status.as_str()).unwrap_or("not_summoned"),
        "image_url": image_url,
        "artifact_id": ready_artifact.as_ref().map(|(id, _, _)| id),
        "username": row.username,
        "display_name": row.display_name,
        "avatar_url": row.avatar_url,
        "cast_count": row.cast_count,
    });
    if include_debug {
        let signal_map: serde_json::Value =
            serde_json::from_str(&row.signal_map_json).unwrap_or_else(|_| json!({}));
        let pfp_cues: serde_json::Value =
            serde_json::from_str(&row.pfp_cues_json).unwrap_or_else(|_| json!({}));
        let evidence: serde_json::Value =
            serde_json::from_str(&row.evidence_ledger_json).unwrap_or_else(|_| json!([]));
        if let Some(obj) = out.as_object_mut() {
            obj.insert("id".into(), json!(row.id));
            obj.insert("follower_count".into(), json!(row.follower_count));
            obj.insert("bio".into(), json!(row.bio));
            obj.insert("pfp_hash".into(), json!(row.pfp_hash));
            obj.insert("reflection".into(), reflection);
            obj.insert("evidence_ledger".into(), evidence);
            obj.insert("signal_map".into(), signal_map);
            obj.insert("pfp_cues".into(), pfp_cues);
            obj.insert("cached".into(), json!(true));
            obj.insert(
                "reflection_prompt_version".into(),
                json!(MIRROR_REFLECTION_PROMPT_VERSION),
            );
            obj.insert(
                "reflection_schema_version".into(),
                json!(MIRROR_REFLECTION_SCHEMA_VERSION),
            );
            obj.insert(
                "pfp_cues_prompt_version".into(),
                json!(MIRROR_PFP_CUES_PROMPT_VERSION),
            );
            obj.insert(
                "pfp_cues_schema_version".into(),
                json!(MIRROR_PFP_CUES_SCHEMA_VERSION),
            );
            obj.insert(
                "doctrine".into(),
                json!({
                    "mirror": "not the user's soul; their public mask with fingerprints on it",
                    "artifact": "not identity; evidence made visible"
                }),
            );
        }
    }
    out
}

fn parse_u64_field(body: &serde_json::Value, names: &[&str]) -> Option<u64> {
    names.iter().find_map(|name| {
        body.get(*name).and_then(|v| {
            v.as_u64()
                .or_else(|| v.as_str().and_then(|s| s.parse::<u64>().ok()))
        })
    })
}

fn query_u64(params: &std::collections::HashMap<String, String>, names: &[&str]) -> Option<u64> {
    names
        .iter()
        .find_map(|name| params.get(*name).and_then(|v| v.parse::<u64>().ok()))
}

fn validate_mirror_reflection_context(
    db: &crate::db::Connection,
    target_fid: u64,
    reflection_id: &str,
    corpus_hash: &str,
) -> Result<MirrorTextRow, AppError> {
    let row = get_reflection_row_by_id(db, reflection_id)?
        .ok_or_else(|| AppError::NotFound("reflection not found".into()))?;
    if row.fid as u64 != target_fid {
        return Err(AppError::BadRequest(
            "target_fid does not match reflection".into(),
        ));
    }
    if row.corpus_hash != corpus_hash {
        return Err(AppError::BadRequest(
            "corpus_hash does not match saved reflection".into(),
        ));
    }
    Ok(row)
}

fn saved_mirror_corpus_exists(
    db: &crate::db::Connection,
    fid: u64,
    corpus_hash: &str,
) -> Result<(), AppError> {
    let mut stmt = db.prepare(
        "SELECT corpus_hash FROM mirror_public_corpora WHERE corpus_hash = ?1 AND fid = ?2 LIMIT 1",
    )?;
    let mut rows = stmt.query_map(crate::params![corpus_hash, fid as i64], |row| {
        row.get::<_, String>(0)
    })?;
    if rows.next().is_some() {
        Ok(())
    } else {
        Err(AppError::BadRequest(
            "saved public corpus missing for reflection".into(),
        ))
    }
}

fn mirror_reflection_has_been_read(
    db: &crate::db::Connection,
    viewer_fid: u64,
    target_fid: u64,
    reflection_id: &str,
    corpus_hash: &str,
) -> Result<bool, AppError> {
    let mut stmt = db.prepare("SELECT id FROM mirror_reflection_reads WHERE COALESCE(viewer_fid, fid) = ?1 AND COALESCE(target_fid, fid) = ?2 AND reflection_id = ?3 AND corpus_hash = ?4 AND reveal_gesture_completed = TRUE LIMIT 1")?;
    let mut rows = stmt.query_map(
        crate::params![
            viewer_fid as i64,
            target_fid as i64,
            reflection_id,
            corpus_hash
        ],
        |row| row.get::<_, String>(0),
    )?;
    Ok(rows.next().transpose()?.is_some())
}

fn get_reflection_row_by_id(
    db: &crate::db::Connection,
    reflection_id: &str,
) -> Result<Option<MirrorTextRow>, AppError> {
    let mut stmt = db.prepare("SELECT id, fid, username, display_name, avatar_url, follower_count, bio, cast_count, corpus_hash, reflection_json, share_text, COALESCE(pfp_hash,''), evidence_ledger_json, signal_map_json, pfp_cues_json FROM mirror_text_reflections WHERE id = ?1 LIMIT 1")?;
    let mut rows = stmt.query_map(crate::params![reflection_id], |row| {
        Ok(MirrorTextRow {
            id: row.get(0)?,
            fid: row.get(1)?,
            username: row.get(2)?,
            display_name: row.get(3)?,
            avatar_url: row.get(4)?,
            follower_count: row.get(5)?,
            bio: row.get(6)?,
            cast_count: row.get(7)?,
            corpus_hash: row.get(8)?,
            reflection_json: row.get(9)?,
            share_text: row.get(10)?,
            pfp_hash: {
                let s: String = row.get(11)?;
                if s.is_empty() {
                    None
                } else {
                    Some(s)
                }
            },
            evidence_ledger_json: row.get(12)?,
            signal_map_json: row.get(13)?,
            pfp_cues_json: row.get(14)?,
        })
    })?;
    Ok(rows.next().and_then(|r| r.ok()))
}

fn get_ready_artifact_for_reflection(
    db: &crate::db::Connection,
    reflection_id: &str,
) -> Option<(String, Option<String>, String)> {
    let mut stmt = db.prepare("SELECT id, image_path, status FROM mirror_artifacts WHERE reflection_id = ?1 AND artifact_schema_version = ?2 AND artifact_prompt_version = ?3 ORDER BY CASE status WHEN 'ready' THEN 0 WHEN 'generating' THEN 1 WHEN 'failed' THEN 2 ELSE 3 END, created_at DESC LIMIT 1").ok()?;
    let mut rows = stmt
        .query_map(
            crate::params![
                reflection_id,
                MIRROR_ARTIFACT_SCHEMA_VERSION,
                MIRROR_IMAGE_PROMPT_VERSION
            ],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, Option<String>>(1)?,
                    row.get::<_, String>(2)?,
                ))
            },
        )
        .ok()?;
    rows.next().and_then(|r| r.ok())
}

fn get_artifact_state(
    db: &crate::db::Connection,
    reflection_id: &str,
    corpus_hash: &str,
) -> Result<Option<MirrorArtifactState>, AppError> {
    let mut stmt = db.prepare("SELECT id, status, image_path, failure_reason, generation_attempts, retry_eligible, created_at::text, updated_at::text FROM mirror_artifacts WHERE reflection_id = ?1 AND corpus_hash = ?2 AND artifact_schema_version = ?3 AND artifact_prompt_version = ?4 ORDER BY created_at DESC LIMIT 1")?;
    let mut rows = stmt.query_map(
        crate::params![
            reflection_id,
            corpus_hash,
            MIRROR_ARTIFACT_SCHEMA_VERSION,
            MIRROR_IMAGE_PROMPT_VERSION
        ],
        |row| {
            Ok(MirrorArtifactState {
                id: row.get(0)?,
                status: row.get(1)?,
                image_path: row.get(2)?,
                failure_reason: row.get(3)?,
                generation_attempts: row.get(4)?,
                retry_eligible: row.get(5)?,
                created_at: row.get(6)?,
                updated_at: row.get(7)?,
            })
        },
    )?;
    Ok(rows.next().and_then(|r| r.ok()))
}

fn daily_generation_attempts_for_fid(
    db: &crate::db::Connection,
    fid: u64,
) -> Result<i64, AppError> {
    let mut stmt = db.prepare("SELECT COUNT(*) FROM mirror_artifacts WHERE COALESCE(summoned_by_fid, fid) = ?1 AND generation_attempts > 0 AND created_at >= CURRENT_DATE")?;
    let mut rows = stmt.query_map(crate::params![fid as i64], |row| row.get::<_, i64>(0))?;
    Ok(rows.next().and_then(|r| r.ok()).unwrap_or(0))
}

fn log_mirror_cost_attempt(db: &crate::db::Connection, model: &str, artifact_id: &str, cost: f64) {
    let _ = crate::db::queries::insert_cost_record(
        db,
        "openrouter_image_attempt",
        model,
        0,
        0,
        cost,
        Some(artifact_id),
    );
}

fn mark_artifact_failed(
    db: &crate::db::Connection,
    artifact_id: &str,
    failure: &str,
    duration_ms: Option<i64>,
) {
    let _ = db.execute("UPDATE mirror_artifacts SET status='failed', failure_reason=?1, generation_finished_at=NOW(), generation_duration_ms=COALESCE(?2, generation_duration_ms), retry_eligible=TRUE, last_state_transition='artifact_failed', updated_at=NOW() WHERE id=?3 AND status='generating'", crate::params![failure, duration_ms, artifact_id]);
}

/// Content that must never appear in the LLM-authored scene: rendered text,
/// UI, logos, screens. Reasons: text-render artifacts, IP exposure on a minted
/// NFT, and it poisons the LoRA dataset with non-character content.
const SCENE_BANNED_TOKENS: [&str; 24] = [
    "logo",
    "logos",
    "watermark",
    "lettering",
    "typography",
    "caption",
    "subtitle",
    "ui",
    "interface",
    "browser",
    "screen",
    "screens",
    "monitor",
    "keyboard",
    "text",
    "texts",
    "words",
    "letters",
    "sql",
    "hashtag",
    "emoji",
    "farcaster feed",
    "news feed",
    "app icon",
];

/// PFP traits must never be transplanted onto Anky's body. Props/accessories
/// are fine (tortoiseshell glasses = acceptable echo; black hair = violation).
const SCENE_MORPHOLOGY_VIOLATIONS: [&str; 12] = [
    "black hair",
    "blonde",
    "brown hair",
    "red hair",
    "white hair",
    "gray hair",
    "grey hair",
    "green skin",
    "pink skin",
    "pale skin",
    "tan skin",
    "human",
];

fn normalized_padded(text: &str) -> String {
    let cleaned: String = text
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();
    format!(
        " {} ",
        cleaned.split_whitespace().collect::<Vec<_>>().join(" ")
    )
}

fn scene_text_of(builder: &serde_json::Value) -> String {
    let mut parts = Vec::new();
    for key in [
        "scene_description",
        "scene_body",
        "anky_action",
        "environment",
        "emotional_tension",
        "strange_memorable_detail",
    ] {
        if let Some(s) = builder.get(key).and_then(|v| v.as_str()) {
            parts.push(s.to_string());
        }
    }
    if let Some(arr) = builder.get("evidence_objects").and_then(|v| v.as_array()) {
        for v in arr {
            if let Some(s) = v.as_str() {
                parts.push(s.to_string());
            }
        }
    }
    parts.join(" ")
}

fn image_prompt_builder_failures(builder: &serde_json::Value) -> Vec<String> {
    let prompt = builder
        .get("final_image_prompt")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let lower = prompt.to_ascii_lowercase();
    let evidence_count = builder
        .get("evidence_objects")
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter(|v| v.as_str().map(|s| !s.trim().is_empty()).unwrap_or(false))
                .count()
        })
        .unwrap_or(0);
    let required = [
        (lower.contains("anky"), "Anky as subject"),
        (
            builder
                .get("anky_action")
                .and_then(|v| v.as_str())
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false),
            "concrete action",
        ),
        (
            builder
                .get("environment")
                .and_then(|v| v.as_str())
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false),
            "concrete setting",
        ),
        (evidence_count >= 3, "at least three evidence objects"),
        (
            builder
                .get("emotional_tension")
                .and_then(|v| v.as_str())
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false),
            "emotional/public tension",
        ),
        (
            lower.contains("pfp cues")
                || lower.contains("profile picture")
                || lower.contains("avatar"),
            "symbolic pfp cue usage",
        ),
        (
            lower.contains("do not copy") && lower.contains("pfp"),
            "no raw PFP copying",
        ),
        (
            lower.contains("not a portrait")
                || lower.contains("do not generate a literal portrait"),
            "no user portrait",
        ),
        (
            (lower.contains("mirror")
                && lower.contains("chamber")
                && lower.contains("tarot")
                && lower.contains("cosmic"))
                || lower.contains("ban generic"),
            "generic mystical scene ban",
        ),
        (
            lower.contains("morphology is locked"),
            "morphology invariant block",
        ),
        (
            lower.contains("no rendered text") || lower.contains("no legible characters"),
            "rendered text ban block",
        ),
    ];
    let mut failures: Vec<String> = required
        .iter()
        .filter_map(|(ok, name)| {
            if *ok {
                None
            } else {
                Some(format!("missing: {}", name))
            }
        })
        .collect();

    // Negative checks on the authored scene itself (not the constraint blocks).
    let scene = normalized_padded(&scene_text_of(builder));
    for token in SCENE_BANNED_TOKENS {
        if scene.contains(&format!(" {} ", token)) {
            failures.push(format!(
                "scene contains banned content token '{}': replace literal digital/text surfaces with symbolic physical stand-ins (a feed becomes hanging paper threads; code becomes glowing glyphs with no legible characters; a token becomes an unmarked coin)",
                token
            ));
        }
    }
    for token in SCENE_MORPHOLOGY_VIOLATIONS {
        if scene.contains(&format!(" {} ", token)) {
            failures.push(format!(
                "scene contains morphology violation '{}': PFP traits may influence environment, palette, props, accessories, and mood only — never Anky's skin, hair, eyes, face, or body",
                token
            ));
        }
    }
    failures
}

fn validate_image_prompt_builder(builder: &serde_json::Value) -> Result<(), AppError> {
    let failures = image_prompt_builder_failures(builder);
    if !failures.is_empty() {
        return Err(AppError::Internal(format!(
            "image prompt quality gate failed: {}",
            failures.join(", ")
        )));
    }
    Ok(())
}

fn save_generated_mirror_image(artifact_id: &str, b64: &str) -> Result<String, AppError> {
    let bytes = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, b64)
        .map_err(|e| AppError::Internal(format!("image b64 decode: {}", e)))?;
    image::load_from_memory(&bytes)
        .map_err(|e| AppError::Internal(format!("invalid image data: {}", e)))?;
    let image_dir = "data/mirrors";
    std::fs::create_dir_all(image_dir).map_err(|e| AppError::Internal(format!("mkdir: {}", e)))?;
    let image_path = format!("{}/{}.png", image_dir, artifact_id);
    std::fs::write(&image_path, bytes)
        .map_err(|e| AppError::Internal(format!("write image: {}", e)))?;
    Ok(image_path)
}

async fn call_mirror_text_llm(
    state: &AppState,
    system: &str,
    user: &str,
    max_tokens: u32,
) -> Result<String, AppError> {
    if !state.config.mind_url.trim().is_empty() {
        match crate::services::mind::call(&state.config.mind_url, system, user, max_tokens, 0.35).await {
            Ok(text) if !text.trim().is_empty() => {
                tracing::info!("mirror text handled locally by Mind ({} chars)", text.len());
                return Ok(text);
            }
            Ok(_) => tracing::warn!("mirror Mind returned empty text; falling back to cloud chain"),
            Err(e) => tracing::warn!("mirror Mind failed: {}; falling back to cloud chain", e),
        }
    }

    match crate::services::claude::call_claude_public(
        &state.config.anthropic_api_key,
        MIRROR_TEXT_MODEL,
        system,
        user,
        max_tokens,
    )
    .await
    {
        Ok(r) => Ok(r.text),
        Err(e) => {
            tracing::warn!("mirror Sonnet failed: {}; trying OpenRouter", e);
            crate::services::openrouter::call_openrouter(
                &state.config.openrouter_api_key,
                &state.config.openrouter_anky_model,
                system,
                user,
                max_tokens,
                90,
            )
            .await
            .map_err(|e2| AppError::Internal(format!("mirror text generation failed: {}", e2)))
        }
    }
}

async fn generate_reflection_from_corpus(
    state: &AppState,
    snapshot: &crate::services::mirror_signal::PublicCorpusSnapshot,
) -> Result<
    (
        serde_json::Value,
        serde_json::Value,
        String,
        serde_json::Value,
    ),
    AppError,
> {
    let (genesis, _accent) = kingdom_genesis(snapshot.public_identity.fid);
    let (signal_system, signal_user, _) =
        crate::services::mirror_signal::build_signal_map_prompts(snapshot, &genesis);
    let signal_raw = call_mirror_text_llm(state, &signal_system, &signal_user, 8000).await?;
    let signal_map = crate::services::mirror_signal::parse_signal_map_json(&signal_raw)
        .map_err(|e| AppError::Internal(format!("signal map parse failed: {}", e)))?;

    let selected = crate::services::mirror_signal::selected_receipts(snapshot);
    let receipts_block = crate::services::mirror_signal::compact_receipts_block(&selected);
    let (render_system, render_user) = crate::services::mirror_signal::build_mirror_render_prompts(
        &signal_map,
        &genesis,
        &receipts_block,
    );

    // Seen-score gate: render, validate, re-render once with specific failures
    // fed back, then fail loudly. Same pattern as validate_image_prompt_builder.
    let mut render_user_msg = render_user;
    let mut reflection = json!({});
    let mut report = crate::services::mirror_signal::validate_reflection_seen(&json!({}), &[]);
    for attempt in 0..2 {
        let reflection_raw =
            call_mirror_text_llm(state, &render_system, &render_user_msg, 7000).await?;
        let mut parsed: serde_json::Value =
            serde_json::from_str(strip_json_fences_local(&reflection_raw))
                .map_err(|e| AppError::Internal(format!("reflection JSON parse failed: {}", e)))?;
        if let Some(s) = parsed
            .get("full_markdown_reflection")
            .and_then(|v| v.as_str())
        {
            parsed["full_markdown_reflection"] = json!(s
                .replace("YOUR PUBLIC PERSONNA", "YOUR PUBLIC MASK")
                .replace("public personna", "public mask"));
        }
        report = crate::services::mirror_signal::validate_reflection_seen(&parsed, &selected);
        reflection = parsed;
        if report.passed {
            break;
        }
        tracing::warn!(
            attempt,
            failures = ?report.failures,
            "mirror reflection failed seen-score gate"
        );
        if attempt == 0 {
            render_user_msg = format!(
                "{}\n\nYOUR PREVIOUS ATTEMPT FAILED THE SEEN-SCORE GATE. fix exactly these failures and return the full corrected JSON again:\n- {}",
                render_user_msg,
                report.failures.join("\n- ")
            );
        }
    }
    if !report.passed {
        return Err(AppError::Internal(format!(
            "reflection failed seen-score gate after re-render: {}",
            report.failures.join("; ")
        )));
    }

    let share_text = reflection
        .get("the_gap")
        .or_else(|| reflection.get("public_share_line"))
        .or_else(|| reflection.get("one_line"))
        .and_then(|v| v.as_str())
        .unwrap_or("not your soul. your signal.")
        .to_string();
    Ok((
        serde_json::to_value(&signal_map).unwrap_or_else(|_| json!({})),
        reflection,
        share_text,
        report.to_json(),
    ))
}

fn collect_strings(value: &serde_json::Value, pointer: &str, max: usize) -> Vec<String> {
    value
        .pointer(pointer)
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(|s| s.trim().to_string()))
                .filter(|s| !s.is_empty())
                .take(max)
                .collect()
        })
        .unwrap_or_default()
}

/// Assemble the three-section final prompt:
/// [canonical identity block] + [scene] + [canonical constraint block].
/// The identity and constraint sections are byte-identical constants across
/// all artifacts; only the scene varies.
fn assemble_final_image_prompt(
    scene_body: &str,
    palette: &str,
    composition: &str,
    accent: &str,
    recipe_key: &str,
) -> String {
    let (_, camera, lighting) = camera_recipe(recipe_key);
    format!(
        "{}\n\n{} This is not a portrait of the user; it is Anky inhabiting the public mask suggested by the reflection. Use the PFP cues only as inspiration for environment, palette, props, accessories, and mood: palette {}; composition/mood {}. Subtle accent palette: {}. Materials should feel touchable: paper fibers, smudged glass, bent metal, cable rubber, worn wood. Render as a cinematic 3D character scene with a detailed environment, expressive but not cartoonishly exaggerated. Camera/framing: {}. Lighting: {}.\n\n{}",
        ANKY_IMAGE_IDENTITY_BLOCK,
        scene_body,
        palette,
        composition,
        accent,
        camera,
        lighting,
        MIRROR_IMAGE_CONSTRAINT_BLOCK
    )
}

fn pfp_palette_string(pfp_cues: &serde_json::Value) -> String {
    let cues = collect_strings(pfp_cues, "/palette", 4);
    if cues.is_empty() {
        "cobalt, ink black, warm amber".to_string()
    } else {
        cues.join(", ")
    }
}

fn pfp_composition_string(pfp_cues: &serde_json::Value) -> String {
    let cues = collect_strings(pfp_cues, "/composition", 3);
    if cues.is_empty() {
        "public-mask centered but imperfect".to_string()
    } else {
        cues.join(", ")
    }
}

fn prop_echo_sentence(pfp_cues: &serde_json::Value) -> String {
    let props = collect_strings(pfp_cues, "/prop_echoes", 3);
    if props.is_empty() {
        String::new()
    } else {
        format!(
            " Anky wears or carries, as external props only: {}.",
            props.join(", ")
        )
    }
}

/// Deterministic fallback builder. Never ships an unvalidated prompt: this
/// template is constructed to always pass the quality gate.
fn build_image_prompt_builder(
    row: &MirrorTextRow,
    reflection: &serde_json::Value,
    signal_map: &serde_json::Value,
    pfp_cues: &serde_json::Value,
    accent: &str,
) -> serde_json::Value {
    let primary_public_pattern = reflection
        .get("public_pattern")
        .or_else(|| reflection.get("one_line"))
        .and_then(|v| v.as_str())
        .unwrap_or("a public signal that keeps returning");
    let emotional_tension = reflection
        .get("the_gap")
        .or_else(|| reflection.get("where_it_grips"))
        .or_else(|| signal_map.get("public_contradiction"))
        .and_then(|v| v.as_str())
        .unwrap_or("the tension between wanting the network to see the work and not wanting to become only the performance");
    let handoff = signal_map
        .get("artifact_handoff_context")
        .cloned()
        .unwrap_or_else(|| json!({}));
    let mut evidence_objects = Vec::<String>::new();
    evidence_objects.extend(collect_strings(signal_map, "/visual_seeds/0/objects", 4));
    evidence_objects.extend(collect_strings(reflection, "/visual_motifs", 4));
    evidence_objects.extend(collect_strings(pfp_cues, "/symbolic_echoes", 2));
    // Drop any inherited object that would trip the scene bans, then pad with
    // clean physical fallbacks.
    evidence_objects.retain(|o| {
        let padded = normalized_padded(o);
        !SCENE_BANNED_TOKENS
            .iter()
            .any(|t| padded.contains(&format!(" {} ", t)))
    });
    for fallback in [
        "hanging paper threads",
        "an unmarked coin",
        "a worn ceramic cup",
        "a coil of cable",
        "bundled paper receipts",
    ] {
        if evidence_objects.len() >= 6 {
            break;
        }
        if !evidence_objects.iter().any(|o| o == fallback) {
            evidence_objects.push(fallback.to_string());
        }
    }
    evidence_objects.truncate(6);
    let environment = handoff
        .get("scene_family")
        .or_else(|| signal_map.pointer("/visual_seeds/0/environment"))
        .and_then(|v| v.as_str())
        .unwrap_or(
            "a lived-in workshop where public signal is being sorted into physical evidence",
        );
    let anky_action = handoff
        .get("symbolic_action")
        .or_else(|| signal_map.pointer("/visual_seeds/0/symbolic_action"))
        .and_then(|v| v.as_str())
        .unwrap_or(
            "sorting paper receipts into a small unstable machine that is almost starting to hum",
        );
    let strange = "one evidence object is slightly misaligned, worn at the edge, and positioned like it was found rather than placed";
    // Deterministic recipe from fid: variety across the collection even in
    // template mode.
    let recipe_key = CAMERA_RECIPES[(row.fid.unsigned_abs() % 4) as usize].0;
    let scene_family = handoff
        .get("scene_family")
        .and_then(|v| v.as_str())
        .unwrap_or("workshop");
    let objects_sentence = evidence_objects.join(", ");
    let scene_body = format!(
        "Anky is {}, inside {}. The emotional tension is visible: {}. The scene is dense with physical evidence objects: {}.{} Foreground: one evidence object close to the lens with worn physical texture. Middle ground: Anky's hands actively doing the work. Background: the larger environment, slightly blurred but concrete. Strange memorable detail: {}.",
        anky_action,
        environment,
        clip_chars(emotional_tension, 260),
        objects_sentence,
        prop_echo_sentence(pfp_cues),
        strange
    );
    let palette = pfp_palette_string(pfp_cues);
    let composition = pfp_composition_string(pfp_cues);
    let final_prompt =
        assemble_final_image_prompt(&scene_body, &palette, &composition, accent, recipe_key);
    let (_, camera, lighting) = camera_recipe(recipe_key);
    json!({
        "fid": row.fid.to_string(),
        "reflection_id": row.id,
        "corpus_hash": row.corpus_hash,
        "prompt_authoring": "template",
        "primary_public_pattern": primary_public_pattern,
        "emotional_tension": emotional_tension,
        "anky_action": anky_action,
        "environment": environment,
        "evidence_objects": evidence_objects,
        "pfp_palette_cues": collect_strings(pfp_cues, "/palette", 4),
        "pfp_composition_cues": collect_strings(pfp_cues, "/composition", 3),
        "prop_echoes": collect_strings(pfp_cues, "/prop_echoes", 3),
        "strange_memorable_detail": strange,
        "camera_recipe": recipe_key,
        "camera_framing": camera,
        "lighting": lighting,
        "scene_family": scene_family,
        "pose_category": "working-with-hands",
        "accent_palette": accent,
        "scene_body": scene_body,
        "negative_constraints": [
            "no rendered text, letters, numbers, logos, UI, or screens with content",
            "do not copy the user's PFP directly",
            "do not generate a literal portrait of the user",
            "PFP cues never influence Anky's skin, hair, eyes, face, or body",
            "no generic glowing mirror",
            "no mystical chamber",
            "no cosmic portal",
            "no tarot-card symmetry"
        ],
        "final_image_prompt": final_prompt,
        "image_prompt_version": MIRROR_IMAGE_PROMPT_VERSION
    })
}

fn builder_from_llm_scene(
    row: &MirrorTextRow,
    reflection: &serde_json::Value,
    pfp_cues: &serde_json::Value,
    accent: &str,
    scene: &serde_json::Value,
) -> serde_json::Value {
    let s = |k: &str| -> String {
        scene
            .get(k)
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string()
    };
    let evidence_objects = scene
        .get("evidence_objects")
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(|x| x.trim().to_string()))
                .filter(|x| !x.is_empty())
                .take(6)
                .collect::<Vec<String>>()
        })
        .unwrap_or_default();
    let recipe_key_owned = s("camera_recipe");
    let recipe_key = match recipe_key_owned.as_str() {
        "A" | "B" | "C" | "D" => recipe_key_owned.as_str(),
        _ => CAMERA_RECIPES[(row.fid.unsigned_abs() % 4) as usize].0,
    };
    let scene_body = format!(
        "{} Anky is {}, inside {}. The emotional tension is visible: {}. Physical evidence objects: {}.{} Strange memorable detail: {}.",
        s("scene_description"),
        s("anky_action"),
        s("environment"),
        clip_chars(&s("emotional_tension"), 260),
        evidence_objects.join(", "),
        prop_echo_sentence(pfp_cues),
        s("strange_memorable_detail")
    );
    let palette = pfp_palette_string(pfp_cues);
    let composition = pfp_composition_string(pfp_cues);
    let final_prompt =
        assemble_final_image_prompt(&scene_body, &palette, &composition, accent, recipe_key);
    let (_, camera, lighting) = camera_recipe(recipe_key);
    json!({
        "fid": row.fid.to_string(),
        "reflection_id": row.id,
        "corpus_hash": row.corpus_hash,
        "prompt_authoring": "llm",
        "primary_public_pattern": reflection.get("public_pattern").and_then(|v| v.as_str()).unwrap_or(""),
        "emotional_tension": s("emotional_tension"),
        "anky_action": s("anky_action"),
        "environment": s("environment"),
        "evidence_objects": evidence_objects,
        "pfp_palette_cues": collect_strings(pfp_cues, "/palette", 4),
        "pfp_composition_cues": collect_strings(pfp_cues, "/composition", 3),
        "prop_echoes": collect_strings(pfp_cues, "/prop_echoes", 3),
        "strange_memorable_detail": s("strange_memorable_detail"),
        "camera_recipe": recipe_key,
        "camera_framing": camera,
        "lighting": lighting,
        "scene_family": if s("scene_family").is_empty() { "unlabeled".to_string() } else { s("scene_family") },
        "pose_category": if s("pose_category").is_empty() { "other".to_string() } else { s("pose_category") },
        "accent_palette": accent,
        "scene_description": s("scene_description"),
        "scene_body": scene_body,
        "negative_constraints": [
            "no rendered text, letters, numbers, logos, UI, or screens with content",
            "do not copy the user's PFP directly",
            "do not generate a literal portrait of the user",
            "PFP cues never influence Anky's skin, hair, eyes, face, or body",
            "no generic glowing mirror",
            "no mystical chamber",
            "no cosmic portal",
            "no tarot-card symmetry"
        ],
        "final_image_prompt": final_prompt,
        "image_prompt_version": MIRROR_IMAGE_PROMPT_VERSION
    })
}

/// Sonnet authors the scene, grounded in the signal map's handoff context and
/// the reflection (especially the gap — the image embodies the tension, not
/// the job). Rust prepends the canonical identity block and appends the
/// constraint block. Validation failure → one re-prompt with failure reasons →
/// caller falls back to the deterministic template. Never ships unvalidated.
async fn author_image_prompt_with_llm(
    state: &AppState,
    row: &MirrorTextRow,
    reflection: &serde_json::Value,
    signal_map: &serde_json::Value,
    pfp_cues: &serde_json::Value,
    accent: &str,
) -> Result<serde_json::Value, AppError> {
    let system = format!(
        "{}\n\nyou are anky designing the scene for your own artifact image — the shareable proof of a public mirror. a fixed identity block already locks your appearance and a fixed constraint block already bans text, logos, UI, portraits, and pfp copying. your job is ONLY the scene: what anky is doing, where, with which evidence objects, under which camera recipe.\n\nrules:\n- the scene must embody the mirror's tension (the gap), not illustrate the person's job. show the pull between the two receipted behaviors physically.\n- every object must be a physical symbolic stand-in, never a literal digital surface: a social feed becomes hanging paper threads; code becomes glowing glyphs with no legible characters; a token becomes an unmarked coin; a dashboard becomes a wall of small brass dials. nothing in the scene may include readable characters, numbers, logos, brands, screens, monitors, keyboards, or interfaces — do not even mention those words.\n- pfp cues may inspire palette, mood, environment, props, and accessories only. never anky's skin, hair, eyes, face, or body — do not describe anky's appearance at all.\n- pick exactly one camera recipe letter; choose what the scene needs, not always the same one.\n- return ONLY valid JSON. no markdown fences.",
        crate::services::mirror_signal::MIRROR_CORE_IDENTITY
    );
    let handoff = signal_map
        .get("artifact_handoff_context")
        .cloned()
        .unwrap_or_else(|| json!({}));
    let recipes_block = CAMERA_RECIPES
        .iter()
        .map(|(k, cam, light)| format!("{}: camera: {} / lighting: {}", k, cam, light))
        .collect::<Vec<_>>()
        .join("\n");
    let base_user = format!(
        "mirror title: {}\nthe gap (the tension the image must embody): {}\nwhere it grips: {}\n\nartifact handoff context:\n{}\n\nvisual motifs: {}\n\npfp cues (environment/palette/prop inspiration only):\n{}\n\nkingdom accent palette (subtle accent only): {}\n\ncamera recipes (pick one letter):\n{}\n\nreturn this exact JSON object:\n{{\n  \"anky_action\": \"one concrete physical action anky is performing\",\n  \"environment\": \"one concrete lived-in setting\",\n  \"evidence_objects\": [\"3-6 physical symbolic stand-ins derived from the receipts and motifs\"],\n  \"emotional_tension\": \"how the gap is physically visible in the scene\",\n  \"strange_memorable_detail\": \"one specific off-kilter detail\",\n  \"scene_family\": \"short category label for dataset tracking, e.g. workshop|rooftop|kitchen-table|shoreline|garden|archive\",\n  \"pose_category\": \"one of: standing|crouching|reaching|carrying|balancing|sitting|climbing|mid-step|other\",\n  \"camera_recipe\": \"A|B|C|D\",\n  \"scene_description\": \"one flowing paragraph, 60-110 words, the full scene with anky mid-action; no appearance description, no digital surfaces\"\n}}",
        reflection.get("mirror_title").and_then(|v| v.as_str()).unwrap_or("public mask"),
        reflection.get("the_gap").or_else(|| reflection.get("public_share_line")).and_then(|v| v.as_str()).unwrap_or(""),
        reflection.get("where_it_grips").and_then(|v| v.as_str()).unwrap_or(""),
        serde_json::to_string_pretty(&handoff).unwrap_or_default(),
        collect_strings(reflection, "/visual_motifs", 4).join(", "),
        serde_json::to_string(pfp_cues).unwrap_or_default(),
        accent,
        recipes_block,
    );
    let mut user_msg = base_user;
    let mut last_failures = Vec::new();
    for attempt in 0..2 {
        let raw = call_mirror_text_llm(state, &system, &user_msg, 8000).await?;
        let scene: serde_json::Value = serde_json::from_str(strip_json_fences_local(&raw))
            .map_err(|e| AppError::Internal(format!("scene JSON parse failed: {}", e)))?;
        let builder = builder_from_llm_scene(row, reflection, pfp_cues, accent, &scene);
        let failures = image_prompt_builder_failures(&builder);
        if failures.is_empty() {
            return Ok(builder);
        }
        tracing::warn!(attempt, failures = ?failures, "llm image prompt failed quality gate");
        last_failures = failures;
        if attempt == 0 {
            user_msg = format!(
                "{}\n\nYOUR PREVIOUS SCENE FAILED THE QUALITY GATE. fix exactly these failures and return the full corrected JSON again:\n- {}",
                user_msg,
                last_failures.join("\n- ")
            );
        }
    }
    Err(AppError::Internal(format!(
        "llm image prompt failed quality gate after re-prompt: {}",
        last_failures.join("; ")
    )))
}

async fn generate_comfyui_image_b64(
    prompt: &str,
) -> Result<(String, Option<String>, serde_json::Value), AppError> {
    let bytes = tokio::time::timeout(
        std::time::Duration::from_secs(150),
        crate::services::comfyui::generate_image(prompt),
    )
    .await
    .map_err(|_| AppError::Internal("ComfyUI image generation timed out".into()))?
    .map_err(|e| AppError::Internal(format!("ComfyUI image generation failed: {}", e)))?;

    let b64 = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, bytes);
    Ok((
        b64,
        None,
        json!({"provider": "comfyui", "model": MIRROR_IMAGE_MODEL}),
    ))
}

async fn generate_openrouter_image(
    api_key: &str,
    model: &str,
    prompt: &str,
) -> Result<(String, Option<String>, serde_json::Value), AppError> {
    if !cloud_image_allowed() {
        return Err(AppError::Internal(
            "OpenRouter image generation disabled: set ANKY_ALLOW_CLOUD_IMAGE=true to permit paid cloud image generation".into(),
        ));
    }
    if api_key.trim().is_empty() {
        return Err(AppError::Internal(
            "OPENROUTER_API_KEY is not configured".into(),
        ));
    }
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(150))
        .build()
        .map_err(|e| AppError::Internal(format!("http client: {}", e)))?;
    let payload = json!({"model": model,"prompt": prompt,"size":"1024x1024","quality":"medium","response_format":"b64_json"});
    let resp = client
        .post("https://openrouter.ai/api/v1/images")
        .header("Authorization", format!("Bearer {}", api_key))
        .header("Content-Type", "application/json")
        .header("HTTP-Referer", "https://mirror.anky.app")
        .header("X-Title", "Anky Mirrors")
        .json(&payload)
        .send()
        .await
        .map_err(|e| AppError::Internal(format!("OpenRouter image request failed: {}", e)))?;
    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        return Err(AppError::Internal(format!(
            "OpenRouter image error {}: {}",
            status,
            body.chars().take(1200).collect::<String>()
        )));
    }
    let data: serde_json::Value = resp.json().await?;
    let b64 = data
        .pointer("/data/0/b64_json")
        .and_then(|v| v.as_str())
        .or_else(|| data.get("b64_json").and_then(|v| v.as_str()))
        .ok_or_else(|| AppError::Internal("OpenRouter image response had no b64_json".into()))?
        .to_string();
    let response_id = data
        .get("id")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    Ok((b64, response_id, data))
}

/// GET /api/mirror/text?target_fid=<u64>&viewer_fid=<u64> (legacy fid accepted)
/// Canonical reflection creation path. No artifact is generated here.
pub async fn mirror_text(
    State(state): State<AppState>,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> Result<Response, AppError> {
    let viewer_fid = query_u64(&params, &["viewer_fid"]);
    let target_fid = query_u64(&params, &["target_fid", "fid"])
        .or(viewer_fid)
        .ok_or_else(|| AppError::BadRequest("missing target_fid".into()))?;
    let force_refresh = params
        .get("refresh")
        .map(|v| v == "true" || v == "1")
        .unwrap_or(false);
    let include_debug = params
        .get("debug")
        .map(|v| v == "true" || v == "1")
        .unwrap_or(false);
    let (snapshot, corpus_json) = fetch_mirror_corpus(&state, target_fid).await?;
    let corpus_hash = snapshot.corpus_selection_hash.clone();
    if !force_refresh {
        let db = crate::db::conn(&state.db)?;
        if let Some(row) = crate::db::queries::get_mirror_text_by_fid_hash(
            &db,
            target_fid,
            &corpus_hash,
            MIRROR_REFLECTION_PROMPT_VERSION,
            MIRROR_REFLECTION_SCHEMA_VERSION,
        )? {
            if let Some(full) = get_reflection_row_by_id(&db, &row.0)? {
                let artifact = get_ready_artifact_for_reflection(&db, &full.id);
                let has_read = mirror_reflection_has_been_read(
                    &db,
                    viewer_fid.unwrap_or(target_fid),
                    target_fid,
                    &full.id,
                    &full.corpus_hash,
                )
                .unwrap_or(false);
                let mut response = reflection_response_from_row(full, artifact, include_debug);
                if let Some(obj) = response.as_object_mut() {
                    obj.insert("read".into(), json!(has_read));
                    obj.insert("viewer_fid".into(), json!(viewer_fid));
                    obj.insert(
                        "mode".into(),
                        json!(if viewer_fid == Some(target_fid) {
                            "self"
                        } else {
                            "search"
                        }),
                    );
                }
                return Ok(Json(response).into_response());
            }
        }
    }
    let (pfp_hash, pfp_cues) =
        get_or_create_pfp_cues(&state, snapshot.public_identity.avatar_url.as_deref()).await?;
    let (signal_map, mut reflection, share_text, seen_score) =
        generate_reflection_from_corpus(&state, &snapshot).await?;
    reflection["evidence_ledger"] = signal_map
        .get("evidence_ledger")
        .cloned()
        .unwrap_or_else(|| json!([]));
    reflection["corpus_hash"] = json!(corpus_hash.clone());
    reflection["pfp_hash"] = json!(pfp_hash.clone());
    let mut reflection_id = uuid::Uuid::new_v4().to_string();
    let reflection_json = serde_json::to_string(&reflection).unwrap_or_else(|_| "{}".into());
    let signal_map_json = serde_json::to_string(&signal_map).unwrap_or_else(|_| "{}".into());
    let pfp_cues_json = serde_json::to_string(&pfp_cues).unwrap_or_else(|_| "{}".into());
    let evidence_ledger_json =
        serde_json::to_string(signal_map.get("evidence_ledger").unwrap_or(&json!([])))
            .unwrap_or_else(|_| "[]".into());
    let public_corpus_json = serde_json::to_string(&corpus_json).unwrap_or_else(|_| "{}".into());
    {
        let db = crate::db::conn(&state.db)?;
        db.execute("INSERT INTO mirror_public_corpora (corpus_hash, fid, provider, corpus_json, raw_corpus_hash, selection_hash) VALUES (?1, ?2, 'neynar', ?3, ?4, ?5) ON CONFLICT (corpus_hash) DO UPDATE SET corpus_json = EXCLUDED.corpus_json", crate::params![corpus_hash, target_fid as i64, public_corpus_json, snapshot.raw_corpus_hash, snapshot.corpus_selection_hash])?;
        crate::db::queries::insert_mirror_text_reflection(
            &db,
            &reflection_id,
            target_fid,
            &snapshot.public_identity.username,
            &snapshot.public_identity.display_name,
            snapshot.public_identity.avatar_url.as_deref(),
            snapshot.public_identity.follower_count,
            &snapshot.public_identity.bio,
            crate::services::mirror_signal::selected_receipts(&snapshot).len(),
            &corpus_hash,
            MIRROR_REFLECTION_PROMPT_VERSION,
            MIRROR_REFLECTION_SCHEMA_VERSION,
            &reflection_json,
            "{}",
            &share_text,
        )?;
        // insert is an ON CONFLICT upsert keyed on (target_fid, corpus_hash,
        // versions): on conflict the existing row keeps its id, so resolve the
        // canonical id before updating and before answering the client.
        if let Some(existing) = crate::db::queries::get_mirror_text_by_fid_hash(
            &db,
            target_fid,
            &corpus_hash,
            MIRROR_REFLECTION_PROMPT_VERSION,
            MIRROR_REFLECTION_SCHEMA_VERSION,
        )? {
            reflection_id = existing.0;
        }
        let seen_score_json = serde_json::to_string(&seen_score).unwrap_or_else(|_| "{}".into());
        db.execute("UPDATE mirror_text_reflections SET pfp_hash = ?1, public_corpus_json = ?2, evidence_ledger_json = ?3, signal_map_json = ?4, pfp_cues_json = ?5, pfp_cues_prompt_version = ?6, pfp_cues_schema_version = ?7, model_provider = ?8, model_name = ?9, seen_score_json = ?10 WHERE id = ?11", crate::params![pfp_hash, public_corpus_json, evidence_ledger_json, signal_map_json, pfp_cues_json, MIRROR_PFP_CUES_PROMPT_VERSION, MIRROR_PFP_CUES_SCHEMA_VERSION, "anthropic/openrouter", MIRROR_TEXT_MODEL, seen_score_json, reflection_id])?;
    }
    let selected_count = crate::services::mirror_signal::selected_receipts(&snapshot).len() as i64;
    let row = MirrorTextRow {
        id: reflection_id,
        fid: target_fid as i64,
        username: snapshot.public_identity.username,
        display_name: snapshot.public_identity.display_name,
        avatar_url: snapshot.public_identity.avatar_url,
        follower_count: snapshot.public_identity.follower_count as i64,
        bio: snapshot.public_identity.bio,
        cast_count: selected_count,
        corpus_hash,
        reflection_json,
        share_text,
        pfp_hash,
        evidence_ledger_json,
        signal_map_json,
        pfp_cues_json,
    };
    let mut response = reflection_response_from_row(row, None, include_debug);
    if let Some(obj) = response.as_object_mut() {
        obj.insert("read".into(), json!(false));
        obj.insert("viewer_fid".into(), json!(viewer_fid));
        obj.insert(
            "mode".into(),
            json!(if viewer_fid == Some(target_fid) {
                "self"
            } else {
                "search"
            }),
        );
        if include_debug {
            obj.insert("seen_score".into(), seen_score);
        }
    }
    Ok(Json(response).into_response())
}

pub async fn mirror_text_post(
    State(state): State<AppState>,
    Json(body): Json<serde_json::Value>,
) -> Result<Response, AppError> {
    let mut params = std::collections::HashMap::<String, String>::new();
    for key in [
        "viewer_fid",
        "target_fid",
        "fid",
        "username",
        "mode",
        "refresh",
        "debug",
    ] {
        if let Some(v) = body.get(key) {
            if let Some(s) = v.as_str() {
                params.insert(key.to_string(), s.to_string());
            } else if let Some(n) = v.as_u64() {
                params.insert(key.to_string(), n.to_string());
            } else if let Some(b) = v.as_bool() {
                params.insert(
                    key.to_string(),
                    if b { "true" } else { "false" }.to_string(),
                );
            }
        }
    }
    mirror_text(State(state), Query(params)).await
}

pub async fn mirror_debug(
    State(state): State<AppState>,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> Result<Response, AppError> {
    // With ?reflection_id=X, return the latest artifact row for that
    // reflection: prompt, builder, validator, variety axes, on-model verdict.
    // This is the LoRA dataset inspection surface.
    if let Some(rid) = params.get("reflection_id").filter(|s| !s.is_empty()) {
        let db = crate::db::conn(&state.db)?;
        let mut stmt = db.prepare("SELECT id, status, image_path, image_prompt, image_prompt_builder_json, validator_json, scene_family, lighting_recipe, pose_category, prompt_authoring, on_model_check_json, on_model_passed, image_provider, image_model, failure_reason, generation_attempts FROM mirror_artifacts WHERE reflection_id = ?1 ORDER BY created_at DESC LIMIT 1")?;
        let mut rows = stmt.query_map(crate::params![rid], |row| {
            Ok(json!({
                "artifact_id": row.get::<_, String>(0)?,
                "status": row.get::<_, String>(1)?,
                "image_url": row.get::<_, Option<String>>(2)?.map(|p| mirror_public_url(&p)),
                "image_prompt": row.get::<_, Option<String>>(3)?,
                "image_prompt_builder": row.get::<_, Option<String>>(4)?.and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok()),
                "validator": row.get::<_, Option<String>>(5)?.and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok()),
                "scene_family": row.get::<_, Option<String>>(6)?,
                "lighting_recipe": row.get::<_, Option<String>>(7)?,
                "pose_category": row.get::<_, Option<String>>(8)?,
                "prompt_authoring": row.get::<_, Option<String>>(9)?,
                "on_model_check": row.get::<_, Option<String>>(10)?.and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok()),
                "on_model_passed": row.get::<_, Option<bool>>(11)?,
                "image_provider": row.get::<_, Option<String>>(12)?,
                "image_model": row.get::<_, Option<String>>(13)?,
                "failure_reason": row.get::<_, Option<String>>(14)?,
                "generation_attempts": row.get::<_, i64>(15)?,
            }))
        })?;
        return match rows.next().transpose()? {
            Some(artifact) => Ok(Json(artifact).into_response()),
            None => Err(AppError::NotFound("no artifact for reflection".into())),
        };
    }
    Ok(axum::response::Html("<!doctype html><html><body style='background:#050505;color:#f4f0e8;font-family:monospace'><h1>Anky Mirror Debug</h1><p>Use /api/mirror/text?fid=FID to create a reflection, then POST /api/mirror/summon with fid, reflection_id, corpus_hash. Pass ?reflection_id=X here for the artifact's prompt/validator/on-model record.</p></body></html>").into_response())
}

pub async fn test_mirror_pipeline(
    State(_state): State<AppState>,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> Result<Response, AppError> {
    let fid = params
        .get("fid")
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0);
    Ok(Json(json!({"fid": fid, "status": "reflection_first", "message": "/api/mirror/text creates the saved reflection; /api/mirror/summon refuses fid-only artifact generation."})).into_response())
}

pub async fn test_mirror_upload_image(
    State(state): State<AppState>,
    mut multipart: axum::extract::Multipart,
) -> Result<Response, AppError> {
    let mut reflection_id: Option<String> = None;
    let mut image_bytes: Option<Vec<u8>> = None;
    let mut extension = "png".to_string();
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::BadRequest(format!("multipart error: {}", e)))?
    {
        let name = field.name().unwrap_or("").to_string();
        match name.as_str() {
            "mirror_id" | "reflection_id" => {
                let text = field
                    .text()
                    .await
                    .map_err(|e| AppError::BadRequest(format!("id read error: {}", e)))?;
                if !text.trim().is_empty() {
                    reflection_id = Some(text.trim().to_string());
                }
            }
            "image" => {
                if let Some(ct) = field.content_type() {
                    extension = match ct {
                        "image/jpeg" => "jpg".into(),
                        "image/webp" => "webp".into(),
                        _ => "png".into(),
                    };
                }
                let bytes = field
                    .bytes()
                    .await
                    .map_err(|e| AppError::BadRequest(format!("image read error: {}", e)))?;
                if bytes.len() > 64 * 1024 * 1024 {
                    return Err(AppError::BadRequest(
                        "image too large; keep it under 64mb".into(),
                    ));
                }
                image_bytes = Some(bytes.to_vec());
            }
            _ => {}
        }
    }
    let reflection_id =
        reflection_id.ok_or_else(|| AppError::BadRequest("missing reflection_id".into()))?;
    let bytes = image_bytes.ok_or_else(|| AppError::BadRequest("missing image".into()))?;
    let db = crate::db::conn(&state.db)?;
    let row = get_reflection_row_by_id(&db, &reflection_id)?
        .ok_or_else(|| AppError::NotFound("reflection row not found".into()))?;
    let artifact_id = uuid::Uuid::new_v4().to_string();
    let image_dir = "data/mirrors";
    tokio::fs::create_dir_all(image_dir)
        .await
        .map_err(|e| AppError::Internal(format!("mkdir error: {}", e)))?;
    let safe_ext = match extension.as_str() {
        "jpg" | "webp" | "png" => extension,
        _ => "png".into(),
    };
    let image_path = format!("{}/{}-manual.{}", image_dir, artifact_id, safe_ext);
    tokio::fs::write(&image_path, &bytes)
        .await
        .map_err(|e| AppError::Internal(format!("write error: {}", e)))?;
    let reflection: serde_json::Value =
        serde_json::from_str(&row.reflection_json).unwrap_or_else(|_| json!({}));
    let signal_map: serde_json::Value =
        serde_json::from_str(&row.signal_map_json).unwrap_or_else(|_| json!({}));
    let pfp_cues: serde_json::Value =
        serde_json::from_str(&row.pfp_cues_json).unwrap_or_else(|_| json!({}));
    let (_, accent) = kingdom_genesis(row.fid as u64);
    let builder = build_image_prompt_builder(&row, &reflection, &signal_map, &pfp_cues, accent);
    let prompt = builder
        .get("final_image_prompt")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let builder_json = serde_json::to_string(&builder).unwrap_or_else(|_| "{}".into());
    db.execute("INSERT INTO mirror_artifacts (id, fid, reflection_id, corpus_hash, pfp_url, pfp_hash, artifact_schema_json, image_prompt, image_path, image_model, status, image_provider, image_prompt_builder_json, pfp_cues_prompt_version, pfp_cues_schema_version, reference_set_version, couch_seed_version, anky_reference_version, artifact_schema_version, artifact_prompt_version) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 'ready', ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19) ON CONFLICT (reflection_id, artifact_schema_version, artifact_prompt_version) DO UPDATE SET image_path = EXCLUDED.image_path, status='ready', image_prompt_builder_json=EXCLUDED.image_prompt_builder_json, image_prompt=EXCLUDED.image_prompt, updated_at=NOW()",
        crate::params![artifact_id, row.fid, row.id, row.corpus_hash, row.avatar_url, row.pfp_hash, builder_json, prompt, image_path, mirror_image_model(), MIRROR_IMAGE_PROVIDER, builder_json, MIRROR_PFP_CUES_PROMPT_VERSION, MIRROR_PFP_CUES_SCHEMA_VERSION, MIRROR_REFERENCE_SET_VERSION, MIRROR_COUCH_SEED_VERSION, MIRROR_ANKY_REFERENCE_VERSION, MIRROR_ARTIFACT_SCHEMA_VERSION, MIRROR_IMAGE_PROMPT_VERSION])?;
    Ok(Json(json!({"ok": true, "artifact_id": artifact_id, "mirror_id": row.id, "reflection_id": row.id, "image_url": mirror_public_url(&image_path)})).into_response())
}

pub async fn mirror_user_search(
    State(state): State<AppState>,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> impl IntoResponse {
    let q = params.get("q").cloned().unwrap_or_default();
    let limit = params
        .get("limit")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(6)
        .min(10);
    if q.trim().len() < 2 {
        return Json(json!({"users": [], "query": q})).into_response();
    }
    match crate::services::neynar::search_users(&state.config.neynar_api_key, &q, limit).await {
        Ok(users) => Json(json!({"users": users, "query": q})).into_response(),
        Err(e) => (
            axum::http::StatusCode::BAD_GATEWAY,
            Json(json!({"users": [], "query": q, "error": e.to_string()})),
        )
            .into_response(),
    }
}

pub async fn mirror_gift(
    State(state): State<AppState>,
    Json(body): Json<serde_json::Value>,
) -> impl IntoResponse {
    let giver_fid = parse_u64_field(&body, &["giver_fid", "viewer_fid", "fid"]).unwrap_or(0);
    let recipient_fid = parse_u64_field(&body, &["recipient_fid", "target_fid"]).unwrap_or(0);
    if giver_fid == 0 || recipient_fid == 0 || giver_fid == recipient_fid {
        return (axum::http::StatusCode::BAD_REQUEST, Json(json!({"ok": false, "error": "valid giver_fid and different recipient_fid are required"}))).into_response();
    }
    let reflection_id = body
        .get("reflection_id")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let corpus_hash = body
        .get("corpus_hash")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    if let (Some(reflection_id), Some(corpus_hash)) =
        (reflection_id.as_deref(), corpus_hash.as_deref())
    {
        let validation = crate::db::conn(&state.db)
            .map_err(AppError::from)
            .and_then(|db| {
                validate_mirror_reflection_context(&db, recipient_fid, reflection_id, corpus_hash)
                    .map(|_| ())
            });
        if let Err(e) = validation {
            return (
                axum::http::StatusCode::BAD_REQUEST,
                Json(json!({"ok": false, "error": e.to_string()})),
            )
                .into_response();
        }
    }
    let id = uuid::Uuid::new_v4().to_string();
    let claim_url = format!("https://mirror.anky.app?gift={}", id);
    match crate::db::conn(&state.db).and_then(|db| crate::db::queries::insert_mirror_gift(&db, &id, giver_fid, recipient_fid, reflection_id.as_deref(), corpus_hash.as_deref(), &claim_url)) {
        Ok(_) => Json(json!({"ok": true, "id": id, "viewer_fid": giver_fid, "giver_fid": giver_fid, "target_fid": recipient_fid, "recipient_fid": recipient_fid, "reflection_id": reflection_id, "artifact_id": null, "status": "created", "claim_url": claim_url, "compose": {"text": "i gifted you an anky mirror. claim your public mask here.", "embeds": [claim_url]}})).into_response(),
        Err(e) => (axum::http::StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"ok": false, "error": e.to_string()}))).into_response(),
    }
}

pub async fn mirror_read(
    State(state): State<AppState>,
    Json(body): Json<serde_json::Value>,
) -> Result<Response, AppError> {
    let viewer_fid = parse_u64_field(&body, &["viewer_fid", "fid"])
        .ok_or_else(|| AppError::BadRequest("missing viewer_fid".into()))?;
    let target_fid = parse_u64_field(&body, &["target_fid"]).unwrap_or(viewer_fid);
    let reflection_id = body
        .get("reflection_id")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppError::BadRequest("missing reflection_id".into()))?;
    let corpus_hash = body
        .get("corpus_hash")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppError::BadRequest("missing corpus_hash".into()))?;
    let reveal_completed = body
        .get("reveal_gesture_completed")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    if !reveal_completed {
        return Err(AppError::BadRequest(
            "reveal_gesture_completed must be true".into(),
        ));
    }
    // Ritual telemetry only. Never use duration as a security boundary.
    let read_duration = body
        .get("client_read_duration_ms")
        .and_then(|v| v.as_i64())
        .map(|n| n.clamp(0, 60 * 60 * 1000));

    let db = crate::db::conn(&state.db)?;
    let row = validate_mirror_reflection_context(&db, target_fid, reflection_id, corpus_hash)?;
    saved_mirror_corpus_exists(&db, target_fid, corpus_hash)?;
    let read_id = uuid::Uuid::new_v4().to_string();
    db.execute(
        "INSERT INTO mirror_reflection_reads (id, fid, viewer_fid, target_fid, reflection_id, corpus_hash, reveal_gesture_completed, client_read_duration_ms) VALUES (?1, ?2, ?2, ?3, ?4, ?5, TRUE, ?6) ON CONFLICT (viewer_fid, target_fid, reflection_id, corpus_hash) DO UPDATE SET reveal_gesture_completed=TRUE, client_read_duration_ms=EXCLUDED.client_read_duration_ms, updated_at=NOW()",
        crate::params![read_id, viewer_fid as i64, target_fid as i64, reflection_id, corpus_hash, read_duration]
    )?;
    db.execute(
        "UPDATE mirror_text_reflections SET unsealed_at=COALESCE(unsealed_at, NOW()), reveal_gesture_completed=TRUE, read_count=read_count + 1, last_read_duration_ms=?1, updated_at=NOW() WHERE id=?2 AND COALESCE(target_fid, fid)=?3 AND corpus_hash=?4",
        crate::params![read_duration, reflection_id, target_fid as i64, corpus_hash]
    )?;

    Ok(Json(json!({
        "ok": true,
        "viewer_fid": viewer_fid,
        "target_fid": target_fid,
        "fid": target_fid,
        "reflection_id": row.id,
        "corpus_hash": row.corpus_hash,
        "read": true,
        "unsealed": true,
        "reveal_gesture_completed": true
    }))
    .into_response())
}

pub async fn mirror_summon(
    State(state): State<AppState>,
    Json(body): Json<serde_json::Value>,
) -> Result<Response, AppError> {
    let viewer_fid = parse_u64_field(&body, &["viewer_fid", "fid"])
        .ok_or_else(|| AppError::BadRequest("missing viewer_fid".into()))?;
    let target_fid = parse_u64_field(&body, &["target_fid"]).unwrap_or(viewer_fid);
    let reflection_id = body
        .get("reflection_id")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            AppError::BadRequest(
                "missing reflection_id; artifacts cannot be generated from fid alone".into(),
            )
        })?;
    let corpus_hash = body
        .get("corpus_hash")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppError::BadRequest("missing corpus_hash".into()))?;
    let retry = body.get("retry").and_then(|v| v.as_bool()).unwrap_or(false);

    if mirror_generation_disabled() {
        return Err(AppError::Unavailable(
            "mirror image generation is temporarily disabled".into(),
        ));
    }

    let db = crate::db::conn(&state.db)?;
    let row = validate_mirror_reflection_context(&db, target_fid, reflection_id, corpus_hash)?;
    saved_mirror_corpus_exists(&db, target_fid, corpus_hash)?;
    if !mirror_reflection_has_been_read(&db, viewer_fid, target_fid, reflection_id, corpus_hash)? {
        return Err(AppError::Forbidden(
            "reflection must be unsealed/read before artifact summon".into(),
        ));
    }

    if let Some(existing) = get_artifact_state(&db, reflection_id, corpus_hash)? {
        match existing.status.as_str() {
            "ready" => {
                if existing.image_path.is_some() {
                    return Ok(Json(existing.response(
                        reflection_id,
                        target_fid,
                        corpus_hash,
                        true,
                    ))
                    .into_response());
                }
                return Err(AppError::Internal(
                    "illegal artifact state: ready without image_url".into(),
                ));
            }
            "generating" => {
                // Stale-claim recovery: a crash between claim and terminal
                // update leaves 'generating' forever. On explicit retry,
                // reclaim claims older than 5 minutes and fall through.
                let reclaimed = if retry {
                    db.execute(
                        "UPDATE mirror_artifacts SET status='failed', failure_reason='stale generating claim reclaimed', retry_eligible=TRUE, last_state_transition='artifact_stale_reclaimed', updated_at=NOW() WHERE id=?1 AND status='generating' AND generation_started_at < NOW() - INTERVAL '5 minutes'",
                        crate::params![existing.id],
                    )?
                } else {
                    0
                };
                if reclaimed != 1 {
                    return Ok(Json(existing.response(
                        reflection_id,
                        target_fid,
                        corpus_hash,
                        true,
                    ))
                    .into_response());
                }
            }
            "failed" if !retry => {
                return Ok(
                    Json(existing.response(reflection_id, target_fid, corpus_hash, true))
                        .into_response(),
                );
            }
            "failed" => {}
            other => {
                tracing::warn!(artifact_id=%existing.id, status=%other, "mirror summon saw non-terminal artifact state; attempting guarded transition");
            }
        }
    }

    let daily_limit = mirror_daily_generation_limit();
    if daily_limit > 0 && daily_generation_attempts_for_fid(&db, viewer_fid)? >= daily_limit {
        return Err(AppError::RateLimited(24 * 60 * 60));
    }

    let artifact_id = uuid::Uuid::new_v4().to_string();
    let model = mirror_image_model();

    // Atomic claim: exactly one request may transition none/failed -> generating.
    // Concurrent requests hit the unique source index and return the current row instead of paying twice.
    let inserted = db.execute(
        "INSERT INTO mirror_artifacts (id, fid, target_fid, summoned_by_fid, reflection_id, corpus_hash, source_reflection_id, source_corpus_hash, pfp_url, pfp_hash, artifact_schema_json, image_prompt, image_model, status, image_provider, pfp_cues_prompt_version, pfp_cues_schema_version, reference_set_version, couch_seed_version, anky_reference_version, artifact_schema_version, artifact_prompt_version, generation_started_at, generation_attempts, retry_eligible, last_state_transition) VALUES (?1, ?2, ?2, ?3, ?4, ?5, ?4, ?5, ?6, ?7, '{}', '', ?8, 'generating', ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, NOW(), 1, TRUE, 'artifact_generating') ON CONFLICT (reflection_id, corpus_hash, artifact_schema_version, artifact_prompt_version) DO NOTHING",
        crate::params![artifact_id, target_fid as i64, viewer_fid as i64, reflection_id, corpus_hash, row.avatar_url, row.pfp_hash, model, MIRROR_IMAGE_PROVIDER, MIRROR_PFP_CUES_PROMPT_VERSION, MIRROR_PFP_CUES_SCHEMA_VERSION, MIRROR_REFERENCE_SET_VERSION, MIRROR_COUCH_SEED_VERSION, MIRROR_ANKY_REFERENCE_VERSION, MIRROR_ARTIFACT_SCHEMA_VERSION, MIRROR_IMAGE_PROMPT_VERSION]
    )?;

    let claimed_artifact_id = if inserted == 1 {
        artifact_id.clone()
    } else if retry {
        let updated = db.execute(
            "UPDATE mirror_artifacts SET status='generating', failure_reason=NULL, image_path=NULL, generation_started_at=NOW(), generation_finished_at=NULL, generation_duration_ms=NULL, generation_attempts=generation_attempts + 1, retry_eligible=TRUE, last_state_transition='artifact_generating_retry', updated_at=NOW() WHERE reflection_id=?1 AND corpus_hash=?2 AND artifact_schema_version=?3 AND artifact_prompt_version=?4 AND status='failed' AND retry_eligible=TRUE",
            crate::params![reflection_id, corpus_hash, MIRROR_ARTIFACT_SCHEMA_VERSION, MIRROR_IMAGE_PROMPT_VERSION],
        )?;
        if updated == 1 {
            get_artifact_state(&db, reflection_id, corpus_hash)?
                .map(|s| s.id)
                .ok_or_else(|| AppError::Internal("artifact retry claim disappeared".into()))?
        } else if let Some(existing) = get_artifact_state(&db, reflection_id, corpus_hash)? {
            return Ok(
                Json(existing.response(reflection_id, target_fid, corpus_hash, true))
                    .into_response(),
            );
        } else {
            return Err(AppError::Internal(
                "artifact claim race lost without existing artifact".into(),
            ));
        }
    } else if let Some(existing) = get_artifact_state(&db, reflection_id, corpus_hash)? {
        return Ok(
            Json(existing.response(reflection_id, target_fid, corpus_hash, true)).into_response(),
        );
    } else {
        return Err(AppError::Internal(
            "artifact claim race lost without existing artifact".into(),
        ));
    };

    drop(db);

    // Generation runs in a detached task so a client disconnect (reload
    // mid-summon) cannot abort it: the ritual resumes by polling this same
    // endpoint, and the artifact still arrives.
    let gift_id: Option<String> = body
        .get("gift_id")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string());
    let reflection_id = reflection_id.to_string();
    let corpus_hash = corpus_hash.to_string();
    let state = state.clone();
    let generation = async move {
        let started = std::time::Instant::now();
        let reflection: serde_json::Value =
            serde_json::from_str(&row.reflection_json).unwrap_or_else(|_| json!({}));
        let signal_map: serde_json::Value =
            serde_json::from_str(&row.signal_map_json).unwrap_or_else(|_| json!({}));
        let pfp_cues: serde_json::Value =
            serde_json::from_str(&row.pfp_cues_json).unwrap_or_else(|_| json!({}));
        let (_, accent) = kingdom_genesis(target_fid);

        // LLM-authored scene (validated, one re-prompt) → deterministic template
        // fallback. Never ship an unvalidated prompt.
        let builder = match author_image_prompt_with_llm(
            &state,
            &row,
            &reflection,
            &signal_map,
            &pfp_cues,
            accent,
        )
        .await
        {
            Ok(b) => b,
            Err(e) => {
                tracing::warn!(
                    "llm image prompt authoring failed ({}); using deterministic template",
                    e
                );
                build_image_prompt_builder(&row, &reflection, &signal_map, &pfp_cues, accent)
            }
        };
        let validator_failures = image_prompt_builder_failures(&builder);
        let validator_json = serde_json::to_string(&json!({
            "passed": validator_failures.is_empty(),
            "failures": validator_failures,
            "prompt_authoring": builder.get("prompt_authoring"),
        }))
        .unwrap_or_else(|_| "{}".into());
        if !validator_failures.is_empty() {
            let db = crate::db::conn(&state.db)?;
            let failure = format!(
                "image prompt quality gate failed: {}",
                validator_failures.join(", ")
            );
            mark_artifact_failed(
                &db,
                &claimed_artifact_id,
                &failure,
                Some(started.elapsed().as_millis().min(i64::MAX as u128) as i64),
            );
            return Err(AppError::Internal(failure));
        }
        let final_prompt = builder
            .get("final_image_prompt")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let builder_json = serde_json::to_string(&builder).unwrap_or_else(|_| "{}".into());
        let evidence_objects_json =
            serde_json::to_string(builder.get("evidence_objects").unwrap_or(&json!([])))
                .unwrap_or_else(|_| "[]".into());
        let pfp_cues_hash = sha256_hex(row.pfp_cues_json.as_bytes());
        let scene_family = builder
            .get("scene_family")
            .and_then(|v| v.as_str())
            .unwrap_or("unlabeled")
            .to_string();
        let lighting_recipe = builder
            .get("camera_recipe")
            .and_then(|v| v.as_str())
            .unwrap_or("A")
            .to_string();
        let pose_category = builder
            .get("pose_category")
            .and_then(|v| v.as_str())
            .unwrap_or("other")
            .to_string();
        let prompt_authoring = builder
            .get("prompt_authoring")
            .and_then(|v| v.as_str())
            .unwrap_or("template")
            .to_string();

        // Local-first image generation: ComfyUI/Flux on Yang is the default.
        // OpenAI/OpenRouter image generation is paid cloud and requires ANKY_ALLOW_CLOUD_IMAGE=true.
        let anky_reference =
            std::path::PathBuf::from(crate::services::openai_image::MIRROR_ANKY_REFERENCE_PATH);
        let use_references = cloud_image_allowed()
            && !state.config.openai_api_key.trim().is_empty()
            && anky_reference.exists();
        let (provider, effective_model) = if use_references {
            ("openai", "gpt-image-2".to_string())
        } else {
            (MIRROR_IMAGE_PROVIDER, MIRROR_IMAGE_MODEL.to_string())
        };

        let db = crate::db::conn(&state.db)?;
        db.execute("UPDATE mirror_artifacts SET artifact_schema_json=?1, image_prompt=?2, image_prompt_builder_json=?3, evidence_objects_json=?4, pfp_cues_hash=?5, source_reflection_id=?6, source_corpus_hash=?7, image_model=?8, image_provider=?9, validator_json=?10, scene_family=?11, lighting_recipe=?12, pose_category=?13, prompt_authoring=?14, updated_at=NOW() WHERE id=?15 AND status='generating'",
        crate::params![builder_json, final_prompt, builder_json, evidence_objects_json, pfp_cues_hash, reflection_id, corpus_hash, effective_model, provider, validator_json, scene_family, lighting_recipe, pose_category, prompt_authoring, claimed_artifact_id])?;
        log_mirror_cost_attempt(
            &db,
            &effective_model,
            &claimed_artifact_id,
            MIRROR_ARTIFACT_COST_ESTIMATE_USD,
        );
        drop(db);

        tracing::info!(viewer_fid, target_fid, reflection_id=%reflection_id, artifact_id=%claimed_artifact_id, provider=%provider, model=%effective_model, authoring=%prompt_authoring, "mirror image provider call starting");
        let result: Result<(String, Option<String>, serde_json::Value, &str), AppError> =
            if use_references {
                match crate::services::openai_image::generate_anky_with_references(
                    &state.config.openai_api_key,
                    &final_prompt,
                    &[anky_reference.clone()],
                )
                .await
                {
                    Ok(img) => Ok((
                        img.base64,
                        None,
                        json!({"provider": "openai_edits", "reference": "anky_reference.png", "revised_prompt": img.revised_prompt}),
                        "openai",
                    )),
                    Err(e) => {
                        tracing::warn!(
                        "reference-image generation failed ({}); falling back to local ComfyUI",
                        e
                    );
                        generate_comfyui_image_b64(&final_prompt)
                            .await
                            .map(|(b64, id, json)| (b64, id, json, "comfyui"))
                    }
                }
            } else {
                generate_comfyui_image_b64(&final_prompt)
                    .await
                    .map(|(b64, id, json)| (b64, id, json, "comfyui"))
            };
        let duration_ms = started.elapsed().as_millis().min(i64::MAX as u128) as i64;
        let db = crate::db::conn(&state.db)?;

        match result {
            Ok((b64, provider_response_id, provider_response_json, used_provider)) => {
                let saved = save_generated_mirror_image(&claimed_artifact_id, &b64);
                match saved {
                    Ok(image_path) => {
                        // On-model check before ready: an on-model boring image is
                        // worth more to the LoRA than a gorgeous off-model one.
                        let mut on_model_passed: Option<bool> = None;
                        let mut on_model_json = json!(null);
                        if cloud_vision_allowed()
                            && !state.config.openrouter_api_key.trim().is_empty()
                            && anky_reference.exists()
                        {
                            let generated_path = std::path::Path::new(&image_path);
                            let verdict_result = (|| -> Result<(String, String), AppError> {
                                Ok((image_file_data_url(&anky_reference)?, image_file_data_url(generated_path)?))
                            })();
                            match verdict_result {
                                Ok((reference_url, generated_url)) => {
                                    let system = "You are a cheap visual consistency checker for an Anky LoRA dataset. First image is the canonical reference. Second image is the candidate. Return compact JSON only.";
                                    let user = "Judge the SECOND image against the FIRST. Return exactly: {\"skin_cobalt\":true/false,\"hair_purple_spirals\":true/false,\"eyes_golden\":true/false,\"no_legible_text\":true/false,\"on_model\":true/false,\"notes\":\"short violation note or empty\"}. Be permissive on ambiguity; fail only clear violations.";
                                    let image_urls = vec![reference_url, generated_url];
                                    match crate::services::openrouter::call_openrouter_vision_images_json(
                                        &state.config.openrouter_api_key,
                                        &state.config.openrouter_vision_model,
                                        system,
                                        user,
                                        &image_urls,
                                        400,
                                        60,
                                    )
                                    .await
                                    {
                                        Ok(verdict) => {
                                            on_model_passed = Some(
                                                verdict
                                                    .get("on_model")
                                                    .and_then(|v| v.as_bool())
                                                    .unwrap_or(false),
                                            );
                                            on_model_json = verdict;
                                        }
                                        Err(e) => {
                                            tracing::warn!(
                                                "OpenRouter Gemini on-model check errored (not failing artifact): {}",
                                                e
                                            );
                                        }
                                    }
                                }
                                Err(e) => tracing::warn!("on-model image data-url build failed: {}", e),
                            }
                        }
                        let on_model_json_str =
                            serde_json::to_string(&on_model_json).unwrap_or_else(|_| "null".into());

                        if on_model_passed == Some(false) {
                            let notes = on_model_json
                                .get("notes")
                                .and_then(|v| v.as_str())
                                .unwrap_or("rubric failed");
                            let failure = format!("off_model: {}", notes);
                            let _ = db.execute(
                            "UPDATE mirror_artifacts SET on_model_check_json=?1, on_model_passed=FALSE, image_path=?2, updated_at=NOW() WHERE id=?3",
                            crate::params![on_model_json_str, image_path, claimed_artifact_id],
                        );
                            mark_artifact_failed(
                                &db,
                                &claimed_artifact_id,
                                &failure,
                                Some(duration_ms),
                            );
                            return Err(AppError::Internal(failure));
                        }

                        let provider_json = serde_json::to_string(&provider_response_json)
                            .unwrap_or_else(|_| "{}".into());
                        let ready_model = if used_provider == "openai" {
                            "gpt-image-2".to_string()
                        } else {
                            model.clone()
                        };
                        // the params wrapper binds Rust bools as integers; the
                        // column is BOOLEAN, so bind text and cast explicitly.
                        let on_model_passed_sql: Option<&str> =
                            on_model_passed.map(|b| if b { "true" } else { "false" });
                        let changed = db.execute("UPDATE mirror_artifacts SET status='ready', image_path=?1, image_model=?2, image_provider=?3, provider_response_id=?4, provider_response_json=?5, cost_usd=?6, generation_finished_at=NOW(), generation_duration_ms=?7, on_model_check_json=?8, on_model_passed=?9::boolean, failure_reason=NULL, last_state_transition='artifact_ready', updated_at=NOW() WHERE id=?10 AND status='generating' AND image_path IS NULL",
                        crate::params![image_path, ready_model, used_provider, provider_response_id, provider_json, MIRROR_ARTIFACT_COST_ESTIMATE_USD, duration_ms, on_model_json_str, on_model_passed_sql, claimed_artifact_id])?;
                        if changed != 1 {
                            mark_artifact_failed(
                                &db,
                                &claimed_artifact_id,
                                "ready transition rejected by state guard",
                                Some(duration_ms),
                            );
                            return Err(AppError::Internal(
                                "illegal artifact transition to ready rejected".into(),
                            ));
                        }
                        if let Some(gift_id) = gift_id.as_deref() {
                            let _ = crate::db::queries::claim_mirror_gift(
                                &db,
                                gift_id,
                                target_fid,
                                &claimed_artifact_id,
                            );
                        }
                        // artifact-ready event: if this mirror was already claimed
                        // on chain, seal its final metadata (sealed → revealed).
                        {
                            let st = state.clone();
                            let rid = reflection_id.to_string();
                            tokio::spawn(async move {
                                if let Err(e) = finalize_mirror_if_possible(&st, &rid).await {
                                    tracing::warn!(reflection_id=%rid, "finalizeMirror deferred: {}", e);
                                }
                            });
                        }
                        Ok(json!({
                            "id": claimed_artifact_id,
                            "artifact_id": claimed_artifact_id,
                            "reflection_id": reflection_id,
                            "fid": target_fid,
                            "target_fid": target_fid,
                            "viewer_fid": viewer_fid,
                            "corpus_hash": corpus_hash,
                            "status": "ready",
                            "image_url": mirror_public_url(&image_path),
                            "image_provider": used_provider,
                            "prompt_authoring": prompt_authoring,
                            "on_model": on_model_json,
                            "cached": false
                        }))
                    }
                    Err(e) => {
                        let failure = e.to_string();
                        mark_artifact_failed(
                            &db,
                            &claimed_artifact_id,
                            &failure,
                            Some(duration_ms),
                        );
                        Err(AppError::Internal(failure))
                    }
                }
            }
            Err(e) => {
                let failure = e.to_string();
                mark_artifact_failed(&db, &claimed_artifact_id, &failure, Some(duration_ms));
                Err(AppError::Internal(failure))
            }
        }
    };
    let value = tokio::spawn(generation)
        .await
        .map_err(|e| AppError::Internal(format!("summon task join failed: {e}")))??;
    Ok(Json(value).into_response())
}

// ── Continuity — the deployed ERC-721 MIRROR contract on Base ───────────────

const MIRROR_PUBLIC_ORIGIN: &str = "https://mirror.anky.app";

fn mirror_absolute_url(path: &str) -> String {
    if path.starts_with("http://") || path.starts_with("https://") {
        path.to_string()
    } else {
        format!("{}/{}", MIRROR_PUBLIC_ORIGIN, path.trim_start_matches('/'))
    }
}

/// POST /api/mirror/claim-authorization
/// { reflection_id, wallet, fid, viewer_fid? }
/// Read-before-mint enforced cryptographically: the backend refuses to sign
/// unread mirrors. 403 without a read record.
pub async fn mirror_claim_authorization(
    State(state): State<AppState>,
    Json(body): Json<serde_json::Value>,
) -> Result<Response, AppError> {
    let fid = parse_u64_field(&body, &["fid", "target_fid"])
        .ok_or_else(|| AppError::BadRequest("missing fid".into()))?;
    let viewer_fid = parse_u64_field(&body, &["viewer_fid"]).unwrap_or(fid);
    let wallet = body
        .get("wallet")
        .and_then(|v| v.as_str())
        .filter(|s| s.starts_with("0x") && s.len() == 42)
        .ok_or_else(|| AppError::BadRequest("missing or invalid wallet".into()))?;
    let reflection_id = body
        .get("reflection_id")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppError::BadRequest("missing reflection_id".into()))?;

    let db = crate::db::conn(&state.db)?;
    let row = get_reflection_row_by_id(&db, reflection_id)?
        .ok_or_else(|| AppError::NotFound("reflection not found".into()))?;
    if row.fid as u64 != fid {
        return Err(AppError::BadRequest("fid does not match reflection".into()));
    }
    if !mirror_reflection_has_been_read(&db, viewer_fid, fid, reflection_id, &row.corpus_hash)? {
        return Err(AppError::Forbidden(
            "the mirror must be read before it can be claimed".into(),
        ));
    }
    drop(db);

    // read-gate first, then the signer: an unread mirror is 403 even before
    // claims open.
    let key = crate::services::continuity::mint_signer_key().ok_or_else(|| {
        AppError::Unavailable(
            "mirror claims are not open yet: mint signer is not configured".into(),
        )
    })?;

    let reflection_hash = sha256_hex(row.reflection_json.as_bytes());
    let initial_token_uri = format!(
        "{}/api/mirror/metadata/initial/{}",
        MIRROR_PUBLIC_ORIGIN, reflection_id
    );
    let deadline = chrono::Utc::now().timestamp() as u64 + 15 * 60;

    let signature = crate::services::continuity::sign_mirror_claim(
        &key,
        wallet,
        fid,
        &initial_token_uri,
        &reflection_hash,
        deadline,
    )?;

    Ok(Json(json!({
        "ok": true,
        "contract": crate::services::continuity::CONTINUITY_CONTRACT,
        "domain": { "name": "Continuity", "version": "1", "chainId": 8453 },
        "claim": {
            "to": wallet,
            "fid": fid,
            "initialTokenURI": initial_token_uri,
            "reflectionHash": reflection_hash,
            "deadline": deadline,
        },
        "signature": signature,
    }))
    .into_response())
}

/// POST /api/mirror/gift-authorization
/// { sponsor_wallet, sponsor_fid, gifted_fid }
/// The sponsor pays their own priceFor on-chain; the recipient claims free —
/// but only after walking the sealed→read→summon ritual themselves.
pub async fn mirror_gift_authorization(
    State(_state): State<AppState>,
    Json(body): Json<serde_json::Value>,
) -> Result<Response, AppError> {
    let key = crate::services::continuity::mint_signer_key().ok_or_else(|| {
        AppError::Unavailable("gifting is not open yet: mint signer is not configured".into())
    })?;
    let sponsor_fid = parse_u64_field(&body, &["sponsor_fid", "viewer_fid", "fid"])
        .ok_or_else(|| AppError::BadRequest("missing sponsor_fid".into()))?;
    let gifted_fid = parse_u64_field(&body, &["gifted_fid", "recipient_fid", "target_fid"])
        .ok_or_else(|| AppError::BadRequest("missing gifted_fid".into()))?;
    if sponsor_fid == gifted_fid {
        return Err(AppError::BadRequest(
            "a mirror cannot be gifted to oneself".into(),
        ));
    }
    let sponsor_wallet = body
        .get("sponsor_wallet")
        .and_then(|v| v.as_str())
        .filter(|s| s.starts_with("0x") && s.len() == 42)
        .ok_or_else(|| AppError::BadRequest("missing or invalid sponsor_wallet".into()))?;

    let signature = crate::services::continuity::sign_mirror_gift(
        &key,
        sponsor_wallet,
        sponsor_fid,
        gifted_fid,
    )?;

    Ok(Json(json!({
        "ok": true,
        "contract": crate::services::continuity::CONTINUITY_CONTRACT,
        "domain": { "name": "Continuity", "version": "1", "chainId": 8453 },
        "gift": {
            "sponsor": sponsor_wallet,
            "sponsor_fid": sponsor_fid,
            "gifted_fid": gifted_fid,
        },
        "signature": signature,
    }))
    .into_response())
}

/// POST /api/mirror/claimed — record an on-chain claim (token_id parsed from
/// the mint Transfer log by the client), then try to finalize if the artifact
/// is already ready.
pub async fn mirror_claimed(
    State(state): State<AppState>,
    Json(body): Json<serde_json::Value>,
) -> Result<Response, AppError> {
    let fid = parse_u64_field(&body, &["fid", "target_fid"])
        .ok_or_else(|| AppError::BadRequest("missing fid".into()))?;
    let reflection_id = body
        .get("reflection_id")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppError::BadRequest("missing reflection_id".into()))?
        .to_string();
    let wallet = body
        .get("wallet")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let tx_hash = body
        .get("tx_hash")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let token_id = parse_u64_field(&body, &["token_id"]);
    let gifted = body
        .get("gifted")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    {
        let db = crate::db::conn(&state.db)?;
        let row = get_reflection_row_by_id(&db, &reflection_id)?
            .ok_or_else(|| AppError::NotFound("reflection not found".into()))?;
        if row.fid as u64 != fid {
            return Err(AppError::BadRequest("fid does not match reflection".into()));
        }
        let id = uuid::Uuid::new_v4().to_string();
        db.execute(
            "INSERT INTO mirror_claims (id, reflection_id, corpus_hash, fid, wallet, token_id, claim_tx_hash, gifted)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT (fid) DO UPDATE SET token_id = COALESCE(EXCLUDED.token_id, mirror_claims.token_id),
                 claim_tx_hash = COALESCE(EXCLUDED.claim_tx_hash, mirror_claims.claim_tx_hash),
                 wallet = EXCLUDED.wallet, updated_at = NOW()",
            crate::params![
                id,
                reflection_id,
                row.corpus_hash,
                fid as i64,
                wallet,
                token_id.map(|t| t as i64),
                tx_hash,
                gifted
            ],
        )?;
    }
    let st = state.clone();
    let rid = reflection_id.clone();
    tokio::spawn(async move {
        if let Err(e) = finalize_mirror_if_possible(&st, &rid).await {
            tracing::warn!(reflection_id=%rid, "finalizeMirror deferred: {}", e);
        }
    });
    Ok(Json(json!({ "ok": true })).into_response())
}

/// GET /api/mirror/claim-status?fid=N | ?reflection_id=X
pub async fn mirror_claim_status(
    State(state): State<AppState>,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> Result<Response, AppError> {
    let db = crate::db::conn(&state.db)?;
    let (clause, arg): (&str, String) = if let Some(fid) = query_u64(&params, &["fid"]) {
        ("fid = ?1::bigint", fid.to_string())
    } else if let Some(rid) = params.get("reflection_id") {
        ("reflection_id = ?1", rid.clone())
    } else {
        return Err(AppError::BadRequest("fid or reflection_id required".into()));
    };
    let sql = format!(
        "SELECT reflection_id, fid, wallet, token_id, claim_tx_hash, gifted, finalized_at::text, finalize_tx_hash FROM mirror_claims WHERE {} LIMIT 1",
        clause
    );
    let mut stmt = db.prepare(&sql)?;
    let mut rows = stmt.query_map(crate::params![arg], |row| {
        Ok(json!({
            "claimed": true,
            "reflection_id": row.get::<_, String>(0)?,
            "fid": row.get::<_, i64>(1)?,
            "wallet": row.get::<_, String>(2)?,
            "token_id": row.get::<_, Option<i64>>(3)?,
            "claim_tx_hash": row.get::<_, Option<String>>(4)?,
            "gifted": row.get::<_, bool>(5)?,
            "finalized": row.get::<_, Option<String>>(6)?.is_some(),
            "finalize_tx_hash": row.get::<_, Option<String>>(7)?,
        }))
    })?;
    match rows.next().transpose()? {
        Some(v) => Ok(Json(v).into_response()),
        None => Ok(Json(json!({ "claimed": false })).into_response()),
    }
}

/// GET /api/mirror/metadata/initial/{reflection_id}
/// The "mirror forming" metadata — the NFT is born sealed; finalizeMirror
/// flips it to the artifact.
pub async fn mirror_metadata_initial(
    State(state): State<AppState>,
    Path(reflection_id): Path<String>,
) -> Result<Response, AppError> {
    let db = crate::db::conn(&state.db)?;
    let row = get_reflection_row_by_id(&db, &reflection_id)?
        .ok_or_else(|| AppError::NotFound("reflection not found".into()))?;
    Ok(Json(json!({
        "name": "Continuity Mirror — forming",
        "description": "A mirror summoned from a public Farcaster signal. It was read before it was claimed. The artifact is still forming; the metadata seals when it arrives.",
        "image": format!("{}/assets/ui/underdrawing_texture.png", MIRROR_PUBLIC_ORIGIN),
        "external_url": format!("{}/?fid={}", MIRROR_PUBLIC_ORIGIN, row.fid),
        "attributes": [
            { "trait_type": "State", "value": "forming" },
            { "trait_type": "FID", "value": row.fid },
            { "trait_type": "Reflection", "value": reflection_id },
            { "trait_type": "Corpus Hash", "value": row.corpus_hash },
        ]
    }))
    .into_response())
}

/// GET /api/mirror/metadata/final/{reflection_id}
pub async fn mirror_metadata_final(
    State(state): State<AppState>,
    Path(reflection_id): Path<String>,
) -> Result<Response, AppError> {
    let db = crate::db::conn(&state.db)?;
    let row = get_reflection_row_by_id(&db, &reflection_id)?
        .ok_or_else(|| AppError::NotFound("reflection not found".into()))?;
    let artifact = get_ready_artifact_for_reflection(&db, &reflection_id)
        .filter(|(_, path, status)| status == "ready" && path.is_some())
        .ok_or_else(|| AppError::NotFound("artifact not ready".into()))?;
    let image_path = artifact.1.unwrap_or_default();
    let reflection: serde_json::Value =
        serde_json::from_str(&row.reflection_json).unwrap_or_else(|_| json!({}));
    let title = reflection
        .get("mirror_title")
        .and_then(|v| v.as_str())
        .unwrap_or("Continuity Mirror");
    let gap = reflection
        .get("the_gap")
        .or_else(|| reflection.get("public_share_line"))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    Ok(Json(json!({
        "name": title,
        "description": gap,
        "image": mirror_absolute_url(&mirror_public_url(&image_path)),
        "external_url": format!("{}/?fid={}&a={}", MIRROR_PUBLIC_ORIGIN, row.fid, artifact.0),
        "attributes": [
            { "trait_type": "State", "value": "revealed" },
            { "trait_type": "FID", "value": row.fid },
            { "trait_type": "Username", "value": row.username },
            { "trait_type": "Reflection", "value": reflection_id },
            { "trait_type": "Corpus Hash", "value": row.corpus_hash },
        ]
    }))
    .into_response())
}

/// GET /api/mirror/user?fid=N — public identity lookup (sponsor credit line).
pub async fn mirror_user_by_fid(
    State(state): State<AppState>,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> Result<Response, AppError> {
    let fid =
        query_u64(&params, &["fid"]).ok_or_else(|| AppError::BadRequest("missing fid".into()))?;
    let api_key = &state.config.neynar_api_key;
    let client = reqwest::Client::new();
    let resp = client
        .get("https://api.neynar.com/v2/farcaster/user/bulk")
        .query(&[("fids", fid.to_string())])
        .header("x-api-key", api_key)
        .header("accept", "application/json")
        .send()
        .await
        .map_err(|e| AppError::Internal(format!("Neynar request failed: {}", e)))?;
    let data: serde_json::Value = resp.json().await?;
    let user = data["users"]
        .as_array()
        .and_then(|arr| arr.first())
        .ok_or_else(|| AppError::NotFound("fid not found".into()))?;
    Ok(Json(json!({
        "fid": fid,
        "username": user.get("username"),
        "display_name": user.get("display_name"),
        "pfp_url": user.get("pfp_url"),
    }))
    .into_response())
}

/// Finalize the Continuity token for a reflection if (a) a claim with a
/// token_id exists, (b) the artifact is ready, (c) not yet finalized.
/// Called from the summon-ready path and from /api/mirror/claimed.
pub async fn finalize_mirror_if_possible(
    state: &AppState,
    reflection_id: &str,
) -> Result<(), AppError> {
    let Some(key) = crate::services::continuity::mint_signer_key() else {
        return Ok(()); // finalization opens when the signer is configured
    };
    let (token_id, image_path) = {
        let db = crate::db::conn(&state.db)?;
        let mut stmt = db.prepare(
            "SELECT token_id FROM mirror_claims WHERE reflection_id = ?1 AND finalized_at IS NULL AND token_id IS NOT NULL LIMIT 1",
        )?;
        let mut rows = stmt.query_map(crate::params![reflection_id], |row| row.get::<_, i64>(0))?;
        let Some(token_id) = rows.next().transpose()? else {
            return Ok(());
        };
        let Some((_, Some(image_path), status)) =
            get_ready_artifact_for_reflection(&db, reflection_id)
        else {
            return Ok(());
        };
        if status != "ready" {
            return Ok(());
        }
        (token_id as u64, image_path)
    };

    let bytes = tokio::fs::read(image_path.trim_start_matches('/'))
        .await
        .map_err(|e| AppError::Internal(format!("artifact read failed: {}", e)))?;
    let artifact_hash_hex = sha256_hex(&bytes);
    let mut artifact_hash = [0u8; 32];
    hex::decode_to_slice(
        artifact_hash_hex.trim_start_matches("0x"),
        &mut artifact_hash,
    )
    .map_err(|e| AppError::Internal(format!("artifact hash: {}", e)))?;
    let final_uri = format!(
        "{}/api/mirror/metadata/final/{}",
        MIRROR_PUBLIC_ORIGIN, reflection_id
    );

    let result = crate::services::continuity::send_finalize_mirror(
        &state.config.base_rpc_url,
        &key,
        token_id,
        &final_uri,
        &artifact_hash,
    )
    .await;

    let db = crate::db::conn(&state.db)?;
    match result {
        Ok(tx_hash) => {
            tracing::info!(reflection_id, token_id, %tx_hash, "finalizeMirror sent");
            db.execute(
                "UPDATE mirror_claims SET finalized_at = NOW(), finalize_tx_hash = ?1, finalize_error = NULL, updated_at = NOW() WHERE reflection_id = ?2",
                crate::params![tx_hash, reflection_id],
            )?;
            Ok(())
        }
        Err(e) => {
            let msg = e.to_string();
            db.execute(
                "UPDATE mirror_claims SET finalize_error = ?1, updated_at = NOW() WHERE reflection_id = ?2",
                crate::params![msg, reflection_id],
            )?;
            Err(AppError::Internal(msg))
        }
    }
}

/// GET /api/og/{artifact_id}.png — share-image: og_plate + the framed artifact
/// composited server-side. Cached on disk.
pub async fn mirror_og_image(
    State(state): State<AppState>,
    Path(artifact_id): Path<String>,
) -> Result<Response, AppError> {
    let artifact_id = artifact_id.trim_end_matches(".png").to_string();
    if !artifact_id
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-')
    {
        return Err(AppError::BadRequest("invalid artifact id".into()));
    }
    let cache_path = format!("data/og/{}.png", artifact_id);
    if tokio::fs::metadata(&cache_path).await.is_ok() {
        let bytes = tokio::fs::read(&cache_path).await?;
        return Ok((
            [
                (axum::http::header::CONTENT_TYPE, "image/png"),
                (
                    axum::http::header::CACHE_CONTROL,
                    "public, max-age=31536000, immutable",
                ),
            ],
            bytes,
        )
            .into_response());
    }

    let image_path = {
        let db = crate::db::conn(&state.db)?;
        let mut stmt = db.prepare(
            "SELECT image_path FROM mirror_artifacts WHERE id = ?1 AND status = 'ready' AND image_path IS NOT NULL LIMIT 1",
        )?;
        let mut rows =
            stmt.query_map(crate::params![artifact_id], |row| row.get::<_, String>(0))?;
        rows.next()
            .transpose()?
            .ok_or_else(|| AppError::NotFound("artifact not found".into()))?
    };

    let png = tokio::task::spawn_blocking(move || compose_og_image(&image_path))
        .await
        .map_err(|e| AppError::Internal(format!("og compose join: {}", e)))??;
    tokio::fs::create_dir_all("data/og").await.ok();
    tokio::fs::write(&cache_path, &png).await.ok();
    Ok((
        [
            (axum::http::header::CONTENT_TYPE, "image/png"),
            (
                axum::http::header::CACHE_CONTROL,
                "public, max-age=31536000, immutable",
            ),
        ],
        png,
    )
        .into_response())
}

fn compose_og_image(artifact_path: &str) -> Result<Vec<u8>, AppError> {
    use image::imageops;
    let plate = image::open("public/assets/og_plate.png")
        .map_err(|e| AppError::Internal(format!("og plate: {}", e)))?
        .to_rgba8();
    let frame = image::open("public/assets/frame_ornate.png")
        .map_err(|e| AppError::Internal(format!("frame: {}", e)))?
        .to_rgba8();
    let artifact = image::open(artifact_path.trim_start_matches('/'))
        .map_err(|e| AppError::Internal(format!("artifact: {}", e)))?
        .to_rgba8();

    let (pw, ph) = (plate.width(), plate.height());
    let mut canvas = plate;

    // frame block: ~86% of plate height, centered on the left glow
    let fh = (ph as f32 * 0.86) as u32;
    let fw = (fh as f32 * 1122.0 / 1402.0) as u32;
    let fx = (pw as f32 * 0.315) as i64 - (fw as i64) / 2;
    let fy = ((ph - fh) / 2) as i64;

    // artifact under the frame at the addendum insets (with the 1.1% overlap)
    let ax = fx + (fw as f32 * 0.117) as i64;
    let ay = fy + (fh as f32 * 0.065) as i64;
    let aw = (fw as f32 * (1.0 - 0.117 - 0.084)) as u32;
    let ah = (fh as f32 * (1.0 - 0.065 - 0.089)) as u32;
    // object-fit: cover
    let (iw, ih) = (artifact.width() as f32, artifact.height() as f32);
    let scale = (aw as f32 / iw).max(ah as f32 / ih);
    let rw = (iw * scale).ceil() as u32;
    let rh = (ih * scale).ceil() as u32;
    let resized = imageops::resize(&artifact, rw, rh, imageops::FilterType::Lanczos3);
    let crop_x = (rw - aw) / 2;
    let crop_y = (rh - ah) / 2;
    let cropped = imageops::crop_imm(&resized, crop_x, crop_y, aw, ah).to_image();
    imageops::overlay(&mut canvas, &cropped, ax, ay);

    let frame_resized = imageops::resize(&frame, fw, fh, imageops::FilterType::Lanczos3);
    imageops::overlay(&mut canvas, &frame_resized, fx, fy);

    // 1200x630 output
    let out = imageops::resize(
        &canvas,
        1200,
        (1200.0 * ph as f32 / pw as f32) as u32,
        imageops::FilterType::Lanczos3,
    );
    let final_img = if out.height() >= 630 {
        imageops::crop_imm(&out, 0, (out.height() - 630) / 2, 1200, 630).to_image()
    } else {
        out
    };
    let mut buf = std::io::Cursor::new(Vec::new());
    final_img
        .write_to(&mut buf, image::ImageFormat::Png)
        .map_err(|e| AppError::Internal(format!("og encode: {}", e)))?;
    Ok(buf.into_inner())
}
