use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use chrono::Utc;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct JwtInfo {
    pub exp: Option<i64>,
    pub iat: Option<i64>,
    pub is_expired: bool,
    pub remaining_seconds: Option<i64>,
    pub remaining_label: String,
}

pub fn normalize_token(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix("Bearer ").or_else(|| trimmed.strip_prefix("bearer ")) {
        rest.trim().to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn is_plausible_jwt(raw: &str) -> bool {
    let tok = normalize_token(raw);
    let parts: Vec<&str> = tok.split('.').collect();
    parts.len() == 3 && parts.iter().all(|p| !p.is_empty())
}

pub fn inspect_jwt(raw: &str) -> JwtInfo {
    inspect_jwt_at(raw, Utc::now().timestamp())
}

pub fn inspect_jwt_at(raw: &str, now_ts: i64) -> JwtInfo {
    let tok = normalize_token(raw);
    let parts: Vec<&str> = tok.split('.').collect();
    if parts.len() != 3 {
        return JwtInfo {
            exp: None,
            iat: None,
            is_expired: false,
            remaining_seconds: None,
            remaining_label: "未知有效期".to_string(),
        };
    }

    let payload_b64 = parts[1].trim_end_matches('=');
    let decoded = match URL_SAFE_NO_PAD.decode(payload_b64) {
        Ok(bytes) => bytes,
        Err(_) => {
            return JwtInfo {
                exp: None,
                iat: None,
                is_expired: false,
                remaining_seconds: None,
                remaining_label: "无法解析".to_string(),
            }
        }
    };

    let json: serde_json::Value = match serde_json::from_slice(&decoded) {
        Ok(v) => v,
        Err(_) => {
            return JwtInfo {
                exp: None,
                iat: None,
                is_expired: false,
                remaining_seconds: None,
                remaining_label: "无法解析".to_string(),
            }
        }
    };

    let exp = json.get("exp").and_then(|v| v.as_i64());
    let iat = json.get("iat").and_then(|v| v.as_i64());

    match exp {
        Some(exp_ts) => {
            let diff = exp_ts - now_ts;
            if diff <= 0 {
                JwtInfo {
                    exp: Some(exp_ts),
                    iat,
                    is_expired: true,
                    remaining_seconds: Some(0),
                    remaining_label: "已过期".to_string(),
                }
            } else {
                let days = diff / 86_400;
                let hours = (diff % 86_400) / 3_600;
                let mins = (diff % 3_600) / 60;
                let label = if days > 0 {
                    format!("{days}天 {hours}小时")
                } else if hours > 0 {
                    format!("{hours}小时 {mins}分钟")
                } else {
                    format!("{}分钟", mins.max(1))
                };
                JwtInfo {
                    exp: Some(exp_ts),
                    iat,
                    is_expired: false,
                    remaining_seconds: Some(diff),
                    remaining_label: label,
                }
            }
        }
        None => JwtInfo {
            exp: None,
            iat,
            is_expired: false,
            remaining_seconds: None,
            remaining_label: "长期有效".to_string(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_token(payload_json: &str) -> String {
        let header = URL_SAFE_NO_PAD.encode(r#"{"alg":"HS256","typ":"JWT"}"#);
        let payload = URL_SAFE_NO_PAD.encode(payload_json);
        format!("{header}.{payload}.sig123")
    }

    #[test]
    fn normalizes_bearer_prefix() {
        assert_eq!(normalize_token("  Bearer a.b.c  "), "a.b.c");
        assert_eq!(normalize_token("bearer x.y.z"), "x.y.z");
        assert_eq!(normalize_token("a.b.c"), "a.b.c");
        assert!(is_plausible_jwt("Bearer a.b.c"));
        assert!(!is_plausible_jwt("not-a-jwt"));
    }

    #[test]
    fn decodes_valid_future_jwt() {
        let tok = make_token(r#"{"iat":1700000000,"exp":1700200000}"#);
        let info = inspect_jwt_at(&tok, 1_700_000_000);
        assert!(!info.is_expired);
        assert_eq!(info.exp, Some(1_700_200_000));
        assert_eq!(info.remaining_seconds, Some(200_000));
        assert_eq!(info.remaining_label, "2天 7小时");
    }

    #[test]
    fn detects_expired_jwt() {
        let tok = make_token(r#"{"exp":1700000000}"#);
        let info = inspect_jwt_at(&tok, 1_700_000_005);
        assert!(info.is_expired);
        assert_eq!(info.remaining_label, "已过期");
    }
}
