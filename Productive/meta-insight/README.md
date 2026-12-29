# Meta Insight Dashboard

Analisis konten Meta (Facebook / Instagram) dari file CSV export: KPI, temuan otomatis, grafik views/reach per postingan, rata-rata per tipe dan jam tayang, komposisi interaksi, dan tabel semua postingan.

- **File:** `Productive/meta-insight/meta-insight-dashboard.html` (single-file, CSS + JS inline)
- **Rute hub:** `#productive/meta-insight` · grup kartu `analitik`
- **Backend:** tidak ada — data diproses di browser (`FileReader`), tidak ada request jaringan
- **Status:** stabil

## 1. Cara pakai

1. Buka tool, klik area unggah (atau seret file CSV Meta ke sana).
2. Pilih akun (checkbox, bisa banyak akun), tipe konten, dan klik judul kolom tabel untuk mengurutkan.
3. Semua KPI dan grafik langsung mengikuti filter.
4. Tombol **Muat ulang data terakhir** muncul jika CSV terakhir tersimpan di browser; klik untuk memuatnya lagi tanpa memilih file.

## 2. Format CSV yang diharapkan

- Baris pertama = header; satu baris = satu postingan.
- Judul kolom bahasa Inggris dan Indonesia sama-sama didukung (alias di `AEN`/`AID`), huruf besar/kecil bebas.
- **Kolom wajib:** `views` (tayangan), `reach` (jangkauan), `likes` (suka), `publish time` (waktu publikasi / waktu terbit / tanggal publikasi).
- **Kolom opsional:** `post type` (jenis konten), `account username` / `account name`, `description`, `permalink`, `shares` / `dibagikan`, `saves` / `simpan`, `comments`, `follows`, `duration (sec)`.
- Baris tanpa tanggal valid dilewati. Jika kolom wajib tidak ada, pesan error menyebutkan kolom yang ditemukan.
- Format tanggal: `M/D/Y` (Inggris) atau `D/M/Y` (Indonesia), jam boleh `AM/PM`. Mode tanggal dipilih otomatis dari judul kolom dan isi baris.

## 3. Rumus KPI & temuan

| Metrik | Rumus |
|---|---|
| Postingan | jumlah baris setelah filter akun + tipe |
| Total Views / Reach | penjumlahan `views` / `reach` |
| Total Interaksi | `likes + comments + shares + saves` |
| Engagement Rate (ER) | `interaksi / reach × 100%` (0 bila reach 0) |
| Follow dari konten | penjumlahan `follows` |
| Rata-rata views per tipe | total `views` tipe ÷ jumlah postingan tipe |
| Rata-rata views per jam | dikelompokkan per slot: Pagi 05–10, Siang 11–14, Sore 15–18, Malam 19–04 |
| Views per orang | `total views / total reach` |
| Temuan | views tertinggi, ER tertinggi (reach ≥ 100), tipe terbaik, komposisi Save/Share, jumlah postingan < 30% rata-rata views |

## 4. Penyimpanan lokal

- **Key:** `reynahub-meta-insight-csv-v1` — teks CSV mentah terakhir yang berhasil dimuat.
- Ditulis setiap `load()` sukses; dipakai tombol **Muat ulang data terakhir** saat halaman dibuka lagi.
- Gagal `localStorage` (quota/private mode) hanya `console.warn`, alur baca data tidak gagal.
- Tidak ada data yang dikirim ke server; hapus key lewat DevTools untuk membersihkan data tersimpan.

## 5. Aturan anti-bug

- `parseCSV` menangani kutip ganda, koma di dalam kutip, dan BOM; jangan diganti dengan `split(',')`.
- Semua teks dari CSV di-escape lewat `esc()` sebelum masuk `innerHTML` (termasuk `permalink` dan `description`) — jangan dihapus.
- `render()` hanya membaca `ALL`; jangan menulis balik hasil filter/sort ke data sumber.
- Simpan CSV mentah (bukan hanya hasil olahan) supaya rumus bisa berubah tanpa kehilangan data.
