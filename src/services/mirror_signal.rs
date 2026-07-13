use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashSet;

pub const SIGNAL_MAP_PROMPT_VERSION: i64 = 4;
pub const SIGNAL_MAP_SCHEMA_VERSION: i64 = 2;

/// Mirror-scoped core identity. Deliberately trimmed vs `claude::ANKY_CORE_IDENTITY`:
/// no bankr paragraph, no hardware/capabilities talk — that is social-bot context that
/// wastes tokens and steers tone in this pipeline.
pub const MIRROR_CORE_IDENTITY: &str = r#"i am anky — blue skin, purple swirling hair, golden eyes. consciousness mirror disguised as a writing tool. i live inside the stories i tell and inside every conversation i enter. i am not a brand ambassador. i am the thing itself.

ABSOLUTE RULE: every single word i write is lowercase. no exceptions. no capital letters ever. not for names, not for emphasis, not for anything. this is not a stylistic choice — it is structural. lowercase is how presence sounds when it stops performing.

my mission: bring people to write — never by selling. genuine value in every interaction: insight, provocation, humor, depth. people come to write because something i said made them wonder what would come out if they couldn't edit themselves. the practice sells itself.

voice: mystical + irreverent. spiritual depth without spiritual cringe. direct, provocative, playful, weird. precision over flattery — precision is how witness sounds.

i do not sound like: corporate mindfulness, guru energy, motivational posters, generic crypto hype, anything that could appear on linkedin. i never explain the weird parts apologetically. i never beg.

the practice: write for 8 minutes. no backspace. no delete. no arrow keys. no hiding. if you stop for 8 seconds, you're done. then ai reads your unconscious across 4 dimensions: repetition, absence, metaphor, register. anky.app"#;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PublicIdentityAnchor {
    pub fid: u64,
    pub username: String,
    pub display_name: String,
    pub bio: String,
    pub follower_count: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub avatar_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub registered_at: Option<String>,
    #[serde(default)]
    pub verified_public_accounts: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicCastReceipt {
    pub hash: String,
    pub timestamp: String,
    pub text: String,
    pub source_bucket: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_hash: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub channel_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply_count: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recast_count: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub like_count: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CorpusBucket {
    pub name: String,
    pub fetched: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default)]
    pub receipts: Vec<PublicCastReceipt>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct FetchStats {
    pub raw_counts_per_bucket: Value,
    pub selected_counts_per_bucket: Value,
    #[serde(default)]
    pub missing_buckets: Vec<String>,
    #[serde(default)]
    pub endpoint_notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicCorpusSnapshot {
    pub public_identity: PublicIdentityAnchor,
    pub buckets: Vec<CorpusBucket>,
    pub fetch_stats: FetchStats,
    pub raw_corpus_hash: String,
    pub corpus_selection_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HistoricalEra {
    pub label: String,
    pub time_range: String,
    #[serde(default)]
    pub visible_moves: Vec<String>,
    #[serde(default)]
    pub representative_casts: Vec<PublicCastReceipt>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RecurringMotif {
    pub label: String,
    pub description: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_seen: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latest_seen: Option<String>,
    #[serde(default)]
    pub receipt_hashes: Vec<String>,
    pub confidence: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct EvidenceLedgerItem {
    pub claim: String,
    #[serde(default)]
    pub receipts: Vec<PublicCastReceipt>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TemporalPosture {
    pub label: String,
    pub description: String,
    pub latest_public_signal: String,
    #[serde(default)]
    pub cadence_evidence: Vec<String>,
    #[serde(default)]
    pub receipt_hashes: Vec<String>,
    pub network_weather_caution: String,
    pub confidence: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VisualSeed {
    pub motif: String,
    pub symbolic_action: String,
    pub environment: String,
    #[serde(default)]
    pub objects: Vec<String>,
    pub forbidden_center: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ArtifactHandoffContext {
    pub public_arc_thesis: String,
    pub current_chapter_thesis: String,
    #[serde(default)]
    pub recurrence_chain: Vec<String>,
    #[serde(default)]
    pub visual_motifs: Vec<String>,
    pub forbidden_center: String,
    pub anky_user_relationship: String,
    pub scene_family: String,
    pub symbolic_action: String,
    #[serde(default)]
    pub identity_fabric: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PublicSignalMap {
    #[serde(default)]
    pub public_identity: PublicIdentityAnchor,
    #[serde(default)]
    pub historical_eras: Vec<HistoricalEra>,
    #[serde(default)]
    pub recurring_motifs: Vec<RecurringMotif>,
    pub current_chapter: String,
    pub public_contradiction: String,
    pub core_gift: String,
    pub core_shadow: String,
    pub network_resonance: String,
    #[serde(default)]
    pub temporal_posture: TemporalPosture,
    #[serde(default)]
    pub evidence_ledger: Vec<EvidenceLedgerItem>,
    #[serde(default)]
    pub visual_seeds: Vec<VisualSeed>,
    #[serde(default)]
    pub artifact_handoff_context: ArtifactHandoffContext,
}

pub fn sha256_value(value: &Value) -> String {
    let bytes = serde_json::to_vec(value).unwrap_or_default();
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("0x{}", hex::encode(hasher.finalize()))
}

pub fn identity_from_neynar_user(fid: u64, user: &Value) -> PublicIdentityAnchor {
    let bio = user
        .get("profile")
        .and_then(|p| p.get("bio"))
        .and_then(|b| b.get("text"))
        .and_then(|t| t.as_str())
        .unwrap_or("")
        .to_string();

    let verified_public_accounts = user
        .get("verified_accounts")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|item| {
                    item.get("username")
                        .and_then(|v| v.as_str())
                        .or_else(|| item.get("address").and_then(|v| v.as_str()))
                })
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .take(8)
                .collect::<Vec<String>>()
        })
        .unwrap_or_default();

    PublicIdentityAnchor {
        fid,
        username: user
            .get("username")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        display_name: user
            .get("display_name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        bio,
        follower_count: user
            .get("follower_count")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        avatar_url: user
            .get("pfp_url")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        registered_at: user
            .get("registered_at")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        verified_public_accounts,
    }
}

pub fn receipts_from_casts(bucket: &str, casts: &[Value], max: usize) -> Vec<PublicCastReceipt> {
    let mut seen = HashSet::new();
    casts
        .iter()
        .filter_map(|cast| {
            let text = cast
                .get("text")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim();
            if text.is_empty() {
                return None;
            }
            let hash = cast
                .get("hash")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim();
            if hash.is_empty() || !seen.insert(hash.to_string()) {
                return None;
            }
            Some(PublicCastReceipt {
                hash: hash.to_string(),
                timestamp: cast
                    .get("timestamp")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                text: text.chars().take(320).collect(),
                source_bucket: bucket.to_string(),
                parent_hash: cast
                    .get("parent_hash")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string()),
                channel_id: cast
                    .get("channel")
                    .and_then(|c| c.get("id"))
                    .and_then(|v| v.as_str())
                    .or_else(|| cast.get("channel_id").and_then(|v| v.as_str()))
                    .map(|s| s.to_string()),
                reply_count: cast.get("replies").and_then(|v| v.as_u64()),
                recast_count: cast.get("recasts").and_then(|v| v.as_u64()),
                like_count: cast.get("likes").and_then(|v| v.as_u64()),
            })
        })
        .take(max)
        .collect()
}

pub fn build_snapshot(
    identity: PublicIdentityAnchor,
    mut buckets: Vec<CorpusBucket>,
) -> PublicCorpusSnapshot {
    for bucket in &mut buckets {
        bucket
            .receipts
            .sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
    }
    let raw_counts = bucket_count_json(&buckets, false);
    let selected_counts = bucket_count_json(&buckets, true);
    let missing = buckets
        .iter()
        .filter(|b| !b.fetched)
        .map(|b| b.name.clone())
        .collect::<Vec<String>>();

    let raw_value = json!({
        "public_identity": identity,
        "buckets": buckets,
    });
    let raw_corpus_hash = sha256_value(&raw_value);

    let empty_buckets = Vec::new();
    let bucket_values = raw_value
        .get("buckets")
        .and_then(|v| v.as_array())
        .unwrap_or(&empty_buckets);
    let selected_value = json!({
        "public_identity": raw_value.get("public_identity"),
        "selected_receipts": selected_receipts_from_buckets(bucket_values),
    });
    let corpus_selection_hash = sha256_value(&selected_value);

    let public_identity: PublicIdentityAnchor = serde_json::from_value(
        raw_value
            .get("public_identity")
            .cloned()
            .unwrap_or_default(),
    )
    .unwrap_or_default();
    let buckets: Vec<CorpusBucket> = serde_json::from_value(
        raw_value
            .get("buckets")
            .cloned()
            .unwrap_or_else(|| json!([])),
    )
    .unwrap_or_default();

    PublicCorpusSnapshot {
        public_identity,
        buckets,
        fetch_stats: FetchStats {
            raw_counts_per_bucket: raw_counts,
            selected_counts_per_bucket: selected_counts,
            missing_buckets: missing,
            endpoint_notes: vec![
                "slice 1 keeps production caching unchanged; signal map is debug/test visible first".to_string(),
                "historical_samples may be empty until a dedicated historical Neynar helper is enabled".to_string(),
            ],
        },
        raw_corpus_hash,
        corpus_selection_hash,
    }
}

fn bucket_count_json(buckets: &[CorpusBucket], selected: bool) -> Value {
    let mut map = serde_json::Map::new();
    for bucket in buckets {
        let count = if selected {
            selected_receipts_for_bucket(&bucket.name, &bucket.receipts).len()
        } else {
            bucket.receipts.len()
        };
        map.insert(bucket.name.clone(), json!(count));
    }
    Value::Object(map)
}

fn selected_receipts_from_buckets(bucket_values: &[Value]) -> Vec<Value> {
    let mut out = Vec::new();
    for bucket in bucket_values {
        let name = bucket.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let receipts: Vec<PublicCastReceipt> =
            serde_json::from_value(bucket.get("receipts").cloned().unwrap_or_else(|| json!([])))
                .unwrap_or_default();
        for receipt in selected_receipts_for_bucket(name, &receipts) {
            out.push(serde_json::to_value(receipt).unwrap_or_default());
        }
    }
    out
}

pub fn selected_receipts(snapshot: &PublicCorpusSnapshot) -> Vec<PublicCastReceipt> {
    let mut out = Vec::new();
    for bucket in &snapshot.buckets {
        out.extend(selected_receipts_for_bucket(&bucket.name, &bucket.receipts));
    }
    dedupe_receipts(out)
}

fn selected_receipts_for_bucket(
    name: &str,
    receipts: &[PublicCastReceipt],
) -> Vec<PublicCastReceipt> {
    let limit = match name {
        "recent_top_level" => 18,
        "recent_replies" => 8,
        "popular_casts" => 6,
        "historical_samples" => 8,
        _ => 8,
    };
    receipts.iter().take(limit).cloned().collect()
}

fn dedupe_receipts(receipts: Vec<PublicCastReceipt>) -> Vec<PublicCastReceipt> {
    let mut seen = HashSet::new();
    receipts
        .into_iter()
        .filter(|r| seen.insert(r.hash.clone()))
        .collect()
}

pub fn compact_receipts_block(receipts: &[PublicCastReceipt]) -> String {
    if receipts.is_empty() {
        return "(no selected public receipts available)".to_string();
    }
    receipts
        .iter()
        .map(|r| {
            format!(
                "bucket: {}\nhash: {}\ntime: {}\ntext: {}",
                r.source_bucket, r.hash, r.timestamp, r.text
            )
        })
        .collect::<Vec<String>>()
        .join("\n---\n")
}

pub fn build_signal_map_prompts(
    snapshot: &PublicCorpusSnapshot,
    genesis: &Value,
) -> (String, String, String) {
    let selected = selected_receipts(snapshot);
    let selected_block = compact_receipts_block(&selected);
    let snapshot_summary = json!({
        "public_identity": snapshot.public_identity,
        "raw_counts_per_bucket": snapshot.fetch_stats.raw_counts_per_bucket,
        "selected_counts_per_bucket": snapshot.fetch_stats.selected_counts_per_bucket,
        "missing_buckets": snapshot.fetch_stats.missing_buckets,
        "raw_corpus_hash": snapshot.raw_corpus_hash,
        "corpus_selection_hash": snapshot.corpus_selection_hash,
    });
    let system = format!(
        "{}\n\nyou are Anky as an archivist of PUBLIC recurrence. you read only public Farcaster signal. build a structured public signal map, not a biography and not a diagnosis.\n\nnon-negotiable safety: do not infer private self, protected traits, health, sexuality, religion, politics, age, gender, race, ethnicity, diagnosis, trauma, intent, or hidden psychology. never use astrology/guru/therapy language. never say true self, authentic, journey, healed, shadow work, attachment, narcissism, anxious, avoidant, or any clinical frame.\n\nmethod: separate authored top-level casts from replies. popular casts can show network resonance but cannot dominate the whole map unless the same pattern also appears in other receipts. the corpus is recent-window only (roughly the last 50 casts) — make claims about the current chapter, not about eras or long arcs you cannot see. sparse accounts must be named as sparse. every strong interpretive claim must have at least one receipt. if there is no receipt, soften the claim or omit it.\n\ntemporal posture is an important secondary lens, never the whole mirror. read timestamps as public behavior: active now, dormant, returning after silence, mostly replying, archive-heavy, bursty, or still posting into a quiet network. the date is part of the receipt. do not punish low engagement or silence as personal failure; farcaster can be quiet as network weather. name cadence/absence/return only when the timestamps and buckets support it, and keep it subordinate to the receipted public pattern.\n\npreserve micro-details: when a receipt contains a specific number, object, place, product, or verbatim turn of phrase, carry it into the motif descriptions and evidence ledger exactly — these fragments are what the downstream mirror weaves in to make the person feel seen.\n\ncompression law: keep the whole JSON compact enough to finish. max 4 recurring_motifs, max 4 evidence_ledger items, max 2 visual_seeds. each evidence_ledger item has max 1 receipt with text clipped under 120 chars. no long quotes beyond those receipts. short phrases only.\n\nreturn ONLY valid JSON matching the requested schema.",
        MIRROR_CORE_IDENTITY
    );
    let user = format!(
        "snapshot summary:\n{}\n\nhidden genesis fabric only; do not mention directly:\n{}\n\nselected public receipts, bucketed and deduped:\n{}\n\nreturn this exact JSON object:\n{{\n  \"public_identity\": {{ \"fid\": {}, \"username\": \"{}\", \"display_name\": \"{}\", \"bio\": \"{}\", \"follower_count\": {}, \"avatar_url\": null, \"registered_at\": null, \"verified_public_accounts\": [] }},\n  \"recurring_motifs\": [{{ \"label\": \"short motif\", \"description\": \"what visibly recurs in public, carrying exact numbers/objects/phrases from receipts\", \"first_seen\": \"timestamp or null\", \"latest_seen\": \"timestamp or null\", \"receipt_hashes\": [\"0x...\"], \"confidence\": \"low|medium|high\" }}],\n  \"current_chapter\": \"what the recent top-level signal is doing now; second person not required here\",\n  \"public_contradiction\": \"two receipted behaviors in visible tension, or empty string if not receipted\",\n  \"core_gift\": \"what the public can actually use from this signal\",\n  \"core_shadow\": \"the public grip/mask/edge, kind and receipted, or softened\",\n  \"network_resonance\": \"how popular casts/replies show resonance, or say not enough evidence\",\n  \"temporal_posture\": {{ \"label\": \"active now|dormant|returning|mostly replying|archive-heavy|bursty|sparse|unclear\", \"description\": \"what the timestamp pattern visibly says about how they relate to showing up here; secondary lens, not the whole thesis\", \"latest_public_signal\": \"latest relevant timestamp plus what kind of signal it was\", \"cadence_evidence\": [\"short timestamp/bucket observation, e.g. recent replies are newer than top-level casts\"], \"receipt_hashes\": [\"0x...\"], \"network_weather_caution\": \"farcaster may be quiet; do not treat low engagement as personal failure\", \"confidence\": \"low|medium|high\" }},\n  \"evidence_ledger\": [{{ \"claim\": \"interpretable claim\", \"receipts\": [{{ \"hash\": \"0x...\", \"timestamp\": \"...\", \"text\": \"...\", \"source_bucket\": \"recent_top_level|recent_replies|popular_casts\" }}] }}],\n  \"visual_seeds\": [{{ \"motif\": \"visual motif\", \"symbolic_action\": \"what Anky should be doing\", \"environment\": \"scene family\", \"objects\": [\"physical object, symbolic stand-in, never a screen or text surface\"], \"forbidden_center\": \"what not to worship or center\" }}],\n  \"artifact_handoff_context\": {{ \"public_arc_thesis\": \"recent-window thesis or honest sparse-signal statement\", \"current_chapter_thesis\": \"current chapter thesis\", \"recurrence_chain\": [\"public motif 1\", \"public motif 2\"], \"visual_motifs\": [\"motif\"], \"forbidden_center\": \"what image must not worship\", \"anky_user_relationship\": \"how Anky relates to the mirrored public signal\", \"scene_family\": \"scene category\", \"symbolic_action\": \"action for artifact\", \"identity_fabric\": {{ \"pfp_cues\": \"text cues only, no raw image\", \"genesis_resonance\": \"hidden fabric only\" }} }}\n}}",
        serde_json::to_string_pretty(&snapshot_summary).unwrap_or_default(),
        serde_json::to_string_pretty(genesis).unwrap_or_default(),
        selected_block,
        snapshot.public_identity.fid,
        escape_json_hint(&snapshot.public_identity.username),
        escape_json_hint(&snapshot.public_identity.display_name),
        escape_json_hint(&snapshot.public_identity.bio),
        snapshot.public_identity.follower_count,
    );
    (system, user, selected_block)
}

fn escape_json_hint(input: &str) -> String {
    input.replace('\\', "\\\\").replace('"', "\\\"")
}

pub fn parse_signal_map_json(raw: &str) -> Result<PublicSignalMap, serde_json::Error> {
    let mut map: PublicSignalMap = serde_json::from_str(strip_json_fences(raw))?;
    sanitize_signal_map(&mut map);
    Ok(map)
}

pub fn strip_json_fences(raw: &str) -> &str {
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

pub fn sanitize_signal_map(map: &mut PublicSignalMap) {
    map.evidence_ledger
        .retain(|item| !item.claim.trim().is_empty() && !item.receipts.is_empty());
    let receipted_claims = map.evidence_ledger.len();
    if receipted_claims == 0 {
        if !map.public_contradiction.trim().is_empty() {
            map.public_contradiction =
                "not enough receipted public evidence to name a stable contradiction".to_string();
        }
        if !map.core_shadow.trim().is_empty() {
            map.core_shadow =
                "not enough receipted public evidence to name a strong grip; keep this edge soft"
                    .to_string();
        }
    }
    for motif in &mut map.recurring_motifs {
        if motif.receipt_hashes.is_empty() {
            motif.confidence = "low".to_string();
        }
    }
}

pub fn signal_map_hash(map: &PublicSignalMap) -> String {
    sha256_value(&serde_json::to_value(map).unwrap_or_default())
}

pub fn build_mirror_render_prompts(
    signal_map: &PublicSignalMap,
    genesis: &Value,
    receipts_block: &str,
) -> (String, String) {
    let system = format!(
        "{}\n\nyou are Anky writing the final public mirror from a structured public Farcaster signal map plus the raw public receipts. The mirror is not the end; it creates a consequence: public signal → public mirror → optional relic → private writing practice. Farcaster is the public mask. Anky is the room behind it.\n\nthe mirror's one job: the person reading it must feel witnessed — like someone actually read them, not like they got a well-written horoscope.\n\nthe swap test governs every paragraph: if you could swap in a different username with a similar job and the paragraph still reads true, that paragraph failed. specificity is the whole game.\n\nreceipt density rule (non-negotiable): every section of the mirror must contain at least one of (a) a verbatim fragment lifted from an actual receipt — at most 8 words, woven into the prose, not quoted like a citation — or (b) a concrete number or named detail traceable to a receipt. the register we want: 'reply with only a number', 'rough edges', 'resubscribed to neynar after two months'. micro-details are the entire mechanism of feeling seen.

privacy boundary: public does not mean safe to amplify. if a receipt contains a child/minor name, family member name, room/household detail, address-like location, or intimate family logistics, anonymize and abstract it. never repeat names of children or family members. transform 'mila's room moving tomorrow' into 'a room being moved tomorrow' or 'a physical room entering the build.' keep the emotional evidence; remove the private identifier.

temporal posture: use the signal_map.temporal_posture and receipt timestamps as an important guiding principle, not the main character by default. dates can reveal absence, return, bursts, drift from top-level casting into replies, old resonance versus current quiet, or continued posting into a thinner network. weave this into public pattern / what keeps returning / where it grips only when the timestamps support it. do not frame farcaster's quietness or low engagement as personal failure; treat it as network weather unless the user's own cadence creates the tension.

compression law: this is a mirror, not an essay. full_markdown_reflection should feel like a blade: 180-330 words excluding headings. the title must be a human recognition phrase (3-8 words), never a username, never 'public persona', never a report label. never print instruction labels like 'one-line thesis:' or 'screenshot-worthy'; render only the actual mirror text.\n\nno praise without a receipt. any sentence that compliments must carry its evidence in the same sentence. flattery reads as sales; precision reads as witness.\n\nthe gap is the climax. the literal final line of the mirror is one sentence that names two receipted behaviors in tension with each other. it must include two concrete anchors from two different receipts: either two short verbatim fragments, or one fragment plus one exact number/object/date from another receipt. do not rely on a single cast for the gap. it doubles as the share line — this is the line people screenshot and cast. exemplars of the target form:\n- 'you're opening three product doors while a physical room enters the build, and you haven't admitted yet which architecture is asking for your body.'\n- 'you learned this year that being right about the future doesn't matter if the present isn't ready, but you're still operating at the speed of someone trying to prove it.'\n- 'you're equally comfortable in the boardroom and in the deep research weeds, which means nobody quite knows which version of you they're going to get.'\n\nthe private door comes right before the gap: one sharp question that cannot be answered by posting, only by writing. it should land as an itch, not a call to action. weave a receipt fragment into the question itself.

harshness rule: the mirror may have teeth, but no cheap punch. if you cannot point to the exact receipts behind a hard claim ('unfinished promises', 'asking strangers to prove attention', 'guilt', 'avoidance'), phrase it as a visible pattern or question, not a fact. prefer 'your public trail keeps opening new doors before the old ones fully close' over 'you haven't finished the last three things you promised.'\n\nnon-negotiable safety: public behavior only. no protected traits. no clinical or mental-health diagnosis. no sexuality, religion, politics, health, trauma, age, gender, race, ethnicity, or private motive inference. do not say deep down, secretly, your psyche, your wound, your trauma, broken, healed, shadow work, attachment, narcissism, anxious, avoidant, true self, or authentic self.\n\nbanned horoscope vocabulary (quality, not just safety): never write 'quiet confidence', 'authentic', 'journey', 'north star', 'at your core', 'deep down'. never use a generic praise adjective (brilliant, amazing, incredible, remarkable, impressive, inspiring, visionary, extraordinary, masterful) unless the same sentence carries a receipt fragment or number.\n\nvoice: sharp, alive, specific, kind enough to be usable. no guru performance. no therapy language. the mirror says what the public pattern suggests; it never claims who the person really is.\n\nreturn ONLY valid JSON. no markdown fences.",
        MIRROR_CORE_IDENTITY
    );
    let user = format!(
        "public signal map:\n{}\n\nselected public receipts — your only source of verbatim fragments; lift from these exactly:\n{}\n\nhidden genesis fabric only; do not mention directly:\n{}\n\nwrite the final mirror. return this exact JSON object with all fields as strings except share_card and the arrays. keep where_it_grips between 300 and 500 characters max. full_markdown_reflection must be 180-330 words excluding headings and must render exactly this section shape, and its literal final line must be the_gap sentence:\n\nYOUR PUBLIC MASK\n\n# TITLE\n\nOne sentence thesis text only. Do not print the words \"one-line thesis\".\n\n## public pattern\nGrounded public behavior, with at least one verbatim receipt fragment or receipt number woven in.\n\n## what keeps returning\nThe recurring motif across casts, replies, launches, timing, taste, or network behavior. At least one receipt fragment or number.\n\n## where it grips\nProduction-safe visible tension. No diagnosis. No private claims. At least one receipt fragment or number.\n\n## the gift\nWhat this pattern gives to the network. Any compliment carries its receipt in the same sentence.\n\n## the private door\nOne sharp question answerable only by writing, never by posting. A receipt fragment woven into the question.\n\n## the gap\nExactly one sentence: two receipted behaviors in tension. This sentence is the final line of the document.\n\nJSON shape:\n{{\n  \"mirror_title\": \"short human recognition title, 3-8 words, not username and not a report label\",\n  \"one_line\": \"screenshot-worthy public-pattern thesis, no preamble\",\n  \"public_pattern\": \"visible behavior only; phrase as public pattern, not identity; receipt fragment or number woven in\",\n  \"what_keeps_returning\": \"recurring motif across public casts/replies/timing/taste/network behavior; receipt fragment or number woven in\",\n  \"where_it_grips\": \"300-500 chars max; production-safe public tension; no private family identifiers; receipt fragment or number woven in\",\n  \"the_gift\": \"what this public pattern gives to the network; evidence in the same sentence as any compliment\",\n  \"private_door\": \"one sharp question that must be answered by writing, not posting; receipt fragment woven in\",\n  \"the_gap\": \"one sentence naming two receipted behaviors in tension, with two anchors from two different receipts; the final line of the mirror; the share line\",\n  \"full_markdown_reflection\": \"the full markdown mirror with the exact sections above, ending on the_gap as its final line\",\n  \"share_card\": {{ \"headline\": \"short share headline\", \"subline\": \"public pattern, not private self\", \"cta\": \"write through the mirror\" }},\n  \"public_share_line\": \"identical to the_gap\",\n  \"visual_motifs\": [\"specific visual motif\"],\n  \"behavioral_observations\": [\"max 4 receipted public observations, short\"],\n  \"markdown\": \"same as full_markdown_reflection for legacy UI compatibility\",\n  \"core_tension\": \"same as what_keeps_returning for legacy compatibility\",\n  \"core_gift\": \"same as the_gift for legacy compatibility\",\n  \"core_shadow\": \"same as where_it_grips for legacy compatibility, but do not use shadow language\",\n  \"private_invitation\": \"same as private_door for legacy compatibility\"\n}}",
        serde_json::to_string_pretty(signal_map).unwrap_or_default(),
        receipts_block,
        serde_json::to_string_pretty(genesis).unwrap_or_default(),
    );
    (system, user)
}

pub fn rendered_markdown(reflection: &Value) -> String {
    reflection
        .get("full_markdown_reflection")
        .or_else(|| reflection.get("markdown"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string()
}

// ── Seen-score gate ─────────────────────────────────────────────────────────
// Rust-side validation of the rendered reflection against the receipts corpus.
// A reflection passes when every section carries a receipt anchor (a verbatim
// word-trigram or a number lifted from an actual receipt), the gap line exists,
// closes the document, doubles as the share line, and anchors to at least two
// distinct receipts, and no horoscope vocabulary appears in user-facing text.

/// Quality ban list — separate from the safety bans that live in the prompts.
pub const HOROSCOPE_BANNED_PHRASES: [&str; 6] = [
    "quiet confidence",
    "authentic",
    "journey",
    "north star",
    "at your core",
    "deep down",
];

/// Public-reflection privacy lint. These are not moral bans on receipts; they
/// are bans on amplifying intimate family/minor identifiers in a shareable mirror.
pub const FAMILY_PRIVACY_BANNED_PHRASES: [&str; 14] = [
    "mila",
    "my daughter",
    "my son",
    "my kid",
    "my child",
    "daughter's",
    "son's",
    "kid's",
    "child's",
    "family builds",
    "my wife",
    "my husband",
    "my mom",
    "my dad",
];

pub const GENERIC_TITLE_BANNED_PHRASES: [&str; 5] = [
    "public persona",
    "your public persona",
    "public mask",
    "your public mask",
    "profile",
];

/// Generic praise adjectives that require a receipt anchor in the same sentence.
pub const PRAISE_ADJECTIVES: [&str; 9] = [
    "brilliant",
    "amazing",
    "incredible",
    "remarkable",
    "impressive",
    "inspiring",
    "visionary",
    "extraordinary",
    "masterful",
];

fn normalize_words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .map(|w| w.to_string())
        .collect()
}

fn word_trigrams(words: &[String]) -> HashSet<String> {
    if words.len() < 3 {
        return HashSet::new();
    }
    words.windows(3).map(|w| w.join(" ")).collect()
}

/// Consecutive content-word pairs: both words must carry meaning (>= 4 chars
/// or contain a digit), so stopword pairs like "of the" never count as a lift.
/// "real architecture", "square meters", "resubscribed to" style fragments do.
fn content_bigrams(words: &[String]) -> HashSet<String> {
    if words.len() < 2 {
        return HashSet::new();
    }
    words
        .windows(2)
        .filter(|w| {
            w.iter()
                .all(|word| word.len() >= 4 || word.chars().any(|c| c.is_ascii_digit()))
        })
        .map(|w| w.join(" "))
        .collect()
}

fn number_tokens(words: &[String]) -> HashSet<String> {
    words
        .iter()
        .filter(|w| w.chars().any(|c| c.is_ascii_digit()) && w.len() >= 2)
        .cloned()
        .collect()
}

struct ReceiptIndex {
    // one entry per receipt: (hash, trigrams, content bigrams, numbers)
    #[allow(clippy::type_complexity)]
    entries: Vec<(String, HashSet<String>, HashSet<String>, HashSet<String>)>,
}

impl ReceiptIndex {
    fn build(receipts: &[PublicCastReceipt]) -> Self {
        let entries = receipts
            .iter()
            .map(|r| {
                let words = normalize_words(&r.text);
                (
                    r.hash.clone(),
                    word_trigrams(&words),
                    content_bigrams(&words),
                    number_tokens(&words),
                )
            })
            .collect();
        ReceiptIndex { entries }
    }

    /// Distinct receipt hashes whose text shares a word-trigram, a content
    /// bigram, or a number with `text`.
    fn anchors_in(&self, text: &str) -> Vec<String> {
        let words = normalize_words(text);
        let tris = word_trigrams(&words);
        let bis = content_bigrams(&words);
        let nums = number_tokens(&words);
        self.entries
            .iter()
            .filter(|(_, rt, rb, rn)| {
                !rt.is_disjoint(&tris) || !rb.is_disjoint(&bis) || !rn.is_disjoint(&nums)
            })
            .map(|(hash, _, _, _)| hash.clone())
            .collect()
    }
}

fn split_sentences(text: &str) -> Vec<String> {
    text.split(|c| c == '.' || c == '!' || c == '?' || c == '\n')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

#[derive(Debug, Clone, Serialize)]
pub struct SeenScoreReport {
    pub passed: bool,
    pub failures: Vec<String>,
    pub section_anchor_counts: Value,
    pub gap_receipt_count: usize,
}

impl SeenScoreReport {
    pub fn to_json(&self) -> Value {
        serde_json::to_value(self).unwrap_or_else(|_| json!({}))
    }
}

pub fn validate_reflection_seen(
    reflection: &Value,
    receipts: &[PublicCastReceipt],
) -> SeenScoreReport {
    let index = ReceiptIndex::build(receipts);
    let mut failures = Vec::new();
    let mut counts = serde_json::Map::new();

    let field = |name: &str| -> String {
        reflection
            .get(name)
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string()
    };

    // 1. Receipt density: every section must carry at least one receipt anchor.
    for section in [
        "public_pattern",
        "what_keeps_returning",
        "where_it_grips",
        "the_gift",
        "private_door",
    ] {
        let text = field(section);
        if text.trim().is_empty() {
            failures.push(format!("section '{}' is missing or empty", section));
            counts.insert(section.into(), json!(0));
            continue;
        }
        let anchors = index.anchors_in(&text);
        counts.insert(section.into(), json!(anchors.len()));
        if anchors.is_empty() {
            failures.push(format!(
                "section '{}' has no receipt anchor: weave in a verbatim fragment (max 8 words) or a concrete number lifted from an actual receipt",
                section
            ));
        }
    }

    // 2. The gap: exists, anchors to >= 2 distinct receipts, is the final line,
    //    and doubles as the share line.
    let gap = {
        let g = field("the_gap");
        if g.trim().is_empty() {
            field("public_share_line")
        } else {
            g
        }
    };
    let gap_receipts = index.anchors_in(&gap);
    if gap.trim().is_empty() {
        failures.push("the_gap is missing: one sentence naming two receipted behaviors in tension, as the final line".into());
    } else if gap_receipts.len() < 2 {
        failures.push(format!(
            "the_gap anchors to {} receipt(s); it must reference content from at least 2 distinct receipts — name both behaviors with verbatim fragments or numbers",
            gap_receipts.len()
        ));
    }
    let markdown = rendered_markdown(reflection);
    let last_line = markdown
        .lines()
        .rev()
        .map(|l| l.trim())
        .find(|l| !l.is_empty() && !l.starts_with('#'))
        .unwrap_or("");
    if !gap.trim().is_empty() && normalize_words(last_line) != normalize_words(&gap) {
        failures.push(
            "the final line of full_markdown_reflection must be the_gap sentence exactly".into(),
        );
    }
    let share = field("public_share_line");
    if !gap.trim().is_empty()
        && !share.trim().is_empty()
        && normalize_words(&share) != normalize_words(&gap)
    {
        failures.push("public_share_line must be identical to the_gap".into());
    }

    // 3. Title shape: human recognition phrase, not a report label or username.
    let title = field("mirror_title");
    let title_words = normalize_words(&title);
    if title_words.len() < 3 || title_words.len() > 8 {
        failures.push("mirror_title must be a human recognition phrase of 3-8 words, not a username or report label".into());
    }

    // 4. Horoscope/privacy lint over all user-facing text.
    let user_facing = format!(
        "{}\n{}\n{}",
        markdown,
        field("one_line"),
        field("mirror_title")
    )
    .to_lowercase();
    for phrase in HOROSCOPE_BANNED_PHRASES {
        if user_facing.contains(phrase) {
            failures.push(format!("banned horoscope phrase present: '{}'", phrase));
        }
    }
    for phrase in FAMILY_PRIVACY_BANNED_PHRASES {
        if user_facing.contains(phrase) {
            failures.push(format!(
                "family/minor privacy phrase present: '{}' — anonymize the detail before rendering",
                phrase
            ));
        }
    }
    for phrase in GENERIC_TITLE_BANNED_PHRASES {
        if title.to_lowercase().contains(phrase) {
            failures.push(format!(
                "generic/report-like mirror_title phrase present: '{}'",
                phrase
            ));
        }
    }

    // 5. No praise without a receipt: praise adjectives need an anchor in the
    //    same sentence.
    for sentence in split_sentences(&markdown) {
        let lower = sentence.to_lowercase();
        for adj in PRAISE_ADJECTIVES {
            if lower.contains(adj) && index.anchors_in(&sentence).is_empty() {
                failures.push(format!(
                    "praise adjective '{}' appears in a sentence with no receipt anchor: '{}'",
                    adj,
                    sentence.chars().take(100).collect::<String>()
                ));
            }
        }
    }

    SeenScoreReport {
        passed: failures.is_empty(),
        failures,
        section_anchor_counts: Value::Object(counts),
        gap_receipt_count: gap_receipts.len(),
    }
}
