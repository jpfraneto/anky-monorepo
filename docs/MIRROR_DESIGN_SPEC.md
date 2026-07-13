# ANKY MIRROR — DESIGN SPEC v1
## For Claude Code. Extracted from the approved visual direction board (2026-07).

This document is canon for the mirror miniapp frontend. It covers: design tokens,
the lazure veil system (code, not images), the frame geometry lock, the screen
state machine, gesture + motion specs, and the one-time asset manifest with
generation prompts. Anything not specified here inherits from DESIGN.md
(the iOS app canon) in spirit: lazure over flat, exhalation over pop, warmth over neon.

Runs inside the Farcaster miniapp webview. Design width: 424px. Assume mobile,
OLED-dark, one hand, vertical.

---

## 1. DESIGN TOKENS

### 1.1 Color — the veil system

Colors are never applied as flat fills. Every surface = ground + 1-3 translucent
veils + grain. The hexes below are pigments, not backgrounds.

```css
:root {
  /* GROUND — the chamber's depth. Never pure black. */
  --ground-0: #120e1c;        /* deepest indigo-violet off-black */
  --ground-1: #1a1428;        /* raised surfaces, cards */
  --ground-2: #221a33;        /* highest elevation (rare) */

  /* WARM BREATH VEILS — the warmth of inner life. Always translucent. */
  --veil-plum: rgba(110, 58, 85, 0.35);      /* rose-plum */
  --veil-aubergine: rgba(58, 37, 71, 0.45);
  --veil-violet: rgba(76, 52, 110, 0.30);

  /* UNDERLIGHT VEILS — the quiet that reveals. Glow from beneath. */
  --underlight-gold: rgba(201, 164, 92, 0.12);
  --underlight-peach: rgba(232, 185, 138, 0.10);
  --underlight-parchment: rgba(233, 217, 184, 0.08);

  /* TEXT TONES — for long, slow reading */
  --text-bone: #efe6d3;        /* headings, reflection titles */
  --text-parchment: #d9c9a8;   /* reflection body */
  --text-ash: #9c8fa3;         /* utility labels, captions, metadata */

  /* SACRED ACCENT — restrained gold. Budgeted, see 1.4 */
  --gold: #d4af5f;
  --gold-bright: #f0cd7a;      /* eyes-last moments only */
  --gold-dim: rgba(212, 175, 95, 0.4);

  /* PARCHMENT SURFACE — unsealed reflection only */
  --parchment-bg: #e9dcc0;
  --parchment-ink: #3a2e24;    /* sepia ink on parchment */

  /* STATES */
  --error-ember: #b0654a;      /* failed summon: ember, not red alarm */
}
```

### 1.2 Typography

```css
:root {
  --font-reflection: 'Cormorant Garamond', 'Cormorant', serif;
  --font-ui: 'Inter', system-ui, sans-serif;
}
```

| Role | Face | Size | Weight | Line-height | Tracking |
|---|---|---|---|---|---|
| Reflection title | Cormorant Garamond | 28px | 600 | 1.2 | 0 |
| Reflection body | Cormorant Garamond | 19px | 500 | 1.65 | 0.01em |
| Screen headings | Cormorant Garamond | 24px | 600 | 1.25 | 0 |
| The gap line (screenshot line) | Cormorant Garamond italic | 21px | 500 | 1.55 | 0 |
| Buttons / CTAs | Inter | 15px | 500 | 1 | 0.02em |
| Utility labels, captions | Inter | 13px | 400 | 1.4 | 0.02em |
| Metadata (@handles, dates) | Inter | 12px | 400 | 1.4 | 0.03em |

HARD RULE: Cormorant never below 17px, never below weight 500 on dark grounds.
Below that it disappears on OLED. Anything smaller is Inter's job.

Load via Google Fonts, `display=swap`, subset latin. Preload both.

### 1.3 Space, shape, elevation

```css
:root {
  --space-1: 8px;  --space-2: 16px;  --space-3: 24px;
  --space-4: 40px; --space-5: 64px;

  --radius-soft: 16px;      /* cards, buttons */
  --radius-organic: 28px;   /* major containers */
  --radius-full: 999px;     /* seal medallion, pfp satellites */

  /* No drop shadows. Elevation = glow. */
  --glow-gold: 0 0 24px rgba(212, 175, 95, 0.18);
  --glow-warm: 0 0 40px rgba(110, 58, 85, 0.25);
}
```

No hairline borders in cold gray. Borders, where needed, are
`1px solid rgba(212,175,95,0.15)` — a whisper of gold, or nothing.

### 1.4 The gold budget

Gold is sacred and therefore rationed. Per screen, gold may appear on AT MOST:
1. One interactive element (the primary CTA border/text)
2. One symbolic element (seal, sigil, frame glow)
3. Anky's eyes (in artifact imagery — not our job, pipeline handles it)

If a screen has three gold things and you want a fourth, remove one.
Chanel rule: look at the screen, remove one accessory.

### 1.5 Motion tokens

```css
:root {
  /* Everything is an exhalation. Nothing pops, slides, or bounces. */
  --ease-exhale: cubic-bezier(0.22, 1, 0.36, 1);
  --ease-veil: cubic-bezier(0.4, 0, 0.2, 1);

  --dur-micro: 300ms;       /* hover/press feedback */
  --dur-transition: 700ms;  /* screen-to-screen */
  --dur-decode: 1800ms;     /* reflection unsealing */
  --dur-reveal-stage: 1400ms; /* each artifact reveal stage */
  --breath: 6s;             /* ambient veil drift cycle */
}
```

Respect `prefers-reduced-motion`: ambient drift stops, decode/reveal become
simple cross-fades at the same durations.

---

## 2. THE LAZURE VEIL SYSTEM (code, not images)

The living background. This is CSS/canvas, never an exported PNG backdrop —
a static image of a breathing thing is a dead thing, and it would cost
megabytes in a webview where we have a budget of kilobytes.

### 2.1 Structure

Every screen sits on a single `<LazureGround>` component:

```
<div class="lazure-ground">          ground-0 base
  <div class="veil veil-a" />        radial-gradient, veil-aubergine, drifts
  <div class="veil veil-b" />        radial-gradient, veil-plum, counter-drifts
  <div class="veil veil-c" />        radial-gradient, underlight-gold, slowest
  <div class="grain" />              tileable grain texture, 3-4% opacity
  <div class="vignette" />           radial darkening toward edges
  {children}
</div>
```

### 2.2 Veil implementation

Each veil is an oversized (160% × 160%) absolutely-positioned div with a
radial gradient fading to transparent, animated with slow transform drift:

```css
.veil {
  position: absolute; inset: -30%;
  border-radius: 50%;
  filter: blur(60px);
  will-change: transform;
  pointer-events: none;
}
.veil-a {
  background: radial-gradient(closest-side, var(--veil-aubergine), transparent 70%);
  animation: drift-a var(--breath) ease-in-out infinite alternate;
}
.veil-b {
  background: radial-gradient(closest-side, var(--veil-plum), transparent 70%);
  animation: drift-b calc(var(--breath) * 1.4) ease-in-out infinite alternate;
}
.veil-c {
  background: radial-gradient(closest-side, var(--underlight-gold), transparent 65%);
  animation: drift-c calc(var(--breath) * 1.9) ease-in-out infinite alternate;
}
@keyframes drift-a { from { transform: translate(-4%, -2%) scale(1); }
                     to   { transform: translate(3%, 4%) scale(1.06); } }
/* drift-b and drift-c: different vectors, so veils cross like washes */
```

Performance rules for the Farcaster webview:
- transform + opacity only. Never animate `filter` or `background`.
- Max 3 veils per screen. `will-change: transform` on veils only.
- Grain is ONE 512px tileable PNG (see asset manifest), `background-repeat`.
- If FPS drops (test on mid-tier Android), drop veil-c first.

### 2.3 Per-screen veil moods

Same system, different pigment mix — this is how screens feel distinct
without changing materials:

| Screen | veil-a | veil-b | veil-c |
|---|---|---|---|
| Landing | aubergine | plum | gold (through the doorway only) |
| Reading signal | violet | plum (stronger, 0.45) | peach |
| Sealed | aubergine (darker) | violet | none — gold arrives with the unseal |
| Unsealed | aubergine | plum | parchment underlight rises |
| Result | plum | violet | gold, centered behind frame |

---

## 3. FRAME GEOMETRY LOCK

One ceremonial vessel across summoning, result, gallery, and detail.
Same proportions, same trim, same inner matte. One home, many souls.

### 3.1 The invariants

```css
:root {
  --frame-aspect: 4 / 5;             /* portrait, always */
  --frame-border-pct: 6%;            /* frame trim as % of frame width */
  --frame-matte-pct: 2.5%;           /* inner matte gap between trim and image */
  --frame-max-w: 340px;              /* at 424px viewport: 42px gutters */
}
```

### 3.2 Implementation

The frame is ONE component, `<CeremonialFrame>`, rendered from the frame
asset (see manifest, `frame_ornate.png`) as a 9-slice via `border-image`:

```css
.ceremonial-frame {
  aspect-ratio: var(--frame-aspect);
  border-style: solid;
  border-width: calc(var(--frame-max-w) * 0.06);
  border-image: url('/assets/frame_ornate.png') 128 / 1 / 0 stretch;
  padding: 2.5%;                     /* the matte */
  background: var(--ground-0);       /* matte color = chamber depth */
}
.ceremonial-frame > .artifact { width: 100%; height: 100%; object-fit: cover; }
```

### 3.3 Where the frame appears, at what scale

| Context | Width | Notes |
|---|---|---|
| Summoning | 340px, centered | Reveal sequence plays inside it |
| Result (object-first) | 340px, top of screen | Identical position to summoning — the frame does not move between these two states, only its contents resolve. Same trick as the app's ceremony→home lock. |
| Gallery slide | 300px | Full-bleed slide, frame centered |
| Gift claim preview | 220px | Sealed (black) until recipient unseals |
| OG/share image | rendered server-side at 2x | Same proportions, non-negotiable |

The frame NEVER appears empty and waiting on the sealed screen. See 4.3 —
this is a deliberate inversion of the mood board.

---

## 4. SCREEN STATE MACHINE

```
LANDING
  → (get my reflection) → READING_SIGNAL
READING_SIGNAL
  → (reflection ready) → SEALED
  → (fetch failed)     → LANDING + ember notice
SEALED
  → (unseal gesture complete) → UNSEALING (1.8s decode) → UNSEALED
UNSEALED
  → (POST /api/mirror/read fires on decode completion, not on button press)
  → (summon mirror) → SUMMONING
SUMMONING  { generating | failed | ready }
  → (ready)  → RESULT
  → (failed) → UNSEALED + ember notice + retry
RESULT
  → (gift)   → GIFT_FLOW
  → (gallery)→ GALLERY
  → (mint / share / download) → in-place actions
  → (scroll to bottom) → INVITATION (inline, not a separate route)
GIFT_CLAIM (recipient entry point, from claim URL)
  → behaves as SEALED → UNSEALED → SUMMONING for the recipient.
    A gifted mirror still must be read before its artifact can be summoned.
```

State persists across reload: if a user closes mid-SUMMONING, they return to
SUMMONING with a status poll, not to LANDING. reflection_id + corpus_hash live
in the URL or local state so the ritual is resumable.

### 4.1 LANDING — a doorway, not a dashboard

- LazureGround (landing mood) + `doorway_hero.png` asset as the upper 60%,
  bottom edge dissolved into the ground with a mask-image gradient (no hard
  seam between asset and living background).
- Copy: heading "Before every signal, a mirror." (Cormorant 24). No subheading.
- CTA: "Get my reflection" — gold-bordered pill, ground fill, Inter 15.
- Test mode: small ash-toned "enter a fid" text link under CTA, dev builds only.
- fid comes from the Farcaster miniapp SDK context; no auth screen exists.

### 4.2 READING_SIGNAL — ritualized waiting

- Veils shift to reading mood (stronger plum, faster drift: --breath * 0.7).
- Center: the spiral sigil (`seal_medallion.png` at 64px, or inline SVG spiral)
  slowly rotating, one full turn per breath cycle.
- Status line (Inter 13, ash) cycles every ~4s through honest states:
  "reading your public signal…" → "listening to what returns…" →
  "finding the pattern…"
  These map loosely to real pipeline stages if the API streams status;
  otherwise they're timed. Never a spinner. Never a percentage.
- Haptics: if `sdk.haptics` is available, a soft tick at each status change.
  Feature-detect; degrade silently.
- Minimum dwell: 3s even if the API is instant. The wait is part of the ritual.

### 4.3 SEALED — text-forward inversion (deliberate change from mood board)

The mood board put an empty frame at the top, dominant, with the sealed text
compressed below. That re-establishes image-first hierarchy in the exact state
built to invert it. We flip it:

- NO frame on this screen. The frame does not exist yet.
- The sealed reflection IS the object: a full-width parchment-dark panel
  (ground-1, radius-organic) containing the reflection text rendered but
  obscured — see 5.2 for the encoding treatment.
- Above it, small: the seal medallion (gold, 48px) and one line, Cormorant:
  "Your reflection is sealed."
- Below it, ash Inter: "It waits for your readiness."
- Bottom: upward chevron + "Swipe up to unseal" (Inter 13, gold-dim).
- The frame is EARNED by reading. It materializes for the first time on the
  UNSEALED screen (small, below the text, containing darkness) as the summon
  affordance. Frame-appears-because-you-read is a stronger beat than
  frame-waiting-hungrily.

### 4.4 UNSEALED — clarity after the veil lifts

- The decoded reflection on the parchment surface: --parchment-bg panel,
  --parchment-ink text. This is the ONE light surface in the entire app —
  the reflection is literally the light in the chamber.
- Structure rendered with hierarchy: title (28 Cormorant 600), thesis line,
  sections with generous space-3 gaps, the gap line last, italic, slightly
  larger, with a hairline gold rule above it. The gap line is the screenshot
  line; give it 24px breathing room on all sides so a screenshot crops clean.
- After the reader scrolls to the gap line (IntersectionObserver), the
  ceremonial frame fades in below (dur-transition), 220px, containing
  darkness, with "Summon Mirror" gold CTA beneath it.
- POST /api/mirror/read fires when decode completes (4.3→4.4 transition),
  carrying reflection_id + corpus_hash. The summon button is enabled only
  after the read record returns 200.

### 4.5 SUMMONING — the artifact reveals

- The 220px frame from UNSEALED transitions (dur-transition, ease-exhale) to
  its locked 340px top position. Reflection text compresses below.
- Inside the frame, the four-stage reveal plays as the backend generates:
  1. underdrawing — sepia sketch texture (underdrawing_texture.png) breathing
  2. color washes — veil-plum + veil-violet washes crossing over it
  3. detail emerges — when the image URL arrives, it fades in UNDER a
     blur(24px) that resolves to blur(0) over dur-reveal-stage
  4. eyes last — final 400ms: a gold-bright glow pulse at eye-line height
     (CSS radial overlay), one haptic impact if available
  Stages 1-2 loop while status=generating. Stage 3 begins on status=ready.
- Failed: washes settle into stillness, ember-toned line "The summoning
  faltered. The mirror remains." + retry CTA. Never a red toast.

### 4.6 RESULT — object-first, sacred object page

- Locked frame at top (340px, identical position to summoning end state).
- Below: title (Cormorant 28, bone), the reflection full text (collapsible
  after ~6 lines with "read again" in gold-dim).
- Action row: Mint / Share / Gift / Download — four Inter labels with small
  line-icons, ash by default, gold on the primary (Mint). Icons hand-drawn
  weight, not Feather defaults.
- Below actions, the INVITATION section (4.8) inline.

### 4.7 GIFT_FLOW — a wrapped object, not a referral link

- Search field (Inter, ground-1 panel) → Farcaster user results with pfp +
  handle.
- On select: the envelope asset (`gift_envelope.png`) renders center with the
  recipient's pfp as a small satellite above its seal.
- Copy: "A mirror, wrapped with care. They'll get a link to claim it."
- CTA "Send Gift" → claim URL created → success state shows the sealed
  envelope with a soft gold glow + "copy link" + "cast it".
- The recipient's claim flow enforces read-before-summon identically.

### 4.8 GALLERY — walking past paintings (deliberate change from mood board)

The mood board fell into cards-in-a-grid — the one forbidden pattern. Replace:

- Vertical full-bleed slideshow, one mirror per viewport, CSS scroll-snap
  (`scroll-snap-type: y mandatory`).
- Each slide: LazureGround tinted toward that artifact's dominant hue
  (extract with a tiny canvas sample of the image, apply to veil-a), the
  ceremonial frame at 300px center, title + gap-line excerpt below in
  Cormorant, owner pfp as a 36px satellite floating at the frame's top-right
  corner with a slow orbital drift (±4px, breath cycle).
- Tap → detail view (RESULT layout, read-only, with "get your own mirror" CTA).
- Entry point from RESULT: "Mirrors in the wild" text link, not a nav bar.
  There is no nav bar anywhere in this app.

### 4.9 INVITATION — into writing, into depth

- Inline at the bottom of RESULT, after a space-5 gap and a slow fade-in.
- The doorway motif returns (reuse doorway_hero.png, cropped tighter, masked).
- Copy: "Writing is how you meet what the mirror showed." then, Inter ash:
  "Eight minutes. Just you and the page."
- CTA: "Open Anky (iOS)" — the only screen where the CTA fill is gold-dim
  rather than outlined. Below it, ash text link: "maybe later". No modal,
  no interstitial, no persistence-nagging. Ask once, beautifully.

---

## 5. GESTURE + DECODE SPECS

### 5.1 The unseal gesture

Upward swipe on the sealed panel. Not a button.

- Touch tracking: panel responds live to drag. Progress p = clamp(dragY / 220px, 0, 1).
- During drag: the obscuring veil's opacity eases 1 → 0.35 with p; a warm
  underlight (underlight-peach) rises from the bottom edge proportional to p.
  The text is almost legible at p=0.9 — tantalizing, not withholding.
- Release below p=0.55: veil settles back (dur-micro, ease-veil). A soft
  haptic "not yet."
- Release at/above p=0.55: commit → UNSEALING. One medium haptic impact.
- Also accessible: after 2 failed attempts or if touch events unavailable,
  a quiet "unseal" text button appears (accessibility is not un-sacred).

### 5.2 Reflection encoding (sealed text treatment)

The sealed text must feel like a real thing under veils, not lorem ipsum:

- Render the ACTUAL reflection text, then obscure with three layers:
  1. `filter: blur(6px)` on the text block
  2. a scramble pass: 40% of glyphs swapped for visually-similar glyphs
     (client-side, deterministic from corpus_hash so it's stable) —
     prevents blur-removal screenshots from leaking the text early
  3. an animated veil overlay (veil-aubergine gradient, drifting)
- Decode (1.8s, on commit): scramble resolves first (glyphs settle over 0.9s,
  staggered by line), then blur 6px → 0 (0.9s, ease-exhale), veil lifts
  upward and out. Text tones shift ash → parchment as it clarifies.
- prefers-reduced-motion: single 1.8s cross-fade from obscured to clear.

### 5.3 Haptic map (feature-detected, silent degradation)

| Moment | Pattern |
|---|---|
| Reading-signal status change | soft tick |
| Unseal drag crossing p=0.55 | light impact |
| Decode completion | medium impact |
| Eyes-last reveal pulse | medium impact |
| Gift sent | soft double tick |

---

## 6. ASSET MANIFEST — one-time generated assets

Generate once with gpt-image-2, curate by hand, ship forever. Every prompt
inherits these suffix constraints — append to all of them:

> Rudolf Steiner lazure watercolor quality, many translucent layered veils of
> pigment, hand-painted, luminous depth, aged and warm. No text, no logos, no
> letters, no watermark, no UI elements.

| # | File | Size / format | Purpose |
|---|---|---|---|
| 1 | frame_ornate.png | 2048×2560, PNG alpha | 9-slice ceremonial frame |
| 2 | seal_medallion.png | 512×512, PNG alpha | seal, loading sigil, gift wax |
| 3 | gift_envelope.png | 1536×1024, PNG alpha | gift flow centerpiece |
| 4 | doorway_hero.png | 1024×1536, PNG | landing + invitation motif |
| 5 | grain_tile.png | 512×512, PNG, seamless | global grain overlay |
| 6 | underdrawing_texture.png | 1024×1280, PNG | reveal stage 1 |
| 7 | og_plate.png | 2400×1260, PNG | server-side share image base |

### Prompts

**1. frame_ornate.png**
"Ornate ceremonial picture frame, empty, front-facing, perfectly rectangular
opening, 4:5 portrait proportions. Aged gilded wood with worn gold leaf over
deep aubergine underpainting, delicate spiral motifs carved into the four
corners, slight asymmetric handmade irregularity. Isolated on transparent
background." + suffix. Post-process: verify the opening is clean for 9-slice;
mark slice insets (~128px at 2048 width).

**2. seal_medallion.png**
"A round wax seal medallion in deep gold, embossed with a single elegant
spiral sigil, soft raised relief, candlelit warmth, slight wax texture at the
edges. Isolated on transparent background, centered." + suffix.

**3. gift_envelope.png**
"A parchment envelope tied with a deep violet silk ribbon, closed with a small
golden wax seal bearing a spiral sigil, resting at a gentle angle, warm
candlelight from the upper left, deep indigo-violet darkness around it.
Isolated on transparent background." + suffix.

**4. doorway_hero.png**
"A small child-sized silhouette with softly spiraling hair, seen from behind,
standing before a tall arched stone doorway. Warm golden light pours through
the arch into a chamber of deep indigo and violet washes. The figure is pure
silhouette, no facial features, no skin visible. Vertical composition, figure
in lower third." + suffix.
NOTE: silhouette only — Anky's morphology (blue skin, purple spiral hair,
golden eyes) must never be approximated by a one-off asset generation. The
silhouette dodges drift entirely. Rendered Anky appears ONLY via the artifact
pipeline with the sprite reference.

**5. grain_tile.png**
Not generated — build procedurally (ImageMagick or canvas: monochrome
gaussian noise, 512px, seamless offset check, exported at ~4% intended
opacity). Generated "paper texture" images tile badly.

**6. underdrawing_texture.png**
"Loose sepia underdrawing sketch on warm aged parchment, faint gestural
charcoal-and-sienna lines suggesting an unfinished figure study, mostly empty
warm paper, atmospheric wash stains at the edges. 4:5 portrait." + suffix.
Must read as "a painting about to begin," not as a specific figure.

**7. og_plate.png**
"Wide horizontal chamber of deep indigo-violet lazure washes with a warm
golden glow concentrated left-of-center, empty space on the right third,
atmospheric layered translucent pigment, quiet and vast." + suffix.
Server composites: ceremonial frame + artifact at left glow, title + gap line
set in Cormorant on the right third. 1200×630 output at 2x.

### What is explicitly NOT an asset
- All backgrounds/atmospheres (LazureGround, §2)
- The decode/reveal effects (§5)
- Action icons (inline SVG, 1.5px hand-drawn-weight strokes, ash/gold)
- The loading spiral (prefer inline SVG animated via stroke-dashoffset;
  medallion PNG is the fallback)

---

## 7. BUILD ORDER (suggested)

1. LazureGround + tokens + fonts — the materials
2. CeremonialFrame with a placeholder 9-slice — the vessel
3. SEALED → UNSEALED with the real decode — the heart. Build this best.
4. State machine + API wiring (read → summon → poll)
5. SUMMONING reveal sequence
6. RESULT + INVITATION
7. Generate assets (§6), swap placeholders
8. GIFT + GALLERY
9. OG pipeline + haptics + reduced-motion pass

If the sealed screen feels sacred with placeholder assets, everything else
follows. If it doesn't, no frame PNG will save it.
