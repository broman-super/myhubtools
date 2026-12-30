# REYNAHUB_SYS

Portal hub operasional internal berbasis web. Satu halaman, semua tools ringan, cepat, tanpa framework runtime.

**Live:** [reynahub.web.id](https://reynahub.web.id)

---

## Arsitektur

```
index.html          SPA Shell (landing + workspace + sidebar + iframe router)
  ├── src/
  │   ├── core/router.js              Hash-based routing (#/productive/planner)
  │   ├── core/theme-manager.js       Theme toggle + postMessage sync
  │   ├── components/tool-card.js     Bento card renderer
  │   ├── app.js                      Main app init
  │   └── styles/                     CSS (tools.css, design-system.css, components.css)
  ├── Productive/
  │   ├── planner/taskschedule.html   Team Planner + Calendar + Timeline + Print
  │   ├── analytic/Analytic.html      SAS Analytic Dashboard
  │   ├── nwb-analytics/index.html    NWB Analytics (marketplace TikTok & Shopee, Supabase via Edge Function berpassword)
  │   ├── latch/latch.html            LATCH Link Manager
  │   │   ├── css/style.css
  │   │   └── js/app.js              (GAS backend: https://script.google.com/macros/s/AKfycbwHxK9RHMPXuqlOmucA0GyHwzc33A6WsGeUAD0iwtaGVBSihAQaUeyg_Q7UUn7cULnp/exec)
  │   ├── outbound-track/outbound-track.html  Package Tracker (logistics scan)
  │   ├── activity-tracker/tracking.html  Activity Tracker
  │   ├── retur-track/retur-track.html   Retur Tracker
  │   ├── ArchiveDoc/index.html       SPPD Toolbox (opsional sinkron cloud: gas/sppdtoolbox.gs)
  │   ├── pdf-merger/PDFM_V2.html     PDF Merger + Label Parser
  │   ├── resi-generator/Index.html   Resi Generator
  │   ├── panduan-pengoperasian/panduan-pengoperasian.html  Panduan Pengoperasian webtools
  │   ├── meta-insight/meta-insight-dashboard.html  Meta Insight Dashboard
  │   ├── host-live/index.html        Host Live Dashboard (laporan live TikTok & Shopee, Supabase)
  │   ├── kalkulator-harga-jual/index.html  Kalkulator Harga Jual marketplace
  │   ├── faktur-penjualan/Index.html Faktur Penjualan (Supabase)
  │   └── Project_develop/dist/index.html  RND Roadmap Tracker (lab React/Vite)
  ├── dak/form-dak.html              Form Pengajuan DAK
  └── gas/                           GAS backend (code-*.gs)
```

Shell memuat tools via iframe. Komunikasi antar frame menggunakan `postMessage` untuk sinkronisasi theme (dark/light).

---

## Tech Stack

| Layer | Teknologi |
|-------|-----------|
| Frontend | Vanilla HTML5, CSS3 (Grid, Custom Properties), JavaScript ES6+ |
| Build | Tanpa build (statis). Kecuali `Productive/Project_develop` (React + Vite, build satu file) |
| Backend | Google Apps Script (GAS) — serverless |
| Database | Google Sheets |
| Font | Plus Jakarta Sans (offline, self-hosted via `src/styles/`) |
| Hosting | GitHub Pages (custom domain: reynahub.web.id) |

Zero runtime dependencies. Tanpa toolchain di root; hanya `Productive/Project_develop` yang punya `package.json` sendiri (Vite).

---

## Design System

### Font Baseline
- **HTML & Body:** Plus Jakarta Sans (200–800) — warna netral, heading typography
- **Form & Konten:** Plus Jakarta Sans — semua input, tombol, komponen form
- **Fallback:** `'Plus Jakarta Sans', sans-serif` — diterapkan di semua halaman

### CSS Custom Properties
```css
--primary, --accent, --bg, --card
--text, --text-muted, --border
--success, --success-light
--danger, --danger-light
--warning, --warning-light
```

### Dark Mode
Semua tool mendukung dark mode via `data-theme="dark"` selector. Toggle tersedia di:
- Shell (sumber kebenaran): tombol `#theme-btn` di navigasi hub — inilah satu-satunya tombol tema yang tampil saat modul dibuka dari hub.
- Tiap tool: tombol tema individu hanya untuk pemakaian mandiri. Saat modul dimuat di iframe hub, hub menambahkan kelas `embedded-in-hub` pada `<html>` modul, dan `src/styles/tools.css` menyembunyikan `.theme-toggle` / `[onclick*="toggleTheme"]` milik modul tersebut. Jangan hapus aturan itu; jangan pula menambah tombol tema baru di level tool selain untuk mode mandiri.
- Sinkronisasi antar frame via `postMessage` (`SET_THEME` dari hub, `THEME_CHANGED` dari tool).
- Modul yang tidak memuat `tools.css` (mis. `dak/form-dak.html`) wajib menyembunyikan tombol temanya sendiri saat `window.parent !== window`.

---

## Modul Tools

### 01 / PRODUCTIVE

#### Team Planner (`Productive/planner/taskschedule.html`)
Manajemen tugas, event, reminder, dan campaign dengan calendar view, timeline, dan print view.

**4 Layer Item:**

| Layer | Warna Default | Fungsi |
|-------|---------------|--------|
| Task | Biru `#6366f1` | Tugas harian, bisa ditandai done/undone |
| Campaign | Sesuai platform | Kampanye marketing, terikat platform |
| Event | Teal `#14b8a6` | Acara dengan penyelenggara |
| Reminder | Kuning `#f59e0b` | Pengingat otomatis |

**Fitur:**
- **List View** — daftar task dengan filter status, tag, prioritas, search, pagination
- **Month View** — calendar bulanan dengan dot warna (satu dot per campaign per hari), ribbon bar untuk task multi-hari, weekend markers
- **Timeline View** — view horizontal per hari, zoom level, adjustable label width
- **Day Detail** — klik tanggal di timeline → expand detail panel
- **Print View** — versi cetak A4 landscape dengan two-page layout (calendar + list)
- **CRUD Modal** — create, edit, duplicate, delete semua jenis item
- **Campaign Platform System** — pilih platform → warna + prefix otomatis (IG, WA, TT, SP, WB, EVT)
- **Repeat/Ulangi** — auto-generate task berulang (harian/mingguan/bulan)
- **Multi-day Span** — task dengan tanggal mulai + selesai sebagai bar memanjang
- **Undo/Redo** — history action (Ctrl+Z / Ctrl+Y)
- **Data Normalization** — semua field frontend dinormalisasi (nama→title, mulai→date, selesai→enddate) + fallback kosong agar tidak undefined

**GAS Backend (`code-taskschedule.gs`):**

| Action | Fungsi |
|--------|--------|
| `getCalendarData` | Ambil semua data dari sheet Tasks, Events, Reminders |
| `saveCalendarItem` | Insert/update item ke sheet sesuai tipe |
| `deleteCalendarItem` | Hapus item berdasarkan ID dan tipe |

---

#### SAS Analytic Dashboard (`Productive/analytic/Analytic.html`)
**Judul:** SAS — Sales Analytic Simplify (Bento Edition)

Dashboard analitik penjualan dengan chart interaktif, import Excel, target & expense tracking.

**Fitur:**
- KPI Cards (total penjualan, profit, transaksi, rata-rata per transaksi)
- Line chart tren penjualan (zoom + pan via Chart.js)
- Bar chart margin profit, donut per kategori, bar rekap harian
- DataTables interaktif dengan sorting, search, pagination
- Date Range Picker (harian/mingguan/bulanan/custom)
- Compare Mode (bandingkan 2 periode)
- Import Excel (.xlsx) drag & drop, auto-detect mapping kolom, preview → kirim ke GAS
- Target & Expense tracking
- Dark mode toggle

---

#### Meta Insight Dashboard (`Productive/meta-insight/meta-insight-dashboard.html`)
Analisis konten Meta (Facebook/Instagram) dari CSV export: KPI, temuan otomatis, grafik views/reach, rata-rata per tipe & jam tayang, komposisi interaksi, tabel semua postingan. Data diproses di browser; CSV terakhir disimpan di `localStorage` (`reynahub-meta-insight-csv-v1`) untuk tombol **Muat ulang data terakhir**.

---

#### Kalkulator Harga Jual (`Productive/kalkulator-harga-jual/index.html`)
Kalkulator harga jual marketplace untuk **Tokopedia/TikTok Shop** dan **Shopee**: mode cari harga jual rekomendasi (HPP + target keuntungan) atau cek margin laba, dengan biaya komisi/admin, program opsional, biaya operasional, dan ROI iklan. Tanpa backend — semua dihitung di browser.

---

#### Host Live Dashboard (`Productive/host-live/index.html`)
Laporan sesi live Supersub untuk host Chika dan Allyssa di TikTok dan Shopee: ringkasan dashboard (KPI, tren penjualan, per platform, performa host, interaksi), riwayat dengan filter, wizard 5 langkah, draf otomatis, edit, detail, ekspor CSV, cetak/PDF, dan data contoh sintetis yang terpisah dari data asli.

**Backend:** Supabase project UNITOOLS — tabel `public.hl_reports` (RLS aktif; baca/tulis memakai anon key + header `x-write-token` kunci tim ReynaHub; tanpa policy delete). Skema di `Productive/host-live/supabase/schema.sql`. Draf form tetap di `localStorage` (`reynahub.hostlive.draft.v1`); laporan tidak lagi disimpan di localStorage.

---

#### LATCH Web Link (`Productive/latch/latch.html`)
**Judul:** LATCH — Link Attach

Portal pengumpul dan manajemen tautan/link penting.

**Fitur:**
- CRUD link (tambah, edit, hapus) dengan kategorisasi
- Search & filter
- Dark mode toggle
- **Backend:** GAS Web App (deploy) + localStorage fallback demo mode
- **GAS URL:** `https://script.google.com/macros/s/AKfycbwHxK9RHMPXuqlOmucA0GyHwzc33A6WsGeUAD0iwtaGVBSihAQaUeyg_Q7UUn7cULnp/exec`

---

#### Activity Tracker (`Productive/activity-tracker/tracking.html`)
**Judul:** SUPERSUB Ops — Tracker

Pencatatan aktivitas harian dan pemantauan beban kerja tim.

**Fitur:**
- Login system (autentikasi nama + password via GAS)
- 3 tab utama: Input Activity, Beban Kerja Tim (supervisor), Audit AI (supervisor)
- Personal history dengan filter tanggal
- Unified date picker
- Toast notification, delete/edit modal
- Dark mode toggle

---

#### Retur Tracker (`Productive/retur-track/retur-track.html`)
Pencatatan dan pelacakan barang retur dengan auto-detect ekspedisi dan staging table.

---

#### Package Tracker (`Productive/outbound-track/outbound-track.html`)
Pendataan paket masuk/keluar dengan scanning barcode/QR code, live counter, dan print options (A3 detail, thermal label).

---

#### Faktur Penjualan (`Productive/faktur-penjualan/Index.html`)
Pembuat faktur penjualan format resmi A4: katalog produk + harga dari `faktur_produk` (Supabase), diskon otomatis dari `harga_asli`, PPN 11%, preview cetak, riwayat tersinkron ke `faktur_penjualan` (fallback localStorage saat offline).

---

#### RND Roadmap Tracker (`Productive/Project_develop/dist/index.html`)
Pelacakan roadmap produk R&D (React + Vite + Tailwind/shadcn, satu file build): prioritas, tag, template, salin checklist, duplikasi, timeline Gantt, notifikasi, log aktivitas, ringkasan mingguan. Backend Supabase + bridge GAS; **lab terpisah** (preset shadcn mist) sesuai `docs/guidebook/design.md` Part VII.

---

#### PDF Merger (`Productive/pdf-merger/PDFM_V2.html`)
Penyatuan berkas PDF + ekstraksi label resi (Shopee, TikTok, dll) dengan parse produk dan CSV export.

---

#### Resi Generator (`Productive/resi-generator/Index.html`)
Generator nomor dan label resi otomatis, multi-ekspedisi (JNE, POS, J&T, J&T Cargo, Baraka, Ojol), logo otomatis, preview cetak.

---

#### SPPD Toolbox (`Productive/ArchiveDoc/index.html`)
Manajemen SPPD/perjalanan dinas: event, budget berwallet, transport, produk & penjualan, pengeluaran, checklist, dan laporan. Data tersimpan di browser; sinkron cloud opsional via `gas/sppdtoolbox.gs` (Supabase, skema `sppd_schema.sql`).

---

#### NWB Analytics (`Productive/nwb-analytics/index.html`)
Dashboard analisis penjualan marketplace TikTok & Shopee: alur pesanan lima tahap (funnel), tren, produk/ABC, laba & HPP, perbandingan periode, pelanggan/RFM, COD/batal/retur, pengiriman, wilayah, kanal/kreator, daftar pesanan, impor Excel, dan laporan/ekspor.

**Backend:** Supabase project UNITOOLS — satu baris JSON di `nwb_workspace`, diakses lewat Edge Function `nwb-api` dengan password akses (`x-nwb-password`); 10 versi cadangan di `nwb_workspace_versions`. Tanpa login Supabase; token/password tidak ada di repo.

**Embedded:** sidebar internal disembunyikan, diganti dropdown `#pageNav` di header; tema light/dark mengikuti hub lewat `postMessage` (`SET_THEME`/`request-theme`/`THEME_CHANGED`).

---

### 02 / UNIVERSAL TOOLS

#### Form Pengajuan DAK (`dak/form-dak.html`)
Generator formulir untuk program Dana Amanah Karyawan (DAK) dengan perhitungan Qardh dan Murabahah, auto-format Rupiah & HP, foto upload, dan print langsung.

---

#### Panduan Pengoperasian (`Productive/panduan-pengoperasian/panduan-pengoperasian.html`)
Panduan langkah pengoperasian webtools REYNAHUB (termasuk alur Pendataan Paket). Statis, tanpa backend; bisa dibuka lewat hub (`#productive/panduan-pengoperasian`) atau langsung dari tool Pendataan Paket.

---

## Pengembangan

Repo ini tanpa framework dan tanpa dev toolchain di root — tiap tool adalah HTML statis murni, tinggal dibuka langsung di browser.

Satu-satunya tool yang dibangun adalah `Productive/Project_develop` (React + Vite):

```bash
cd Productive/Project_develop
npm install
npm run build   # output: dist/index.html (satu file, siap dideploy)
```

### Arsip
File/folder arsip sengaja dipertahankan sebagai referensi dan bukan modul aktif (jangan didaftarkan ke hub): `backup/`, `Productive/ArchiveDoc/Draft_UPD/`, `Productive/ArchiveDoc/bk_v062_printcouncil_pre/`, `Productive/ArchiveDoc/devlog/`, `Productive/ArchiveDoc/_defects/`, `Productive/ArchiveDoc/check11.html`.

### Deploy

- **Frontend:** Push ke `main` → GitHub Pages auto-deploy. Custom domain: `reynahub.web.id`.
- **GAS Backend:** Deploy manual dari Google Apps Script editor. URL deployment ada di file masing-masing tool (taskschedule.html, latch/js/app.js, tracking.html, dst.)

---

## Dokumentasi

- **[`docs/guidebook/`](docs/guidebook/README.md)** — panduan membuat tool baru + sistem desain (untuk developer & AI).

---

## Lisensi

Internal use — REYNAHUB_SYS.