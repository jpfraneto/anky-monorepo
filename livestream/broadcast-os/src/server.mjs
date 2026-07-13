import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { WebSocketServer } from 'ws';
import { STAGE, SLOTS, normalizeScene } from './layout.mjs';
import {
  DEFAULT_SHOW_ID,
  applyShowEvent,
  centerArtEvent,
  guestEvent,
  initialShowState,
  makeFullStateEvent,
  quoteEvent,
  tickerEvent,
  validateShowEvent,
} from './show-state.mjs';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(__dirname, '..');
const PORT = Number(process.env.POIESIS_LIVE_PORT || 3021);
const RENDERER_SECRET = process.env.RENDERER_SECRET || 'dev-renderer-secret';
const EVENT_LOG = path.resolve(root, 'data/show-events.jsonl');
const LAYOUT_OVERRIDE_FILE = path.resolve(root, 'data/layout-overrides.json');
const LIVESTREAM_ASSET_DIR = path.resolve(root, '..');

fs.mkdirSync(path.dirname(EVENT_LOG), { recursive: true });

const clients = new Map();
const showStates = new Map();
const sequences = new Map();


function sanitizeSlot(value, fallback) {
  const n = (key, min, max, fb) => {
    const raw = Number(value?.[key]);
    if (!Number.isFinite(raw)) return fb;
    return Math.max(min, Math.min(max, Math.round(raw)));
  };
  const x = n('x', -400, STAGE.width, fallback.x);
  const y = n('y', -400, STAGE.height, fallback.y);
  const w = n('w', 20, STAGE.width * 2, fallback.w);
  const h = n('h', 20, STAGE.height * 2, fallback.h);
  return { x, y, w, h };
}

function sanitizeTransform(value) {
  const fit = ['contain', 'cover', 'fill'].includes(value?.fit) ? value.fit : 'contain';
  const clamp = (raw, min, max, fallback) => {
    const n = Number(raw);
    if (!Number.isFinite(n)) return fallback;
    return Math.max(min, Math.min(max, Math.round(n * 100) / 100));
  };
  return {
    fit,
    scale: clamp(value?.scale, 0.1, 4, 1),
    offsetX: Math.round(clamp(value?.offsetX, -1000, 1000, 0)),
    offsetY: Math.round(clamp(value?.offsetY, -1000, 1000, 0)),
  };
}

function readLayoutOverrides() {
  try {
    if (!fs.existsSync(LAYOUT_OVERRIDE_FILE)) return {};
    const parsed = JSON.parse(fs.readFileSync(LAYOUT_OVERRIDE_FILE, 'utf8'));
    return parsed && typeof parsed === 'object' ? parsed : {};
  } catch (err) {
    console.warn('failed to read layout overrides:', err?.message || err);
    return {};
  }
}

function currentSlots() {
  const overrides = readLayoutOverrides();
  const out = structuredClone(SLOTS);
  for (const [name, slot] of Object.entries(overrides)) {
    if (out[name]) {
      out[name] = sanitizeSlot(slot, out[name]);
      out[name].transform = sanitizeTransform(slot.transform || {});
    }
  }
  for (const name of Object.keys(out)) out[name].transform = sanitizeTransform(out[name].transform || {});
  return out;
}

function writeLayoutOverrides(slots) {
  const out = {};
  for (const [name, baseSlot] of Object.entries(SLOTS)) {
    if (slots?.[name]) {
      out[name] = sanitizeSlot(slots[name], baseSlot);
      out[name].transform = sanitizeTransform(slots[name].transform || {});
    }
  }
  fs.mkdirSync(path.dirname(LAYOUT_OVERRIDE_FILE), { recursive: true });
  fs.writeFileSync(LAYOUT_OVERRIDE_FILE, JSON.stringify(out, null, 2) + '\n', 'utf8');
  return out;
}

function stateFor(showId = DEFAULT_SHOW_ID) {
  if (!showStates.has(showId)) showStates.set(showId, initialShowState(showId));
  if (!sequences.has(showId)) sequences.set(showId, showStates.get(showId).sequence || 0);
  return showStates.get(showId);
}

function nextSequence(showId) {
  const next = (sequences.get(showId) || stateFor(showId).sequence || 0) + 1;
  sequences.set(showId, next);
  return next;
}

function appendEvent(event) {
  fs.appendFileSync(EVENT_LOG, `${JSON.stringify({ ts: new Date().toISOString(), ...event })}\n`, 'utf8');
}

function publish(event, { persist = true } = {}) {
  validateShowEvent(event);
  const oldState = stateFor(event.showId);
  const nextState = applyShowEvent(oldState, event);
  showStates.set(event.showId, nextState);
  sequences.set(event.showId, Math.max(sequences.get(event.showId) || 0, nextState.sequence || event.sequence));
  if (persist && event.type !== 'scene.full_state') appendEvent(event);

  const payload = JSON.stringify(event);
  for (const [ws, meta] of clients.entries()) {
    if (meta.showId === event.showId && ws.readyState === ws.OPEN) ws.send(payload);
  }
  return nextState;
}

function replayEvents() {
  if (!fs.existsSync(EVENT_LOG)) return;
  const lines = fs.readFileSync(EVENT_LOG, 'utf8').split('\n').filter(Boolean);
  for (const line of lines) {
    try {
      const { ts, ...event } = JSON.parse(line);
      publish(event, { persist: false });
    } catch (err) {
      console.warn('failed to replay show event:', err?.message || err);
    }
  }
}

function sendJson(res, code, body) {
  const data = JSON.stringify(body, null, 2);
  res.writeHead(code, { 'content-type': 'application/json; charset=utf-8', 'cache-control': 'no-store' });
  res.end(data);
}

function sendHtml(res, code, html) {
  res.writeHead(code, { 'content-type': 'text/html; charset=utf-8', 'cache-control': 'no-store' });
  res.end(html);
}

function sendPng(res, fileName) {
  const full = path.resolve(LIVESTREAM_ASSET_DIR, fileName);
  if (!full.startsWith(LIVESTREAM_ASSET_DIR) || !fs.existsSync(full)) {
    res.writeHead(404, { 'content-type': 'text/plain; charset=utf-8' });
    return res.end('asset not found');
  }
  res.writeHead(200, { 'content-type': 'image/png', 'cache-control': 'no-store' });
  fs.createReadStream(full).pipe(res);
}

function readJson(req) {
  return new Promise((resolve, reject) => {
    let body = '';
    req.on('data', (chunk) => {
      body += chunk;
      if (body.length > 1024 * 1024) {
        reject(new Error('body too large'));
        req.destroy();
      }
    });
    req.on('end', () => {
      try { resolve(body ? JSON.parse(body) : {}); }
      catch { reject(new Error('invalid json')); }
    });
    req.on('error', reject);
  });
}

function urlOf(req) {
  return new URL(req.url || '/', `http://${req.headers.host || 'localhost'}`);
}

function rendererHtml(showId, token, requestedScene = 'live') {
  const initialScene = normalizeScene(requestedScene);
  const stageJson = JSON.stringify(STAGE);
  const slotsJson = JSON.stringify(currentSlots());
  return `<!doctype html>
<html>
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>Tonight Anky Becomes — renderer</title>
<style>
:root{--stage-w:${STAGE.width};--stage-h:${STAGE.height};--gold:#e1b866;--blue:#81c7ff;--cream:#f7efe3;--muted:rgba(247,239,227,.68);--glass:rgba(5,4,12,.58)}
*{box-sizing:border-box}html,body{margin:0;width:100%;height:100%;overflow:hidden;background:transparent;color:var(--cream);font-family:Inter,system-ui,-apple-system,BlinkMacSystemFont,"Segoe UI",sans-serif}.viewport{position:relative;width:100vw;height:100vh;overflow:hidden;background:transparent}.stage{position:absolute;left:0;top:0;width:1920px;height:1080px;overflow:hidden;background:transparent;transform-origin:top left}.frame-chrome{position:absolute;inset:0;z-index:0;background:transparent url('/assets/main-layout.png?v=13') center center/cover no-repeat}.frame-shade{display:none;position:absolute;inset:0;z-index:1;pointer-events:none;background:transparent}.slot{position:absolute;overflow:hidden;z-index:3}.slot.debug{outline:4px solid rgba(255,0,120,.95);background:rgba(255,0,120,.10)}.slot-label{position:absolute;top:4px;left:6px;z-index:999;padding:5px 8px;border-radius:4px;background:rgba(255,0,120,.95);color:white;font:18px/1.2 ui-monospace,SFMono-Regular,Menlo,monospace;font-weight:900;pointer-events:none}.slot-center-guide::before,.slot-center-guide::after{content:"";position:absolute;pointer-events:none;background:rgba(255,255,255,.22);z-index:998}.slot-center-guide::before{left:50%;top:0;width:1px;height:100%}.slot-center-guide::after{top:50%;left:0;width:100%;height:1px}.fit-media{width:100%;height:100%;display:block;object-fit:cover}.contain-media{width:100%;height:100%;display:block;object-fit:contain}.clock{width:100%;height:100%;display:flex;align-items:center;white-space:nowrap;overflow:hidden;color:rgba(247,239,227,.82);text-shadow:0 2px 14px rgba(0,0,0,.72);font-size:21px;letter-spacing:.15em;text-transform:uppercase;font-weight:650}.clock.right{justify-content:flex-end}.empty-safe{width:100%;height:100%;display:grid;place-items:center;border:1px solid rgba(225,184,102,.12);border-radius:20px;background:linear-gradient(135deg,rgba(255,255,255,.035),rgba(255,255,255,.012));color:rgba(247,239,227,.26);font-size:28px;letter-spacing:.14em;text-transform:uppercase}.debug .empty-safe{background-color:rgba(255,255,255,.045);background-image:linear-gradient(45deg,rgba(255,255,255,.06) 25%,transparent 25%),linear-gradient(-45deg,rgba(255,255,255,.06) 25%,transparent 25%),linear-gradient(45deg,transparent 75%,rgba(255,255,255,.06) 75%),linear-gradient(-45deg,transparent 75%,rgba(255,255,255,.06) 75%);background-size:24px 24px;background-position:0 0,0 12px,12px -12px,-12px 0}.main-art-card{position:relative;width:100%;height:100%;display:grid;place-items:center}.main-art-card img,.main-art-card video{max-width:100%;max-height:100%;border-radius:24px;box-shadow:0 34px 130px rgba(0,0,0,.54);object-fit:contain}.art-caption{position:absolute;left:20px;right:20px;bottom:14px;min-height:38px;display:flex;align-items:center;justify-content:center;padding:8px 14px;border-radius:999px;background:rgba(0,0,0,.54);backdrop-filter:blur(12px);color:rgba(247,239,227,.88);font-size:22px;text-align:center;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.guest-feed{width:100%;height:100%;border-radius:26px;overflow:hidden;background:rgba(0,0,0,.08)}.guest-feed img,.guest-feed video{width:100%;height:100%;display:block;object-fit:cover;object-position:center}.title-card{width:100%;height:100%;display:grid;place-items:center}.title-card img{width:100%;height:100%;display:block;object-fit:contain;filter:drop-shadow(0 20px 48px rgba(0,0,0,.40))}.quote-panel{width:100%;height:100%;display:flex;align-items:center;gap:28px;padding:30px 42px;border-radius:28px;background:linear-gradient(90deg,rgba(5,4,12,.72),rgba(5,4,12,.44));backdrop-filter:blur(18px);border:1px solid rgba(129,199,255,.18);overflow:hidden}.quote-speaker{flex:0 0 170px;color:var(--blue);font-size:18px;line-height:1.1;text-transform:uppercase;letter-spacing:.18em;font-weight:800;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.quote-text{flex:1;max-height:205px;color:#eaf6ff;font-size:48px;line-height:1.04;letter-spacing:-.04em;font-weight:430;overflow:hidden;display:-webkit-box;-webkit-line-clamp:4;-webkit-box-orient:vertical}.quote-empty{width:100%;height:100%;display:flex;align-items:center;padding:0 44px;border-radius:28px;background:rgba(5,4,12,.34);color:rgba(247,239,227,.24);font-size:30px;letter-spacing:.04em}.cta{width:100%;height:100%;display:flex;align-items:center;justify-content:center;border-radius:18px;background:linear-gradient(90deg,rgba(225,184,102,.18),rgba(155,108,255,.16));border:1px solid rgba(225,184,102,.16);color:rgba(247,239,227,.90);font-size:30px;letter-spacing:.08em;text-transform:uppercase;font-weight:800;white-space:nowrap;overflow:hidden}.ticker{width:100%;height:100%;display:flex;align-items:center;overflow:hidden;background:rgba(5,4,12,.78)}.ticker-label{height:100%;flex:0 0 265px;display:grid;place-items:center;background:var(--gold);color:#05040c;font-size:25px;font-weight:950;letter-spacing:.08em;white-space:nowrap}.ticker-window{flex:1;height:100%;display:flex;align-items:center;overflow:hidden}.ticker-track{display:flex;align-items:center;gap:32px;white-space:nowrap;animation:ticker 44s linear infinite;will-change:transform}.ticker-item{width:225px;height:88px;display:flex;align-items:center;justify-content:center;gap:9px;color:var(--cream);font-size:28px;line-height:1;font-weight:850}.ticker-symbol{max-width:96px;overflow:hidden;text-overflow:ellipsis}.ticker-change.up{color:#62e69f}.ticker-change.down{color:#ff6b7a}.ticker-chain{font-size:16px;color:rgba(247,239,227,.48);text-transform:uppercase}@keyframes ticker{from{transform:translateX(0)}to{transform:translateX(-50%)}}.debug-panel{display:none!important}.connection{position:absolute;right:28px;bottom:92px;z-index:1000;padding:5px 8px;border-radius:8px;background:rgba(0,0,0,.62);font:12px ui-monospace,monospace;color:#ff6b7a}.connection.online{color:#62e69f}.layout-toolbar{position:fixed;right:18px;top:18px;z-index:1000000;display:none;gap:8px;align-items:center;padding:10px 12px;border-radius:12px;background:rgba(0,0,0,.78);color:white;font:14px ui-monospace,monospace}.layout-toolbar button{border:0;border-radius:8px;padding:8px 10px;background:#ff0078;color:white;font-weight:900;cursor:pointer}.layout-toolbar select,.layout-toolbar input{background:#111;color:white;border:1px solid rgba(255,255,255,.35);border-radius:7px;padding:6px}.layout-toolbar label{display:flex;align-items:center;gap:5px}.layout-toolbar code{color:#62e69f}.resize-handle{position:absolute;right:0;bottom:0;width:26px;height:26px;z-index:1001;cursor:nwse-resize;background:linear-gradient(135deg,transparent 0 45%,rgba(255,255,255,.95) 46% 58%,transparent 59%),rgba(255,0,120,.9);border-top-left-radius:8px}.debug[data-slot]{cursor:move}.scene-intro .slot:not([data-slot="introLogo"]):not(.debug){display:none}.scene-intro .frame-shade{background:radial-gradient(circle at 50% 50%,rgba(0,0,0,.04),rgba(0,0,0,.48))}.scene-feature [data-slot="mainArt"]{left:180px!important;top:128px!important;width:1180px!important;height:720px!important}.scene-feature [data-slot="guestFeed"]{display:none}.scene-feature [data-slot="quotePanel"]{display:none}.scene-interview [data-slot="guestFeed"]{left:1050px!important;top:126px!important;width:780px!important;height:585px!important}.scene-interview [data-slot="mainArt"]{display:none}.scene-interview [data-slot="quotePanel"]{left:70px!important;top:650px!important;width:1780px!important;height:250px!important}
.frame-chrome{z-index:10!important;background:url('/assets/main-layout.png?v=13') center center/cover no-repeat!important;pointer-events:none!important}.frame-shade{z-index:11!important}.slot[data-slot="mainArt"],.slot[data-slot="guestFeed"]{z-index:2!important}.slot[data-slot="clockChile"],.slot[data-slot="clockNY"],.slot[data-slot="quotePanel"],.slot[data-slot="ctaBar"],.slot[data-slot="memesTicker"]{z-index:12!important}.slot.debug{z-index:30!important}.quote-panel{display:flex!important;flex-direction:column!important;align-items:flex-start!important;justify-content:flex-start!important;gap:14px!important;padding:18px 34px!important;background:transparent!important;border:0!important;backdrop-filter:none!important;border-radius:0!important;box-shadow:none!important}.quote-speaker{flex:0 0 auto!important;min-width:0!important;width:100%!important;color:var(--gold)!important;font-size:26px!important;line-height:1!important;letter-spacing:.22em!important}.quote-text{width:100%!important;color:#eaf6ff!important;font-size:42px!important;line-height:1.08!important;max-height:190px!important;-webkit-line-clamp:4!important}.quote-empty{background:transparent!important;border:0!important}.cta{background:transparent!important;border:0!important;border-radius:0!important;color:#9b6cff!important;font-size:21px!important;letter-spacing:.11em!important;text-shadow:0 0 18px rgba(155,108,255,.35)!important}.ticker{background:transparent!important}.ticker-label{flex:0 0 245px!important;background:transparent!important;color:var(--gold)!important;font-size:22px!important;justify-content:flex-start!important;padding-left:30px!important}.ticker-window{overflow:hidden!important}.ticker-track{animation:none!important;transform:none!important;width:100%!important;justify-content:space-around!important;gap:18px!important}.ticker-item{width:auto!important;min-width:170px!important;height:88px!important;font-size:24px!important;justify-content:center!important}.ticker-chain{font-size:14px!important}.ticker-change{font-size:22px!important}
</style>
</head>
<body>
<div id="serverDebugBanner" style="display:none"></div><div id="layoutToolbar" class="layout-toolbar"><button id="saveLayoutBtn">save layout</button><span id="layoutSaveStatus">select a slot</span><label>slot <code id="selectedSlotName">none</code></label><label>fit <select id="fitControl"><option>contain</option><option>cover</option><option>fill</option></select></label><label>scale <input id="scaleControl" type="range" min="0.1" max="4" step="0.05" value="1"></label><button id="resetTransformBtn">reset inner</button></div>
<div class="viewport"><main id="stage" class="stage"><div class="frame-chrome"></div><div class="frame-shade"></div><div id="slots"></div><div id="debugPanel" class="debug-panel" hidden></div><div id="connection" class="connection" hidden>connecting</div></main></div>
<script>
const SHOW_ID=${JSON.stringify(showId)};const TOKEN=${JSON.stringify(token)};const STAGE=${stageJson};const SLOTS=${slotsJson};const INITIAL_SCENE=${JSON.stringify(initialScene)};
const params=new URLSearchParams(location.search);const DEBUG_LAYOUT=params.get('debug')==='layout';const DEBUG_CONNECTION=params.get('debug')==='connection'||DEBUG_LAYOUT;if(DEBUG_LAYOUT){document.getElementById('serverDebugBanner').style.display='block'}let rendererState={scene:INITIAL_SCENE};let rawState=null;let seq=0;let ws=null;
const stage=document.getElementById('stage');const slotsRoot=document.getElementById('slots');const debugPanel=document.getElementById('debugPanel');const connection=document.getElementById('connection');const layoutToolbar=document.getElementById('layoutToolbar');const saveLayoutBtn=document.getElementById('saveLayoutBtn');const layoutSaveStatus=document.getElementById('layoutSaveStatus');const selectedSlotName=document.getElementById('selectedSlotName');const fitControl=document.getElementById('fitControl');const scaleControl=document.getElementById('scaleControl');const resetTransformBtn=document.getElementById('resetTransformBtn');let selectedSlot=null;
function esc(s){return String(s??'').replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]))}
function fitStage(){const scale=Math.min(innerWidth/STAGE.width,innerHeight/STAGE.height);stage.style.transform='scale('+scale+')';stage.style.left=Math.max(0,(innerWidth-STAGE.width*scale)/2)+'px';stage.style.top=Math.max(0,(innerHeight-STAGE.height*scale)/2)+'px'}addEventListener('resize',fitStage);fitStage();
function fmtTime(tz){try{return new Intl.DateTimeFormat('en-US',{timeZone:tz,hour:'2-digit',minute:'2-digit'}).format(new Date())}catch{return'--:--'}}
function slot(name, html){const s=SLOTS[name];return '<section class="slot '+(DEBUG_LAYOUT?'debug slot-center-guide':'')+'" data-slot="'+name+'" style="left:'+s.x+'px;top:'+s.y+'px;width:'+s.w+'px;height:'+s.h+'px">'+(DEBUG_LAYOUT?'<div class="slot-label">'+name+' '+s.w+'×'+s.h+'</div>':'')+html+(DEBUG_LAYOUT?'<div class="resize-handle" data-resize="'+name+'"></div>':'')+'</section>'}
function normalizeState(current){const sceneParam=params.get('scene');const scene=['intro','live','feature','interview'].includes(sceneParam)?sceneParam:(['intro','live','feature','interview'].includes(current?.scene)?current.scene:INITIAL_SCENE);const center=current?.center||{};const guest=current?.guest||{};const quote=current?.lowerThird?.quote||current?.quote||null;const ticker=current?.ticker?.items||current?.ticker||[];return{scene,clocks:current?.clocks||{},mainArt:center.kind&&center.kind!=='empty'?{kind:center.kind,imageUrl:center.src,caption:center.caption,authorHandle:center.attribution?.handle||center.attribution?.label}:null,guest:guest.kind&&guest.kind!=='empty'?{kind:guest.kind,imageUrl:guest.src,videoUrl:guest.kind==='video'?guest.src:null,name:guest.title||'Einstein',title:guest.title}: {kind:'image',imageUrl:'/assets/anky-einstein.png',name:'Einstein'},quote:quote?.text?{text:quote.text,speaker:quote.speaker||'Anky'}:null,ticker:Array.isArray(ticker)?ticker.map(i=>({symbol:i.symbol,change24h:i.priceChange24h,chain:i.chainId})):[],cta:{text:current?.cta?.text||'Download Anky · Write 8 minutes · Meet the mask speaking through you'}}}
function renderClock(which){const c=rendererState.clocks?.[which==='clockChile'?'left':'right']||{};const label=(c.label|| (which==='clockChile'?'CHILE':'NEW YORK')).toUpperCase();const tz=c.timeZone|| (which==='clockChile'?'America/Santiago':'America/New_York');return '<div class="clock '+(which==='clockNY'?'right':'')+'">'+label+' '+fmtTime(tz)+'</div>'}
function tr(name){return SLOTS[name]?.transform||{fit:'contain',scale:1,offsetX:0,offsetY:0}}
function mediaStyle(name, fallbackFit){const t=tr(name);const fit=t.fit||fallbackFit||'contain';return 'width:100%;height:100%;display:block;object-fit:'+fit+';transform:translate('+Math.round(t.offsetX||0)+'px,'+Math.round(t.offsetY||0)+'px) scale('+(Number(t.scale||1))+');transform-origin:center center;'}
function syncTransformControls(){if(!DEBUG_LAYOUT||!selectedSlot)return;const t=tr(selectedSlot);selectedSlotName.textContent=selectedSlot;fitControl.value=t.fit||'contain';scaleControl.value=String(t.scale||1)}
function selectSlot(name){selectedSlot=name;syncTransformControls();layoutSaveStatus.textContent='selected '+name+' · shift-drag content, wheel scales'}
function ensureTransform(name){SLOTS[name].transform=SLOTS[name].transform||{fit:'contain',scale:1,offsetX:0,offsetY:0};return SLOTS[name].transform}
function renderMainArt(){const art=rendererState.mainArt;if(!art?.imageUrl)return '<div class="empty-safe">awaiting art</div>';const media=art.kind==='video'?'<video style="'+mediaStyle('mainArt','contain')+'" src="'+esc(art.imageUrl)+'" autoplay muted loop playsinline></video>':'<img style="'+mediaStyle('mainArt','contain')+'" src="'+esc(art.imageUrl)+'" alt="submitted art">';const cap=art.caption||art.authorHandle;return '<div class="main-art-card">'+media+(cap?'<div class="art-caption">'+esc(cap)+'</div>':'')+'</div>'}
function renderGuest(){const g=rendererState.guest||{};const src=g.videoUrl||g.imageUrl||'/assets/anky-einstein.png';const media=g.videoUrl?'<video style="'+mediaStyle('guestFeed','cover')+'" src="'+esc(src)+'" autoplay muted loop playsinline></video>':'<img style="'+mediaStyle('guestFeed','cover')+'" src="'+esc(src)+'" alt="guest feed">';return '<div class="guest-feed">'+media+'</div>'}
function renderTitle(){return '<div class="title-card"><img style="'+mediaStyle('showTitle','contain')+'" src="/assets/today-anky-becomes.png" alt="Today Anky Becomes"></div>'}
function renderQuote(){const q=rendererState.quote;if(!q?.text)return '<div class="quote-empty"></div>';return '<div class="quote-panel"><div class="quote-speaker">'+esc(q.speaker||'Anky')+'</div><div class="quote-text">'+esc(q.text)+'</div></div>'}
function renderCTA(){return '<div class="cta">'+esc(rendererState.cta?.text||'Download Anky · Write 8 minutes')+'</div>'}
function renderTicker(){const items=rendererState.ticker?.length?rendererState.ticker:[{symbol:'ANKY',change24h:null,chain:'base'}];const one=items.slice(0,6).map(i=>{const n=Number(i.change24h);const has=Number.isFinite(n);const cls=has&&n<0?'down':'up';return '<div class="ticker-item"><span class="ticker-symbol">$'+esc(i.symbol||'ANKY')+'</span>'+(has?'<span class="ticker-change '+cls+'">'+(n>0?'+':'')+n.toFixed(1)+'%</span>':'')+(i.chain?'<span class="ticker-chain">'+esc(i.chain)+'</span>':'')+'</div>'}).join('');return '<div class="ticker"><div class="ticker-label">🔥 HOT MEMES</div><div class="ticker-window"><div class="ticker-track">'+one+'</div></div></div>'}
function renderIntroLogo(){return '<div class="title-card"><img style="'+mediaStyle('introLogo','contain')+'" src="/assets/today-anky-becomes.png" alt="Today Anky Becomes"></div>'}
function stagePoint(ev){const r=stage.getBoundingClientRect();const scale=r.width/STAGE.width;return{x:(ev.clientX-r.left)/scale,y:(ev.clientY-r.top)/scale}}
function markLayoutDirty(){if(!DEBUG_LAYOUT)return;layoutToolbar.style.display='flex';layoutSaveStatus.textContent='unsaved changes'}
async function saveLayout(){if(!DEBUG_LAYOUT)return;layoutSaveStatus.textContent='saving...';try{const res=await fetch('/api/layout?token='+encodeURIComponent(TOKEN),{method:'POST',headers:{'content-type':'application/json'},body:JSON.stringify({slots:SLOTS})});if(!res.ok)throw new Error(await res.text());const data=await res.json();layoutSaveStatus.textContent='saved '+new Date().toLocaleTimeString();Object.assign(SLOTS,data.slots||SLOTS);render()}catch(err){layoutSaveStatus.textContent='save failed: '+(err?.message||err)}}
if(DEBUG_LAYOUT){layoutToolbar.style.display='flex';saveLayoutBtn.onclick=saveLayout;addEventListener('keydown',e=>{if((e.metaKey||e.ctrlKey)&&e.key.toLowerCase()==='s'){e.preventDefault();saveLayout()}})}
function enableLayoutEditor(){
  if(!DEBUG_LAYOUT)return;
  syncTransformControls();
  fitControl.onchange=()=>{if(!selectedSlot)return;ensureTransform(selectedSlot).fit=fitControl.value;markLayoutDirty();render()};
  scaleControl.oninput=()=>{if(!selectedSlot)return;ensureTransform(selectedSlot).scale=Number(scaleControl.value);markLayoutDirty();render()};
  resetTransformBtn.onclick=()=>{if(!selectedSlot)return;SLOTS[selectedSlot].transform={fit:'contain',scale:1,offsetX:0,offsetY:0};markLayoutDirty();render()};
  for(const el of slotsRoot.querySelectorAll('.slot[data-slot]')){
    const name=el.dataset.slot;
    const handle=el.querySelector('.resize-handle');
    el.onclick=(ev)=>{ev.stopPropagation();selectSlot(name)};
    el.onwheel=(ev)=>{ev.preventDefault();selectSlot(name);const t=ensureTransform(name);t.scale=Math.max(0.1,Math.min(4,Math.round((t.scale+(ev.deltaY<0?0.05:-0.05))*100)/100));markLayoutDirty();render()};
    const startDrag=(ev,mode)=>{
      ev.preventDefault();
      ev.stopPropagation();
      selectSlot(name);
      const origin=stagePoint(ev);
      const base={...SLOTS[name]};
      const baseTr={...ensureTransform(name)};
      const inner=ev.shiftKey && mode==='move';
      const move=(e)=>{
        const p=stagePoint(e);
        const dx=Math.round(p.x-origin.x);
        const dy=Math.round(p.y-origin.y);
        if(inner){
          SLOTS[name].transform.offsetX=baseTr.offsetX+dx;
          SLOTS[name].transform.offsetY=baseTr.offsetY+dy;
          render();
        }else if(mode==='resize'){
          SLOTS[name].w=Math.max(20,base.w+dx);
          SLOTS[name].h=Math.max(20,base.h+dy);
          el.style.width=SLOTS[name].w+'px';
          el.style.height=SLOTS[name].h+'px';
        }else{
          SLOTS[name].x=base.x+dx;
          SLOTS[name].y=base.y+dy;
          el.style.left=SLOTS[name].x+'px';
          el.style.top=SLOTS[name].y+'px';
        }
        const label=el.querySelector('.slot-label');
        if(label)label.textContent=name+' '+SLOTS[name].w+'×'+SLOTS[name].h+' @ '+SLOTS[name].x+','+SLOTS[name].y;
        syncTransformControls();
        markLayoutDirty();
      };
      const up=()=>{
        removeEventListener('mousemove',move);
        removeEventListener('mouseup',up);
      };
      addEventListener('mousemove',move);
      addEventListener('mouseup',up);
    };
    el.onmousedown=(ev)=>{if(ev.target===handle)return;startDrag(ev,'move')};
    if(handle)handle.onmousedown=(ev)=>startDrag(ev,'resize');
  }
}
function render(){stage.className='stage scene-'+rendererState.scene;const parts=[];if(rendererState.scene==='intro'){parts.push(slot('introLogo',renderIntroLogo()))}else{parts.push(slot('clockChile',renderClock('clockChile')));parts.push(slot('clockNY',renderClock('clockNY')));parts.push(slot('mainArt',renderMainArt()));parts.push(slot('guestFeed',renderGuest()));parts.push(slot('quotePanel',renderQuote()));parts.push(slot('ctaBar',renderCTA()));parts.push(slot('memesTicker',renderTicker()))}slotsRoot.innerHTML=parts.join('');enableLayoutEditor();if(DEBUG_LAYOUT){debugPanel.hidden=false;debugPanel.textContent='scene: '+rendererState.scene+'\\nsequence: '+seq+'\\nconnected: '+(ws?.readyState===1)+'\\nstate: '+JSON.stringify({mainArt:!!rendererState.mainArt,guest:!!rendererState.guest,quote:rendererState.quote?.text?.slice(0,60),ticker:rendererState.ticker?.length},null,2)}else{debugPanel.hidden=true}}
setInterval(()=>{if(rawState){rendererState=normalizeState(rawState);render()}},1000);
async function pollState(){
  try{
    const res=await fetch('/api/shows/'+encodeURIComponent(SHOW_ID)+'/state?poll=1',{cache:'no-store'});
    if(!res.ok)return;
    const next=await res.json();
    if(!rawState||Number(next.sequence||0)>=Number(seq||0)){
      rawState=next;
      seq=Number(next.sequence||0);
      rendererState=normalizeState(rawState);
      render();
    }
  }catch(err){
    if(DEBUG_CONNECTION)console.warn('state poll failed',err);
  }
}
function applyEvent(ev){if(ev.showId!==SHOW_ID)return;if(ev.sequence<seq)return;if(ev.type==='scene.full_state'){rawState=ev.payload;seq=ev.sequence;rendererState=normalizeState(rawState);render();return}if(!rawState)rawState={showId:SHOW_ID,sequence:0,lowerThird:{},ticker:{items:[]}};seq=ev.sequence;rawState.sequence=ev.sequence;if(ev.type==='surface.center.set')rawState.center=ev.payload;if(ev.type==='surface.guest.set')rawState.guest=ev.payload;if(ev.type==='surface.host.set')rawState.host=ev.payload;if(ev.type==='surface.headline.set'){rawState.lowerThird=rawState.lowerThird||{};rawState.lowerThird.headline=ev.payload}if(ev.type==='surface.quote.set'){rawState.lowerThird=rawState.lowerThird||{};rawState.lowerThird.quote=ev.payload}if(ev.type==='surface.ticker.set')rawState.ticker=ev.payload;rendererState=normalizeState(rawState);render()}
function setConnection(text,online){if(!DEBUG_CONNECTION)return;connection.hidden=false;connection.textContent=text;connection.className='connection '+(online?'online':'')}
function connect(){const proto=location.protocol==='https:'?'wss':'ws';ws=new WebSocket(proto+'://'+location.host+'/ws/shows/'+SHOW_ID+'/renderer?token='+encodeURIComponent(TOKEN));setConnection('connecting',false);ws.onopen=()=>{setConnection('connected',true);pollState()};ws.onmessage=e=>{try{applyEvent(JSON.parse(e.data))}catch(err){console.error(err)}};ws.onclose=()=>{setConnection('polling / reconnecting',false);setTimeout(connect,1500)};ws.onerror=()=>ws.close()}
connect();pollState();setInterval(pollState,2000);render();
</script>
</body>
</html>`;
}

async function handleDirectorPost(req, res, showId, kind) {
  try {
    const body = await readJson(req);
    const sequence = nextSequence(showId);
    let event;
    if (kind === 'quote') event = quoteEvent({ sequence, showId, speaker: body.speaker, text: body.text });
    if (kind === 'center') event = centerArtEvent({ sequence, showId, kind: body.kind, src: body.src, caption: body.caption, handle: body.handle, avatarUrl: body.avatarUrl, durationMs: body.durationMs });
    if (kind === 'guest') event = guestEvent({ sequence, showId, kind: body.kind, src: body.src, title: body.title });
    if (kind === 'ticker') event = tickerEvent({ sequence, showId, label: body.label, items: body.items });
    if (!event) return sendJson(res, 404, { error: 'unknown director endpoint' });
    const state = publish(event);
    return sendJson(res, 200, { ok: true, event, state });
  } catch (err) {
    return sendJson(res, 400, { error: err?.message || 'bad request' });
  }
}

const server = http.createServer(async (req, res) => {
  const url = urlOf(req);
  const parts = url.pathname.split('/').filter(Boolean);

  if (url.pathname === '/health') return sendJson(res, 200, {
    ok: true,
    service: 'anky-broadcast-os',
    port: PORT,
    defaultShowId: DEFAULT_SHOW_ID,
    clients: clients.size,
    layoutOverride: fs.existsSync(LAYOUT_OVERRIDE_FILE),
    shows: Array.from(showStates.entries()).map(([showId, state]) => ({ showId, sequence: state.sequence || 0 })),
  });

  if (url.pathname === '/api/layout' && req.method === 'GET') {
    return sendJson(res, 200, { ok: true, stage: STAGE, slots: currentSlots() });
  }

  if (url.pathname === '/api/layout' && req.method === 'POST') {
    if ((url.searchParams.get('token') || '') !== RENDERER_SECRET) return sendJson(res, 401, { error: 'layout editor locked' });
    try {
      const body = await readJson(req);
      const slots = writeLayoutOverrides(body?.slots || {});
      return sendJson(res, 200, { ok: true, stage: STAGE, slots: currentSlots(), saved: slots });
    } catch (err) {
      return sendJson(res, 400, { error: err?.message || 'bad layout payload' });
    }
  }

  if (url.pathname === '/assets/main-layout.png') return sendPng(res, 'MAIN_LAYOUT_TRANSPARENT.png');
  if (url.pathname === '/assets/anky-einstein.png') return sendPng(res, 'ANKY_EINSTEIN.png');
  if (url.pathname === '/assets/today-anky-becomes.png') return sendPng(res, 'TODAY_ANKY_BECOMES.png');

  if (url.pathname === '/assets/anky-mark.svg') {
    res.writeHead(200, { 'content-type': 'image/svg+xml' });
    return res.end('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><circle cx="50" cy="50" r="44" fill="#05040b" stroke="#e1b866" stroke-width="6"/><path d="M28 62 50 22l22 40M38 49h24" stroke="#e1b866" stroke-width="7" stroke-linecap="round" stroke-linejoin="round"/></svg>');
  }
  if (url.pathname === '/assets/einstein-mask.svg') {
    res.writeHead(200, { 'content-type': 'image/svg+xml' });
    return res.end('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 500 500"><rect width="500" height="500" rx="42" fill="#120d1f"/><circle cx="250" cy="242" r="122" fill="#ead8b8"/><path d="M126 156c48-94 200-99 248-3-68-44-171-44-248 3Z" fill="#f3f0e8"/><path d="M142 104c12 45 45 75 91 90M358 104c-12 45-45 75-91 90" stroke="#f3f0e8" stroke-width="28" stroke-linecap="round"/><circle cx="206" cy="239" r="13" fill="#21170f"/><circle cx="294" cy="239" r="13" fill="#21170f"/><path d="M204 322c29 18 63 18 92 0" fill="none" stroke="#21170f" stroke-width="10" stroke-linecap="round"/><path d="M245 253c-11 28-19 46 14 49" fill="none" stroke="#21170f" stroke-width="8" stroke-linecap="round"/><text x="250" y="455" text-anchor="middle" fill="#e1b866" font-size="38" font-family="serif">EINSTEIN</text></svg>');
  }

  if ((parts[0] === 'renderer' || parts[0] === 'obs-renderer') && parts[1]) {
    const token = url.searchParams.get('token') || '';
    if (token !== RENDERER_SECRET) return sendHtml(res, 401, '<h1>renderer locked</h1>');
    return sendHtml(res, 200, rendererHtml(parts[1], token, normalizeScene(url.searchParams.get('scene') || 'live')));
  }

  if (parts[0] === 'api' && parts[1] === 'shows' && parts[2]) {
    const showId = parts[2];
    if (req.method === 'GET' && parts[3] === 'state') return sendJson(res, 200, stateFor(showId));
    if (req.method === 'POST' && parts[3] === 'director') return handleDirectorPost(req, res, showId, parts[4]);
  }

  return sendJson(res, 404, { error: 'not found' });
});

const wss = new WebSocketServer({ noServer: true });

server.on('upgrade', (req, socket, head) => {
  const url = urlOf(req);
  const parts = url.pathname.split('/').filter(Boolean);
  if (!(parts[0] === 'ws' && parts[1] === 'shows' && parts[2] && parts[3] === 'renderer')) {
    socket.destroy();
    return;
  }
  if ((url.searchParams.get('token') || '') !== RENDERER_SECRET) {
    socket.write('HTTP/1.1 401 Unauthorized\r\n\r\n');
    socket.destroy();
    return;
  }
  const showId = parts[2];
  wss.handleUpgrade(req, socket, head, (ws) => wss.emit('connection', ws, req, showId));
});

wss.on('connection', (ws, _req, showId) => {
  clients.set(ws, { showId, connectedAt: new Date().toISOString() });
  ws.send(JSON.stringify(makeFullStateEvent(stateFor(showId))));
  ws.on('close', () => clients.delete(ws));
  ws.on('error', () => clients.delete(ws));
});

replayEvents();
server.listen(PORT, '0.0.0.0', () => {
  console.log(`Anky Broadcast OS listening on http://0.0.0.0:${PORT}`);
  console.log(`Renderer: http://127.0.0.1:${PORT}/renderer/${DEFAULT_SHOW_ID}?token=${RENDERER_SECRET === 'dev-renderer-secret' ? 'dev-renderer-secret' : 'RENDERER_SECRET'}`);
});
