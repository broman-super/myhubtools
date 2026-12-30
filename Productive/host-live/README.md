# Host Live Dashboard — REYNAHUB

Laporan sesi live Supersub untuk host **Chika** dan **Allyssa** di platform **TikTok** dan **Shopee**.

- **File:** `Productive/host-live/index.html` (single-file, CSS + JS inline)
- **Rute hub:** `#productive/host-live` · grup kartu `analitik`
- **Backend:** Supabase project **UNITOOLS** (`iyraamxkrygtzsqkvnqz`) — tabel `public.hl_reports`, PostgREST dengan anon key + header `x-write-token` (kunci tim ReynaHub), RLS aktif.
- **Status:** aktif — data laporan tersinkron di Supabase; draf form tetap disimpan di browser (`reynahub.hostlive.draft.v1`).

## Fitur

- **Ringkasan:** 4 KPI (sesi, penjualan, penonton, produk), tren penjualan 14 tanggal, per platform, performa host, interaksi, laporan terbaru, kendala terbaru; filter host/platform (dropdown kustom) dan pemilih rentang tanggal dengan **default Kemarin** (preset Hari ini, Kemarin, 7 hari, 30 hari, 90 hari, Custom dengan dua kalender).
- **Riwayat laporan:** tabel sesi, filter yang sama, detail, edit, ekspor CSV (Excel), cetak/PDF.
- **Isi laporan:** wizard 5 langkah (Identitas → TikTok → Shopee → Kendala → Review), host Chika/Allyssa, tanggal via date picker tunggal dan jam WIB, durasi jam/menit/detik, checkbox aktif per platform, metrik opsional kecuali total penonton pada platform aktif, draf otomatis.
- **Data contoh:** 12 sesi sintetis berlabel, tidak disimpan dan tidak pernah dikirim ke Supabase; keluar dari data contoh untuk mengisi laporan.

## Cara pakai

1. Buka lewat hub (`#productive/host-live`) atau langsung `Productive/host-live/index.html`.
2. Klik **Isi laporan**; isi identitas, metrik TikTok/Shopee (biarkan kosong bila tidak tersedia, isi `0` bila benar-benar nol), kendala, lalu review dan simpan. Penyimpanan menunggu respons Supabase; jika gagal, pesan error tampil dan draf tetap aman.
3. Satu laporan = satu sesi live. Dua platform dalam sesi yang sama memakai satu laporan; sesi berbeda dengan jam mulai berbeda membuat laporan baru.
4. Edit laporan lewat tombol **Edit** di riwayat. Jika laporan sudah diubah di perangkat lain, penyimpanan ditolak dan minta muat ulang.

## Database & keamanan

- Skema: `supabase/schema.sql`; catatan integrasi: `supabase/INTEGRASI.md`.
- Tabel `hl_reports` menyimpan `id`, `host`, `date`, `start`, `duration_seconds`, `tiktok`/`shopee` (JSONB; `null` = platform tidak aktif), `feedback`, `created_at`, `updated_at`.
- RLS: `SELECT`/`INSERT`/`UPDATE` hanya untuk anon/authenticated yang mengirim `x-write-token` valid (`public.has_write_key()`); tidak ada policy `DELETE`. Tanggal masa depan ditolak di RLS.
- Constraint DB: host Chika/Allyssa, durasi 1–86400 detik, minimal satu platform, `unique(host, date, start)`, validasi bentuk metrik (`hl_valid_metrics`), feedback ≤ 4000 karakter. Trigger `hl_report_touch` menjaga `id`/`created_at` dan memperbarui `updated_at`.
- Frontend memuat `CONFIG_DB` (URL, anon key, kunci tim) di `index.html`; kunci tim sama dengan tool Supabase ReynaHub lain dan **bukan** `service_role`. Jangan pernah menaruh `service_role` di klien.
- Edit memakai optimistic lock `updated_at`; error `23505`/409 → sesi ganda, 401/403 → akses ditolak, jaringan gagal → draf tetap lokal.
- Muat data memakai paginasi 1000 baris dan refresh senyap saat jendela kembali fokus (kecuali sedang di form/popup).

## Aturan anti-bug

- Tanggal dan waktu memakai **WIB** (`Asia/Jakarta`), bukan zona perangkat.
- **Null ≠ 0:** metrik kosong berarti tidak dilaporkan/tidak aktif, `0` berarti benar-benar nol. Jangan mengubah `null` menjadi `0` saat normalisasi atau agregasi.
- Durasi sesi simultan dihitung **sekali**; penonton dijumlah antar sesi/platform (bukan unique viewer). Nominal adalah total penjualan live, bukan laba.
- Jangan menganggap simpan sukses sebelum respons Supabase; tombol simpan dinonaktifkan selama request dan dipulihkan saat gagal.
- Semua teks dinamis (feedback, host, tanggal, id, pesan error DB) wajib lewat `escape()` sebelum masuk `innerHTML`; CSV meng-escape kutip ganda dan mencegah formula injection.
- Jangan kirim data contoh (`demo-*`) atau timestamp manual (`created_at`/`updated_at`) ke database; `PATCH` tidak boleh mengirim `id`/`created_at`.
- Jangan hapus `.is-embedded .topbar`, bridge tema, atau token `:root`/dark/print; ikon inline SVG, tanpa emoji, konfirmasi memakai `<dialog>`.
- Kunci draf lokal: `reynahub.hostlive.draft.v1`. Data laporan tidak lagi disimpan di localStorage.

## Keterkaitan

- Didaftarkan di `src/components/tool-card.js` (grup `analitik`, kartu `BARU`) dan `src/core/router.js`.
- `src/sw.js` tidak diubah — semua file di bawah `/Productive/` sudah network-first.
- Test regresi: `tests/host-live.test.js` (ekstrak skrip inline `LiveCore` + simulasi DOM/fetch Supabase).

## Flow singkat

```
Buka lewat hub (#productive/host-live)
  → iframe memuat index.html; body.is-embedded + minta tema (request-theme)
  → GET hl_reports (anon key + x-write-token, paginasi 1000) → render Ringkasan/Riwayat
  → Isi laporan (wizard 5 langkah, draf lokal)
  → Simpan: validasi WIB + cek duplikat → POST/PATCH Supabase → Riwayat
  → Gagal jaringan: pesan error, draf tetap ada, tombol simpan aktif kembali
```
