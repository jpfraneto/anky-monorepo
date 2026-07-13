# MIRROR ASSETS — ADDENDUM v1
## Supersedes §3.2 and amends §6 of MIRROR_DESIGN_SPEC.md
## Processed assets in /assets — use these files, NOT the raw ChatGPT exports.

## 0. What was wrong with the raw exports

All "transparent" exports were RGB with a PAINTED fake checkerboard — no alpha
channel. Real alpha has been extracted (neutral-bright keying with a soft ramp)
for frame, seal, and envelope. The three full-bleed paintings (doorway,
underdrawing, og) needed no processing. grain_tile.png was generated
procedurally (seamless, seed 888) — apply at 3-4% opacity via CSS.

## 1. FRAME — measured geometry (frame_ornate.png, 1122×1402)

The frame is hand-wobbly and its outer silhouette bows — it CANNOT be 9-sliced.
`border-image` from the spec is dead; replaced with fixed-aspect overlay:
artifact positioned under the frame PNG, frame composited on top. Since the
frame's aspect is locked everywhere (§3.3), uniform scaling is all we need.

Measured opening (interior transparent region, pixel-exact):
- bbox: x 144–1014, y 106–1261 → 871 × 1156 px
- opening aspect: 0.7535 (slightly narrower than 4:5 — object-fit: cover
  crops ~3% from artifact left/right; acceptable, artifacts have no edge text)
- insets are ASYMMETRIC (handmade wobble — this is a feature):

| side | inset |
|---|---|
| left | 12.83% |
| right | 9.54% |
| top | 7.56% |
| bottom | 9.99% |

Artifact rect must EXPAND ~1.1% beyond the opening bbox on all sides so the
frame's inner lip overlaps it (no ground-color gaps at the wobbles).

### Integration (replaces §3.2)

```css
.ceremonial-frame {
  position: relative;
  aspect-ratio: 1122 / 1402;   /* the frame asset's own aspect ≈ 4:5 */
  width: min(340px, calc(100vw - 84px));
}
.ceremonial-frame > .artifact {
  position: absolute;
  /* opening insets minus 1.1% overlap allowance */
  left: 11.7%; right: 8.4%; top: 6.5%; bottom: 8.9%;
  object-fit: cover;
  background: var(--ground-0);   /* matte shows during load */
}
.ceremonial-frame > .frame-img {
  position: absolute; inset: 0;
  width: 100%; height: 100%;
  pointer-events: none;          /* frame is always the top layer */
}
```

The reveal sequence (§4.5), sealed-black state, and gallery slides all render
inside `.artifact`. The frame-img never changes.

## 2. Asset verdicts

| Asset | Verdict | Notes |
|---|---|---|
| frame_ornate.png | ✅ ship | Alpha extracted, geometry measured above |
| seal_medallion.png | ✅ ship | Clean on dark ground; use at 48-64px |
| gift_envelope.png | ✅ ship | Its painted violet halo is a bonus — sits on the dark ground as built-in glow; no CSS glow needed on top (gold budget!) |
| doorway_hero.png | ✅ ship | Apply the §4.1 bottom dissolve mask in code. The half-emerged figures in the walls are lazure logic working — keep |
| og_plate.png | ⚠️ ship w/ note | Right third is clean deep blue — good for text. A haloed figure appears in the glow; the frame composite sits over that zone and mostly covers it. If the figure peeks and reads too iconographic, regenerate with "empty luminous doorway, no figures" added |
| underdrawing_texture.png | ❌ regenerate | See below |
| grain_tile.png | ✅ ship | Procedural, seamless, 512px |

## 3. The underdrawing problem

The generated underdrawing is a FINISHED figure study of a specific woman in
profile. As reveal stage 1 it creates an identity mismatch: the user watches
"some woman" dissolve into Anky. The spec said "a painting about to begin,
not a specific figure" — this is a specific figure.

Regeneration prompt:
> "Extremely faint, barely-there gestural sketch marks in sienna and sepia on
> warm aged parchment, loose abstract compositional lines only, no
> recognizable figure, no face, no body, mostly empty luminous paper with
> soft atmospheric wash stains gathering toward the center, the feeling of a
> painting one breath before it begins. 4:5 portrait. Rudolf Steiner lazure
> watercolor quality, many translucent layered veils of pigment, hand-painted.
> No text, no logos."

Interim mitigation if building before regen: use current file at 35% opacity
under a blur(8px) + the veil overlay — it degrades to "a warm presence."
But regenerate. Stage 1 is the first thing every user watches while waiting.

## 4. File manifest (processed, in /assets)

frame_ornate.png      1122×1402  RGBA   the ceremonial vessel
seal_medallion.png    ~1176²     RGBA   cropped to content +4px pad
gift_envelope.png     ~1225×1003 RGBA   cropped to content +4px pad
doorway_hero.png      1122×1402  RGB    landing + invitation
underdrawing_texture  1122×1402  RGB    ⚠️ placeholder until regen
og_plate.png          1672×941   RGB    server-side share compositing
grain_tile.png        512×512    RGBA   procedural, tile at 3-4% opacity

Serve frame/seal/envelope as PNG (alpha required). Doorway/underdrawing/og
should be re-encoded to WebP q80 at build time (~70% smaller, no alpha needed).
