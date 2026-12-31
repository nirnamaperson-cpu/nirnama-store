# NIRNAMA STORE

Computer Parts & Electronics — katalog toko dengan dashboard admin.

## Arsitektur

Satu layanan Rust (Axum + SQLx) menyajikan API dan frontend statis (HTML/CSS/JS
tanpa framework) dari origin yang sama. Database: Supabase PostgreSQL. Foto:
Supabase Storage. Hosting: Render (Web Service, runtime Rust, Singapura).

```
src/         backend (auth, catalog, admin, storage, validate, seed)
frontend/    index.html, product.html, admin.html
migrations/  skema database, dijalankan otomatis saat start
supabase/    setup sekali pakai (peran DB, skema, bucket)
scripts/     uji end-to-end
```

## Environment variables

| Nama | Keterangan |
|---|---|
| `DATABASE_URL` | Session pooler Supabase (port 5432), user `nirnama_app.<ref>`, `?sslmode=require` |
| `SUPABASE_URL` | `https://<ref>.supabase.co` |
| `SUPABASE_SERVICE_ROLE_KEY` | **Rahasia.** Tanpa ini unggah foto nonaktif |
| `ADMIN_EMAIL`, `ADMIN_PASSWORD` | Membuat akun pemilik bila belum ada (min. 12 karakter) |
| `SEED_DEMO` | `true` mengisi produk berlabel DEMO bila katalog kosong |
| `COOKIE_SECURE` | `false` hanya untuk pengembangan lokal |

Jangan pernah commit nilai rahasia.

## Menjalankan lokal

```sh
DATABASE_URL=postgres://user:pass@localhost/nirnama \
ADMIN_EMAIL=owner@example.com ADMIN_PASSWORD='ganti-dengan-password-panjang' \
SEED_DEMO=true COOKIE_SECURE=false cargo run
```

Buka `http://localhost:8080` dan `/admin.html`. Tanpa variabel Supabase, foto
disimpan di folder `uploads/`.

## Pengujian

```sh
cargo test
DATABASE_URL=postgres://.../database_kosong scripts/e2e.sh
```

## Deployment (Render)

- Build: `cargo build --release`
- Start: `./target/release/nirnama-store`
- Health check: `/healthz`
- Auto-deploy setiap push ke branch yang dipilih.

Catatan paket gratis: layanan Render tidur setelah tidak ada pengunjung
(kunjungan pertama lambat), dan proyek Supabase gratis dapat dijeda bila lama
tidak aktif.

## Alternatif: hosting container (`Dockerfile`)

Untuk hosting berbasis Docker (misalnya Back4app Containers), pilih branch ini,
port `8080`, health check `/healthz`, dan isi environment variables di atas.

## Keamanan

- Password di-hash Argon2id; token sesi acak, hanya hash-nya yang disimpan.
- Cookie `HttpOnly`, `Secure`, `SameSite=Strict`, berlaku 12 jam.
- Endpoint yang mengubah data wajib header `X-Requested-With` (anti-CSRF).
- Percobaan login dibatasi per IP.
- Jenis foto diperiksa dari isi file.
- Tabel berada di skema privat dengan RLS aktif; backend memakai peran terbatas.
