use crate::error::{bad, Result};

pub fn text(value: &str, field: &str, min: usize, max: usize) -> Result<String> {
    let v = value.trim();
    let n = v.chars().count();
    if n < min || n > max {
        return Err(bad(format!("{field} harus {min}–{max} karakter")));
    }
    Ok(v.to_string())
}

/// Kosong diperbolehkan; selain itu wajib https tanpa spasi.
pub fn https_url(value: &str, field: &str) -> Result<String> {
    let v = text(value, field, 0, 500)?;
    let valid = v.is_empty()
        || (v.starts_with("https://")
            && v.len() > 8
            && !v[8..].starts_with('/')
            && !v.chars().any(|c| c.is_whitespace() || c.is_control()));
    if valid {
        Ok(v)
    } else {
        Err(bad(format!("{field} harus diawali https://")))
    }
}

/// Menormalkan nomor ke format internasional untuk wa.me (08xx -> 628xx).
pub fn whatsapp(value: &str) -> Result<String> {
    let cleaned: String = value
        .chars()
        .filter(|c| !matches!(c, ' ' | '-' | '+' | '(' | ')'))
        .collect();
    if cleaned.is_empty() {
        return Ok(cleaned);
    }
    if !cleaned.chars().all(|c| c.is_ascii_digit()) {
        return Err(bad("Nomor WhatsApp hanya boleh berisi angka"));
    }
    let n = match cleaned.strip_prefix('0') {
        Some(rest) => format!("62{rest}"),
        None => cleaned,
    };
    if !(9..=15).contains(&n.len()) {
        return Err(bad("Panjang nomor WhatsApp tidak valid"));
    }
    Ok(n)
}

pub fn slug(value: &str) -> String {
    let mut out = String::new();
    for c in value.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let out = out.trim_end_matches('-').to_string();
    if out.is_empty() {
        "item".into()
    } else {
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls() {
        assert!(https_url("", "u").is_ok());
        assert!(https_url("https://example.com/p/1", "u").is_ok());
        for bad_url in [
            "http://a.com",
            "javascript:alert(1)",
            "https://",
            "https:///x",
            "https://a b",
        ] {
            assert!(https_url(bad_url, "u").is_err(), "{bad_url}");
        }
    }

    #[test]
    fn phone_numbers() {
        assert_eq!(whatsapp("0812-0000-0000").unwrap(), "6281200000000");
        assert_eq!(whatsapp("+62 812 0000 0000").unwrap(), "6281200000000");
        assert!(whatsapp("abc").is_err());
        assert!(whatsapp("123").is_err());
    }

    #[test]
    fn slugs() {
        assert_eq!(slug("  RAM DDR4 8GB (DEMO)! "), "ram-ddr4-8gb-demo");
        assert_eq!(slug("***"), "item");
    }
}
