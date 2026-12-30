# Integrasi Supabase — Host Live

Status: **aktif** di project UNITOOLS (`iyraamxkrygtzsqkvnqz`).

## Model akses (mengikuti konvensi ReynaHub)

- Frontend memakai Supabase URL + anon/publishable key + header `x-write-token` (kunci tim yang sama dengan tool ReynaHub lain, dibaca dari `app_private.write_key` lewat `public.has_write_key()`).
- Tidak ada Supabase Auth/login per host; identitas host (Chika/Allyssa) dipilih di form. Ini sama dengan model tool Supabase lain di ReynaHub dan memenuhi aturan repo `x-write-token`.
- RLS aktif di `public.hl_reports`:
  - `SELECT` hanya dengan `x-write-token` valid.
  - `INSERT`/`UPDATE` hanya dengan `x-write-token` valid; tanggal tidak boleh melewati hari ini WIB.
  - Tidak ada policy `DELETE`; UI tidak menyediakan hapus.
- Anon tanpa kunci tidak bisa membaca/menulis. Kunci ada di klien (repo publik) — lapisan RLS menahan akses iseng, bukan orang yang membaca source halaman (tradeoff sama dengan `docs/SECURITY.md`).

## Tabel

| Tabel | Fungsi |
|---|---|
| `public.hl_reports` | Satu baris per sesi live; `tiktok`/`shopee` JSONB (null = platform tidak aktif), `feedback`, timestamp. |
| `public.hl_valid_metrics(jsonb)` | Validasi bentuk metrik: `viewers` wajib angka; field lain angka bulat 0..999999999999 atau null; key tak dikenal ditolak. |

Constraint: `host in ('Chika','Allyssa')`, `duration_seconds 1..86400`, minimal satu platform, `unique(host, date, start)` mencegah sesi ganda, `feedback <= 4000` karakter. Trigger `hl_report_touch` menjaga `id`/`created_at` dan memperbarui `updated_at`.

## Penerapan

SQL sumber: `schema.sql` (sudah diterapkan ke project UNITOOLS). Jika perlu diterapkan ulang di project lain:

1. Jalankan `schema.sql` di SQL Editor project tujuan.
2. Pastikan `public.has_write_key()` dan `app_private.write_key` sudah ada (dari `supabase/security_hardening.sql`).
3. Samakan `app_private.write_key.secret` dengan kunci tim ReynaHub (`docs/SECURITY.md`).
4. Update konstanta `CONFIG_DB` di `Productive/host-live/index.html` bila URL/key project berbeda.

## Kontrak frontend

- `GET /rest/v1/hl_reports?select=*&order=date.desc,start.desc` dengan paginasi 1000 baris + header `x-write-token`.
- `POST /rest/v1/hl_reports` (`Prefer: return=representation`) untuk laporan baru.
- `PATCH /rest/v1/hl_reports?id=eq.<uuid>&updated_at=eq.<updated_at_lama>` untuk edit (optimistic locking); bila 0 baris kembali → konflik, minta muat ulang.
- Error `23505`/409 → sesi ganda; 401/403 → akses tulis ditolak; error jaringan → draf tetap lokal dan tombol simpan aktif kembali.
- Draf tetap di `localStorage` (`reynahub.hostlive.draft.v1`); data contoh (`demo-*`) tidak pernah dikirim ke database.
