mod admin;
mod auth;
mod catalog;
mod error;
mod seed;
mod storage;
mod validate;

use std::{net::SocketAddr, sync::Arc};

use axum::{
    extract::{DefaultBodyLimit, State},
    http::{header, HeaderName, HeaderValue},
    routing::{delete, get, post, put},
    Router,
};
use sqlx::{postgres::PgPoolOptions, PgPool};
use tower_http::{services::ServeDir, set_header::SetResponseHeaderLayer, trace::TraceLayer};

use crate::{error::Result, storage::Storage};

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub storage: Arc<Storage>,
    pub limiter: Arc<auth::LoginLimiter>,
    pub secure_cookie: bool,
}

async fn health(State(s): State<AppState>) -> Result<&'static str> {
    sqlx::query("SELECT 1").execute(&s.db).await?;
    Ok("ok")
}

fn header_layer(name: HeaderName, value: &'static str) -> SetResponseHeaderLayer<HeaderValue> {
    SetResponseHeaderLayer::if_not_present(name, HeaderValue::from_static(value))
}

fn router(state: AppState) -> Router {
    let admin_api = Router::new()
        .route("/me", get(auth::me))
        .route("/logout", post(auth::logout))
        .route("/password", put(auth::change_password))
        .route(
            "/products",
            get(admin::list_products).post(admin::create_product),
        )
        .route(
            "/products/{id}",
            put(admin::update_product).delete(admin::delete_product),
        )
        .route("/categories", post(admin::create_category))
        .route(
            "/categories/{id}",
            delete(admin::delete_category).put(admin::update_category),
        )
        .route("/settings", put(admin::update_settings))
        .route("/upload", post(admin::upload));

    let api = Router::new()
        .route("/settings", get(catalog::settings))
        .route("/categories", get(catalog::categories))
        .route("/products", get(catalog::products))
        .route("/products/{slug}", get(catalog::product))
        .route("/admin/login", post(auth::login))
        .nest("/admin", admin_api)
        .layer(header_layer(header::CACHE_CONTROL, "no-store"));

    let mut app = Router::new()
        .route("/healthz", get(health))
        .nest("/api", api)
        .fallback_service(ServeDir::new("frontend"));
    if let Some(dir) = state.storage.local_dir() {
        app = app.nest_service("/uploads", ServeDir::new(dir));
    }

    app.layer(DefaultBodyLimit::max(4 * 1024 * 1024))
        .layer(header_layer(
            header::CONTENT_SECURITY_POLICY,
            "default-src 'self'; img-src 'self' https: data:; object-src 'none'; \
             base-uri 'none'; form-action 'self'; frame-ancestors 'none'",
        ))
        .layer(header_layer(header::X_CONTENT_TYPE_OPTIONS, "nosniff"))
        .layer(header_layer(
            header::REFERRER_POLICY,
            "strict-origin-when-cross-origin",
        ))
        .layer(header_layer(
            header::STRICT_TRANSPORT_SECURITY,
            "max-age=31536000",
        ))
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();

    let database_url =
        std::env::var("DATABASE_URL").map_err(|_| anyhow::anyhow!("DATABASE_URL wajib diisi"))?;
    let db = PgPoolOptions::new()
        .max_connections(5)
        .connect(&database_url)
        .await?;
    sqlx::migrate!().run(&db).await?;

    auth::bootstrap_admin(&db).await?;
    if std::env::var("SEED_DEMO").is_ok_and(|v| v == "true") {
        seed::demo(&db).await?;
    }

    let state = AppState {
        db,
        storage: Arc::new(Storage::from_env()?),
        limiter: Arc::default(),
        // Hanya dimatikan untuk pengembangan lokal lewat HTTP.
        secure_cookie: std::env::var("COOKIE_SECURE").map_or(true, |v| v != "false"),
    };

    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8080);
    let listener = tokio::net::TcpListener::bind(SocketAddr::from(([0, 0, 0, 0], port))).await?;
    tracing::info!("mendengarkan di port {port}");
    axum::serve(listener, router(state))
        .with_graceful_shutdown(async {
            let mut term =
                tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
                    .expect("signal handler");
            tokio::select! {
                _ = term.recv() => {}
                _ = tokio::signal::ctrl_c() => {}
            }
        })
        .await?;
    Ok(())
}
