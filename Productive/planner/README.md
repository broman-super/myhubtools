# TaskSpace — Premium Team Planner

Manajemen perencanaan tugas tim, campaign, event, dan reminder dengan tampilan kalender + timeline, plus view cetak. Backend Google Sheets + GAS.

- **File:** `Productive/planner/taskschedule.html` (±5.738 baris)
- **Backend:** `gas/code-taskschedule.gs` (Web App GAS)
- **Status:** ✅ Stable
- **Catatan:** file backend pernah di `Productive/planner/`, sekarang dipusatkan di `gas/`.

---

## 1. Fitur & Cara Pakai

- **Kalender** bulanan + **timeline** tugas/campaign/event per hari.
- **CRUD** task, campaign, event, reminder (simpan/ubah/hapus via GAS).
- **Print** kalender/timeline & daftar tugas (landscape, `@page` khusus — lihat string `html` cetak di dalam file).
- Deteksi **hari libur nasional** via API eksternal (tanggalmerah), di-cache per tahun.
- **Tunda overdue** — semua task terlewat dipindah sekaligus ke hari kerja terdekat (hari libur dilewati).
- **Aksi massal** — tombol *Pilih*: banyak task → selesai / pindah tanggal / hapus, plus undo.
- **Rangkaian campaign** — campaign baru bisa langsung membuat task turunan (Brief H-3, Approval H-1, Laporan H+1).
- **Tema** sendiri (toggle) — independen dari tema hub (key `ts-theme`).

---

## 2. Keterkaitan

### 2.1 Backend GAS
- `GAS_URL = https://script.google.com/macros/s/AKfycbwfE2068A_QaJpCLYvOTPCLuk5ap28qmQaSzz1pEcctCNK9N5gcMElHT00UH8sxXDtS/exec` (sesuai `taskschedule.html` — **yang LIVE**; URL lama di README sebelumnya sudah basi)
- **Baca data:** `GET ?action=getTasks` → array objek task.
- **Tulis data:** `POST` JSON `{ action, data }` dengan header `Content-Type: text/plain;charset=utf-8` (bukan `application/json` — jangan diganti, GAS butuh `postData.contents`).
- Action tulis didefinisikan di `gas/code-taskschedule.gs` (save/update/delete item per tipe).

### 2.2 Hub & Shell
- Router: `#productive/planner` → `Productive/planner/taskschedule.html` (`src/core/router.js`).
- Dimuat via iframe — CSS/JS terisolasi, TAPI file ini **menautkan CSS bersama hub**: `../../src/styles/tools.css`.

### 2.3 CSS bersama hub — ⚠️ berbeda dari tool lain
`taskschedule.html` memuat `src/styles/tools.css`. Artinya:
- Perubahan di `src/styles/*.css` **berdampak langsung** ke tampilan tool ini (dan tool lain yang memuatnya).
- Bug lama (T6): `--platform-ig: var(--platform-ig)` — *circular self-reference*, nilai asli hanya ada di `design-system.css` yang tidak di-load. Sudah diperbaiki jadi `#a855f7`. **Jangan kembalikan ke `var(--platform-ig)`.**
- Kalau menambah CSS, prioritaskan inline di file ini, jangan menambah ke hub CSS tanpa uji semua tool pemakainya.

### 2.4 Storage & API eksternal
| Key | Scope | Fungsi |
|---|---|---|
| `ts_cache_data_v2` | localStorage | Cache hasil `getTasks` (offline/caching cepat) |
| `ts_holidays_<tahun>` | localStorage | Cache libur nasional per tahun |
| `ts-theme` | localStorage | Tema tool (key khusus tool ini, **bukan** `theme` milik hub) |

- **API libur:** `https://tanggalmerah.upset.dev/api/holidays?year=<tahun>` → `{ success, data: [{ date, ... }] }`.

---

## 3. Catatan Perubahan & Aturan Anti-Bug

### 3.1 ✅ Bug backend yang sudah diperbaiki (jangan regresi)
Bug di `gas/code-taskschedule.gs` ini pernah terjadi dan sudah fixed:
- **T1** — hapus item pakai `rows[i][0]` hardcode → kini lookup kolom ID dinamis. Jangan hardcode index kolom.
- **T2** — frontend kirim `reminders` (plural), backend map key `reminder` → dinormalisasi. Pertahankan konsistensi key frontend↔backend.
- **T3** — filter campaign baca `r.type` padahal data ber-key `r.tipe`. Sudah diselaraskan ke `r.tipe` (header sheet: "Tipe").
- **T4** — update N+1 cell → di-batch dengan `setValues` (hemat quota).
- **T5** — `JSON.parse(postData.contents)` tanpa guard → kini ada guard untuk request kosong.

### 3.2 Pola request GAS yang harus dijaga
- GET pakai `?action=...`; tulis selalu POST **text/plain** + body JSON `{ action, data }`.
- Setiap aksi baru: pastikan backend punya nama action yang sama persis dengan frontend, dan map key tidak singular/plural tidak konsisten (ini akar T2/T3).

### 3.3 Cache & libur
- `ts_cache_data_v2` menyimpan `{ timestamp, data }` — jangan buang field `timestamp`, dipakai logika kesegaran cache. Key di-versioning (v2, 2026-08-05) karena data lama menyimpan campaign dengan `type:'task'` (campaign jadi muncul di Task List).
- Cache libur per-tahun (`ts_holidays_${year}`) — saat pindah tahun, key baru otomatis dibuat.

### 3.4 Cetak
- Halaman cetak dibuat lewat window baru (string HTML berisi `@page{size:landscape}`). Saat mengubah tampilan, pastikan selektor `.p-grid`, `.p-track`, `.p-leg` dkk tidak ikut berubah — print view terpisah total dari UI utama.

### 3.5 Struktur file
- Tool ini single-file. Satu-satunya file pendamping = `gas/code-taskschedule.gs`.
- `Productive/planner/` sekarang hanya berisi `taskschedule.html`.

### 3.6 Tunda overdue, aksi massal, rangkaian campaign (2026-11)
- **Geser hari libur** memakai `holidaysCache` (`nextHariKerja_`, `geserRepsLibur_`). `fetchHolidays(year)` membaca cache `ts_holidays_<tahun>` lebih dulu, lalu fetch jaringan dan **menyimpan hasilnya**; promise-nya ditunggu `pastikanLibur_` (dan dipakai bersama untuk tahun yang sama) supaya geseran memakai data terbaru. Kalau cache tahun itu kosong dan jaringan gagal, tanggal **tidak** digeser (fallback statis 2026 tetap jalan); jangan mengubah kegagalan jaringan ini jadi error.
- `computeRepeats_` **tidak diubah**. Penggeseran libur adalah pasca-proses di pemanggilnya (`submitTask` & `repeatCalendarItem_`) — jangan pindahkan logikanya ke dalam `computeRepeats_`, jalur lama harus tetap identik.
- **Task turunan campaign wajib `tag: 'Campaign'`**, bukan nama channel. Tag channel (`Instagram`, `Whatsapp`, dst.) membuat baris dikenali `isCampaignRow_`/`isCampaignLike` → hilang dari Task List dan dianggap campaign di sheet. Jangan diganti.
- Rangkaian hanya dibuat untuk campaign **baru** (`!editId`). Mengubah campaign lama tidak boleh menambah task turunan.
- Mode pilih hidup di `S.selectMode`/`S.selectedIds`; `selectTask()` wajib tetap punya cabang `if (S.selectMode) { pickRow(id); return; }`. Baris harus merender `.pick-box` dan kelas `.picked` saat mode aktif.
- Undo hapus massal memakai `_pendingBulkRestore` → `undoBulkDelete()` menyimpan ulang salinan dengan **id yang sama** (`saveTask`); backend menambah baris baru bila id tidak ketemu, jadi id tidak boleh diubah saat restore.

### 3.7 Timeline: label sticky, deskripsi berformat, usia task (2026-11)
- `.timeline-row` dan `.timeline-header-row` memakai **flex**, bukan grid. Dengan grid, `position: sticky` pada label terkurung selebar kolomnya sehingga tidak bisa menempel saat digeser. Track body lebarnya `calc(var(--tl-days) * var(--tl-day-w))` — jangan dikembalikan ke `1fr`.
- `#tl-label-drag` digeser `translateX(scrollLeft)` oleh listener scroll; tanpa itu handle ketinggalan di posisi awal saat timeline digulir.
- Auto-fit lebar hari memakai minimum **30px** (`getTimelineDayWidth`). Turun lagi membuat header "MIN/SEN" bertumpuk di layar sempit.
- Deskripsi disimpan sebagai teks biasa (`**tebal**`, `*miring*`, `->`, `* ` list). Tampilkan lewat `descHtml_()`, bukan `esc()` langsung — kalau tidak, marker muncul mentah. Tooltip memakai `descPlain_()`.
- Badge Event/Reminder = yang akan datang; Reminder wajib `date >= todayStr()` dan belum selesai, sementara tab "Tertunda" tetap menampilkan yang terlewat (`isReminderPending_`).
- Usia task (`taskAgeDays_`) hanya dirender untuk task belum selesai dan usia ≥ 1 hari.
- **Grid dan legend cetak dipadatkan**: grid satu baris per judul+tipe, semua tanggal sebagai bar dan **setiap bar menampilkan teks judul** (jangan dikosongkan). Legend satu kartu per kelompok (campaign: judul+deskripsi; lainnya: judul+tipe) dengan semua tanggal. Timeline di layar tetap satu baris per item. Packing legenda per halaman memakai skrip (bukan `columns`/grid) supaya tidak ada halaman judul kosong.
- **Panel “Jadwal Reminder”** ditempel di sisa halaman terakhir (8 baris: **nama hari + tanggal**, judul, status) supaya reminder eksplisit dan ruang kertas terpakai. Ikon tipe (calendar/flag/task/bell) dipakai di label grid dan kartu legend; tanggal reminder juga memakai nama hari (mis. “Rabu - 16 Des”).
- **Legend cetak memakai page-aware packing** (skrip di dokumen cetak): kartu diukur pada lebar kolom, lalu dipecah ke **4 kolom per halaman**—halaman 1 memakai sisa tinggi setelah grid+judul, halaman berikutnya tinggi penuh. Halaman fisik 193,5mm; `printDoc_` menunggu `window.__printReady` sebelum `print()`. Jangan kembalikan ke grid baris atau satu blok `columns` (native print menghasilkan halaman judul kosong dan halaman sisa hampir kosong).
- **Campaign lintas tanggal digabung** memakai `normCampaignTitle_` + `groupCampaignsByTitle_` + `campaignDateRanges_`: grid timeline cetak, legend "Daftar Campaign & Tugas", daftar cetak kalender, dan panel detail mengelompokkan campaign berdasarkan **judul yang dinormalisasi** (spasi ganda/case diabaikan), bukan judul+deskripsi—deskripsi campaign bisa berbeda periode per tanggal dan dulu membuat kartu duplikat ke bawah. Semua tanggal unik ditampilkan sebagai chip rentang (`5 Jan`, `12 Jan`, dst.); panel detail campaign menampilkan semua chip tanggal + jumlah jadwal. Regresi dikunci di `tests/planner.test.js`.

### 3.8 Share Timeline (`#ss-<slug>`) — 2026-12
- Mode share read-only. Semua aksi tulis dijaga `if (SHARE) return;` (termasuk `toggleDone`, `openTaskModal`, bulk). Saat menambah aksi baru, tambahkan guard yang sama.
- Link share dibuka lewat hub. `openTool` (`src/app.js`) menambahkan query unik `?_=...` untuk `#ss-...` supaya iframe **reload** — mengganti hash saja adalah navigasi same-document, sehingga `const SHARE` tidak terbaca.
- Halaman share tetap memuat hari libur (`fetchHolidays` di `shareSync`) dan **menyembunyikan** `.stats-bar` (angkanya hanya bulan itu, menyesatkan) serta `.quick-toggle` (read-only).
- Polling 30 detik: kalau share dicabut, banner menampilkan peringatan dan polling berhenti.
- `listShares` sekarang **POST + token** (GET publik dihapus) karena daftar slug = daftar link rahasia. Frontend (`loadShareList`) memakai `api('listShares')`.
- `getShare_` hanya mengirim kolom lewat `pickShareRow_` (whitelist). Jangan kembalikan baris sheet mentah — kolom baru akan otomatis bocor ke publik.
- Deploy GAS dan frontend berpasangan: deploy GAS (Manage deployments → New version) lalu push frontend. Kalau hanya salah satu, modal "Share aktif" menampilkan gagal memuat sampai keduanya sinkron.

---

## 4. Flow Data (ringkas)

```
Buka → baca tema (ts-theme) → load tugas:
  fetch(GAS_URL?action=getTasks)
    → simpan ts_cache_data
    → render kalender + timeline
  fetch(tanggalmerah?year=) → cache ts_holidays_<tahun> → tandai libur
Simpan/Ubah/Hapus item:
  fetch(GAS_URL, { POST text/plain, JSON {action, data} })
```

### 3.9 Hex di luar token yang dikecualikan (data & cetak)
- Palet data dinamis: `COLORS`, `TT_COLOR`, `VAR_COLOR_MAP`, warna platform, dan kontras teks otomatis (`#fff`/`#111`) — warna berasal dari data pengguna, bukan tema UI.
- Template cetak (timeline & kalender di JS, `@media print`): selalu kertas terang / hitam-putih.
- `<meta name="theme-color">` dan `.banner-off` mode gelap `#D70000` (pengecualian kontras AA yang disengaja).
- Aturan: hex UI di luar daftar ini wajib token (`--on-accent`, `--text`, dst.).
