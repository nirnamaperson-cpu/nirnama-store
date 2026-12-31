use std::collections::BTreeMap;

use axum::{
    extract::{Multipart, Path, State},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    auth::Admin,
    catalog::{Product, PRODUCT_SELECT},
    error::{bad, Error, Result},
    validate, AppState,
};

#[derive(Deserialize)]
pub struct ProductInput {
    category_id: Option<Uuid>,
    name: String,
    #[serde(default)]
    description: String,
    price: i64,
    stock: i32,
    #[serde(default)]
    image_url: String,
    #[serde(default)]
    toco_url: String,
    #[serde(default)]
    published: bool,
}

impl ProductInput {
    fn validated(mut self, s: &AppState) -> Result<Self> {
        self.name = validate::text(&self.name, "Nama produk", 1, 200)?;
        self.description = validate::text(&self.description, "Deskripsi", 0, 5000)?;
        self.toco_url = validate::https_url(&self.toco_url, "URL Toco")?;
        if !(0..=1_000_000_000_000).contains(&self.price) {
            return Err(bad("Harga tidak valid"));
        }
        if !(0..=1_000_000).contains(&self.stock) {
            return Err(bad("Stok tidak valid"));
        }
        if !self.image_url.is_empty() && !s.storage.owns(&self.image_url) {
            return Err(bad("Foto harus diunggah melalui dashboard"));
        }
        Ok(self)
    }
}

pub async fn list_products(_: Admin, State(s): State<AppState>) -> Result<Json<Vec<Product>>> {
    let sql = format!("{PRODUCT_SELECT} ORDER BY p.created_at DESC, p.id");
    Ok(Json(sqlx::query_as(&sql).fetch_all(&s.db).await?))
}

pub async fn create_product(
    _: Admin,
    State(s): State<AppState>,
    Json(input): Json<ProductInput>,
) -> Result<Json<Value>> {
    let p = input.validated(&s)?;
    let id = Uuid::new_v4();
    let slug = format!("{}-{}", validate::slug(&p.name), &id.to_string()[..8]);
    sqlx::query(
        "INSERT INTO products (id, category_id, name, slug, description, price, stock,
         image_url, toco_url, published) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)",
    )
    .bind(id)
    .bind(p.category_id)
    .bind(p.name)
    .bind(slug)
    .bind(p.description)
    .bind(p.price)
    .bind(p.stock)
    .bind(p.image_url)
    .bind(p.toco_url)
    .bind(p.published)
    .execute(&s.db)
    .await?;
    Ok(Json(json!({ "id": id })))
}

/// Menghapus foto yang sudah tidak dipakai produk mana pun.
async fn discard_image(s: &AppState, url: &str) -> Result<()> {
    if url.is_empty() {
        return Ok(());
    }
    let used: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM products WHERE image_url = $1)")
            .bind(url)
            .fetch_one(&s.db)
            .await?;
    if !used {
        if let Err(e) = s.storage.delete(url).await {
            tracing::warn!("gagal menghapus foto lama: {e:#}");
        }
    }
    Ok(())
}

pub async fn update_product(
    _: Admin,
    State(s): State<AppState>,
    Path(id): Path<Uuid>,
    Json(input): Json<ProductInput>,
) -> Result<Json<Value>> {
    let p = input.validated(&s)?;
    let old: String = sqlx::query_scalar("SELECT image_url FROM products WHERE id = $1")
        .bind(id)
        .fetch_optional(&s.db)
        .await?
        .ok_or(Error::NotFound)?;
    sqlx::query(
        "UPDATE products SET category_id=$2, name=$3, description=$4, price=$5, stock=$6,
         image_url=$7, toco_url=$8, published=$9, updated_at=now() WHERE id=$1",
    )
    .bind(id)
    .bind(p.category_id)
    .bind(p.name)
    .bind(p.description)
    .bind(p.price)
    .bind(p.stock)
    .bind(&p.image_url)
    .bind(p.toco_url)
    .bind(p.published)
    .execute(&s.db)
    .await?;
    if old != p.image_url {
        discard_image(&s, &old).await?;
    }
    Ok(Json(json!({ "ok": true })))
}

pub async fn delete_product(
    _: Admin,
    State(s): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>> {
    let old: String = sqlx::query_scalar("DELETE FROM products WHERE id = $1 RETURNING image_url")
        .bind(id)
        .fetch_optional(&s.db)
        .await?
        .ok_or(Error::NotFound)?;
    discard_image(&s, &old).await?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
pub struct CategoryInput {
    name: String,
}

pub async fn create_category(
    _: Admin,
    State(s): State<AppState>,
    Json(input): Json<CategoryInput>,
) -> Result<Json<Value>> {
    let name = validate::text(&input.name, "Nama kategori", 1, 80)?;
    let id: Uuid =
        sqlx::query_scalar("INSERT INTO categories (name, slug) VALUES ($1, $2) RETURNING id")
            .bind(&name)
            .bind(validate::slug(&name))
            .fetch_one(&s.db)
            .await?;
    Ok(Json(json!({ "id": id })))
}

pub async fn update_category(
    _: Admin,
    State(s): State<AppState>,
    Path(id): Path<Uuid>,
    Json(input): Json<CategoryInput>,
) -> Result<Json<Value>> {
    let name = validate::text(&input.name, "Nama kategori", 1, 80)?;
    let done = sqlx::query("UPDATE categories SET name = $2, slug = $3 WHERE id = $1")
        .bind(id)
        .bind(&name)
        .bind(validate::slug(&name))
        .execute(&s.db)
        .await?;
    if done.rows_affected() == 0 {
        return Err(Error::NotFound);
    }
    Ok(Json(json!({ "ok": true })))
}

pub async fn delete_category(
    _: Admin,
    State(s): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>> {
    let done = sqlx::query("DELETE FROM categories WHERE id = $1")
        .bind(id)
        .execute(&s.db)
        .await?;
    if done.rows_affected() == 0 {
        return Err(Error::NotFound);
    }
    Ok(Json(json!({ "ok": true })))
}

fn validate_setting(key: &str, value: &str) -> Result<String> {
    match key {
        "store_name" => validate::text(value, "Nama toko", 1, 80),
        "tagline" => validate::text(value, "Tagline", 0, 150),
        "description" => validate::text(value, "Deskripsi toko", 0, 2000),
        "whatsapp_number" => validate::whatsapp(value),
        "whatsapp_message" => validate::text(value, "Pesan WhatsApp", 1, 500),
        "facebook_url" => validate::https_url(value, "Tautan Facebook Marketplace"),
        "address" => validate::text(value, "Alamat", 0, 300),
        "opening_hours" => validate::text(value, "Jam buka", 0, 150),
        "email" => validate::text(value, "Email", 0, 150),
        "announcement" => validate::text(value, "Pengumuman", 0, 250),
        _ => Err(bad(format!("Pengaturan tidak dikenal: {key}"))),
    }
}

pub async fn update_settings(
    _: Admin,
    State(s): State<AppState>,
    Json(input): Json<BTreeMap<String, String>>,
) -> Result<Json<Value>> {
    let mut tx = s.db.begin().await?;
    for (key, value) in input {
        let value = validate_setting(&key, &value)?;
        sqlx::query(
            "INSERT INTO settings (key, value) VALUES ($1, $2)
             ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value",
        )
        .bind(key)
        .bind(value)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn upload(
    _: Admin,
    State(s): State<AppState>,
    mut form: Multipart,
) -> Result<Json<Value>> {
    let field = form
        .next_field()
        .await
        .map_err(|_| bad("Unggahan tidak valid"))?
        .ok_or_else(|| bad("Pilih file foto"))?;
    let data = field.bytes().await.map_err(|_| bad("Foto maksimal 3 MB"))?;
    let url = s.storage.save(data.to_vec()).await?;
    Ok(Json(json!({ "url": url })))
}
