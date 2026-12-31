use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use axum::{
    extract::{FromRequestParts, State},
    http::{request::Parts, HeaderMap, Method},
    Json,
};
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use rand::RngCore;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    error::{bad, Error, Result},
    AppState,
};

const COOKIE: &str = "nirnama_session";
const SESSION_HOURS: i32 = 12;
const WINDOW: Duration = Duration::from_secs(15 * 60);
const MAX_ATTEMPTS: usize = 10;
const MAX_TOTAL: usize = 200;

/// Pembatas percobaan login: per klien, ditambah batas total sebagai cadangan.
#[derive(Default)]
pub struct LoginLimiter(Mutex<HashMap<String, Vec<Instant>>>);

impl LoginLimiter {
    fn attempt(&self, client: &str) -> bool {
        let mut map = self.0.lock().unwrap_or_else(|e| e.into_inner());
        map.retain(|_, hits| {
            hits.retain(|t| t.elapsed() < WINDOW);
            !hits.is_empty()
        });
        let total: usize = map.values().map(Vec::len).sum();
        let own = map.get(client).map_or(0, Vec::len);
        if own >= MAX_ATTEMPTS || total >= MAX_TOTAL {
            return false;
        }
        map.entry(client.to_string())
            .or_default()
            .push(Instant::now());
        true
    }

    fn reset(&self, client: &str) {
        self.0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(client);
    }
}

/// `cf-connecting-ip` diisi ulang oleh Cloudflare di depan Render, sehingga
/// tidak dapat dipalsukan di sana. Tanpa header itu semua klien digabung.
fn client_key(headers: &HeaderMap) -> String {
    headers
        .get("cf-connecting-ip")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("unknown")
        .chars()
        .take(64)
        .collect()
}

pub async fn hash_password(password: String) -> Result<String> {
    tokio::task::spawn_blocking(move || {
        Argon2::default() // Argon2id
            .hash_password(password.as_bytes(), &SaltString::generate(&mut OsRng))
            .map(|h| h.to_string())
            .map_err(|e| Error::Internal(anyhow::anyhow!("hash: {e}")))
    })
    .await
    .map_err(|e| Error::Internal(e.into()))?
}

async fn verify_password(password: String, hash: String) -> bool {
    tokio::task::spawn_blocking(move || {
        PasswordHash::new(&hash).is_ok_and(|h| {
            Argon2::default()
                .verify_password(password.as_bytes(), &h)
                .is_ok()
        })
    })
    .await
    .unwrap_or(false)
}

/// Membuat akun pemilik dari ADMIN_EMAIL dan ADMIN_PASSWORD bila belum ada admin.
pub async fn bootstrap_admin(db: &PgPool) -> anyhow::Result<()> {
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM admins")
        .fetch_one(db)
        .await?;
    if count > 0 {
        return Ok(());
    }
    let (Ok(email), Ok(password)) = (
        std::env::var("ADMIN_EMAIL"),
        std::env::var("ADMIN_PASSWORD"),
    ) else {
        tracing::warn!("belum ada admin; isi ADMIN_EMAIL dan ADMIN_PASSWORD");
        return Ok(());
    };
    anyhow::ensure!(password.len() >= 12, "ADMIN_PASSWORD minimal 12 karakter");
    let hash = hash_password(password)
        .await
        .map_err(|_| anyhow::anyhow!("gagal hashing password"))?;
    sqlx::query("INSERT INTO admins (email, password_hash) VALUES ($1, $2) ON CONFLICT DO NOTHING")
        .bind(email.trim().to_lowercase())
        .bind(hash)
        .execute(db)
        .await?;
    tracing::info!("akun admin dibuat");
    Ok(())
}

/// Permintaan yang mengubah data wajib membawa header khusus. Halaman lain
/// tidak dapat menambahkannya tanpa preflight CORS, yang tidak kita izinkan.
fn check_csrf(method: &Method, headers: &HeaderMap) -> Result<()> {
    if method == Method::GET || headers.contains_key("x-requested-with") {
        Ok(())
    } else {
        Err(Error::Forbidden)
    }
}

pub struct Admin {
    pub id: Uuid,
    pub email: String,
    token_hash: Vec<u8>,
}

impl FromRequestParts<AppState> for Admin {
    type Rejection = Error;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self> {
        check_csrf(&parts.method, &parts.headers)?;
        let jar = CookieJar::from_headers(&parts.headers);
        let token = jar.get(COOKIE).ok_or(Error::Unauthorized)?.value();
        let token_hash = Sha256::digest(token.as_bytes()).to_vec();
        let row: Option<(Uuid, String)> = sqlx::query_as(
            "SELECT a.id, a.email FROM sessions s JOIN admins a ON a.id = s.admin_id
             WHERE s.token_hash = $1 AND s.expires_at > now()",
        )
        .bind(&token_hash)
        .fetch_optional(&state.db)
        .await?;
        let (id, email) = row.ok_or(Error::Unauthorized)?;
        Ok(Admin {
            id,
            email,
            token_hash,
        })
    }
}

fn session_cookie(value: String, secure: bool) -> Cookie<'static> {
    Cookie::build((COOKIE, value))
        .path("/")
        .http_only(true)
        .secure(secure)
        .same_site(SameSite::Strict)
        .build()
}

#[derive(Deserialize)]
pub struct Login {
    email: String,
    password: String,
}

pub async fn login(
    State(s): State<AppState>,
    headers: HeaderMap,
    jar: CookieJar,
    Json(body): Json<Login>,
) -> Result<(CookieJar, Json<serde_json::Value>)> {
    check_csrf(&Method::POST, &headers)?;
    if body.password.len() > 200 {
        return Err(Error::Unauthorized);
    }
    let client = client_key(&headers);
    if !s.limiter.attempt(&client) {
        return Err(Error::TooMany);
    }
    let row: Option<(Uuid, String)> =
        sqlx::query_as("SELECT id, password_hash FROM admins WHERE email = $1")
            .bind(body.email.trim().to_lowercase())
            .fetch_optional(&s.db)
            .await?;
    let Some((id, hash)) = row else {
        // Samakan waktu respons agar email tidak dapat ditebak.
        let _ = hash_password(body.password).await;
        return Err(bad("Email atau password salah"));
    };
    if !verify_password(body.password, hash).await {
        return Err(bad("Email atau password salah"));
    }
    s.limiter.reset(&client);

    let mut raw = [0u8; 32];
    OsRng.fill_bytes(&mut raw);
    let token: String = raw.iter().map(|b| format!("{b:02x}")).collect();

    sqlx::query("DELETE FROM sessions WHERE expires_at <= now()")
        .execute(&s.db)
        .await?;
    sqlx::query(
        "INSERT INTO sessions (token_hash, admin_id, expires_at)
         VALUES ($1, $2, now() + make_interval(hours => $3))",
    )
    .bind(Sha256::digest(token.as_bytes()).to_vec())
    .bind(id)
    .bind(SESSION_HOURS)
    .execute(&s.db)
    .await?;

    Ok((
        jar.add(session_cookie(token, s.secure_cookie)),
        Json(serde_json::json!({ "ok": true })),
    ))
}

pub async fn me(admin: Admin) -> Json<serde_json::Value> {
    Json(serde_json::json!({ "email": admin.email }))
}

pub async fn logout(
    admin: Admin,
    State(s): State<AppState>,
    jar: CookieJar,
) -> Result<(CookieJar, Json<serde_json::Value>)> {
    sqlx::query("DELETE FROM sessions WHERE token_hash = $1")
        .bind(&admin.token_hash)
        .execute(&s.db)
        .await?;
    Ok((
        jar.remove(session_cookie(String::new(), s.secure_cookie)),
        Json(serde_json::json!({ "ok": true })),
    ))
}

#[derive(Deserialize)]
pub struct PasswordChange {
    current: String,
    new: String,
}

pub async fn change_password(
    admin: Admin,
    State(s): State<AppState>,
    Json(body): Json<PasswordChange>,
) -> Result<Json<serde_json::Value>> {
    if !(12..=200).contains(&body.new.len()) {
        return Err(bad("Password baru harus 12–200 karakter"));
    }
    let key = format!("password:{}", admin.id);
    if !s.limiter.attempt(&key) {
        return Err(Error::TooMany);
    }
    let hash: String = sqlx::query_scalar("SELECT password_hash FROM admins WHERE id = $1")
        .bind(admin.id)
        .fetch_one(&s.db)
        .await?;
    if body.current.len() > 200 || !verify_password(body.current, hash).await {
        return Err(bad("Password saat ini salah"));
    }
    s.limiter.reset(&key);
    let new_hash = hash_password(body.new).await?;
    let mut tx = s.db.begin().await?;
    sqlx::query("UPDATE admins SET password_hash = $1 WHERE id = $2")
        .bind(new_hash)
        .bind(admin.id)
        .execute(&mut *tx)
        .await?;
    // Keluarkan semua perangkat lain.
    sqlx::query("DELETE FROM sessions WHERE admin_id = $1 AND token_hash <> $2")
        .bind(admin.id)
        .bind(&admin.token_hash)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn password_uses_argon2id_and_verifies() {
        let hash = hash_password("rahasia-sekali-123".into()).await.unwrap();
        assert!(hash.starts_with("$argon2id$"));
        assert!(verify_password("rahasia-sekali-123".into(), hash.clone()).await);
        assert!(!verify_password("salah".into(), hash).await);
    }

    #[test]
    fn limiter_blocks_per_client() {
        let l = LoginLimiter::default();
        assert!((0..MAX_ATTEMPTS).all(|_| l.attempt("a")));
        assert!(!l.attempt("a"));
        assert!(l.attempt("b"));
        l.reset("a");
        assert!(l.attempt("a"));
    }
}
