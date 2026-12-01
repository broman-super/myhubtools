// Whitelist kolom share publik — cegah kolom baru di sheet ikut terkirim lewat link.
// Jalankan: node --test "tests/*.test.js"
'use strict';
const fs = require('fs');
const path = require('path');

const gs = fs.readFileSync(path.join(__dirname, '..', 'gas', 'code-taskschedule.gs'), 'utf8');
const m = gs.match(/function pickShareRow_\([\s\S]*?\n\}/);
if (!m) { console.error('FAIL: pickShareRow_ tidak ditemukan'); process.exit(1); }
const pickShareRow_ = new Function(m[0] + '\nreturn pickShareRow_;')();

let pass = 0, fail = 0;
function eq(actual, expected, label) {
  const a = JSON.stringify(actual), e = JSON.stringify(expected);
  if (a === e) { pass++; }
  else { fail++; console.error('FAIL ' + label + ': expected ' + e + ', got ' + a); }
}

const row = { id: 'T1', nama: 'Rapat', mulai: '2026-11-02', selesai: '2026-11-02', rahasia: 'jangan-bocor', catatan_internal: 'x' };
eq(pickShareRow_(row, ['id', 'nama', 'mulai', 'selesai']),
  { id: 'T1', nama: 'Rapat', mulai: '2026-11-02', selesai: '2026-11-02' }, 'kolom di luar whitelist dibuang');
eq(pickShareRow_(row, ['id', 'tidak_ada']), { id: 'T1' }, 'kolom yang tidak ada tidak dibuat undefined');

console.log((fail ? 'FAIL' : 'OK') + ': ' + pass + ' pass, ' + fail + ' fail — whitelist share');
process.exit(fail ? 1 : 0);
