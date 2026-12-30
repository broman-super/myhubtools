// Regresi Kalkulator Harga Jual: rumus biaya, harga rekomendasi, dan laba.
// Jalankan: node --test "tests/*.test.js"
'use strict';
const fs = require('fs');
const path = require('path');

const html = fs.readFileSync(path.join(__dirname, '..', 'Productive', 'kalkulator-harga-jual', 'index.html'), 'utf8');
const scripts = [...html.matchAll(/<script>([\s\S]*?)<\/script>/g)].map(m => m[1]);
const src = scripts.find(s => s.includes('const F ='));
if (!src) { console.error('FAIL: blok script kalkulator tidak ditemukan'); process.exit(1); }

let inputHandler = null;
function el(id) {
  return {
    id, value: '', textContent: '', innerHTML: '', className: '', inputMode: '',
    style: {}, dataset: {}, checked: false, type: 'text',
    setAttribute() {}, addEventListener() {}, setSelectionRange() {}
  };
}
const els = {};
['bTp', 'bSp', 'mSrp', 'mMar', 'hpp', 'sell', 'tType', 'target', 'opPct', 'opRp', 'fees', 'label', 'price', 'summary', 'detail', 'costCard', 'rowPrice', 'rowTarget']
  .forEach(id => { els[id] = el(id); });
const documentStub = {
  getElementById(id) { return els[id] || (els[id] = el(id)); },
  querySelector() { return { addEventListener(evt, fn) { if (evt === 'input') inputHandler = fn; } }; },
  querySelectorAll() { return []; },
  body: { className: '' }
};
const windowStub = { self: 1, top: 1 };
const api = new Function('document', 'window', src + '\nreturn { F, V, num, costs, profit, solve, draw, calc, setP(x) { p = x; } };')(documentStub, windowStub);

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

// 0. Default produk kosong; biaya platform non-aktif tidak menampilkan input.
eq(api.V.tp.hpp, '', 'default HPP Tokopedia kosong');
eq(api.V.tp.target, '', 'default target Tokopedia kosong');
eq(api.V.tp.sell, '', 'default harga jual Tokopedia kosong');
eq(els.fees.innerHTML.includes('fee-off'), true, 'biaya non-aktif memakai placeholder Rp ,-');
eq(api.F.tp[4][3], 0, 'default Program pemasaran lainnya non-aktif');
api.draw();
const beforeToggle = els.fees.innerHTML;
eq(/data-i="4"[^>]*data-k="1"/.test(beforeToggle), false, 'baris non-aktif tidak punya input persen');
const offToggle = { type: 'checkbox', checked: false, value: 'on', dataset: { i: '0', k: '3' } };
inputHandler({ target: offToggle });
eq(api.F.tp[0][3], false, 'checkbox non-aktif tersimpan');
eq(/data-i="0"[^>]*data-k="1"/.test(els.fees.innerHTML), false, 'baris yang dinonaktifkan menyembunyikan input persen');
eq(els.fees.innerHTML.includes('fee-off'), true, 'baris yang dinonaktifkan menampilkan placeholder');
const onToggle = { type: 'checkbox', checked: true, value: 'on', dataset: { i: '0', k: '3' } };
inputHandler({ target: onToggle });
eq(api.F.tp[0][3], true, 'checkbox aktif kembali tersimpan');
eq(/data-i="0"[^>]*data-k="1"/.test(els.fees.innerHTML), true, 'baris yang diaktifkan menampilkan input persen');

// 1. Tokopedia: rekomendasi harga harus menghasilkan laba ≈ target Rp45.000.
api.setP('tp');
Object.assign(api.V.tp, { hpp: '60000', target: '45000', tType: 'rp', opPct: '31', opRp: '0', roi: '15' });
const priceTp = api.solve();
eq(typeof priceTp, 'number', 'Tokopedia solve mengembalikan harga');
near(api.profit(priceTp, true), 45000, 1, 'Tokopedia laba ≈ target 45.000');
const costTp = Object.fromEntries(api.costs(priceTp, true));
eq(costTp['Harga Pokok Penjualan (HPP)'], 60000, 'Tokopedia HPP masuk biaya');
near(costTp['Biaya operasional'], priceTp * 0.31, 0.01, 'Tokopedia biaya operasional 31% dari harga');
eq(api.F.tp.length, 6, 'Tokopedia punya 6 baris biaya');

// 2. Shopee (laba tanpa biaya bersyarat vs dengan biaya bersyarat).
api.setP('sp');
Object.assign(api.V.sp, { hpp: '350000', sell: '650000', opPct: '0', opRp: '0', proc: '1250', roi: '0' });
els.mMar.onclick();
eq(els.costCard.hidden, false, 'kartu Total biaya tampil saat hasil terisi');
eq(els.detail.innerHTML.includes('Total biaya'), true, 'rincian biaya dirender terpisah dari kartu hasil');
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

// 5. Regresi input terformat: ketik "60.000" di HPP harus tersimpan 60000, bukan 60.
api.setP('tp');
api.V.tp.opPct = 31;
api.V.tp.tType = 'rp';
const hppInput = els.hpp;
hppInput.value = '60.000';
hppInput.dataset = {};
inputHandler({ target: hppInput });
eq(api.num(api.V.tp.hpp), 60000, 'input HPP terformat ribuan tersimpan 60000 (bukan 60)');
// Mode Cek margin laba: harga jual 650.000, HPP 350.000, tanpa biaya lain -> laba 300.000.
api.setP('sp');
Object.assign(api.V.sp, { hpp: '350000', sell: '650000', opPct: '0', opRp: '0', proc: '0', roi: '0' });
api.F.sp.forEach(f => { if (f[0] !== 'Biaya proses pesanan') f[3] = 0; });
api.V.sp.proc = '0';
near(api.profit(api.num(api.V.sp.sell), true), 300000, 100, 'Cek margin laba: 650.000 - HPP 350.000 = 300.000');
const sellInput = els.sell;
sellInput.value = '650.000';
sellInput.dataset = {};
inputHandler({ target: sellInput });
eq(api.num(api.V.sp.sell), 650000, 'input harga jual terformat ribuan tersimpan 650000');
const feeMaxInput = els.feesMax || (els.feesMax = el('feesMax'));
feeMaxInput.value = '20.000';
feeMaxInput.dataset = { i: '0', k: '2' };
inputHandler({ target: feeMaxInput });
eq(api.F.sp[0][2], 20000, 'input maksimum biaya terformat tersimpan 20000');

console.log((fail === 0 ? 'PASS' : 'FAIL') + ' kalkulator-harga-jual: ' + pass + ' pass, ' + fail + ' fail');
if (fail) process.exit(1);
