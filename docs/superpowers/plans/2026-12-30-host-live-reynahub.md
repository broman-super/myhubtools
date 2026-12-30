# Host Live ReynaHub Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Menambahkan modul Host Live lokal ke ReynaHub, patuh token dan kontrak hub.

**Architecture:** Satu HTML mandiri (`Productive/host-live/index.html`) berisi CSS token ReynaHub, skrip inti (`LiveCore`), dan skrip UI (`app`). Didaftarkan lewat kartu hub + router, didokumentasikan di README, diuji lewat ekstraksi skrip inline.

**Tech Stack:** HTML/CSS/JS vanilla, `localStorage`, `Intl` WIB, Node test script.

**Spec:** `docs/superpowers/specs/2026-12-30-host-live-reynahub-design.md`

## Global Constraints
- 0 hex/rgba di luar blok token `:root`, `[data-theme="dark"]`, dan `@media print`.
- Semua teks UI bahasa Indonesia, tanpa emoji; ikon inline SVG.
- Topbar tersembunyi saat embedded; bridge tema listener sebelum `request-theme`.
- Jangan ubah hash rute lama / `src/sw.js`; jangan commit/push.
- WIB (`Asia/Jakarta`); null ≠ 0; durasi sesi simultan dihitung sekali; penjualan bukan laba.

## Review Focus
- Draf/konfirmasi saat edit laporan dengan draf aktif.
- Duplikat host+tanggal+jam mulai saat simpan/edit.
- Nilai 0 vs kosong pada metrik dan agregat.
- Escape XSS pada feedback dan detail laporan.
- Tema gelap/terang + mode standalone/embedded.

---

### Task 1: Rangka modul + CSS token
**Files:** Create `Productive/host-live/index.html`
- [x] Tulis head anti-flash, link `tools.css`, token light/dark, layout topbar + `.tool-main` + tabs, style komponen, print.
- [x] Pastikan `.is-embedded .topbar { display: none !important; }` dan tidak ada hex di luar token.

### Task 2: Inti data + UI
**Files:** Modify `Productive/host-live/index.html`
- [x] Port `core.js` ke skrip inline `LiveCore` (validasi, normalisasi, filter, statistik, CSV, sample).
- [x] Port `app.js` ke skrip inline dengan DOM baru, ikon SVG, dialog konfirmasi kustom, scroll `.tool-main`; pertahankan semua fitur.

### Task 3: Registrasi + dokumentasi
**Files:** Modify `src/components/tool-card.js`, `src/core/router.js`, `README.md`; Create `Productive/host-live/README.md`, `Productive/host-live/supabase/{schema.sql,INTEGRASI.md}`
- [x] Tambah kartu (`analitik`, `#productive/host-live`, badge BARU) + rute.
- [x] Update README root (peta folder + modul); tulis README tool; salin dokumen Supabase sebagai rencana tahap 2.

### Task 4: Test + verifikasi
**Files:** Create `tests/host-live.test.js`
- [x] Test struktur/kontrak (token, topbar, bridge tema, tanpa confirm/emoji, registrasi).
- [x] Test `LiveCore` (validasi, normalisasi, statistik, filter, CSV, sample).
- [x] Test simulasi UI (demo, wizard, draf, simpan, edit, XSS, filter, duplikat, dialog konfirmasi).
- [x] Jalankan `node --check` tiap blok script inline dan `node --test "tests/*.test.js"`.
