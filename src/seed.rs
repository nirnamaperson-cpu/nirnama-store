use sqlx::PgPool;
use uuid::Uuid;

/// Data contoh berlabel DEMO. Hanya diisi bila katalog masih kosong.
pub async fn demo(db: &PgPool) -> anyhow::Result<()> {
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM products")
        .fetch_one(db)
        .await?;
    if count > 0 {
        return Ok(());
    }
    let items = [
        (
            "Komponen",
            "komponen",
            "[DEMO] RAM DDR4 8GB",
            100_000_i64,
            5,
        ),
        (
            "Penyimpanan",
            "penyimpanan",
            "[DEMO] SSD SATA 256GB",
            200_000,
            3,
        ),
        ("Aksesori", "aksesori", "[DEMO] Keyboard USB", 50_000, 0),
    ];
    let mut tx = db.begin().await?;
    for (cat, cat_slug, name, price, stock) in items {
        let cat_id: Uuid = sqlx::query_scalar(
            "INSERT INTO categories (name, slug) VALUES ($1, $2)
             ON CONFLICT (slug) DO UPDATE SET name = categories.name RETURNING id",
        )
        .bind(cat)
        .bind(cat_slug)
        .fetch_one(&mut *tx)
        .await?;
        sqlx::query(
            "INSERT INTO products (category_id, name, slug, description, price, stock, published)
             VALUES ($1, $2, $3, $4, $5, $6, true)",
        )
        .bind(cat_id)
        .bind(name)
        .bind(crate::validate::slug(name))
        .bind("Produk contoh untuk uji tampilan. Harga dan stok bukan data asli.")
        .bind(price)
        .bind(stock)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}
