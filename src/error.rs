use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};

#[derive(Debug)]
pub enum Error {
    BadRequest(String),
    Unauthorized,
    Forbidden,
    NotFound,
    TooMany,
    Internal(anyhow::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

pub fn bad(msg: impl Into<String>) -> Error {
    Error::BadRequest(msg.into())
}

impl From<sqlx::Error> for Error {
    fn from(e: sqlx::Error) -> Self {
        if let Some(db) = e.as_database_error() {
            if db.is_unique_violation() {
                return bad("Data dengan nama yang sama sudah ada");
            }
            if db.is_foreign_key_violation() {
                return bad("Kategori tidak ditemukan");
            }
        }
        Error::Internal(e.into())
    }
}

impl From<anyhow::Error> for Error {
    fn from(e: anyhow::Error) -> Self {
        Error::Internal(e)
    }
}

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        let (status, msg) = match self {
            Error::BadRequest(m) => (StatusCode::BAD_REQUEST, m),
            Error::Unauthorized => (StatusCode::UNAUTHORIZED, "Silakan login".into()),
            Error::Forbidden => (StatusCode::FORBIDDEN, "Permintaan ditolak".into()),
            Error::NotFound => (StatusCode::NOT_FOUND, "Tidak ditemukan".into()),
            Error::TooMany => (
                StatusCode::TOO_MANY_REQUESTS,
                "Terlalu banyak percobaan. Coba lagi dalam 15 menit".into(),
            ),
            Error::Internal(e) => {
                tracing::error!("{e:#}");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Terjadi kesalahan server".into(),
                )
            }
        };
        (status, Json(serde_json::json!({ "error": msg }))).into_response()
    }
}
