use std::collections::BTreeMap;

use axum::{
    extract::{Path, Query, State},
    Json,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    error::{Error, Result},
    AppState,
};

#[derive(Serialize, sqlx::FromRow)]
pub struct Product {
    pub id: Uuid,
    pub category_id: Option<Uuid>,
    pub category_name: Option<String>,
    pub name: String,
    pub slug: String,
    pub description: String,
    pub price: i64,
    pub stock: i32,
    pub image_url: String,
    pub toco_url: String,
    pub published: bool,
    pub updated_at: DateTime<Utc>,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Category {
    id: Uuid,
    name: String,
    slug: String,
}

pub const PRODUCT_SELECT: &str = "SELECT p.id, p.category_id, c.name AS category_name, p.name,
    p.slug, p.description, p.price, p.stock, p.image_url, p.toco_url, p.published, p.updated_at
    FROM products p LEFT JOIN categories c ON c.id = p.category_id";

pub async fn settings(State(s): State<AppState>) -> Result<Json<BTreeMap<String, String>>> {
    let rows: Vec<(String, String)> = sqlx::query_as("SELECT key, value FROM settings")
        .fetch_all(&s.db)
        .await?;
    Ok(Json(rows.into_iter().collect()))
}

pub async fn categories(State(s): State<AppState>) -> Result<Json<Vec<Category>>> {
    Ok(Json(
        sqlx::query_as("SELECT id, name, slug FROM categories ORDER BY name")
            .fetch_all(&s.db)
            .await?,
    ))
}

#[derive(Deserialize)]
pub struct Filter {
    q: Option<String>,
    category: Option<String>,
    page: Option<i64>,
}

#[derive(Serialize)]
pub struct Page {
    items: Vec<Product>,
    has_more: bool,
}

const PER_PAGE: usize = 24;

pub async fn products(State(s): State<AppState>, Query(f): Query<Filter>) -> Result<Json<Page>> {
    let q: String = f.q.unwrap_or_default().trim().chars().take(100).collect();
    // Karakter khusus LIKE diperlakukan sebagai teks biasa.
    let pattern = format!(
        "%{}%",
        q.replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_")
    );
    let page = f.page.unwrap_or(1).clamp(1, 10_000);
    let sql = format!(
        "{PRODUCT_SELECT} WHERE p.published
         AND (p.name ILIKE $1 OR p.description ILIKE $1)
         AND ($2 = '' OR c.slug = $2)
         ORDER BY p.created_at DESC, p.id LIMIT $3 OFFSET $4"
    );
    let mut items: Vec<Product> = sqlx::query_as(&sql)
        .bind(pattern)
        .bind(f.category.unwrap_or_default())
        .bind(PER_PAGE as i64 + 1)
        .bind((page - 1) * PER_PAGE as i64)
        .fetch_all(&s.db)
        .await?;
    let has_more = items.len() > PER_PAGE;
    items.truncate(PER_PAGE);
    Ok(Json(Page { items, has_more }))
}

pub async fn product(State(s): State<AppState>, Path(slug): Path<String>) -> Result<Json<Product>> {
    let sql = format!("{PRODUCT_SELECT} WHERE p.published AND p.slug = $1");
    sqlx::query_as(&sql)
        .bind(slug)
        .fetch_optional(&s.db)
        .await?
        .map(Json)
        .ok_or(Error::NotFound)
}
