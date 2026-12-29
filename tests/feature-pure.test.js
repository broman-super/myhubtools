// RH-13: tes fungsi murni modul Faktur, Retur, dan Outbound (tanpa framework).
// Jalankan: node --test "tests/*.test.js"
'use strict';
const fs = require('fs');
const path = require('path');

function readScript(file, marker) {
  const html = fs.readFileSync(path.join(__dirname, '..', file), 'utf8');
  const scripts = [...html.matchAll(/<script[^>]*>([\s\S]*?)<\/script>/g)].map(m => m[1]);
  const src = scripts.find(s => s.includes(marker));
  if (!src) throw new Error('blok script tidak ditemukan: ' + file + ' (' + marker + ')');
  return src;
}

// Ekstrak deklarasi fungsi top-level berdasarkan indentasi baris pembuka + penutup.
function extractFn(source, name) {
  const re = new RegExp('function\\s+' + name + '\\s*\\(');
  const m = re.exec(source);
  if (!m) throw new Error('fungsi tidak ditemukan: ' + name);
  const lineStart = source.lastIndexOf('\n', m.index) + 1;
  let lineEnd = source.indexOf('\n', m.index);
  if (lineEnd < 0) lineEnd = source.length;
  const firstLine = source.slice(lineStart, lineEnd);
  if (/\}\s*$/.test(firstLine)) return firstLine;
  const indent = firstLine.match(/^\s*/)[0];
  let idx = lineEnd + 1;
  while (idx < source.length) {
    const nl = source.indexOf('\n', idx);
    const end = nl < 0 ? source.length : nl;
    let line = source.slice(idx, end);
    if (line.endsWith('\r')) line = line.slice(0, -1);
    if (line === indent + '}' || /^\s*\}\s*$/.test(line) && line.startsWith(indent + '}')) {
      return source.slice(lineStart, end);
    }
    idx = end + 1;
  }
  throw new Error('penutup tidak ketemu: ' + name);
}

let pass = 0, fail = 0;
function eq(actual, expected, label) {
  const a = JSON.stringify(actual), e = JSON.stringify(expected);
  if (a === e) pass++;
  else { fail++; console.error('FAIL ' + label + ': expected ' + e + ', got ' + a); }
}
function sandbox(file, marker, names, params) {
  const src = readScript(file, marker);
  const code = names.map(n => extractFn(src, n)).join('\n');
  const argNames = Object.keys(params || {});
  const argVals = argNames.map(k => params[k]);
  const fn = Function.apply(null, argNames.concat([code + '\nreturn { ' + names.join(', ') + ' };']));
  return fn.apply(null, argVals);
}

// ── Faktur Penjualan: perhitungan uang & validasi ──────────
const faktur = sandbox('Productive/faktur-penjualan/Index.html', 'function hitungFaktur',
  ['roundRp', 'hitungFaktur', 'diskonPersen', 'sanitizeTelp', 'esc'],
  { CONFIG_FAKTUR: { ppnPersen: 11 } });
const f1 = faktur.hitungFaktur([{ produk: 'Classic', qty: 2, harga: 185000, diskon: 5.1 }], 10000);
eq(f1.rows[0].jumlah, 351130, 'hitungFaktur jumlah baris (qty x harga x (1-diskon))');
eq(f1.subtotal, 351130, 'hitungFaktur subtotal');
eq(f1.ppn, 38624, 'hitungFaktur PPN 11% dibulatkan');
eq(f1.total, 399754, 'hitungFaktur total = subtotal + ppn + ongkir');
eq(f1.diskonTotal, 18870, 'hitungFaktur total diskon nominal');
const f2 = faktur.hitungFaktur([{ produk: 'X', qty: 1.9, harga: -5, diskon: 150 }], -100);
eq(f2.rows[0].qty, 1, 'hitungFaktur qty desimal dibulatkan ke bawah (min 0)');
eq(f2.rows[0].harga, 0, 'hitungFaktur harga negatif jadi 0');
eq(f2.rows[0].diskonP, 100, 'hitungFaktur diskon dijepit 0..100');
eq(f2.ongkir, 0, 'hitungFaktur ongkir negatif jadi 0');
const f3 = faktur.hitungFaktur([], 0);
eq([f3.subtotal, f3.ppn, f3.total], [0, 0, 0], 'hitungFaktur tanpa item = 0');
eq(faktur.diskonPersen(200000, 235000), 14.9, 'diskonPersen Waterproof 14.9%');
eq(faktur.diskonPersen(185000, 195000), 5.1, 'diskonPersen Classic 5.1%');
eq(faktur.diskonPersen(200000, 200000), 0, 'diskonPersen harga sama = 0');
eq(faktur.diskonPersen(0, 100), 0, 'diskonPersen harga jual 0 = 0');
eq(faktur.sanitizeTelp('+62 813-2856-7221'), '+6281328567221', 'sanitizeTelp menyimpan + di depan');
eq(faktur.sanitizeTelp('0812abc345'), '0812345', 'sanitizeTelp buang non-angka');
eq(faktur.esc('<a href="x">&'), '&lt;a href=&quot;x&quot;&gt;&amp;', 'faktur esc HTML');

// ── Retur Tracker: format tanggal & pencocokan ekspedisi ───
const configEkspedisi = [
  { regex: '^JNE', name: 'JNE' },
  { regex: '([', name: 'RegexRusak' },
  { regex: '^SPX', name: 'Shopee' }
];
const retur = sandbox('Productive/retur-track/retur-track.html', 'function matchRegex',
  ['fmt2', 'toDateStr', 'toTimeStr', 'matchRegex'],
  { configEkspedisi });
eq(retur.fmt2(5), '05', 'retur fmt2(5)');
eq(retur.toDateStr(new Date(2026, 0, 5)), '2026-01-05', 'retur toDateStr');
eq(retur.toTimeStr(new Date(2026, 0, 5, 7, 8, 9)), '07:08:09', 'retur toTimeStr');
eq(retur.matchRegex('SPX123456'), 'Shopee', 'retur matchRegex lewati regex invalid');
eq(retur.matchRegex('JNE999'), 'JNE', 'retur matchRegex cocok');
eq(retur.matchRegex('ABC123'), null, 'retur matchRegex tidak cocok = null');

// ── Pendataan Paket: pecah waktu & escape HTML ──────────────
const outbound = sandbox('Productive/outbound-track/outbound-track.html', 'function pecahWaktu',
  ['pecahWaktu', 'escHtml']);
eq(outbound.pecahWaktu('12/28/2026, 10:30:00'), { tgl: '12/28/2026', jam: '10:30:00' }, 'pecahWaktu pemisah koma');
eq(outbound.pecahWaktu('12/28/2026 10:30:00'), { tgl: '12/28/2026', jam: '10:30:00' }, 'pecahWaktu pemisah spasi');
eq(outbound.pecahWaktu(''), { tgl: '-', jam: '-' }, 'pecahWaktu kosong');
eq(outbound.escHtml('<b>"x"&\'</b>'), '&lt;b&gt;&quot;x&quot;&amp;&#39;&lt;/b&gt;', 'outbound escHtml');

// ── Resi Generator: validasi form & telepon ─────────────────
const toastLog = [];
const resi = sandbox('Productive/resi-generator/Index.html', 'function validatePhone',
  ['validatePhone', 'validate'],
  { showToast: function (msg) { toastLog.push(msg); }, senderMode: 'reseller' });
const telEl = { value: '0812-abc+ext' };
resi.validatePhone(telEl);
eq(telEl.value, '0812-+', 'resi validatePhone buang karakter non angka/+/-');
const dValid = { namaPengirim: 'A', alamatPengirim: 'B', namaPenerima: 'C', alamatPenerima: 'D', produk: [{ nama: 'X' }] };
eq(resi.validate(dValid), true, 'resi validate data lengkap lolos');
eq(resi.validate(Object.assign({}, dValid, { namaPengirim: '' })), false, 'resi validate pengirim kosong ditolak');
eq(resi.validate(Object.assign({}, dValid, { produk: [] })), false, 'resi validate tanpa produk ditolak');
eq(toastLog.length > 0, true, 'resi validate menampilkan toast saat gagal');

console.log((fail ? 'FAIL' : 'OK') + ': ' + pass + ' pass, ' + fail + ' fail — fungsi murni Faktur/Retur/Outbound/Resi');
process.exit(fail ? 1 : 0);
