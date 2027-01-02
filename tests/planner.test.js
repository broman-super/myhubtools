// C12: harness mini TaskSpace — ekstrak fungsi murni dari taskschedule.html, jalankan asersi.
// Jalankan: node tests/planner.test.js  (exit 1 bila gagal; tanpa framework)
'use strict';
const fs = require('fs');
const path = require('path');

const html = fs.readFileSync(path.join(__dirname, '..', 'Productive', 'planner', 'taskschedule.html'), 'utf8');
const scripts = [...html.matchAll(/<script>([\s\S]*?)<\/script>/g)].map(m => m[1]);
const src = scripts.find(s => s.includes('function normDate'));
if (!src) { console.error('FAIL: blok <script> utama tidak ditemukan'); process.exit(1); }

// Ekstrak deklarasi fungsi top-level (indent 4 spasi; satu-liner langsung berakhir '}')
function extractFn(source, name) {
  const re = new RegExp('function ' + name + '\\s*\\(');
  const m = re.exec(source);
  if (!m) throw new Error('fungsi tidak ditemukan: ' + name);
  const lineStart = source.lastIndexOf('\n', m.index) + 1;
  let lineEnd = source.indexOf('\n', m.index);
  if (lineEnd < 0) lineEnd = source.length;
  const firstLine = source.slice(lineStart, lineEnd);
  if (/\}\s*$/.test(firstLine)) return firstLine;
  let idx = lineEnd + 1;
  while (idx < source.length) {
    const nl = source.indexOf('\n', idx);
    const end = nl < 0 ? source.length : nl;
    if (/^\s{4}\}\s*$/.test(source.slice(idx, end))) return source.slice(lineStart, end);
    idx = end + 1;
  }
  throw new Error('penutup tidak ketemu: ' + name);
}

const MONTHS_ID = ['Januari', 'Februari', 'Maret', 'April', 'Mei', 'Juni', 'Juli', 'Agustus', 'September', 'Oktober', 'November', 'Desember'];
const CHANNELS = {};
// data uji untuk normalizeAll_ — S diikat per-call, isi sejak awal
const S = {
  tasks: [{ nama: 'T1', mulai: '2026-02-01', deskripsi: 'd', warna: '#123456' }],
  events: [{ nama: 'E1', mulai: '2026-02-02', selesai: '2026-02-03' }],
  reminders: [{ nama: 'R1', mulai: '2026-02-04' }]
};

const NAMES = ['pad', 'dateStr', 'normDate', 'formatShortDate', 'esc', 'isCampaignLike', 'hexToRgbArr', 'sortByUrutan', 'normalizeAll_', 'getWeekNumber', 'shareSlugFromHash', 'descHtml_', 'descPlain_', 'taskAgeDays_', 'normCampaignTitle_', 'groupCampaignsByTitle_', 'campaignDateRanges_'];
const code = NAMES.map(n => extractFn(src, n)).join('\n');
const f = new Function('MONTHS_ID', 'CHANNELS', 'S', code + '\nreturn { ' + NAMES.join(', ') + ' };')(MONTHS_ID, CHANNELS, S);

let pass = 0, fail = 0;
function eq(actual, expected, label) {
  const a = JSON.stringify(actual), e = JSON.stringify(expected);
  if (a === e) { pass++; }
  else { fail++; console.error('FAIL ' + label + ': expected ' + e + ', got ' + a); }
}

eq(f.pad(7), '07', 'pad(7)');
eq(f.pad(12), 12, 'pad(12)');
eq(f.dateStr(new Date(2026, 0, 5)), '2026-01-05', 'dateStr');
eq(f.normDate(''), '', 'normDate kosong');
eq(f.normDate('2026-10-15'), '2026-10-15', 'normDate polos');
eq(f.normDate('2026-10-15T10:00:00.000'), '2026-10-15', 'normDate ISO lokal (tanpa Z = tanpa geser TZ)');
eq(f.formatShortDate('2026-10-15'), '15 Okt', 'formatShortDate');
eq(f.esc('a<b&"c"'), 'a&lt;b&amp;&quot;c&quot;', 'esc');
eq(f.isCampaignLike({ title: 'IG | Konten feed' }), true, 'isCampaignLike prefix IG');
eq(f.isCampaignLike({ title: 'Rapat mingguan' }), false, 'isCampaignLike bukan campaign');
eq(f.hexToRgbArr('#ff8800'), [255, 136, 0], 'hexToRgbArr');

// sortByUrutan: kosong/'' → 1e9 (belakang), stabil
eq(f.sortByUrutan([{ id: 'a' }, { id: 'b', urutan: 2 }, { id: 'c', urutan: 1 }, { id: 'd', urutan: '' }]).map(x => x.id),
  ['c', 'b', 'a', 'd'], 'sortByUrutan urut + kosong di belakang');

// normalizeAll_: row sheet lama (key Indonesia) → field standar
f.normalizeAll_();
eq(S.tasks[0].title, 'T1', 'normalizeAll_ task.title');
eq(S.tasks[0].date, '2026-02-01', 'normalizeAll_ task.date');
eq(S.tasks[0].color, '#123456', 'normalizeAll_ task.color');
eq(S.tasks[0].enddate, '2026-02-01', 'normalizeAll_ task.enddate fallback ke date');
eq(S.events[0].title, 'E1', 'normalizeAll_ event.title');
eq(S.events[0].enddate, '2026-02-03', 'normalizeAll_ event.enddate');
eq(S.reminders[0].title, 'R1', 'normalizeAll_ reminder.title');
eq(S.reminders[0].date, '2026-02-04', 'normalizeAll_ reminder.date');

// getWeekNumber: 2026-01-01 jatuh Kamis → minggu 1
eq(f.getWeekNumber(new Date(2026, 0, 1)), 1, 'getWeekNumber 2026-01-01');

// shareSlugFromHash: parse hash share mode (#ss-<slug>)
eq(f.shareSlugFromHash('#ss-campaign-oct2026'), 'ss-campaign-oct2026', 'shareSlugFromHash valid');
eq(f.shareSlugFromHash('#productive/planner'), '', 'shareSlugFromHash hash tool lama diabaikan');
eq(f.shareSlugFromHash(''), '', 'shareSlugFromHash kosong');
eq(f.shareSlugFromHash('#ss-Campaign'), '', 'shareSlugFromHash huruf besar ditolak');
eq(f.shareSlugFromHash('#ss-a b'), '', 'shareSlugFromHash spasi ditolak');

// descHtml_ / descPlain_: format ringan deskripsi (tebal, miring, list, panah)
eq(f.descHtml_('**tebal** dan *miring*'), '<strong>tebal</strong> dan <em>miring</em>', 'descHtml_ tebal + miring');
eq(f.descHtml_('<img src=x onerror=alert(1)>'), '&lt;img src=x onerror=alert(1)&gt;', 'descHtml_ escape XSS');
eq(f.descHtml_('20*30*40'), '20*30*40', 'descHtml_ ukuran bertanda kali tidak jadi miring');
eq(f.descHtml_('  * item'), '  \u2022 item', 'descHtml_ list berspasi depan jadi titik');
eq(f.descPlain_('**tebal** *miring*'), 'tebal miring', 'descPlain_ buang marker');
eq(f.descPlain_('20*30*40'), '20*30*40', 'descPlain_ ukuran bertanda kali utuh');

// taskAgeDays_: usia task dari tanggal mulai (tanggal lokal, bukan UTC string)
const _now = new Date();
function _isoOffset(offset) {
  const d = new Date(_now.getFullYear(), _now.getMonth(), _now.getDate() + offset);
  return d.getFullYear() + '-' + String(d.getMonth() + 1).padStart(2, '0') + '-' + String(d.getDate()).padStart(2, '0');
}
eq(f.taskAgeDays_(_isoOffset(-30)), 30, 'taskAgeDays_ 30 hari');
eq(f.taskAgeDays_(_isoOffset(0)), 0, 'taskAgeDays_ hari ini');
eq(f.taskAgeDays_(_isoOffset(5)), -5, 'taskAgeDays_ tanggal masa depan negatif');
eq(f.taskAgeDays_(''), null, 'taskAgeDays_ tanpa tanggal');

// Grup campaign lintas tanggal (judul sama = satu grup; tanggal unik)
eq(f.normCampaignTitle_('  TT |  LIVE   Festival '), 'tt | live festival', 'normCampaignTitle_ rapikan spasi & case');
const campItems = [
  { id: 'c1', type: 'campaign', title: 'TT | LIVE Festival', description: 'Periode 5 Jan', date: '2027-01-05', enddate: '2027-01-05' },
  { id: 'c2', type: 'campaign', title: 'tt |  live festival', description: 'Periode 12 Jan', date: '2027-01-12', enddate: '2027-01-12' },
  { id: 'c3', type: 'campaign', title: 'TT | LIVE Festival', description: 'Periode 12 Jan', date: '2027-01-12', enddate: '2027-01-12' },
  { id: 'c4', type: 'campaign', title: 'SP | RABU SERU', description: 'Diskon', date: '2027-01-06', enddate: '2027-01-06' },
  { id: 't1', type: 'task', title: 'TT | LIVE Festival', description: 'bukan campaign', date: '2027-01-05' }
];
const campGroups = f.groupCampaignsByTitle_(campItems);
eq(campGroups.length, 2, 'groupCampaignsByTitle_ gabung judul campaign sama lintas tanggal');
eq(campGroups[0].key, 'tt | live festival', 'groupCampaignsByTitle_ key ternormalisasi');
eq(campGroups[0].items.map(x => x.id), ['c1', 'c2', 'c3'], 'groupCampaignsByTitle_ urut tanggal & abaikan non-campaign');
eq(f.campaignDateRanges_(campGroups[0].items), [{ start: '2027-01-05', end: '2027-01-05' }, { start: '2027-01-12', end: '2027-01-12' }], 'campaignDateRanges_ unik per rentang tanggal');
eq(f.campaignDateRanges_([{ date: '2027-01-12', enddate: '2027-01-15' }, { date: '2027-01-12', enddate: '2027-01-15' }, { date: '2027-01-12', enddate: '2027-01-13' }]), [{ start: '2027-01-12', end: '2027-01-15' }, { start: '2027-01-12', end: '2027-01-13' }], 'campaignDateRanges_ dedupe rentang sama');
eq(/printTimelineView[\s\S]*groupCampaignsByTitle_/.test(html), true, 'printTimelineView memakai groupCampaignsByTitle_');
eq(/buildDetailDateHtml_[\s\S]*campaignDateRanges_/.test(html), true, 'detail campaign memakai campaignDateRanges_');

// RH-06: cache hari libur per tahun (tahan offline) + fetch ditunggu pastikanLibur_
const LIBUR_FNS = ['pad', 'parseDateOnly_', 'ymd_', 'isHariLibur_', 'nextHariKerja_', 'selisihHari_', 'tanggalPlus_', 'fetchHolidays', 'pastikanLibur_', 'geserRepsLibur_'];
const liburCode = LIBUR_FNS.map(n => extractFn(src, n)).join('\n');
function liburSandbox(opts) {
  const store = Object.assign({}, opts.store || {});
  const localStorageStub = {
    getItem: k => (k in store ? store[k] : null),
    setItem: (k, v) => { store[k] = String(v); }
  };
  const holidaysCache = {};
  const fetchedYears = new Set();
  const holidayPromises = {};
  const warns = [];
  const sandboxConsole = { warn: function () { warns.push(Array.prototype.join.call(arguments, ' ')); } };
  const api = new Function('localStorage', 'fetch', 'renderAll', 'console', 'holidaysCache', 'fetchedYears', 'holidayPromises',
    liburCode + '\nreturn { fetchHolidays, pastikanLibur_, nextHariKerja_, geserRepsLibur_, isHariLibur_ };'
  )(localStorageStub, opts.fetch || (() => Promise.reject(new Error('offline'))), () => {}, sandboxConsole, holidaysCache, fetchedYears, holidayPromises);
  return { api, store, holidaysCache, warns };
}

(async function () {
  // 1. Offline + cache tahun itu ada: libur tetap dikenali dan tanggal digeser.
  const s1 = liburSandbox({
    store: { ts_holidays_2026: JSON.stringify([{ date: '2026-08-17', name: 'HUT RI' }]) },
    fetch: () => Promise.reject(new Error('offline'))
  });
  await s1.api.fetchHolidays(2026);
  eq(s1.api.isHariLibur_('2026-08-17'), true, 'cache libur: 17 Agustus dikenali saat offline');
  eq(s1.api.nextHariKerja_('2026-08-17'), '2026-08-18', 'cache libur offline: geser ke 18 Agustus');
  const g1 = s1.api.geserRepsLibur_([{ date: '2026-08-17', enddate: '2026-08-17' }], 'date', 'enddate');
  eq(g1.shifted, 1, 'cache libur offline: geserRepsLibur_ menghitung 1 geseran');
  eq(g1.reps[0].date, '2026-08-18', 'cache libur offline: tanggal salinan digeser');
  eq(g1.reps[0].enddate, '2026-08-18', 'cache libur offline: tanggal selesai ikut digeser');

  // 2. Fetch pertama (belum ada cache) harus ditunggu pastikanLibur_ dan disimpan ke localStorage.
  const s2 = liburSandbox({
    fetch: (url) => Promise.resolve({
      json: () => Promise.resolve({
        success: true,
        data: /year=2026/.test(url) ? [{ date: '2026-12-25', name: 'Natal' }] : []
      })
    })
  });
  await s2.api.pastikanLibur_('2026-12-25');
  eq(s2.api.nextHariKerja_('2026-12-25'), '2026-12-26', 'fetch pertama ditunggu pastikanLibur_');
  eq(JSON.parse(s2.store.ts_holidays_2026 || '[]').length, 1, 'hasil fetch disimpan ke ts_holidays_<tahun>');

  // 3. Offline tanpa cache: tidak boleh melempar error; fallback statis 2026 tetap jalan.
  const s3 = liburSandbox({ fetch: () => Promise.reject(new Error('offline')) });
  let err = null;
  try { await s3.api.fetchHolidays(2026); } catch (e) { err = e; }
  eq(err, null, 'fetch gagal tanpa cache tidak melempar error');
  eq(s3.api.isHariLibur_('2026-01-01'), true, 'fallback statis 2026 tetap terisi');
  eq(s3.api.nextHariKerja_('2026-01-01'), '2026-01-02', 'fallback statis 2026 tetap menggeser');

  // 4. Dua pemanggil untuk tahun yang sama menunggu fetch yang sama (tidak ada race).
  let resolveFetch;
  const s4 = liburSandbox({ fetch: () => new Promise(res => { resolveFetch = res; }) });
  const p1 = s4.api.fetchHolidays(2026);
  let secondDone = false;
  const p2 = Promise.resolve(s4.api.fetchHolidays(2026)).then(() => { secondDone = true; });
  await Promise.resolve();
  eq(secondDone, false, 'pemanggil kedua menunggu fetch yang sedang berjalan');
  resolveFetch({ json: () => Promise.resolve({ success: true, data: [{ date: '2026-12-25', name: 'Natal' }] }) });
  await p1; await p2;
  eq(secondDone, true, 'pemanggil kedua selesai setelah fetch selesai');
  eq(s4.api.nextHariKerja_('2026-12-25'), '2026-12-26', 'hasil fetch bersama dipakai geseran');

  console.log((fail ? 'FAIL' : 'OK') + ': ' + pass + ' pass, ' + fail + ' fail — ' + NAMES.length + ' fungsi diekstrak dari taskschedule.html');
  process.exit(fail ? 1 : 0);
})();
