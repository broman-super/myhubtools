# RND Roadmap Desktop (Rust + Dioxus 0.7)

Aplikasi desktop Windows untuk RND Roadmap Tracker. UI dan logika ditulis ulang di Rust
(Dioxus desktop); data dan backend sama persis dengan tool web `Productive/Project_develop`
(Supabase `rnd_roadmap` + bridge GAS), tanpa migrasi data.

## Prasyarat

- Windows 10/11 dengan **WebView2 Runtime** (Microsoft Edge WebView2 Runtime).
- Rust toolchain stable (diuji dengan `rustc 1.100.0`, edition 2021).
- Tidak butuh Dioxus CLI (`dx`); aset CSS dan font di-embed ke biner lewat asset handler.

## Menjalankan & build

Jalankan dari folder ini:

```powershell
cd Productive/rnd-roadmap-desktop
cargo run
```

Catatan: pada toolchain GNU (lihat bagian build di bawah), `cargo run` juga membutuhkan
`WebView2Loader.dll` di `target/debug/`; bila belum ada, salin dulu dari
`target/debug/build/webview2-com-sys/*/out/x64/WebView2Loader.dll`.

Build release:

```powershell
cargo build --release
```

Hasil build:

- Biner: `Productive/rnd-roadmap-desktop/target/release/rnd-roadmap-desktop.exe`
- **`WebView2Loader.dll` wajib ada di folder yang sama dengan exe** pada toolchain yang
  dipakai saat build ini (`x86_64-pc-windows-gnu`). Cargo tidak menyalinnya otomatis ke
  `target/release/`; tanpa DLL tersebut aplikasi gagal start (0xC0000135 / DLL tidak
  ditemukan). Salin versi x64 dari output build dependency:

  ```powershell
  $dll = Get-ChildItem target\release\build\webview2-com-sys -Recurse -Filter WebView2Loader.dll |
    Where-Object { $_.FullName -match '\\x64\\' } | Select-Object -First 1
  Copy-Item $dll.FullName target\release\
  ```

  Saat mendistribusikan aplikasi, salin **exe dan `WebView2Loader.dll` bersama-sama** dalam
  satu folder. (Pada toolchain MSVC, `webview2-com-sys` me-link `WebView2LoaderStatic`
  secara statis sehingga DLL tidak diperlukan; kombinasi itu belum diuji di repo ini.)
  Mesin target tetap membutuhkan WebView2 Runtime terpasang.

Tes:

```powershell
cd Productive/rnd-roadmap-desktop
cargo test
```

Tes web (dari akar repo, untuk memastikan web tidak berubah):

```powershell
node --test "tests/*.test.js"
```

Unit test desktop tidak melakukan panggilan jaringan; tidak ada penulisan ke Supabase/GAS
produksi saat tes.

## Data & endpoint (sama dengan web)

Nilai ada di `src/config.rs` dan disalin dari `Productive/Project_develop/src/config.js`
dan `src/supabase.js`:

- **Baca**: Supabase project `iyraamxkrygtzsqkvnqz`, tabel `rnd_roadmap`, anon key (GET
  `select=id,data,updated_at&order=updated_at.desc`).
- **Tulis**: bridge GAS `action: "sync"` dengan `POST text/plain;charset=utf-8` berisi
  `{ action: "sync", token, payload: { rows, deletes } }`. Desktop hanya mengirim baris
  proyek yang berubah (bukan seluruh tabel); `deletes` kosong untuk versi ini.
- Field JSON yang tidak diedit desktop (`evaluations`, `photoUrl`, `history`, `autoStatus`,
  field asing lain) dibawa lewat `extra` agar round-trip utuh.

### Peringatan token tulis

Token tulis GAS yang dipakai desktop adalah **token bersama yang sama dengan web dan
tertanam di kode klien publik**. Siapa pun yang memegang biner/aplikasi atau membuka
`Productive/Project_develop/src/supabase.js` bisa membaca token tersebut dan memanggil
bridge GAS. Token ini bukan rahasia keamanan; risikonya setara dengan tool web. Jangan
menambah secret baru atau menganggap token ini sebagai kontrol akses. Jika token perlu
diganti, ganti di backend GAS dan kedua klien (web + desktop) bersamaan.

## Perilaku simpan & guard tutup jendela

- Setiap perubahan proyek/milestone/checklist menandai baris proyek dirty. Auto-save
  berjalan dengan debounce **400 ms**, mengirim hanya baris dirty lewat `SaveQueue::take_batch`,
  lalu status topbar: `Menyimpan…` → `Tersimpan` (hilang setelah 3 detik).
- Jika simpan gagal: retry otomatis maksimal **3×** dengan jeda **2,5 detik** per percobaan.
  Setelah jatah habis, status menjadi `Gagal simpan` persisten dengan tombol **Coba lagi**;
  data lokal di memori tidak hilang. Tombol Coba lagi mereset jatah retry.
- Loop simpan berhenti saat `take_batch` mengembalikan `None` walaupun antrean masih
  dirty (mis. id dirty yang belum ada di daftar proyek), sehingga tidak terjadi spin/retry
  tanpa akhir.
- **Guard tutup jendela**: saat ada perubahan belum tersimpan (debounce, sedang menyimpan,
  atau gagal), klik tombol tutup jendela memunculkan dialog **Simpan & Keluar / Buang
  Perubahan / Batal**:
  - `Simpan & Keluar` menunggu sync sukses lalu menutup jendela. Bila sync gagal, dialog
    berubah menjadi pilihan **Tetap di aplikasi** atau **Buang Perubahan & Keluar**
    (buang hanya terjadi lewat pilihan eksplisit; antrean dirty dibersihkan).
  - `Buang Perubahan` membuang perubahan lokal yang belum tersimpan lalu menutup jendela.
  - `Batal` menutup dialog dan kembali ke aplikasi.
- Catatan implementasi (jujur): Dioxus desktop 0.7.10 tidak menyediakan API "prevent close"
  langsung. Aplikasi memakai `WindowCloseBehaviour::WindowHides` di `main.rs`; handler event
  wry `CloseRequested` memeriksa perubahan belum tersimpan. Bila ada, jendela sempat
  disembunyikan oleh Dioxus lalu ditampilkan kembali oleh effect untuk menampilkan dialog
  (bisa ada kedipan singkat). Bila tidak ada perubahan, perilaku close diubah ke
  `WindowCloses` dan jendela tertutup normal. Smoke test Task 7: exe release membuka
  jendela "RND Roadmap" dan close bersih (tanpa perubahan) lewat `WM_CLOSE` keluar normal
  tanpa menulis ke Supabase; jalur dialog guard saat ada perubahan belum tersimpan hanya
  diverifikasi statis + unit test (belum diuji klik otomatis di GUI agar tidak menulis ke
  data produksi).

## Non-goal (ditunda ke iterasi berikutnya)

- Template, duplikasi proyek, salin checklist, UI pengaturan auto-status, notifikasi/badge,
  log aktivitas/komentar, ringkasan mingguan, ekspor CSV/PDF, cetak, upload/kompres foto,
  editor evaluasi Go/No-Go, UI arsip/trash (pulihkan proyek terhapus lewat web; arsip hanya
  field yang bisa diedit), share link, import/export, hard-delete/hapus foto Storage.
- Mode offline-first, multi-device conflict resolution (tetap "simpanan terakhir menang"
  seperti web), lintas OS (target Windows dulu), mengganti/menyentuh `desktop/` Electron.
- Preferensi tema (`d`) hanya disimpan di state sesi (reset saat aplikasi dibuka ulang).
