---
name: REYNAHUB — Workspace Operasional
description: Hub kumpulan webtools dengan bahasa desain Professional Business Minimalist — permukaan netral, tipografi tegas, satu aksen merah brand.
colors:
  accent-red: "#ff0000"
  accent-red-dark: "#ff3b3b"
  accent-ink: "#cc0000"
  bg-light: "#f8fafc"
  bg-dark: "#090d16"
  surface-light: "#ffffff"
  surface-dark: "#121826"
  ink: "#0f172a"
  ink-dark: "#f1f5f9"
  ink-muted: "#64748b"
  ink-muted-dark: "#94a3b8"
  surface2: "#f1f5f9"
  surface2-dark: "#1e293b"
  sidebar-ink: "#000000"
  sidebar-ink-dark: "#060911"
typography:
  display:
    fontFamily: "Geomini, Plus Jakarta Sans, sans-serif"
    fontWeight: 900
  body:
    fontFamily: "Plus Jakarta Sans, -apple-system, BlinkMacSystemFont, Segoe UI, Roboto, Helvetica, Arial, sans-serif"
    fontWeight: 400
  label:
    fontFamily: "Plus Jakarta Sans, -apple-system, BlinkMacSystemFont, Segoe UI, Roboto, Helvetica, Arial, sans-serif"
    fontWeight: 600
rounded:
  xs: "2px"
  sm: "6px"
  md: "8px"
  btn: "10px"
  card: "12px"
  panel: "16px"
  hero: "20px"
  pill: "999px"
spacing:
  sm: "8px"
  md: "14px"
  lg: "20px"
  xl: "28px"
---

# Design System: REYNAHUB — Workspace Operasional

<!-- impeccable:design-map -->
Name: REYNAHUB — Workspace Operasional
Colors: primary: accent-red #ff0000; neutral: bg-light #f8fafc; primary: accent-ink #cc0000; neutral: surface-light #ffffff; neutral: ink #0f172a
Fonts: Geomini (display); Plus Jakarta Sans (body, label)
Spacing: sm 8px, md 14px, lg 20px, xl 28px
Radius: xs 2px, sm 6px, md 8px, btn 10px, card 12px, panel 16px, hero 20px, pill 999px
North Star: "The Executive Desk"
Rules:
- The Scarce Red Rule. Merah hanya untuk identitas (titik logo), fokus keyboard, dan indikator aksi.
- The One Family Rule. Shell hub memakai Plus Jakarta Sans di semua peran teks.
- The Variable Font Rule. Plus Jakarta Sans di-host sebagai satu file variable (`assets/fonts/plus-jakarta-sans-var.woff2`, axis wght 200–800) dengan satu deklarasi `@font-face; font-weight: 200 800` — jangan memecahnya kembali jadi beberapa @font-face per bobot.
- The Response-Only Shadow Rule. Bayangan tidak muncul tanpa sebab (hover/fokus/benda utama).
Elevation:
- Card rest: 0 1px 2px rgba(17,17,17,.04)
- Card hover: 0 10px 24px -12px rgba(17,17,17,.18)
- Hero objects: 0 24px 54px -26px
Don't:
- Don't memakai metafora dekoratif (tiket, stempel, barcode, rotasi cap).
- Don't menjadikan merah latar luas atau gradien dekoratif.
- Don't pakai monospace sebagai kostum "teknikal" di shell.
- Don't pakai hard offset shadow atau border kiri tebal.
- Don't memakai emoji/glyph sebagai ikon — semua ikon SVG inline.
- Don't menambah kicker/eyebrow di atas judul — judul membawa bobotnya sendiri.
Do:
- Do pakai merah hanya untuk titik logo, fokus, dan hover aksi.
- Do pertahankan hierarki tipografi PJS (weight & size steps, bukan warna) sebagai pemisah utama.
- Do angkat kartu `translateY(-2px)` + bayangan lembut saat hover/fokus.
- Do hormati `prefers-reduced-motion`.
- Do isi jumlah modul dari data (`count-*` di app.js), jangan hardcode.
- Do pertahankan kontrak selector (`#landing-page`, `#enter-btn`, `#grid-productive`, `#grid-universal`, `.nav-btn`).
Components (13): Halaman Awal (Landing), Motion (Halaman Awal), Tombol Utama (CTA), Navigasi, Kartu Modul, Pencarian, Empty State, Modal Tentang, Primary CTA, Module Card, Top Navigation, Search Field, Module Not Found
Map: assets/fonts/plus-jakarta-sans-var.woff2
Map: assets/banner.jpg
Full: .impeccable/design-full.md (read a section when you need its detail)
