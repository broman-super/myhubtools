# Host Live di ReynaHub — Desain Singkat

**Tanggal:** 2026-12-30

## Intent
Menambahkan webtool laporan live Supersub (host Chika & Allyssa, platform TikTok & Shopee) ke ReynaHub sebagai modul `#productive/host-live`, menggantikan paket mandiri `ReynaHub-HostLive-V1.0`.

## Scope
- Satu file mandiri `Productive/host-live/index.html` (CSS + JS inline) sesuai kontrak hub.
- Fitur paket dipertahankan: ringkasan dashboard, riwayat + filter, wizard 5 langkah, draf otomatis, edit, detail, data contoh sintetis, ekspor CSV, cetak/PDF.
- Data lokal dulu (`localStorage` key `reynahub.hostlive.reports.v1` & `reynahub.hostlive.draft.v1`); Supabase Auth/RLS adalah tahap berikutnya dan tidak dijalankan sekarang.
- Adaptasi ReynaHub: token `:root` + `[data-theme="dark"]`, font Geomini/Plus Jakarta Sans via `tools.css`, aksen `--primary`, ikon inline SVG (tanpa emoji), tanpa `confirm()` bawaan, topbar hilang saat embedded, bridge tema hub (`request-theme`/`SET_THEME`/`THEME_CHANGED`), print A4 landscape paksa terang.
- Daftar kartu di `src/components/tool-card.js` (grup `analitik`, badge `BARU`), rute di `src/core/router.js`, README root + folder tool, test regresi di `tests/host-live.test.js`.
- Dokumentasi SQL/RLS paket disimpan di `Productive/host-live/supabase/` sebagai rencana tahap 2 (tidak dieksekusi).

## Approaches
1. **Port langsung ke satu file mandiri + token ReynaHub (dipilih).** Paling aman: struktur data & validasi paket dipertahankan, tampilan disesuaikan kontrak hub, bisa diuji statis + simulasi DOM.
2. Bungkus paket multi-file di iframe tanpa diubah. Ditolak: melanggar kontrak self-contained, tetap punya navbar ganda, Inter, light-only, emoji.
3. Langsung Supabase Auth + tabel `hl_*`. Ditunda: butuh staging, akun, dan bukti RLS; di luar cakupan lokal dulu.

## Keputusan
- Navigasi internal jadi tab horizontal (Ringkasan / Riwayat laporan / Isi laporan), bukan sidebar kedua.
- Konfirmasi edit/buang draf memakai `<dialog>` kustom.
- Warna platform memakai token ReynaHub (`--platform-tt`, `--platform-sp`).
- Data contoh tetap terpisah dari data asli dan berlabel.
- Non-goal: login, sinkronisasi antar perangkat, service worker, perubahan `src/sw.js`.
