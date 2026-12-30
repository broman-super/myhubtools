// Regresi Kalkulator Harga Jual: rumus biaya, harga rekomendasi, dan laba.
// Jalankan: node --test "tests/*.test.js"
'use strict';
const fs = require('fs');
const path = require('path');

const html = fs.readFileSync(path.join(__dirname, '..', 'Productive', 'kalkulator-harga-jual', 'index.html'), 'utf8');
const scripts = [...html.matchAll(/<script>([\s\S]*?)<\/script>/g)].map(m => m[1]);
const src = scripts.find(s => s.includes('const F ='));
if (!src) { console.error('FAIL: blok script kalkulator tidak ditemukan'); process.exit(1); }

function el(id) {
  return {
    id, value: '', textContent: '', innerHTML: '', className: '', inputMode: '',
    style: {}, dataset: {}, checked: false, type: 'text',
    setAttribute() {}, addEventListener() {}, setSelectionRange() {}
  };
}
const els = {};
['bTp', 'bSp', 'mSrp', 'mMar', 'hpp', 'sell', 'tType', 'target', 'opPct', 'opRp', 'fees', 'label', 'price', 'summary', 'detail', 'rowPrice', 'rowTarget']
  .forEach(id => { els[id] = el(id); });
const documentStub = {
  getElementById(id) { return els[id] || (els[id] = el(id)); },
  querySelector() { return { addEventListener() {} }; },
  querySelectorAll() { return []; },
  body: { className: '' }
};
const windowStub = { self: 1, top: 1 };
const api = new Function('document', 'window', src + '\nreturn { F, V, costs, profit, solve, setP(x) { p = x; } };')(documentStub, windowStub);

let pass = 0, fail = 0;
function eq(actual, expected, label) {
  const a = JSON.stringify(actual), e = JSON.stringify(expected);
  if (a === e) pass++;
  else { fail++; console.error('FAIL ' + label + ': expected ' + e + ', got ' + a); }
}
function near(actual, expected, tol, label) {
  if (Math.abs(actual - expected) <= tol) pass++;
  else { fail++; console.error('FAIL ' + label + ': expected ' + expected + ' ± ' + tol + ', got ' + actual); }
}

// 1. Tokopedia default: rekomendasi harga harus menghasilkan laba ≈ target Rp45.000.
api.setP('tp');
const priceTp = api.solve();
eq(typeof priceTp, 'number', 'Tokopedia solve mengembalikan harga');
near(api.profit(priceTp, true), 45000, 1, 'Tokopedia laba ≈ target 45.000');
const costTp = Object.fromEntries(api.costs(priceTp, true));
eq(costTp['Harga Pokok Penjualan (HPP)'], 60000, 'Tokopedia HPP masuk biaya');
near(costTp['Biaya operasional'], priceTp * 0.31, 0.01, 'Tokopedia biaya operasional 31% dari harga');
eq(api.F.tp.length, 6, 'Tokopedia punya 6 baris biaya');

// 2. Shopee default (laba tanpa biaya bersyarat vs dengan biaya bersyarat).
api.setP('sp');
near(api.profit(650000, true), 61690, 1, 'Shopee laba bersih dengan biaya bersyarat');
near(api.profit(650000, false), 155875, 1, 'Shopee laba tanpa biaya bersyarat');
const costSp = Object.fromEntries(api.costs(650000, true));
near(costSp['Gratis Ongkir XTRA'], 60000, 0.01, 'Shopee biaya di-cap maks 60.000');
near(costSp['AMS / afiliasi (+PPN 11%)'], 650000 * 0.09 * 1.11, 0.01, 'Shopee AMS dikali PPN 11%');
near(costSp['Biaya proses pesanan'], 1250, 0.01, 'Shopee biaya proses pesanan tetap');

// 3. Target persentase: laba ≈ persen dari harga jual.
api.setP('tp');
api.V.tp.tType = 'pct';
api.V.tp.target = 10;
api.V.tp.opPct = 10;
const pricePct = api.solve();
eq(typeof pricePct, 'number', 'target % solve mengembalikan harga');
near(api.profit(pricePct, true), pricePct * 0.10, 2, 'laba ≈ 10% dari harga jual');

// 4. Target mustahil (biaya >= harga) -> null (UI menampilkan "Tidak tercapai").
api.V.tp.tType = 'rp';
api.V.tp.opPct = 100;
eq(api.solve(), null, 'target tidak tercapai saat biaya operasional 100%');

console.log((fail === 0 ? 'PASS' : 'FAIL') + ' kalkulator-harga-jual: ' + pass + ' pass, ' + fail + ' fail');
if (fail) process.exit(1);
