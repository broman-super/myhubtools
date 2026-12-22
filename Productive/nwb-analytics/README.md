# NWB Analytics — Analisis Penjualan Marketplace

Dashboard analitik penjualan TikTok Shop & Shopee: alur pesanan, produk, laba & HPP, pelanggan, COD/retur, pengiriman, wilayah, kanal, daftar pesanan, dan laporan.

- **File:** `Productive/nwb-analytics/index.html` + `style.css` + `js/{engine,files,cloud-config,cloud,app,worker}.js` (multi-file, tanpa build step)
- **Backend:** Supabase project **UNITOOLS** — tabel `nwb_workspace` (JSON workspace), `nwb_workspace_versions` (10 cadangan), `nwb_api_keys` (hash password). Akses lewat Edge Function `nwb-api` di `js/cloud-config.js` (publik: URL + publishable key). Password dikirim di header `x-nwb-password`; tidak ada password di repo.
- **Status:** Aktif — terpasang di hub pada `#productive/nwb-analytics`.

## Fitur

- 14 halaman: Ringkasan Bisnis, Analisis Penjualan, Analisis Produk, Laba & Biaya, Perbandingan Periode, Analisis Pelanggan, COD/Batal & Retur, Pengiriman & Ketepatan Waktu, Analisis Wilayah, Kanal & Kreator, Daftar Pesanan, Kelola Data, Laporan, Pengaturan & HPP.
- Impor banyak file XLSX/CSV (parser lokal di browser, worker normalisasi), pratinjau validasi, mode gabung/ganti.
- **Panduan unduh data terbaru:** order terakhir di database, tanggal mulai unduh marketplace (H+1), rentang sampai hari ini (WIB), dan saran sertakan ulang tanggal terakhir untuk pembaruan status; tampil di Kelola Data, modal unggah, dan data strip.
- Tema light/dark mengikuti `data-theme` hub; font Plus Jakarta Sans + Geomini dari `../../src/styles/tools.css`.
- Mode standalone: punya `.nwb-topbar` (Kembali ke Hub + toggle tema); mode embedded: sidebar dan topbar internal disembunyikan, navigasi halaman lewat 3 dropdown grup `#pageMenus` di desktop dan satu `<select id="pageNav">` di layar ≤860px.

## Keterkaitan

- Router hub: `#productive/nwb-analytics` → `Productive/nwb-analytics/index.html`.
- Kartu hub: `src/components/tool-card.js` grup `analitik`.
- Tema: bridge `postMessage` (`request-theme` setelah listener, `SET_THEME`, `THEME_CHANGED`) ada di akhir `js/app.js`; anti-flash tema standalone di `<head>` `index.html`.
- Service worker hub (`src/sw.js`) network-first untuk semua aset same-origin; folder ini otomatis ter-cache tanpa perubahan SW.
- Jika file sumber NWB di folder proyek terpisah diperbarui, salin ulang `index.html`, `style.css`, dan `js/{engine,files,cloud-config,cloud,app,worker}.js` ke folder ini. **Jangan** menyalin `sample.js`, `data awal/`, atau file backup/data pribadi.

## Aturan anti-bug (jangan diregresi)

- **Animasi dipertahankan**: blok `@keyframes`, `animation`, `transition` di `style.css` tidak boleh diubah timing/transform-nya; warna memakai token `:root`/`[data-theme="dark"]`.
- **Token & dark mode**: 0 hex/rgba di luar blok `:root` / `[data-theme="dark"]`; warna chart di `js/app.js` memakai `var(--chart-*)`/token lain (aman di atribut SVG dan inline style).
- **Navigasi menu**: hash/ID halaman 14 halaman, `nav`, `setPage`, dan urutan halaman stabil. `#pageMenus` (desktop) dan `#pageNav` (layar sempit) hanya cerminan `nav` untuk mode embedded.
- **Vite/tool-card counts** dihubungkan dari `ToolCard.configs`; jangan hardcode jumlah modul.
- **Password**: jangan menaruh password/token asli di repo; Edge Function membandingkan SHA-256 password dengan `nwb_api_keys.token_hash`.
- **Data sensitif**: `js/sample.js`, `data awal/`, `NWB-backup*.json` tidak boleh ikut ke repo publik.

## Flow singkat

```
Buka lewat hub (#productive/nwb-analytics)
  → iframe memuat index.html; body.is-embedded + minta tema ke hub
  → layar password (atau otomatis jika browser mengingat password)
  → GET nwb-api (x-nwb-password) → JSON workspace → render 14 halaman
Impor / ubah pengaturan → PUT nwb-api → nwb_workspace (+ versi cadangan)
```
