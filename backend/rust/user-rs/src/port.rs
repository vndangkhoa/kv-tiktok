//! The Rust port of `api/routes/user.py`.

#![forbid(unsafe_code)]

const FALLBACK_ACCOUNTS: &[(&str, &str)] = &[
    ("cciinnn", "👑 CiiN (Bùi Thảo Ly)"),
    ("hoaa.hanassii", "💃 Hoa Hanassii"),
    ("lebong95", "💪 Lê Bống"),
    ("tieu_hy26", "👰 Tiểu Hý"),
    ("hieuthuhai2222", "🎧 HIEUTHUHAI"),
    ("mtp.fan", "🎤 Sơn Tùng M-TP"),
    ("changmakeup", "💄 Changmakeup"),
    ("theanh28entertainment", "🎬 Theanh28"),
    ("linhbarbie", "👗 Linh Barbie"),
    ("phuonglykchau", "✨ Phương Ly"),
    ("phimtieutrang", "📺 Tiểu Trang"),
    ("nhunguyendy", "💕 Như Nguyễn"),
    ("trucnhantv", "🎤 Trúc Nhân"),
    ("justvietanh", "😄 Just Việt Anh"),
    ("minngu.official", "🌸 Min NGU"),
    ("quangdangofficial", "🕺 Quang Đăng"),
    ("minhhangofficial", "👑 Minh Hằng"),
    ("dungntt", "🎭 Dũng NTT"),
    ("chipu88", "🎤 Chi Pu"),
    ("kaydinh", "🎵 Kay Dinh"),
];

/// Return up to `limit` fallback Vietnamese TikTok creator accounts.
#[must_use]
pub fn fallback_accounts_slice(limit: usize) -> Vec<serde_json::Value> {
    FALLBACK_ACCOUNTS
        .iter()
        .take(limit)
        .map(|(username, nickname)| {
            serde_json::json!({
                "username": username,
                "nickname": nickname,
                "region": "VN",
            })
        })
        .collect()
}

/// Port of `get_fallback_accounts` (`api/routes/user.py:285`).
pub fn get_fallback_accounts() -> Result<serde_json::Value, String> {
    Ok(serde_json::Value::Array(fallback_accounts_slice(
        FALLBACK_ACCOUNTS.len(),
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_accounts_count_and_slice() {
        let all = get_fallback_accounts();
        assert!(all.is_ok());
        let arr = all.unwrap_or(serde_json::Value::Null);
        assert_eq!(arr.as_array().map(Vec::len), Some(20));

        let top10 = fallback_accounts_slice(10);
        assert_eq!(top10.len(), 10);
        assert_eq!(top10[0]["username"], "cciinnn");
        assert_eq!(top10[9]["username"], "phuonglykchau");
    }
}
