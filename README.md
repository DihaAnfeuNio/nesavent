# Nesavent: Platform Tiket & Event Kampus UNESA

Nesavent adalah aplikasi web full-stack penjualan dan pengelolaan tiket event untuk ekosistem kampus **Universitas Negeri Surabaya (UNESA)**, dibangun menggunakan **Laravel for Rust**, **SQLite (WAL) / PostgreSQL**, dan **Inertia.js v3 + React + TypeScript + Tailwind CSS v4**.

> **Catatan:** Nesavent adalah proyek independen berbasis komunitas dan **tidak berafiliasi secara resmi** dengan Universitas Negeri Surabaya (UNESA).

## Fitur Utama

### Beranda, Katalog & Direktori Publik
- **5 Lokasi Kampus:** Kampus 1 Ketintang (Surabaya), Kampus 2 Lidah Wetan (Surabaya), Kampus 3 Moestopo (Surabaya), Kampus 5 Magetan (PSDKU), dan Online / Hybrid.
- **13 Fakultas / Unit Akademik + Lintas Fakultas:**
  - Kampus 1 Ketintang: `FT`, `FEB`, `FMIPA`, `FISIPOL`, `FH`, `FV`
  - Kampus 2 Lidah Wetan: `FIP`, `FBS`, `FIKK`, `FPsi`, `FK`
  - Kampus 3 Moestopo: `FKP` (Fakultas Ketahanan Pangan)
  - Kampus 5 Magetan: `PSDKU`
  - Umum: `LINTAS_FAKULTAS`
- **Beranda Visual, Katalog & Kalender:** Banner event sorotan, 6 kategori ikon, filter sidebar kiri, pengurutan (`soonest`, `newest`, `price_asc`, `free_first`), paginasi 9 event/halaman, kalender bulanan (`/calendar`), direktori penyelenggara (`/organizers`), event tersimpan (`/saved`), dan ekspor kalender `.ics`.
- **SEO & PWA:** Meta OpenGraph + gambar share default (`/og-default.png`), JSON-LD `Event`, `/robots.txt`, `/sitemap.xml`, `manifest.webmanifest`, Service Worker (`/sw.js`), dan cache dompet tiket offline.

### Akun Google, Dompet Tiket & Transaksi Peserta
- **Google OAuth & Verifikasi Civitas UNESA:** Login dengan Google serta aturan akses `Terbuka untuk Umum` maupun `Khusus Civitas UNESA` (`@mhs.unesa.ac.id` / `@unesa.ac.id`, atau NIM 10-12 digit + Fakultas UNESA).
- **Checkout Anti-Oversell, Kode Promo & Waitlist:** Hold 15 menit, rate limit checkout, kode promo nominal/persen, notifikasi waitlist otomatis, serta pertanyaan registrasi kustom dari penyelenggara.
- **Pengelolaan Tiket & Keuangan Pembeli (`/tickets`):**
  - QR Code bertanda tangan HMAC-SHA256 (`NSV-XXXX-XXXX`), unduh PNG, perbesar QR luring.
  - Ubah nama/NIM peserta dan transfer kepemilikan tiket antar-akun sebelum check-in.
  - Unduh **E-Sertifikat PDF** (termasuk latar JPEG kustom) serta **Kuitansi Pembayaran PDF** (`GET /orders/{order}/receipt.pdf`).
  - Riwayat lengkap pesanan dan pengajuan refund sebelum acara dimulai (`POST /orders/{order}/refund`).

### Portal Organizer (`dashboard.nesavent.id`) & Admin
- **Portal Tim & Profil Organisasi:** Pengajuan & moderasi organizer, undangan anggota tim (`Owner`, `Manager`, `Scanner Staff`), serta edit profil publik & logo organisasi (`/organizer/profile`).
- **Manajemen Event, LPJ & Keuangan:** CRUD event dengan optimasi poster WebP di browser, builder pertanyaan kustom saat checkout, tabel peserta & jawaban kustom, ekspor CSV bebas formula injection, pengumuman email peserta, statistik penjualan/LPJ, review permintaan refund, dan pengajuan pencairan dana (`PayoutRequest`).
- **Check-in Hari-H:** Pemindai QR + snapshot & sinkronisasi offline untuk area sinyal lemah.
- **Panel Admin (`/admin`):** Moderasi organizer, log audit permanen, kurasi banner sorotan beranda (`is_featured`), dan verifikasi pencairan dana organizer.

## Menjalankan Secara Lokal (SQLite)

```bash
cp .env.example .env
pnpm install
npm run build:ssr
cargo run -- migrate
cargo run -- db:seed
cargo run
```

Buka `http://127.0.0.1:8000` di browser. Untuk pengembangan dengan hot reload:

```bash
npm run dev
```

## Menjalankan dengan PostgreSQL Lokal (Docker)

Jika ingin menguji atau menjalankan aplikasi secara lokal dengan PostgreSQL 17 ([docker-compose.yml](docker-compose.yml)):

```bash
# Gunakan POSTGRES_PORT=5433 jika port 5432 sudah dipakai container/database lain di host
POSTGRES_PORT=5433 docker compose up -d postgres

DB_CONNECTION=postgres DATABASE_URL=postgres://nesavent:nesavent@127.0.0.1:5433/nesavent \
  cargo run --no-default-features --features postgres -- migrate

DB_CONNECTION=postgres DATABASE_URL=postgres://nesavent:nesavent@127.0.0.1:5433/nesavent \
  cargo run --no-default-features --features postgres -- db:seed

DB_CONNECTION=postgres DATABASE_URL=postgres://nesavent:nesavent@127.0.0.1:5433/nesavent \
  cargo run --no-default-features --features postgres
```

## Deploy Produksi (Docker + PostgreSQL + Caddy)

Paket produksi tersedia di [Dockerfile](Dockerfile), [docker-compose.prod.yml](docker-compose.prod.yml), dan [deploy/Caddyfile](deploy/Caddyfile) untuk domain utama `nesavent.id` dan portal `dashboard.nesavent.id` (dengan volume persisten untuk PostgreSQL, Redis, dan `storage/app/public`).

```bash
# Siapkan .env.production berdasarkan .env.example (PostgreSQL, APP_URL, DASHBOARD_URL, Google OAuth, payment live, SMTP)
# Stack produksi mencakup layanan: postgres, redis, app, ssr, queue, scheduler, dan caddy.
docker compose -f docker-compose.prod.yml up -d --build
docker compose -f docker-compose.prod.yml exec app nesavent migrate
```

## Pengujian & Verifikasi

```bash
cargo test
cargo clippy --all-targets
cargo check --no-default-features --features postgres
npm run types:check
npm run check
npm run build:ssr
```

## Dokumentasi & Lisensi

- [Arah Visual & Sistem Desain (DESIGN.md)](DESIGN.md)
- Dirilis di bawah lisensi [MIT](LICENSE.md).
