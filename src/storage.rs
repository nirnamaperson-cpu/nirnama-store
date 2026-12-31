use std::path::PathBuf;

use uuid::Uuid;

use crate::error::{bad, Result};

const BUCKET: &str = "product-images";
const MAX_BYTES: usize = 3 * 1024 * 1024;

pub enum Storage {
    Supabase {
        base: String,
        key: String,
        http: reqwest::Client,
    },
    /// Supabase diatur tetapi kunci belum diisi: toko tetap jalan, unggah ditolak.
    MissingKey,
    /// Hanya untuk pengembangan lokal; disk hosting gratis tidak permanen.
    Local(PathBuf),
}

/// Jenis file ditentukan dari isi, bukan nama atau Content-Type kiriman klien.
fn detect(data: &[u8]) -> Option<(&'static str, &'static str)> {
    if data.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(("jpg", "image/jpeg"))
    } else if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(("png", "image/png"))
    } else if data.len() > 12 && &data[..4] == b"RIFF" && &data[8..12] == b"WEBP" {
        Some(("webp", "image/webp"))
    } else {
        None
    }
}

/// Kunci lama (JWT) juga dikirim sebagai Bearer; kunci `sb_secret_` cukup
/// lewat header `apikey`, gateway Supabase yang menerjemahkannya.
fn authorize(req: reqwest::RequestBuilder, key: &str) -> reqwest::RequestBuilder {
    let req = req.header("apikey", key);
    if key.starts_with("eyJ") {
        req.bearer_auth(key)
    } else {
        req
    }
}

impl Storage {
    pub fn from_env() -> anyhow::Result<Self> {
        let var = |k| std::env::var(k).ok().filter(|v: &String| !v.is_empty());
        match (var("SUPABASE_URL"), var("SUPABASE_SERVICE_ROLE_KEY")) {
            (Some(url), Some(key)) => Ok(Storage::Supabase {
                base: url.trim_end_matches('/').to_string(),
                key,
                http: reqwest::Client::builder()
                    .timeout(std::time::Duration::from_secs(30))
                    .build()?,
            }),
            (None, None) => {
                tracing::warn!(
                    "Supabase Storage belum diatur; foto disimpan lokal (tidak permanen)"
                );
                std::fs::create_dir_all("uploads")?;
                Ok(Storage::Local("uploads".into()))
            }
            (Some(_), None) => {
                tracing::warn!("SUPABASE_SERVICE_ROLE_KEY belum diisi; unggah foto dinonaktifkan");
                Ok(Storage::MissingKey)
            }
            (None, Some(_)) => anyhow::bail!("SUPABASE_URL wajib diisi"),
        }
    }

    pub fn local_dir(&self) -> Option<&PathBuf> {
        match self {
            Storage::Local(d) => Some(d),
            Storage::Supabase { .. } | Storage::MissingKey => None,
        }
    }

    fn public_prefix(&self) -> Option<String> {
        match self {
            Storage::Supabase { base, .. } => {
                Some(format!("{base}/storage/v1/object/public/{BUCKET}/"))
            }
            Storage::Local(_) => Some("/uploads/".into()),
            Storage::MissingKey => None,
        }
    }

    fn file_name<'a>(&self, url: &'a str) -> Option<&'a str> {
        let name = url.strip_prefix(&self.public_prefix()?)?;
        let safe = name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
            && !name.starts_with('.')
            && !name.is_empty();
        safe.then_some(name)
    }

    pub fn owns(&self, url: &str) -> bool {
        self.file_name(url).is_some()
    }

    pub async fn save(&self, data: Vec<u8>) -> Result<String> {
        if data.len() > MAX_BYTES {
            return Err(bad("Foto maksimal 3 MB"));
        }
        let (ext, mime) = detect(&data).ok_or_else(|| bad("Foto harus JPG, PNG, atau WebP"))?;
        let name = format!("{}.{ext}", Uuid::new_v4());
        match self {
            Storage::MissingKey => {
                return Err(bad(
                    "Unggah foto belum aktif: kunci Supabase belum diisi di server",
                ))
            }
            Storage::Supabase { base, key, http } => {
                authorize(
                    http.post(format!("{base}/storage/v1/object/{BUCKET}/{name}")),
                    key,
                )
                .header("content-type", mime)
                .body(data)
                .send()
                .await
                .and_then(|r| r.error_for_status())
                .map_err(anyhow::Error::from)?;
            }
            Storage::Local(dir) => tokio::fs::write(dir.join(&name), data)
                .await
                .map_err(anyhow::Error::from)?,
        }
        Ok(format!(
            "{}{name}",
            self.public_prefix().unwrap_or_default()
        ))
    }

    pub async fn delete(&self, url: &str) -> anyhow::Result<()> {
        let Some(name) = self.file_name(url) else {
            return Ok(());
        };
        match self {
            Storage::Supabase { base, key, http } => {
                authorize(
                    http.delete(format!("{base}/storage/v1/object/{BUCKET}/{name}")),
                    key,
                )
                .send()
                .await?
                .error_for_status()?;
            }
            Storage::Local(dir) => tokio::fs::remove_file(dir.join(name)).await?,
            Storage::MissingKey => {}
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_by_content() {
        assert_eq!(detect(&[0xFF, 0xD8, 0xFF, 0]).unwrap().0, "jpg");
        assert_eq!(detect(b"RIFF0000WEBPxxxx").unwrap().0, "webp");
        assert!(detect(b"<svg onload=alert(1)>").is_none());
    }

    #[test]
    fn only_own_urls_without_traversal() {
        let s = Storage::Local("uploads".into());
        assert!(s.owns("/uploads/abc-1.jpg"));
        assert!(!s.owns("/uploads/../.env"));
        assert!(!s.owns("https://evil.example/x.jpg"));
    }
}
