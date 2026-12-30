# Kalkulator Harga Jual — REYNAHUB

Kalkulator harga jual marketplace untuk **Tokopedia / TikTok Shop** dan **Shopee**: hitung rekomendasi harga jual atau cek margin laba bersih. Self-contained, tanpa backend; semua perhitungan di browser.

- **File:** `Productive/kalkulator-harga-jual/index.html`
- **Rute hub:** `#utilities/kalkulator-harga-jual` · grup kartu `analitik`
- **Backend:** tidak ada (statis)

## Cara pakai

1. Pilih platform: **Tokopedia / TikTok Shop** atau **Shopee**.
2. Pilih mode: **Cari harga jual** (harga jual direkomendasikan dari HPP + target keuntungan) atau **Cek margin laba** (masukkan harga jual, lihat laba bersih).
3. Isi HPP, biaya operasional (% dan/atau tetap per pesanan), ROI iklan.
4. Centang program/biaya yang berlaku; persen dan maksimum Rp bisa diubah (maks `0` = tanpa batas).
5. Panel kanan menampilkan harga rekomendasi/laba, ringkasan, dan rincian biaya per kelompok.

## Rumus & aturan anti-bug

- Biaya platform dihitung sebagai `% x harga`; untuk `AMS / afiliasi` dikali `1,11` (PPN 11%). Bila `maks > 0`, biaya di-cap `min(biaya, maks)`.
- `costs(price, withCond)`: `withCond=false` melewati biaya bersyarat (SPayLater, AMS, Live, Video) — dipakai untuk menampilkan "Laba tanpa biaya bersyarat" di Shopee.
- Biaya iklan = `harga / ROI` bila ROI > 0. Biaya operasional = `harga x opPct% + opRp`.
- Mode cari harga jual memakai pencarian biner 80 iterasi untuk mencari harga `x` terkecil dengan `profit(x, true) >= target` (target Rp atau % dari harga). Bila tidak tercapai, tampil "Tidak tercapai" + saran menurunkan target/biaya.
- Tabel biaya default `F.tp`/`F.sp` mengikuti file asli; ubah hanya bila tarif platform berubah.
- Format input uang memakai pemisah ribuan titik (`fmt`), parser `num` menerima koma desimal. **Simpan `val` mentah (digit) ke state, jangan `t.value` yang sudah diformat** — `parseFloat("60.000")` = 60.
- Default input produk/operasional kosong dengan placeholder contoh; selama field wajib kosong panel hasil menampilkan petunjuk.
- Baris biaya non-aktif hanya menampilkan placeholder abu-abu `Rp ,-` (input persen/maks disembunyikan); checkbox memanggil `draw()` untuk menampilkan/menyembunyikan input tanpa menghapus nilai yang sudah diisi.
- Kolom kanan terdiri dari dua kartu terpisah: `.result-card` (rekomendasi/laba + ringkasan) dan `#costCard` (Total biaya + rincian); kartu biaya disembunyikan (`hidden`) saat input wajib belum lengkap.
- Jangan hapus `.is-embedded .topbar` atau bridge tema; topbar hanya tampil saat standalone dan ikut tema hub via `request-theme`/`SET_THEME`/`THEME_CHANGED`.

## Keterkaitan

- Didaftarkan di `src/components/tool-card.js` dan `src/core/router.js`.
- Token tema dari `docs/guidebook/design.md` (aksen utama `--primary`, surface/border/muted, radius, shadow); saat embedded hanya konten `.tool-main` yang tampil.
- Regresi rumus dikunci di `tests/kalkulator-harga-jual.test.js` (ekstrak `costs`/`profit`/`solve` dari HTML).
