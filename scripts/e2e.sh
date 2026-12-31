#!/bin/bash
# Uji end-to-end. Butuh DATABASE_URL ke database KOSONG, serta curl dan jq.
set -u
cd "$(dirname "$0")/.."
ROOT=$PWD
: "${DATABASE_URL:?isi DATABASE_URL}"
D=$(mktemp -d)
cargo build -q || exit 1
W=$(mktemp -d); cp -r frontend "$W/"
(cd "$W" && ADMIN_EMAIL=owner@example.com \
  ADMIN_PASSWORD=password-uji-lokal-123 SEED_DEMO=true COOKIE_SECURE=false PORT=8099 \
  exec "$ROOT/target/debug/nirnama-store" >"$D/app.log" 2>&1) &
APP=$!; trap 'kill $APP 2>/dev/null' EXIT
for i in $(seq 50); do curl -s localhost:8099/healthz >/dev/null && break; sleep 0.2; done
B=http://localhost:8099; J="$D/jar"; X='X-Requested-With: t'; C='Content-Type: application/json'
fail=0
check() { if [ "$2" = "$3" ]; then echo "ok   $1"; else echo "FAIL $1: mau $2 dapat $3"; fail=1; fi; }
code() { curl -s -o "$D/body" -w '%{http_code}' -b "$J" -c "$J" "$@"; }
check health 200 "$(code $B/healthz)"
for p in / /product.html /admin.html /common.js; do check "statis $p" 200 "$(code $B$p)"; done
check katalog 3 "$(curl -s $B/api/products | jq '.items|length')"
check cari 1 "$(curl -s "$B/api/products?q=ssd" | jq '.items|length')"
check wildcard-literal 0 "$(curl -s "$B/api/products?q=%25%25_" | jq '.items|length')"
check filter 1 "$(curl -s "$B/api/products?category=komponen" | jq '.items|length')"
check detail 200 "$(code $B/api/products/demo-ram-ddr4-8gb)"
check tanpa-login 401 "$(code $B/api/admin/products)"
check tanpa-csrf 403 "$(code -X POST -H "$C" -d '{"email":"owner@example.com","password":"x"}' $B/api/admin/login)"
check password-salah 400 "$(code -X POST -H "$X" -H "$C" -d '{"email":"owner@example.com","password":"salah"}' $B/api/admin/login)"
check login 200 "$(code -X POST -H "$X" -H "$C" -d '{"email":"owner@example.com","password":"password-uji-lokal-123"}' $B/api/admin/login)"
check me 200 "$(code $B/api/admin/me)"
check kategori 200 "$(code -X POST -H "$X" -H "$C" -d '{"name":"Monitor"}' $B/api/admin/categories)"
CAT=$(jq -r .id "$D/body")
check kategori-ganda 400 "$(code -X POST -H "$X" -H "$C" -d '{"name":"Monitor"}' $B/api/admin/categories)"
printf '\x89PNG\r\n\x1a\n0000' > "$D/a.png"; echo '<svg/>' > "$D/a.svg"
check unggah 200 "$(code -X POST -H "$X" -F file=@$D/a.png $B/api/admin/upload)"
IMG=$(jq -r .url "$D/body")
check unggah-svg 400 "$(code -X POST -H "$X" -F file=@$D/a.svg $B/api/admin/upload)"
check foto-terlayani 200 "$(code "$B$IMG")"
P="{\"name\":\"Uji\",\"category_id\":\"$CAT\",\"price\":1000,\"stock\":2,\"image_url\":\"$IMG\",\"toco_url\":\"https://example.com/p\",\"published\":false}"
check buat 200 "$(code -X POST -H "$X" -H "$C" -d "$P" $B/api/admin/products)"
ID=$(jq -r .id "$D/body")
check draf-tersembunyi 3 "$(curl -s $B/api/products | jq '.items|length')"
check terbit 200 "$(code -X PUT -H "$X" -H "$C" -d "${P/false/true}" $B/api/admin/products/$ID)"
check terlihat 4 "$(curl -s $B/api/products | jq '.items|length')"
check url-jahat 400 "$(code -X POST -H "$X" -H "$C" -d '{"name":"x","price":1,"stock":1,"toco_url":"javascript:alert(1)"}' $B/api/admin/products)"
check harga-negatif 400 "$(code -X POST -H "$X" -H "$C" -d '{"name":"x","price":-1,"stock":1}' $B/api/admin/products)"
check pengaturan 200 "$(code -X PUT -H "$X" -H "$C" -d '{"whatsapp_number":"0812-0000-0000"}' $B/api/admin/settings)"
check wa-normal 6281200000000 "$(curl -s $B/api/settings | jq -r .whatsapp_number)"
check pengaturan-asing 400 "$(code -X PUT -H "$X" -H "$C" -d '{"xx":"1"}' $B/api/admin/settings)"
check hapus 200 "$(code -X DELETE -H "$X" $B/api/admin/products/$ID)"
check foto-ikut-terhapus 404 "$(code "$B$IMG")"
check hapus-kategori 200 "$(code -X DELETE -H "$X" $B/api/admin/categories/$CAT)"
cp "$J" "$D/jar.old"
check logout 200 "$(code -X POST -H "$X" $B/api/admin/logout)"
check sesi-lama-mati 401 "$(curl -s -o /dev/null -w '%{http_code}' -b "$D/jar.old" $B/api/admin/me)"
for i in $(seq 12); do last=$(code -X POST -H "$X" -H "$C" -d '{"email":"a@b.c","password":"x"}' $B/api/admin/login); done
check rate-limit 429 "$last"
if [ $fail = 0 ]; then echo SEMUA LULUS; else echo ADA GAGAL; tail -20 "$D/app.log"; exit 1; fi
