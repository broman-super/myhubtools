// tests/host-live.test.js — regresi Host Live: kontrak hub, token, inti data, dan simulasi UI.
// Jalankan: node --test "tests/*.test.js"
'use strict';
const fs = require('fs');
const path = require('path');
const vm = require('vm');

const root = path.join(__dirname, '..');
const htmlPath = path.join(root, 'Productive', 'host-live', 'index.html');
const html = fs.readFileSync(htmlPath, 'utf8');
const scripts = [...html.matchAll(/<script(?:\s[^>]*)?>([\s\S]*?)<\/script>/g)].map(m => m[1]);
const styleMatch = html.match(/<style>([\s\S]*?)<\/style>/);
const css = styleMatch ? styleMatch[1] : '';
const coreSrc = scripts.find(s => s.includes('root.LiveCore ='));
const appSrc = scripts.find(s => s.includes('const CONFIG_DB ='));
const themeSrc = scripts.find(s => s.includes("type: 'request-theme'"));

let pass = 0;
let fail = 0;
function ok(cond, label) {
  if (cond) pass++;
  else { fail++; console.error('FAIL ' + label); }
}
function eq(actual, expected, label) {
  const a = JSON.stringify(actual), e = JSON.stringify(expected);
  if (a === e) pass++;
  else { fail++; console.error('FAIL ' + label + ': expected ' + e + ', got ' + a); }
}

// ── 1. Kontrak file & desain ReynaHub ──────────────────────
ok(scripts.length >= 4, 'semua blok script inline ada');
ok(!!coreSrc, 'skrip inti LiveCore ditemukan');
ok(!!appSrc, 'skrip aplikasi ditemukan');
ok(!!themeSrc, 'skrip bridge tema ditemukan');
scripts.forEach((s, i) => {
  try { new vm.Script(s); ok(true, 'syntax script #' + i); }
  catch (err) { ok(false, 'syntax script #' + i + ': ' + err.message); }
});
ok(html.includes('href="../../src/styles/tools.css"'), 'memuat tools.css');
ok(html.indexOf("localStorage.getItem('reynahub-theme')") > 0
  && html.indexOf("localStorage.getItem('reynahub-theme')") < html.indexOf('href="../../src/styles/tools.css"'),
  'anti-flash tema ada sebelum stylesheet');
ok(css.includes('.is-embedded .topbar { display: none !important; }'), 'topbar disembunyikan saat embedded');
ok(themeSrc.indexOf("addEventListener('message'") < themeSrc.indexOf("'request-theme'"),
  'listener tema dipasang sebelum request-theme');
ok(themeSrc.includes("'SET_THEME'") && themeSrc.includes("'THEME_CHANGED'"),
  'bridge tema mengirim/menerima pesan hub');
ok(!/\bwindow\.confirm\s*\(|\bconfirm\s*\(/.test(appSrc), 'tidak memakai confirm() bawaan');
ok(!/\balert\s*\(/.test(appSrc), 'tidak memakai alert() bawaan');
ok(html.includes('<dialog id="confirm"') && html.includes('<dialog id="detail"'), 'dialog konfirmasi & detail ada');
ok(appSrc.includes('<th scope="col">Tanggal / jam</th>'), 'header tabel memakai scope kolom');

// Token wajib + nol warna hardcoded di luar blok token/print.
const lightBlock = css.match(/:root\s*\{([\s\S]*?)\}/);
const darkBlock = css.match(/\[data-theme="dark"\]\s*\{([\s\S]*?)\}/);
ok(!!lightBlock, 'blok token :root ada');
ok(!!darkBlock, 'blok token dark ada');
const required = ['--bg', '--surface', '--surface2', '--text', '--muted', '--border', '--primary',
  '--primary-light', '--primary-soft', '--danger', '--success', '--warning', '--radius-sm', '--radius-md',
  '--radius-bento', '--shadow-sm', '--shadow-md', '--focus-ring'];
required.forEach(t => ok(css.includes(t + ':'), 'token ' + t + ' didefinisikan'));
['--bg', '--surface', '--text', '--muted', '--border', '--primary'].forEach(t =>
  ok(new RegExp('\\[data-theme="dark"\\][\\s\\S]*?' + t + ':').test(css), 'token dark ' + t + ' di-override'));

function stripBlock(text, marker) {
  const idx = text.indexOf(marker);
  if (idx < 0) return text;
  const open = text.indexOf('{', idx);
  if (open < 0) return text;
  let depth = 0;
  for (let i = open; i < text.length; i++) {
    if (text[i] === '{') depth++;
    else if (text[i] === '}') {
      depth--;
      if (depth === 0) return text.slice(0, idx) + text.slice(i + 1);
    }
  }
  return text;
}
let cssRest = stripBlock(css, ':root {');
cssRest = stripBlock(cssRest, '@media print {');
cssRest = stripBlock(cssRest, '[data-theme="dark"] {');
ok(!/(#[0-9a-fA-F]{3,8}\b|rgba?\s*\()/.test(cssRest), 'tidak ada hex/rgba di luar blok token & print');
ok(!/(#[0-9a-fA-F]{3,8}\b|rgba?\s*\()/.test(coreSrc + appSrc), 'tidak ada warna hardcoded di JS');
const visibleText = html
  .replace(/<style[\s\S]*?<\/style>/g, ' ')
  .replace(/<script[\s\S]*?<\/script>/g, ' ')
  .replace(/<[^>]+>/g, ' ');
ok(!/[\u2190-\u21FF\u2300-\u27BF\u2B00-\u2BFF\u{1F000}-\u{1FAFF}]/u.test(visibleText),
  'teks UI tanpa emoji/simbol ikon');

// Registrasi hub.
const cardSrc = fs.readFileSync(path.join(root, 'src', 'components', 'tool-card.js'), 'utf8');
const routerSrc = fs.readFileSync(path.join(root, 'src', 'core', 'router.js'), 'utf8');
ok(cardSrc.includes("hash: '#productive/host-live'"), 'kartu hub terdaftar');
ok(cardSrc.includes("title: 'Host Live Dashboard'"), 'judul kartu hub');
ok(/hash: '#productive\/host-live'[\s\S]*?group:/.test(cardSrc) || /group: 'analitik'[\s\S]*?hash: '#productive\/host-live'/.test(cardSrc),
  'kartu host-live masuk grup analitik');
ok(cardSrc.includes("config.hash === '#productive/host-live'"), 'badge BARU untuk host-live');
ok(routerSrc.includes("'#productive/host-live': 'Productive/host-live/index.html'"), 'rute hub host-live terdaftar');
ok(fs.existsSync(path.join(root, 'Productive', 'host-live', 'README.md')), 'README tool ada');
const rootReadme = fs.readFileSync(path.join(root, 'README.md'), 'utf8');
ok(rootReadme.includes('Productive/host-live/index.html'), 'README root mencatat Host Live');

// ── 2. Inti data (LiveCore) ────────────────────────────────
const core = new Function(coreSrc + '\nreturn globalThis.LiveCore;')();

function makeDraft(over = {}) {
  const d = core.draft();
  Object.assign(d, { host: 'Chika', start: '09:00', hours: '1', ...over });
  d.tiktok.viewers = '100';
  d.tiktok.sales = '120000';
  d.tiktok.units = '2';
  d.shopee.active = false;
  return d;
}

ok(/^\d{4}-\d{2}-\d{2}$/.test(core.today()), 'today() format YYYY-MM-DD');
eq(core.today(), new Intl.DateTimeFormat('en-CA', { timeZone: 'Asia/Jakarta', year: 'numeric', month: '2-digit', day: '2-digit' }).format(new Date()),
  'today() memakai WIB Asia/Jakarta');
eq(core.dateShift('2026-01-01', -1), '2025-12-31', 'dateShift() melewati batas tahun');

for (const [key, val] of [['host', 'Nia'], ['start', '24:00'], ['date', '2026-02-30'], ['hours', '0'], ['minutes', '60'], ['hours', '1.2']]) {
  const d = makeDraft();
  d[key] = val;
  ok(!!core.validate(d, 0), 'validasi identitas menolak ' + key + '=' + val);
}
{
  const d = makeDraft();
  d.host = 'Chika'; d.date = core.today(); d.start = '09:00'; d.hours = '1'; d.minutes = '0'; d.seconds = '0';
  eq(core.validate(d, 0), '', 'validasi identitas menerima data valid');
  d.date = core.dateShift(core.today(), 1);
  ok(core.validate(d, 0).includes('masa depan'), 'tanggal masa depan ditolak');
}
{
  const d = makeDraft();
  d.tiktok.viewers = '';
  ok(core.validate(d, 1).includes('wajib'), 'viewer kosong ditolak');
  d.tiktok.viewers = '0';
  d.tiktok.likes = '-1';
  ok(!!core.validate(d, 1), 'like negatif ditolak');
  d.tiktok.likes = '1.5';
  ok(!!core.validate(d, 1), 'like pecahan ditolak');
  d.tiktok.likes = '';
  eq(core.validate(d, 1), '', 'metrik opsional kosong diterima');
}
{
  const d = makeDraft();
  d.tiktok.active = false;
  ok(core.validate(d, 4).includes('minimal satu platform'), 'minimal satu platform aktif');
  d.shopee.active = true;
  d.shopee.viewers = '40';
  eq(core.validate(d, 4), '', 'dua platform/valid lolos validasi akhir');
  d.feedback = 'x'.repeat(4001);
  ok(core.validate(d, 4).includes('4.000'), 'feedback > 4000 ditolak');
}
{
  const d = makeDraft();
  d.tiktok.likes = '0';
  const r = core.normalize(d);
  eq(r.tiktok.likes, 0, 'normalisasi angka 0 tetap 0');
  eq(r.tiktok.comments, null, 'normalisasi field kosong jadi null');
  eq(r.shopee, null, 'platform non-aktif jadi null');
  eq(r.duration_seconds, 3600, 'durasi detik dihitung dari jam/menit/detik');
  eq(core.validate(core.toDraft(r), 4), '', 'toDraft(normalize(d)) valid');
}
{
  const d = makeDraft();
  d.shopee.active = true;
  d.shopee.viewers = '40';
  d.shopee.sales = '60000';
  const s = core.stats([core.normalize(d)]);
  eq(s.sessions, 1, 'sesi simultan dihitung 1 sesi');
  eq(s.duration, 3600, 'durasi sesi simultan tidak dobel');
  eq(s.sales, 180000, 'penjualan digabung antar platform');
  eq(s.viewers, 140, 'penonton digabung antar platform');
  eq(s.platformSessions, 2, 'platformSessions menghitung 2 platform');
  eq(core.stats([core.normalize(d)], 'shopee').sales, 60000, 'stats filter platform');
}
{
  eq(core.stats([]).sales, null, 'data kosong = null bukan 0');
  const d = makeDraft();
  d.tiktok.sales = '0';
  eq(core.stats([core.normalize(d)]).sales, 0, 'penjualan 0 tetap 0');
}
{
  const r = core.normalize(makeDraft());
  eq(core.duplicate([r], r), false, 'laporan sendiri tidak dianggap duplikat');
  eq(core.duplicate([r], { ...r, id: 'other' }), true, 'host/tanggal/jam sama dianggap duplikat');
  eq(core.duplicate([r], { ...r, id: 'other', start: '10:00' }), false, 'jam berbeda bukan duplikat');
}
{
  const r = core.normalize(makeDraft());
  const a = { ...r, id: 'a', host: 'Allyssa' };
  eq(core.filter([r, a], { host: 'Chika', from: r.date, to: r.date, platform: 'tiktok' }).length, 1,
    'filter host/rentang/platform inklusif');
  eq(core.filter([r, a], { platform: 'shopee' }).length, 0, 'filter platform mengecualikan laporan tanpa shopee');
}
{
  const d = makeDraft();
  d.feedback = '=SUM(1,2) "uji"';
  const out = core.csv([core.normalize(d)]);
  ok(out.includes("'=SUM(1,2) \"\"uji\"\""), 'CSV meng-escape kutip & mencegah formula injection');
  ok(out.startsWith('\uFEFF'), 'CSV diawali BOM UTF-8');
  ok(out.includes('"Total penjualan (Rp)"') || out.includes('tiktok Total penjualan (Rp)'), 'CSV memuat kolom metrik');
}
{
  const rows = core.sample();
  eq(rows.length, 12, 'data contoh 12 sesi');
  rows.forEach((r, i) => {
    eq(core.validate(core.toDraft(r), 4), '', 'data contoh #' + i + ' valid');
    ok(r.id.startsWith('demo-'), 'data contoh ber-id demo-');
  });
}
ok(typeof core.fmt(null) === 'string' && core.fmt(null) === '—', 'fmt(null) = —');
eq(core.rupiah(120000), 'Rp 120.000', 'format rupiah id-ID');
eq(core.duration(3661), '1j 1m 1d', 'format durasi');

// ── 3. Simulasi UI (DOM & localStorage tiruan) ────────────
function makeEl(id) {
  const classes = new Set();
  return {
    id, innerHTML: '', textContent: '', dataset: {}, scrollTop: 0, open: false, hidden: true, attrs: {},
    focus() {},
    classList: {
      add(c) { classes.add(c); },
      remove(c) { classes.delete(c); },
      toggle(c, force) {
        if (force === undefined) classes.has(c) ? classes.delete(c) : classes.add(c);
        else if (force) classes.add(c);
        else classes.delete(c);
      },
      contains(c) { return classes.has(c); }
    },
    setAttribute(k, v) { this.attrs[k] = String(v); },
    getAttribute(k) { return this.attrs[k]; },
    removeAttribute(k) { delete this.attrs[k]; },
    showModal() { this.open = true; },
    close() { this.open = false; },
    click() {},
    addEventListener() {}
  };
}
const elems = new Map();
const tabs = ['dashboard', 'reports', 'form'].map(nav => {
  const t = makeEl('tab-' + nav);
  t.dataset.nav = nav;
  return t;
});
const store = new Map();
const events = {};
const windowEvents = {};
const doc = {
  querySelector(sel) {
    if (!elems.has(sel)) elems.set(sel, makeEl(sel));
    return elems.get(sel);
  },
  querySelectorAll(sel) { return sel === '.tabs [data-nav]' ? tabs : []; },
  addEventListener(k, fn) { events[k] = fn; },
  createElement() { return makeEl('created'); }
};
const win = {
  self: 1, top: 1, LiveCore: core, printed: 0,
  scrollTo() {},
  addEventListener(k, fn) { windowEvents[k] = fn; },
  print() { this.printed++; }
};

// Tiruan PostgREST Supabase untuk menguji alur async tanpa jaringan.
const DB_ANON = 'eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJpc3MiOiJzdXBhYmFzZSIsInJlZiI6Iml5cmFhbXhrcnlndHpzcWt2bnF6Iiwicm9sZSI6ImFub24iLCJpYXQiOjE3ODY1MDE3NTQsImV4cCI6MjEwMjA3Nzc1NH0.g9naRe6CJaZ-FIZHjUkVx_62GZlxVFixQbIUzDF3M7s';
const DB_WRITE_KEY = 'f71777528484496aa4dc15b12fdfca88';
const dbSim = {
  rows: [],
  requests: [],
  failNextWrite: false,
  failGet: false,
  seq: 0,
  nextTime() {
    this.seq++;
    return new Date(Date.UTC(2026, 11, 30, 12, 0, this.seq)).toISOString();
  },
  respond(status, payload) {
    const body = payload === undefined ? '' : JSON.stringify(payload);
    return Promise.resolve({ ok: status >= 200 && status < 300, status, text: () => Promise.resolve(body) });
  }
};
function fakeFetch(url, opts) {
  opts = opts || {};
  const method = (opts.method || 'GET').toUpperCase();
  const headers = opts.headers || {};
  const abs = String(url);
  const marker = '/rest/v1/';
  const idx = abs.indexOf(marker);
  const rel = idx >= 0 ? abs.slice(idx + marker.length) : abs;
  const parts = rel.split('?');
  const pathPart = parts[0];
  const queryPart = parts[1] || '';
  const body = opts.body ? JSON.parse(opts.body) : null;
  dbSim.requests.push({ method, url: abs, headers, body });
  if (headers.apikey !== DB_ANON || headers['x-write-token'] !== DB_WRITE_KEY) {
    return dbSim.respond(401, { code: '42501', message: 'Akses ditolak' });
  }
  if (method !== 'GET' && dbSim.failNextWrite) {
    dbSim.failNextWrite = false;
    return Promise.reject(new Error('Failed to fetch'));
  }
  if (method === 'GET' && pathPart === 'hl_reports') {
    if (dbSim.failGet) return Promise.reject(new Error('Failed to fetch'));
    const list = dbSim.rows.slice().sort((a, b) => (b.date + b.start).localeCompare(a.date + a.start));
    return dbSim.respond(200, list);
  }
  if (method === 'POST' && pathPart === 'hl_reports') {
    if (dbSim.rows.some(r => r.host === body.host && r.date === body.date && r.start.slice(0, 5) === body.start)) {
      return dbSim.respond(409, { code: '23505', message: 'duplicate key value violates unique constraint' });
    }
    const now = dbSim.nextTime();
    const row = {
      ...body,
      start: body.start.length === 5 ? body.start + ':00' : body.start,
      created_at: now,
      updated_at: now
    };
    dbSim.rows.push(row);
    return dbSim.respond(201, [row]);
  }
  if (method === 'PATCH' && pathPart === 'hl_reports') {
    const params = new URLSearchParams(queryPart);
    const id = (params.get('id') || '').replace(/^eq\./, '');
    const expected = (params.get('updated_at') || '').replace(/^eq\./, '');
    const row = dbSim.rows.find(r => r.id === id);
    if (!row) return dbSim.respond(200, []);
    if (expected && row.updated_at !== expected) return dbSim.respond(200, []);
    Object.assign(row, body, {
      start: body.start.length === 5 ? body.start + ':00' : body.start,
      updated_at: dbSim.nextTime()
    });
    return dbSim.respond(200, [row]);
  }
  return dbSim.respond(404, { message: 'not found' });
}

const appErrors = [];
const ctx = vm.createContext({
  window: win,
  document: doc,
  fetch: fakeFetch,
  localStorage: {
    getItem: k => (store.has(k) ? store.get(k) : null),
    setItem: (k, v) => store.set(k, String(v)),
    removeItem: k => store.delete(k)
  },
  console: {
    error: (...args) => appErrors.push(args.map(String).join(' ')),
    warn: (...args) => appErrors.push(args.map(String).join(' ')),
    log: (...args) => console.log(...args)
  },
  setTimeout: () => 0,
  clearTimeout() {},
  Blob: function (parts) { this.parts = parts; },
  URL: { createObjectURL: () => 'blob:test', revokeObjectURL() {} }
});
vm.runInContext(appSrc, ctx);
const tick = () => new Promise(resolve => setImmediate(resolve));

(async () => {
await tick();
const makeClickTarget = (id, dataset, scope) => ({
  closest(sel) {
    if (sel === 'button') return { id, dataset };
    if (sel === '.range-picker') return scope === 'range' ? {} : null;
    if (sel === '.dropdown-picker') return scope === 'dropdown' ? {} : null;
    if (sel === '.date-picker-field') return scope === 'date' ? {} : null;
    return null;
  }
});
const click = (id, dataset = {}) => events.click({ target: makeClickTarget(id, dataset, '') });
const clickIn = (id, dataset = {}) => events.click({ target: makeClickTarget(id, dataset, 'range') });
const clickDrop = (id, dataset = {}) => events.click({ target: makeClickTarget(id, dataset, 'dropdown') });
const clickDate = (id, dataset = {}) => events.click({ target: makeClickTarget(id, dataset, 'date') });
const input = (key, value) => events.input({ target: { dataset: { field: key }, value } });
const change = (id, value, checked) => events.change({ target: { id, value, checked } });
const htmlMain = () => doc.querySelector('#main').innerHTML;
const q = sel => doc.querySelector(sel);
const DRAFT_KEY = 'reynahub.hostlive.draft.v1';
const kemarin = core.dateShift(core.today(), -1);

ok(/Belum ada sesi/.test(htmlMain()), 'awal: dashboard kosong');
ok(tabs.find(t => t.dataset.nav === 'dashboard').getAttribute('aria-current') === 'page', 'tab aktif awal = dashboard');
eq(q('#mode').textContent, 'Supabase online', 'db: status online setelah data dimuat');
ok(dbSim.requests.length >= 1 && dbSim.requests[0].method === 'GET', 'db: GET awal laporan terkirim');
ok(dbSim.requests.every(r => r.headers['x-write-token'] === DB_WRITE_KEY && r.headers.apikey === DB_ANON),
  'db: semua request membawa anon key + x-write-token');
ok(!/reynahub\.hostlive\.reports\.v1/.test(appSrc), 'db: laporan tidak lagi disimpan di localStorage');

click('demo');
ok(/Data contoh sintetis/.test(htmlMain()), 'demo: label data contoh tampil');
ok(/>2<\/strong>/.test(htmlMain()), 'demo: 2 sesi kemarin di KPI (default Kemarin)');
eq(q('#mode').textContent, 'Data contoh', 'demo: pill mode berubah');
click('demo');
ok(/Belum ada sesi/.test(htmlMain()), 'keluar demo: kembali kosong');

click('', { nav: 'form' });
ok(/Isi laporan harian/.test(htmlMain()), 'form: judul tampil');
click('next');
ok(/Pilih nama host/.test(q('#error').textContent), 'form: validasi host wajib');
click('', { host: 'Chika' });
clickDate('wizard-date-trigger');
clickDate('', { day: kemarin });
clickDate('', { rangeApply: '1' });
eq(JSON.parse(store.get(DRAFT_KEY)).data.date, kemarin, 'form: tanggal diset ke kemarin via date picker');
input('start', '10:00');
input('hours', '1');
click('next');
ok(/Detail live — TikTok/.test(htmlMain()), 'form: lanjut ke langkah TikTok');
click('next');
ok(/wajib/.test(q('#error').textContent), 'form: viewer wajib');
input('tiktok.viewers', '100');
input('tiktok.sales', '120000');
click('next');
ok(/Detail live — Shopee/.test(htmlMain()), 'form: lanjut ke langkah Shopee');
change('platform-active', '', false);
ok(/Platform dilewati/.test(htmlMain()), 'form: Shopee nonaktif ditandai dilewati');
click('next');
ok(/Feedback recap/.test(htmlMain()), 'form: lanjut ke feedback');
input('feedback', '<script>alert(1)</script>');
click('cancel');
ok(store.has(DRAFT_KEY), 'draf tersimpan di localStorage');
click('', { nav: 'form' });
ok(/&lt;script&gt;/.test(htmlMain()), 'draf menampilkan feedback ter-escape');
click('next');
ok(/Periksa sebelum simpan/.test(htmlMain()), 'form: review sebelum simpan');
click('next');
await tick();
let rows = dbSim.rows;
eq(rows.length, 1, 'simpan: 1 laporan tersimpan di database');
eq(rows[0].shopee, null, 'simpan: shopee nonaktif = null');
eq(rows[0].tiktok.sales, 120000, 'simpan: sales tersimpan angka');
ok(!store.has(DRAFT_KEY), 'simpan: draf dihapus');
ok(/1 laporan/.test(htmlMain()), 'simpan: pindah ke riwayat laporan');
const postReq = dbSim.requests.find(r => r.method === 'POST');
ok(!!postReq && postReq.body.id === rows[0].id, 'db: POST membawa id laporan');
ok(!!postReq && !('created_at' in postReq.body) && !('updated_at' in postReq.body),
  'db: insert tidak mengirim timestamp manual');

click('', { detail: rows[0].id });
ok(q('#detail').open, 'detail: dialog terbuka');
ok(/&lt;script&gt;/.test(q('#detail-body').innerHTML), 'detail: feedback ter-escape');
ok(!/<script>/.test(q('#detail-body').innerHTML), 'detail: tidak ada script mentah');
click('close-detail');
ok(!q('#detail').open, 'detail: dialog tertutup');

click('', { edit: rows[0].id });
ok(/Edit laporan/.test(htmlMain()), 'edit: membuka laporan ke form');
click('next');
input('tiktok.sales', '150000');
click('next');
click('next');
click('next');
click('next');
await tick();
rows = dbSim.rows;
eq(rows.length, 1, 'edit: tidak menambah laporan baru');
eq(rows[0].tiktok.sales, 150000, 'edit: penjualan terbarui');
ok(/150\.000/.test(htmlMain()), 'edit: nilai baru tampil di riwayat');
const patchReq = dbSim.requests.find(r => r.method === 'PATCH');
ok(!!patchReq && patchReq.url.includes('id=eq.') && patchReq.url.includes('updated_at=eq.'),
  'db: update memakai optimistic locking updated_at');
ok(!!patchReq && !('id' in patchReq.body) && !('created_at' in patchReq.body),
  'db: update tidak mengirim id/created_at');

// Dropdown Host & Platform memakai komponen sendiri (bukan select native).
ok(!/<select/.test(htmlMain()), 'dropdown: tidak ada select native');
clickDrop('', { dropdownTrigger: 'host' });
ok(q('#host-menu').hidden === false, 'dropdown: menu host terbuka');
let menuHtml = q('#host-menu').innerHTML;
ok(menuHtml.includes('Semua host') && menuHtml.includes('Chika') && menuHtml.includes('Allyssa'),
  'dropdown: opsi host lengkap');
ok(/dropdown-option active/.test(menuHtml), 'dropdown: opsi aktif ditandai');
clickDrop('', { dropdownField: 'host', dropdownOption: 'Allyssa' });
ok(q('#host-menu').hidden === true, 'dropdown: menu tertutup setelah memilih');
ok(/range-trigger-label">Allyssa</.test(htmlMain()), 'dropdown: label host terbarui');
ok(/0 laporan/.test(htmlMain()), 'filter: host tanpa laporan');
click('reset');
ok(/1 laporan/.test(htmlMain()), 'filter: reset mengembalikan laporan');

clickDrop('', { dropdownTrigger: 'platform' });
menuHtml = q('#platform-menu').innerHTML;
ok(menuHtml.includes('Semua platform') && menuHtml.includes('TikTok') && menuHtml.includes('Shopee'),
  'dropdown: opsi platform lengkap');
clickDrop('', { dropdownField: 'platform', dropdownOption: 'shopee' });
ok(/range-trigger-label">Shopee</.test(htmlMain()), 'dropdown: label platform terbarui');
ok(/0 laporan/.test(htmlMain()), 'filter: platform tanpa laporan');
click('reset');
ok(/1 laporan/.test(htmlMain()), 'filter: reset platform');

// Pemilih rentang tanggal: default Kemarin, preset, dua kalender, custom, terapkan.
const hariIni = core.today();
ok(/range-trigger-label">Kemarin</.test(htmlMain()), 'tanggal: default Kemarin di trigger');
ok(/<div class="field range-picker">/.test(htmlMain()), 'tanggal: filter memakai range picker');
ok(!/id="from"|id="to"/.test(htmlMain()), 'tanggal: dua input date lama sudah diganti');

clickIn('range-trigger');
ok(q('#range-popup').hidden === false, 'tanggal: popup terbuka saat trigger diklik');
let popHtml = q('#range-popup').innerHTML;
['Hari ini', 'Kemarin', '7 hari', '30 hari', '90 hari', 'Custom'].forEach(label =>
  ok(popHtml.includes('>' + label + '</button>'), 'tanggal: opsi ' + label + ' tersedia'));
ok((popHtml.match(/class="cal-month"/g) || []).length === 2, 'tanggal: dua kalender tampil');
ok(popHtml.includes('class="cal-weekdays"'), 'tanggal: header hari kalender ada');
ok(popHtml.includes('data-preset="yesterday" aria-pressed="true"'), 'tanggal: preset aktif Kemarin ditandai');

// Batal menutup popup tanpa mengubah filter.
clickIn('', { rangeCancel: '1' });
ok(q('#range-popup').hidden === true, 'tanggal: tombol Batal menutup popup');
ok(/range-trigger-label">Kemarin</.test(htmlMain()), 'tanggal: Batal tidak mengubah filter');

// Preset Kemarin langsung diterapkan dan menutup popup.
clickIn('range-trigger');
clickIn('', { preset: 'yesterday' });
ok(/range-trigger-label">Kemarin</.test(htmlMain()), 'tanggal: preset Kemarin mengubah trigger');
ok(/1 laporan/.test(htmlMain()), 'tanggal: filter Kemarin menampilkan laporan kemarin');

// Buka lagi: preset Kemarin aktif; pilih rentang custom di dua kalender.
clickIn('range-trigger');
popHtml = q('#range-popup').innerHTML;
ok(popHtml.includes('data-preset="yesterday" aria-pressed="true"'), 'tanggal: popup menandai preset Kemarin aktif');
const mulai = core.dateShift(hariIni, -10);
const selesai = core.dateShift(hariIni, -5);
clickIn('', { day: mulai });
popHtml = q('#range-popup').innerHTML;
ok(popHtml.includes('Pilih tanggal selesai'), 'tanggal: klik tanggal pertama minta tanggal selesai');
ok(/is-start/.test(popHtml), 'tanggal: tanggal awal ditandai');
clickIn('', { day: selesai });
popHtml = q('#range-popup').innerHTML;
ok(popHtml.includes('is-start') && popHtml.includes('is-end'), 'tanggal: rentang custom ditandai start/end');
ok(popHtml.includes('data-preset="custom" aria-pressed="true"'), 'tanggal: mode Custom aktif');

// Navigasi bulan dan Escape.
clickIn('', { calNav: '1' });
ok(q('#range-popup').innerHTML !== popHtml, 'tanggal: navigasi bulan mengubah kalender');
events.keydown({ key: 'Escape' });
ok(q('#range-popup').hidden === true, 'tanggal: Escape menutup popup');

// Klik di luar popup juga menutup.
clickIn('range-trigger');
click('', { nav: 'reports' });
ok(q('#range-popup').hidden === true, 'tanggal: klik di luar popup menutupnya');

// Custom diterapkan -> laporan hari ini tersaring keluar.
clickIn('range-trigger');
clickIn('', { day: mulai });
clickIn('', { day: selesai });
clickIn('', { rangeApply: '1' });
ok(/range-trigger-label">Custom</.test(htmlMain()), 'tanggal: rentang custom diterapkan');
ok(/0 laporan/.test(htmlMain()), 'tanggal: filter custom menyaring laporan');
click('reset');
ok(/range-trigger-label">Kemarin</.test(htmlMain()), 'tanggal: reset kembali ke Kemarin');
ok(/1 laporan/.test(htmlMain()), 'tanggal: reset menampilkan laporan lagi');

// Duplikat sesi ditolak.
click('', { nav: 'form' });
click('', { host: 'Chika' });
clickDate('wizard-date-trigger');
clickDate('', { day: kemarin });
clickDate('', { rangeApply: '1' });
input('start', '10:00');
input('hours', '1');
click('next');
input('tiktok.viewers', '1');
click('next');
change('platform-active', '', false);
click('next');
click('next');
click('next');
ok(/sudah ada/.test(q('#error').textContent), 'duplikat: ditolak dengan pesan jelas');
eq(dbSim.rows.length, 1, 'duplikat: data tidak bertambah');

// Dialog konfirmasi kustom: buang draf.
click('discard');
ok(q('#confirm').open, 'konfirmasi buang draf terbuka');
ok(/Buang draf ini/.test(q('#confirm-message').textContent), 'pesan konfirmasi buang draf');
click('confirm-no');
ok(!q('#confirm').open, 'konfirmasi batal menutup dialog');
ok(/Isi laporan harian/.test(htmlMain()) || /Edit laporan/.test(htmlMain()) || /Periksa sebelum simpan/.test(htmlMain()),
  'konfirmasi batal tetap di form');
click('discard');
click('confirm-yes');
ok(!q('#confirm').open, 'konfirmasi ya menutup dialog');
ok(/Ringkasan Host Live/.test(htmlMain()), 'buang draf kembali ke ringkasan');
ok(!store.has(DRAFT_KEY), 'buang draf menghapus localStorage draf');

// Edit saat ada draf di memori -> konfirmasi.
click('', { nav: 'form' });
click('', { host: 'Allyssa' });
rows = dbSim.rows;
click('', { edit: rows[0].id });
ok(q('#confirm').open, 'edit dengan draf aktif minta konfirmasi');
ok(/Ganti draf/.test(q('#confirm-message').textContent), 'pesan konfirmasi ganti draf');
click('confirm-no');
ok(!/Edit laporan/.test(htmlMain()), 'batal ganti draf tetap di draf');
click('', { edit: rows[0].id });
click('confirm-yes');
ok(/Edit laporan/.test(htmlMain()), 'setuju ganti draf membuka laporan');

// Ekspor CSV & cetak tidak error.
click('cancel');
click('', { nav: 'reports' });
click('export');
click('print');
eq(win.printed, 1, 'tombol cetak memanggil window.print()');

// Date picker tunggal di wizard memakai komponen yang sama dengan picker periode.
click('', { nav: 'form' });
ok(/id="wizard-date-trigger"/.test(htmlMain()), 'wizard: trigger tanggal kustom ada');
ok(!/type="date"/.test(htmlMain()), 'wizard: tidak ada input date native');
ok(/primary cta-primary/.test(htmlMain()) === false, 'wizard: tombol CTA dominan hanya di heading');
clickDate('wizard-date-trigger');
ok(q('#wizard-date-popup').hidden === false, 'wizard: popup kalender tunggal terbuka');
let singleHtml = q('#wizard-date-popup').innerHTML;
ok((singleHtml.match(/class="cal-month"/g) || []).length === 1, 'wizard: satu kalender ditampilkan');
ok(singleHtml.includes('class="cal-weekdays"'), 'wizard: header hari ada');
ok(singleHtml.includes('is-today'), 'wizard: tanggal hari ini ditandai');
ok(singleHtml.includes('disabled'), 'wizard: tanggal masa depan dinonaktifkan');
clickDate('', { day: kemarin });
singleHtml = q('#wizard-date-popup').innerHTML;
ok(/is-start/.test(singleHtml) && /is-end/.test(singleHtml), 'wizard: tanggal terpilih ditandai');
clickDate('', { rangeApply: '1' });
ok(q('#wizard-date-popup').hidden === true, 'wizard: popup tertutup setelah Pilih');
let draftSaved = JSON.parse(store.get(DRAFT_KEY));
eq(draftSaved.data.date, kemarin, 'wizard: tanggal tersimpan ke draf');
ok(htmlMain().includes('class="range-trigger-label">' ) && htmlMain().includes(kemarin.slice(8) + ' '),
  'wizard: trigger menampilkan tanggal baru');
clickDate('wizard-date-trigger');
clickDate('', { day: core.today() });
clickDate('', { rangeCancel: '1' });
ok(q('#wizard-date-popup').hidden === true, 'wizard: Batal menutup popup tanggal');
eq(JSON.parse(store.get(DRAFT_KEY)).data.date, kemarin, 'wizard: Batal tidak mengubah tanggal');

// Gagal jaringan saat simpan: error tampil, draf aman, tombol aktif kembali; retry berhasil.
click('discard');
click('confirm-yes');
click('', { nav: 'form' });
click('', { host: 'Allyssa' });
input('start', '11:11');
input('hours', '1');
click('next');
input('tiktok.viewers', '55');
click('next');
change('platform-active', '', false);
click('next');
click('next');
dbSim.failNextWrite = true;
click('next');
await tick();
ok(/Gagal menyimpan ke database Supabase/.test(q('#error').textContent), 'db: error jaringan saat simpan ditampilkan');
ok(appErrors.some(e => e.includes('gagal menyimpan laporan ke Supabase')), 'db: error simpan dicatat ke console');
ok(store.has(DRAFT_KEY), 'db: draf tetap ada saat simpan gagal');
eq(dbSim.rows.length, 1, 'db: data tidak bertambah saat gagal');
eq(q('#next').disabled, false, 'db: tombol simpan aktif kembali setelah gagal');
eq(q('#next').textContent, 'Simpan laporan', 'db: label tombol simpan pulih');
click('next');
await tick();
eq(dbSim.rows.length, 2, 'db: retry simpan berhasil setelah koneksi pulih');
ok(/2 laporan/.test(htmlMain()), 'db: riwayat menampilkan 2 laporan');

console.log((fail === 0 ? 'PASS' : 'FAIL') + ' host-live: ' + pass + ' pass, ' + fail + ' fail');
process.exit(fail ? 1 : 0);
})().catch(err => {
  console.error('FAIL host-live test error:', err);
  process.exit(1);
});
