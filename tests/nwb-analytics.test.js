// tests/nwb-analytics.test.js — regresi kualitas token, kontras, dan aksesibilitas tool NWB Analytics
'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

const dir = path.join(__dirname, '..', 'Productive', 'nwb-analytics');
const css = fs.readFileSync(path.join(dir, 'style.css'), 'utf8');
const app = fs.readFileSync(path.join(dir, 'js', 'app.js'), 'utf8');
const html = fs.readFileSync(path.join(dir, 'index.html'), 'utf8');

function tokenBlock(re) {
  const m = css.match(re);
  assert.ok(m, 'blok token tidak ditemukan: ' + re);
  const out = {};
  for (const mm of m[1].matchAll(/--([a-z0-9-]+)\s*:\s*([^;]+);/g)) out[mm[1]] = mm[2].trim();
  return out;
}
const light = tokenBlock(/:root\{([\s\S]*?)\}/);
const dark = tokenBlock(/\[data-theme="dark"\]\{([\s\S]*?)\}/);

function rgb(hex) {
  const h = hex.replace('#', '');
  assert.ok(/^[0-9a-f]{6}$/i.test(h), 'bukan hex 6 digit: ' + hex);
  return [0, 2, 4].map(i => parseInt(h.slice(i, i + 2), 16));
}
function lum(hex) {
  const c = rgb(hex).map(v => { v /= 255; return v <= 0.03928 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4); });
  return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
}
function contrast(a, b) {
  const A = lum(a), B = lum(b);
  return (Math.max(A, B) + 0.05) / (Math.min(A, B) + 0.05);
}
function blendOver(fg, bg) {
  const m = fg.match(/^rgba?\(([^)]+)\)$/);
  if (!m) return fg;
  const p = m[1].split(',').map(x => parseFloat(x.trim()));
  const a = p.length > 3 ? p[3] : 1, top = p.slice(0, 3), bot = rgb(bg);
  return '#' + top.map((v, i) => Math.round(v * a + bot[i] * (1 - a)).toString(16).padStart(2, '0')).join('');
}
function need(theme, key) {
  const t = theme === 'dark' ? dark : light;
  assert.ok(t[key], `${theme} --${key} belum didefinisikan`);
  return t[key];
}

test('toast dark mode memakai token dengan kontras AA', () => {
  for (const theme of ['light', 'dark']) {
    const bg = need(theme, 'toast-bg');
    const fg = need(theme, 'toast-text');
    assert.ok(contrast(bg, fg) >= 4.5, `${theme} toast kontras ${contrast(bg, fg).toFixed(2)}`);
  }
  assert.match(css, /#toast\{[^}]*background:var\(--toast-bg\)/);
  assert.match(css, /#toast\{[^}]*color:var\(--toast-text\)/);
});

test('tombol primary memakai pasangan warna yang terbaca di kedua tema', () => {
  for (const theme of ['light', 'dark']) {
    const bg = need(theme, 'primary-action');
    const hover = need(theme, 'primary-action-hover');
    const ink = need(theme, 'primary-action-ink');
    assert.ok(contrast(bg, ink) >= 4.5, `${theme} primary-action vs ink: ${contrast(bg, ink).toFixed(2)}`);
    assert.ok(contrast(hover, ink) >= 4.5, `${theme} primary-action-hover vs ink: ${contrast(hover, ink).toFixed(2)}`);
    assert.ok(contrast(bg, need(theme, 'surface')) >= 3, `${theme} batas tombol primary di surface: ${contrast(bg, need(theme, 'surface')).toFixed(2)}`);
    assert.ok(contrast(bg, need(theme, 'bg')) >= 3, `${theme} batas tombol primary di bg: ${contrast(bg, need(theme, 'bg')).toFixed(2)}`);
  }
  assert.match(css, /\.primary\{[^}]*background:var\(--primary-action\)[^}]*color:var\(--primary-action-ink\)/);
  assert.match(css, /\.primary:hover\{[^}]*background:var\(--primary-action-hover\)/);
});

test('link dan kontrol aktif memakai --primary-ink yang kontras', () => {
  for (const theme of ['light', 'dark']) {
    const ink = need(theme, 'primary-ink');
    const surface = need(theme, 'surface');
    assert.ok(contrast(ink, surface) >= 4.5, `${theme} primary-ink di surface: ${contrast(ink, surface).toFixed(2)}`);
  }
  assert.ok(contrast(need('light', 'primary-ink'), blendOver(need('light', 'primary-soft'), need('light', 'surface'))) >= 4.5, 'light primary-ink di primary-soft');
  assert.match(css, /button\.link\{[^}]*color:var\(--primary-ink\)/);
  assert.match(css, /\.segmented button\.active\{[^}]*color:var\(--primary-ink\)/);
  assert.match(css, /nav button\.active\{[^}]*color:var\(--primary-ink\)/);
});

test('warna funnel punya kontras AA dengan teks putih di light dan dark', () => {
  for (const theme of ['light', 'dark']) {
    for (let i = 1; i <= 5; i++) {
      const c = need(theme, `funnel-${i}`);
      assert.ok(contrast('#ffffff', c) >= 4.5, `${theme} funnel-${i} (${c}) kontras ${contrast('#ffffff', c).toFixed(2)}`);
    }
    assert.ok(need(theme, 'funnel-overlay'), `${theme} --funnel-overlay belum didefinisikan`);
  }
  assert.match(css, /\.funnel-rate\{[^}]*background:color-mix\(in srgb, var\(--funnel-overlay\) 24%, transparent\)/);
});

test('token heat/tile punya kontras AA dan app.js memakainya', () => {
  for (const theme of ['light', 'dark']) {
    for (const key of ['heat-fill', 'heat-risk']) {
      const c = need(theme, key);
      assert.ok(contrast('#ffffff', c) >= 4.5, `${theme} ${key} (${c}) kontras ${contrast('#ffffff', c).toFixed(2)}`);
    }
    assert.ok(need(theme, 'heat-ink'), `${theme} --heat-ink belum didefinisikan`);
  }
  assert.match(app, /var\(--heat-fill\)/);
  assert.match(app, /var\(--heat-risk\)/);
  assert.match(app, /var\(--heat-ink\)/);
  assert.ok(!/v\/max>\.6\?var\(--on-accent\)/.test(app), 'sel heat/tile tidak boleh bercabang ke putih berdasarkan rasio');
});

test('token teks sekunder light/dark memenuhi kontras minimum pada surface', () => {
  const keys = ['chart-tick', 'chart-muted', 'chart-axis', 'chart-label', 'chart-label2', 'chart-axis2', 'chart-value', 'chart-text', 'heat-text', 'tile-text'];
  for (const key of keys) {
    assert.ok(contrast(need('light', key), light.surface) >= 4.5, `light --${key} di surface: ${contrast(light[key], light.surface).toFixed(2)}`);
    assert.ok(contrast(need('dark', key), dark.surface) >= 4.5, `dark --${key} di surface: ${contrast(dark[key], dark.surface).toFixed(2)}`);
  }
});

test('teks UI yang sebelumnya pucat memakai --muted', () => {
  assert.match(css, /\.empty\{[^}]*color:var\(--muted\)/);
  assert.match(css, /\.funnel-head span\{[^}]*color:var\(--muted\)/);
  assert.match(css, /nav \.navgroup\{[^}]*color:var\(--muted\)/);
  assert.match(css, /\.funnel-stat small\{[^}]*color:var\(--text\)/);
});

test('form password punya field username tersembunyi untuk aksesibilitas', () => {
  assert.match(app, /autocomplete="username"/);
});

test('grid donut tidak overflow di layar 320px', () => {
  assert.match(app, /repeat\(auto-fit,minmax\(min\(125px,100%\),1fr\)\)/);
});

test('dialog dan tombol tutup punya atribut aksesibilitas', () => {
  assert.match(html, /<dialog id="modal"[^>]*aria-labelledby="modalTitle"/);
  assert.match(html, /id="closeModal"[^>]*title="Tutup"/);
});

test('tabel memakai scope kolom dan ikon dekoratif aria-hidden', () => {
  assert.match(app, /<th scope="col">/);
  assert.match(app, /<svg[^>]*aria-hidden="true"/);
});

test('reduced-motion dan print token lengkap', () => {
  assert.match(css, /@media \(prefers-reduced-motion: reduce\)\{[^}]*\*[^}]*transition-duration:\.001ms!important/);
  assert.match(css, /--success-text:#16765f/);
  assert.match(css, /--danger-text:#b42336/);
  assert.match(css, /print-color-adjust:exact/);
});

test('funnel good & wait memakai token kontras', () => {
  assert.match(css, /\.funnel-stat\.good\{[^}]*color:var\(--success-text\)/);
  assert.match(css, /\.funnel-drop\.wait\{[^}]*background:var\(--warning-soft\)/);
  assert.match(css, /\.funnel-drop small[^{]*\{[^}]*color:inherit/);
});

test('pesan bantuan tidak merujuk docs yang tidak ikut ke hub', () => {
  assert.ok(!app.includes('docs/PANDUAN-ONLINE.md'));
});

test('simpan hanya menampilkan toast sukses setelah save() berhasil', () => {
  assert.ok(!/save\(\);render\(\);toast\(/.test(app), 'masih ada save();render();toast() tanpa cek hasil');
  assert.ok(!/save\(\);refreshFilters\(\);toast\(/.test(app), 'masih ada save();refreshFilters();toast() tanpa cek hasil');
  assert.ok(!/refreshFilters\(true\);save\(\);toast\(/.test(app), 'hapus data masih toast sukses tanpa cek save');
  assert.ok(!/sample\(\);save\(\);toast\(/.test(app), 'muat contoh masih toast sukses tanpa cek save');
  for (const marker of ['Konfigurasi disimpan', 'Penyatuan SKU disimpan', 'Data contoh dimuat', 'Semua transaksi dihapus', 'HPP disimpan']) {
    const at = app.indexOf(marker);
    assert.ok(at > 0, 'marker toast hilang: ' + marker);
    const window = app.slice(Math.max(0, at - 260), at);
    assert.match(window, /(?:const|let) ok=await save\(\)/, `toast "${marker}" tidak menunggu hasil save()`);
  }
  const settlementAt = app.indexOf('baris pencairan dana diimpor');
  assert.match(app.slice(settlementAt - 160, settlementAt), /const ok=await save\(\);render\(\);if\(ok\)toast\(/);
});

test('auth saat simpan mengunci UI dan menghapus password lama', () => {
  const flush = app.slice(app.indexOf('async function nwbCloudFlush'), app.indexOf('async function save()'));
  assert.match(flush, /e&&e\.code==='auth'/, 'catch simpan tidak memeriksa error auth');
  assert.match(flush, /NWBCloud\.clearPassword\(\)/, 'password lama tidak dihapus saat auth gagal');
  assert.match(flush, /lockUI\(/, 'UI tidak dikunci saat auth gagal');
  assert.match(flush, /nwbCloudWaiters\.splice\(0\)\.forEach/, 'antrean simpan tersisa tidak di-reject saat auth gagal');
});

test('beforeunload melindungi simpan yang tertunda', () => {
  const at = app.indexOf("addEventListener('beforeunload'");
  assert.ok(at > 0, 'listener beforeunload hilang');
  const snippet = app.slice(at, at + 180);
  assert.match(snippet, /nwbCloudSaving/);
  assert.match(snippet, /nwbCloudWaiters\.length/);
});

test('timeout cloud mencakup pembacaan body respons', () => {
  const cloud = fs.readFileSync(path.join(dir, 'js', 'cloud.js'), 'utf8');
  const timerAt = cloud.indexOf('const timer = setTimeout');
  const jsonAt = cloud.indexOf('res.json()');
  const clearAt = cloud.indexOf('clearTimeout(timer)');
  assert.ok(timerAt > 0 && jsonAt > timerAt && clearAt > jsonAt, 'clearTimeout masih berjalan sebelum res.json()');
});

test('perbandingan tidak memperingatkan overlap saat tanggal kosong', () => {
  assert.match(app, /let overlap=!!\(c\.aS&&c\.aE&&c\.bS&&c\.bE\)&&c\.aS<=c\.bE&&c\.bS<=c\.aE;/);
});

test('print mereset token gelap dan menyembunyikan topbar standalone', () => {
  assert.match(css, /\.nwb-topbar\{display:none!important\}/);
  const printCss = css.slice(css.lastIndexOf('@media print'));
  assert.match(printCss, /--primary-ink:#cc0000/);
  assert.match(printCss, /--funnel-1:#245ca6;--funnel-2:#1d4ed8;--funnel-3:#0f766e;--funnel-4:#047857;--funnel-5:#17724e/);
});

test('navigasi embedded memakai dropdown per grup di desktop dan select di layar sempit', () => {
  assert.match(html, /<div id="pageMenus" class="page-menus" role="navigation" aria-label="Navigasi halaman NWB"><\/div>/);
  assert.match(html, /<select id="pageNav" class="page-nav" aria-label="Pilih halaman NWB"><\/select>/);
  assert.match(css, /body\.is-embedded \.page-menus\{display:flex\}/);
  assert.match(css, /body\.is-embedded \.page-nav\{display:none\}/);
  assert.match(css, /@media\(max-width:860px\)\{body\.is-embedded \.page-menus\{display:none\}body\.is-embedded \.page-nav\{display:block\}\}/);
  assert.match(app, /pm\.innerHTML=nav\.map/);
  assert.match(app, /class="page-menu-btn"[^']*aria-expanded="false"/);
  assert.match(app, /aria-controls="pageMenu/);
  assert.match(app, /aria-current/);
  assert.match(app, /e\.key==='Escape'/);
});

test('normalisasi Excel membuang item duplikat dalam pesanan yang sama', () => {
  const E = require(path.join(dir, 'js', 'engine.js'));
  const H = ['Order ID', 'Order Status', 'Created Time', 'Order Amount', 'Quantity', 'Seller SKU', 'Product Name', 'Variation'];
  const base = ['1001', 'Selesai', '2026-01-02 10:00:00', 100000, 1, 'SKU-A', 'Kaos', 'Merah'];
  const dup = ['1001', 'Selesai', '2026-01-02 10:00:00', 100000, 1, 'SKU-A', ' Kaos ', 'Merah'];
  const r = E.normalize([H, base, dup], 'dup.csv');
  assert.equal(r.orders.length, 1);
  assert.equal(r.orders[0].items.length, 1, 'baris item duplikat tidak boleh digandakan');
  assert.equal(r.diagnostics.rawQty, 1);
  assert.equal(r.diagnostics.duplicateItems, 1);
  assert.ok(r.diagnostics.warnings >= 1, 'duplikat item harus dilaporkan sebagai peringatan');
});

test('normalisasi Excel tetap menyimpan SKU atau variasi berbeda dalam satu pesanan', () => {
  const E = require(path.join(dir, 'js', 'engine.js'));
  const H = ['Order ID', 'Order Status', 'Created Time', 'Order Amount', 'Quantity', 'Seller SKU', 'Product Name', 'Variation'];
  const a = ['1001', 'Selesai', '2026-01-02 10:00:00', 200000, 1, 'SKU-A', 'Kaos', 'Merah'];
  const b = ['1001', 'Selesai', '2026-01-02 10:00:00', 200000, 1, 'SKU-A', 'Kaos', 'Biru'];
  const c = ['1001', 'Selesai', '2026-01-02 10:00:00', 200000, 1, 'SKU-B', 'Celana', 'Hitam'];
  const r = E.normalize([H, a, b, c], 'multi.csv');
  assert.equal(r.orders.length, 1);
  assert.equal(r.orders[0].items.length, 3);
  assert.equal(r.diagnostics.rawQty, 3);
  assert.equal(r.diagnostics.duplicateItems, 0);
});

test('merge lintas file dan impor ulang tidak menggandakan pesanan', () => {
  const E = require(path.join(dir, 'js', 'engine.js'));
  const H = ['Order ID', 'Order Status', 'Created Time', 'Order Amount', 'Quantity', 'Seller SKU', 'Product Name', 'Variation'];
  const row = ['2001', 'Selesai', '2026-02-01 09:00:00', 50000, 1, 'SKU-X', 'Topi', 'Hitam'];
  const a = E.normalize([H, row], 'a.csv');
  const b = E.normalize([H, row], 'b.csv');
  const cross = E.merge(a.orders, b.orders);
  assert.equal(cross.orders.length, 1);
  assert.equal(cross.stats.skipped, 1);
  const again = E.merge(cross.orders, b.orders);
  assert.equal(again.orders.length, 1);
  assert.equal(again.stats.skipped, 1);
});

test('kartu ekspor laporan tersusun satu baris di desktop', () => {
  const start = app.indexOf('function reports(');
  const end = app.indexOf('function settings(', start);
  const fn = app.slice(start, end);
  assert.ok(start > 0 && end > start, 'fungsi reports tidak ditemukan');
  assert.match(fn, /<div class="grid reports-grid">/, 'keempat kartu ekspor harus dalam satu grid');
  assert.equal((fn.match(/class="grid reports-grid"/g) || []).length, 1);
  for (const id of ['fullExport', 'rawExport', 'csvExport', 'printReport']) assert.ok(fn.includes(`id="${id}"`), 'tombol hilang: ' + id);
  assert.match(css, /\.grid\.reports-grid\{grid-template-columns:repeat\(4,minmax\(0,1fr\)\)\}/);
  assert.match(css, /\.reports-grid>\.card\{display:flex;flex-direction:column\}/);
  assert.match(css, /\.reports-grid>\.card>\.primary\{margin-block-start:auto;align-self:flex-start\}/);
  assert.match(css, /@media\(max-width:1000px\)\{\.grid\.reports-grid\{grid-template-columns:repeat\(2,minmax\(0,1fr\)\)\}\}/);
  assert.match(css, /@media\(max-width:560px\)\{\.grid\.reports-grid\{grid-template-columns:1fr\}\}/);
});

test('segmen donut digambar dengan rotasi masing-masing tanpa dashoffset negatif', () => {
  const start = app.indexOf('function donut(');
  const end = app.indexOf('function series(', start);
  const fn = app.slice(start, end);
  assert.ok(start > 0 && end > start, 'fungsi donut tidak ditemukan');
  assert.ok(!/stroke-dashoffset/.test(fn), 'donut tidak boleh memakai dashoffset negatif');
  assert.match(fn, /angle=-90\+offset\/C\*360/);
  assert.match(fn, /stroke-dasharray="'\+len\+' '\+\(C-len\)/);
  assert.match(fn, /C-len<\.001\?''/);
});

test('panduan unduh menghitung mulai dari order terakhir + 1 hari', () => {
  const start = app.indexOf('function downloadGuide(');
  const end = app.indexOf('function downloadPanel(', start);
  assert.ok(start > 0 && end > start, 'fungsi downloadGuide/downloadPanel tidak ditemukan');
  const E = require(path.join(dir, 'js', 'engine.js'));
  const range = orders => { const days = orders.map(o => o.created.day).sort(); return [days[0] || '', days.at(-1) || '']; };
  const fn = new Function('range', 'E', app.slice(start, end) + ';return downloadGuide;')(range, E);
  const orders = [{ created: { day: '2026-10-05' } }, { created: { day: '2026-11-30' } }, { created: { day: '2026-09-01' } }];
  const g = fn(orders, '2026-12-22');
  assert.equal(g.first, '2026-09-01');
  assert.equal(g.last, '2026-11-30');
  assert.equal(g.next, '2026-12-01');
  assert.equal(g.fresh, true);
  assert.equal(g.from, '2026-12-01');
  assert.equal(g.to, '2026-12-22');
  const today = fn(orders, '2026-11-30');
  assert.equal(today.next, '2026-12-01');
  assert.equal(today.fresh, false);
  assert.equal(today.from, '2026-11-30');
  assert.equal(today.to, '2026-11-30');
  const empty = fn([], '2026-12-22');
  assert.equal(empty.empty, true);
  assert.equal(empty.last, '');
});

test('UI menampilkan order terakhir database dan panduan tanggal unduh', () => {
  assert.match(html, /id="latestLabel"/);
  assert.match(app, /latestLabel/);
  assert.match(app, /Panduan unduh data terbaru/);
  assert.match(app, /Order terakhir di database/);
  assert.match(app, /Mulai unduh marketplace/);
  assert.match(app, /downloadPanel\(\)/);
  assert.match(app, /function downloadHint\(/);
  assert.match(app, /Data terakhir di database:/);
});

test('pratinjau impor menghitung duplikat antar file yang diunggah bersamaan', () => {
  assert.match(app, /cross\.skipped\+=r\.stats\.skipped/);
  assert.match(app, /merge\.stats\.skipped\+=cross\.skipped/);
  assert.match(app, /p\.crossStats=cross/);
});
