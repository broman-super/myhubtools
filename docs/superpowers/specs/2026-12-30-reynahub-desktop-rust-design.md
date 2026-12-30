# ReynaHub Desktop (Rust/Dioxus) — Seluruh Hub, Bertahap

Tanggal: 2026-12-30
Status: keputusan diambil sendiri atas permintaan user ("lanjutkan bertahap di background, putuskan opsi sendiri").

## Tujuan
Aplikasi desktop Windows Rust (Dioxus desktop 0.7, UI murni Rust) untuk **seluruh ReynaHub** — hub + 15 tool — hidup berdampingan dengan web yang tetap React/Vite di `Productive/Project_develop` (tidak diubah). Data/endpoint tetap sama; tidak ada migrasi backend.

## Pendekatan
Crate baru `Productive/reynahub-desktop/` (biner `reynahub-desktop.exe`) berisi shell hub dan seluruh tool, termasuk RND Roadmap (implementasi standalone awal tidak dipertahankan).
- Shell: sidebar 4 grup (analitik, operasional, dokumen, tim) + kartu tool di beranda + pencarian + toggle tema (mist/biru, Inter, dark/light).
- Tool dikerjakan bergelombang; tiap gelombang harus bisa dikompilasi, dites, dan dipakai. Placeholder "Belum diimplementasikan" untuk tool yang belum selesai.
- Tiap tool Core: fungsi utama harian; fitur lanjutan yang bergantung browser (cetak PDF native, upload storage, share link, Office WASM) boleh disederhanakan dengan jalur yang jujur (export HTML lalu buka di browser untuk cetak) dan dicatat di README.
- Tanpa menulis ke Supabase/GAS produksi saat test; unit test untuk logika murni; `cargo test`, `cargo build --release`, dan pengecekan web `node --test "tests/*.test.js"` tetap 41 pass.

## Cakupan per tool (Core)
1. **Panduan Pengoperasian** — panduan statis (alur utama, tips, checklist).
2. **Meta Insight** — impor CSV Meta (dialog file), KPI, temuan, tabel/grafik ringkas, simpan data terakhir lokal.
3. **LATCH Web Link** — baca/tambah/edit/hapus link & kategori via GAS yang sama.
4. **Faktur Penjualan** — katalog Supabase `faktur_produk` (harga + harga_asli/diskon), item, PPN 11%, total, ekspor/print HTML.
5. **Form DAK** — form pengajuan + perhitungan Qardh/Murabahah + cetak HTML.
6. **Resi Generator** — form resi + label HTML/cetak (produk dari `products.json` embedded).
7. **Retur Tracker** — daftar/scan retur + auto-deteksi ekspedisi + simpan ke Supabase + riwayat.
8. **Pendataan Paket** — scan resi, cek duplikat, simpan ke Supabase, daftar & hapus.
9. **Activity Tracker** — login GAS, input aktivitas, riwayat.
10. **SPPD Toolbox** — daftar event SPPD + detail/checklist ringkas (data lokal/GAS sesuai yang memungkinkan).
11. **RND Roadmap** - Core CRUD RND (baca/tulis `rnd_roadmap`, dashboard/detail/milestone/checklist/timeline) terintegrasi di hub.
12. **Analytic Dashboard** — baca RPC `rekap_dashboard` (rentang tanggal), KPI + ringkasan produk/kategori (read-only).
13. **NWB Analytics** — gerbang password + baca workspace via Edge Function `nwb-api`, ringkasan KPI/daftar (read-only core).
14. **TaskSpace (Planner)** — baca kalender GAS (`getCalendarData`), daftar task/event/reminder + tambah/hapus task sederhana.
15. **PDFM Merger** — gabung beberapa PDF lokal (dialog file) dengan crate Rust murni, simpan hasil.

## Non-goal/simplifikasi yang dicatat
- Tidak ada upload foto/Storage, template, share link publik, notifikasi OS, multi-window, auto-update, atau konversi Office LibreOffice WASM di desktop v1.
- Print memakai ekspor file HTML ke folder data aplikasi lalu buka di browser default (bukan print API WebView).
- Tool yang butuh sesi/login (Activity) memakai form login GAS yang sama; tidak menyimpan password.
- Fitur web lanjutan (Excel import, chart interaktif penuh, PDF split/stamp/dll.) menyusul di luar Core.

## Verifikasi
- Per gelombang: `cargo test` (unit test logika tool baru), `cargo check`, `cargo build --release`, `node --test "tests/*.test.js"` (web tetap).
- Smoke test GUI jika memungkinkan (buka app, navigasi semua tool, tidak panic; tanpa write produksi).
- README aplikasi memuat cara build/run, daftar tool + status, simplifikasi, catatan `WebView2Loader.dll`.
