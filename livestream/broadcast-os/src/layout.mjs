export const STAGE = Object.freeze({
  width: 1920,
  height: 1080,
});

export const SLOTS = Object.freeze({
  clockChile: { x: 42, y: 50, w: 360, h: 42 },
  clockNY: { x: 1518, y: 50, w: 360, h: 42 },

  mainArt: { x: 52, y: 138, w: 1010, h: 460 },
  guestFeed: { x: 1292, y: 346, w: 540, h: 405 },

  showTitle: { x: 36, y: 632, w: 500, h: 268 },
  quotePanel: { x: 550, y: 632, w: 1328, h: 268 },

  ctaBar: { x: 20, y: 916, w: 1880, h: 56 },
  memesTicker: { x: 0, y: 992, w: 1920, h: 88 },

  introLogo: { x: 360, y: 230, w: 1200, h: 620 },
  featureArt: { x: 180, y: 128, w: 1180, h: 720 },
  featureCaption: { x: 180, y: 858, w: 1180, h: 96 },
  interviewGuest: { x: 1050, y: 126, w: 780, h: 585 },
  interviewQuote: { x: 70, y: 650, w: 1780, h: 250 },
});

export const SCENES = Object.freeze(['intro', 'live', 'feature', 'interview']);

export function normalizeScene(value) {
  return SCENES.includes(value) ? value : 'live';
}
