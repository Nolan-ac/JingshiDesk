use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

pub fn de_string<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: Deserializer<'de>,
{
    let v = Option::<Value>::deserialize(deserializer)?;
    Ok(match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s,
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(b)) => b.to_string(),
        Some(other) => other.to_string(),
    })
}

pub fn de_i64<'de, D>(deserializer: D) -> Result<i64, D::Error>
where
    D: Deserializer<'de>,
{
    let v = Option::<Value>::deserialize(deserializer)?;
    Ok(match v {
        None | Some(Value::Null) => 0,
        Some(Value::Number(n)) => n
            .as_i64()
            .or_else(|| n.as_f64().map(|f| f as i64))
            .unwrap_or(0),
        Some(Value::String(s)) => s
            .trim()
            .parse::<i64>()
            .or_else(|_| s.trim().parse::<f64>().map(|f| f as i64))
            .unwrap_or(0),
        Some(Value::Bool(b)) => i64::from(b),
        _ => 0,
    })
}

pub fn de_f64<'de, D>(deserializer: D) -> Result<f64, D::Error>
where
    D: Deserializer<'de>,
{
    let v = Option::<Value>::deserialize(deserializer)?;
    Ok(match v {
        None | Some(Value::Null) => 0.0,
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0),
        Some(Value::String(s)) => s.trim().parse::<f64>().unwrap_or(0.0),
        Some(Value::Bool(b)) => {
            if b {
                1.0
            } else {
                0.0
            }
        }
        _ => 0.0,
    })
}

pub fn de_bool_like<'de, D>(deserializer: D) -> Result<bool, D::Error>
where
    D: Deserializer<'de>,
{
    let v = Option::<Value>::deserialize(deserializer)?;
    Ok(match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => b,
        Some(Value::Number(n)) => n.as_i64().unwrap_or(0) != 0,
        Some(Value::String(s)) => matches!(s.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"),
        _ => false,
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoryItem {
    #[serde(default, deserialize_with = "de_i64")]
    pub id: i64,
    #[serde(default, deserialize_with = "de_string")]
    pub cate_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FilterOptions {
    pub city_name: String,
    pub platform_name: String,
    pub grades: Vec<String>,
    pub subjects: Vec<String>,
    pub exam_types: Vec<String>,
    pub years: Vec<String>,
    pub districts: Vec<String>,
}

impl Default for FilterOptions {
    fn default() -> Self {
        Self {
            city_name: "北京".to_string(),
            platform_name: "北京题库".to_string(),
            grades: vec![
                "高三", "高二", "高一", "初三", "初二", "初一", "六年级", "五年级", "四年级",
                "三年级", "二年级", "一年级",
            ]
            .into_iter()
            .map(String::from)
            .collect(),
            subjects: vec![
                "语文", "数学", "英语", "物理", "化学", "生物", "政治", "历史", "地理", "道法",
                "综合",
            ]
            .into_iter()
            .map(String::from)
            .collect(),
            exam_types: vec![
                "真题", "(上)期中", "(上)期末", "(下)期中", "(下)期末", "一模", "二模", "三模",
                "月考", "合格考试", "分班考试", "真题汇编",
            ]
            .into_iter()
            .map(String::from)
            .collect(),
            years: (2013..=2027).rev().map(|y| y.to_string()).collect(),
            districts: vec![
                "海淀", "西城", "东城", "朝阳", "丰台", "石景山", "通州", "大兴", "昌平",
                "顺义", "房山", "门头沟", "平谷", "怀柔", "密云", "延庆",
            ]
            .into_iter()
            .map(String::from)
            .collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ProductQuery {
    #[serde(default = "default_page")]
    pub page: u32,
    #[serde(default = "default_limit")]
    pub limit: u32,
    #[serde(default)]
    pub keyword: String,
    #[serde(default)]
    pub store_subject: String,
    #[serde(default)]
    pub store_grade: String,
    #[serde(default)]
    pub store_type: String,
    #[serde(default)]
    pub store_year: String,
    #[serde(default)]
    pub district: String,
    #[serde(default)]
    pub select_order: String,
    #[serde(default = "default_true")]
    pub include_assembly: bool,
    #[serde(default)]
    pub only_downloadable: bool,
    #[serde(default)]
    pub source_mode: String, // "paper" | "smallclass"
}

fn default_page() -> u32 {
    1
}
fn default_limit() -> u32 {
    20
}
fn default_true() -> bool {
    true
}

impl ProductQuery {
    pub fn cache_key(&self) -> String {
        format!(
            "src={}|p={}|l={}|kw={}|sub={}|gr={}|ty={}|yr={}|dist={}|ord={}|asm={}|dl={}",
            self.source_mode,
            self.page,
            self.limit,
            self.keyword.trim(),
            self.store_subject,
            self.store_grade,
            self.store_type,
            self.store_year,
            self.district,
            self.select_order,
            self.include_assembly,
            self.only_downloadable
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProductItem {
    #[serde(default, deserialize_with = "de_i64")]
    pub id: i64,
    #[serde(default, deserialize_with = "de_string")]
    pub store_name: String,
    #[serde(default, deserialize_with = "de_f64")]
    pub price: f64,
    #[serde(default, deserialize_with = "de_string")]
    pub add_time: String,
    #[serde(default, deserialize_with = "de_i64")]
    pub browse: i64,
    #[serde(default, deserialize_with = "de_i64")]
    pub sales: i64,
    #[serde(default, deserialize_with = "de_i64")]
    pub upload_num: i64,
    #[serde(default, deserialize_with = "de_string")]
    pub upload_people: String,
    #[serde(default, deserialize_with = "de_string")]
    pub store_type: String,
    #[serde(default, deserialize_with = "de_string")]
    pub store_subject: String,
    #[serde(default, deserialize_with = "de_string")]
    pub store_grade: String,
    #[serde(default, deserialize_with = "de_string")]
    pub district: String,
    #[serde(default, deserialize_with = "de_i64")]
    pub file_num: i64,
    #[serde(default, deserialize_with = "de_string")]
    pub have_answer: String,
    #[serde(default, deserialize_with = "de_string")]
    pub all_type: String,
    #[serde(default, deserialize_with = "de_string")]
    pub intersection: String,
    #[serde(default, deserialize_with = "de_bool_like")]
    pub is_vipfree: bool,
    #[serde(default, deserialize_with = "de_bool_like")]
    pub svip_free: bool,
    #[serde(default, deserialize_with = "de_bool_like")]
    pub is_hot: bool,
    #[serde(default, deserialize_with = "de_bool_like")]
    pub is_quality: bool,
    #[serde(default, deserialize_with = "de_bool_like")]
    pub is_official: bool,
    #[serde(default, deserialize_with = "de_bool_like")]
    pub is_have_audio: bool,
    #[serde(default, deserialize_with = "de_bool_like")]
    pub is_have_video: bool,
    #[serde(default, deserialize_with = "de_bool_like")]
    pub if_collect: bool,
    #[serde(default, deserialize_with = "de_bool_like")]
    pub if_download: bool,
    #[serde(default, deserialize_with = "de_bool_like")]
    pub is_pay: bool,
    #[serde(default, deserialize_with = "de_bool_like")]
    pub if_gocat: bool,
    #[serde(default, deserialize_with = "de_i64")]
    pub cart_id: i64,
    #[serde(default, deserialize_with = "de_i64")]
    pub count: i64,
}

impl ProductItem {
    /// Strict compliance check: an item is directly downloadable ONLY when
    /// it is free, already purchased (`is_pay`), or explicitly marked entitled by the server (`if_download`).
    pub fn can_download_legitimately(&self) -> bool {
        self.price <= 0.0 || self.is_pay || self.if_download
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductListResponse {
    pub items: Vec<ProductItem>,
    pub total: i64,
    pub page: u32,
    pub limit: u32,
    pub from_cache: bool,
    pub cached_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EntitlementKind {
    Free,
    Purchased,
    Entitled,
    RequiresPurchase,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileFormatOption {
    pub key: String,   // "pdf_answer" | "pdf_paper" | "word_answer" | "word_paper" | "baidu"
    pub label: String, // e.g. "PDF 答案版"
    pub ext: String,   // "pdf" | "docx" | "link"
    pub available: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductDetail {
    pub id: i64,
    pub store_name: String,
    pub price: f64,
    pub add_time: String,
    pub browse: i64,
    pub upload_num: i64,
    pub upload_people: String,
    pub store_grade: String,
    pub store_subject: String,
    pub store_type: String,
    pub paper_type: String,
    pub district: String,
    pub have_answer: String,
    pub intersection: String,
    pub file_num: i64,
    pub is_vipfree: bool,
    pub svip_free: bool,
    pub is_quality: bool,
    pub is_hot: bool,
    pub if_collect: bool,
    pub if_download: bool,
    pub is_pay: bool,
    pub if_gocat: bool,
    pub cart_id: i64,
    pub can_download: bool,
    pub entitlement: EntitlementKind,
    pub formats: Vec<FileFormatOption>,
    pub has_baidu: bool,
    pub listen_url: String,
    pub official_web_url: String,
    pub from_cache: bool,
    pub cached_at: Option<i64>,
    // Internal authorized file paths (only populated by server when entitled; kept for official /public/filedown)
    #[serde(skip_serializing)]
    pub raw_pdf_answer: String,
    #[serde(skip_serializing)]
    pub raw_pdf_paper: String,
    #[serde(skip_serializing)]
    pub raw_word_answer: String,
    #[serde(skip_serializing)]
    pub raw_word_paper: String,
    #[serde(skip_serializing)]
    pub raw_baidu_url: String,
    #[serde(skip_serializing)]
    pub raw_baidu_pw: String,
}

impl ProductDetail {
    pub fn evaluate_entitlement(price: f64, is_pay: bool, if_download: bool) -> (bool, EntitlementKind) {
        if is_pay {
            (true, EntitlementKind::Purchased)
        } else if price <= 0.0 {
            (true, EntitlementKind::Free)
        } else if if_download {
            (true, EntitlementKind::Entitled)
        } else {
            (false, EntitlementKind::RequiresPurchase)
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct QuotaSummary {
    pub free_day_used: i64,
    pub free_day_limit: i64,
    pub free_year_used: i64,
    pub free_year_limit: i64,
    pub paid_remaining: i64,
    pub raw_free_hint: String,
    pub raw_paid_hint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UserProfile {
    pub uid: i64,
    pub nickname: String,
    pub phone: String,
    pub avatar: String,
    pub is_vip: bool,
    pub vip_name: String,
    pub vip_end_time: String,
    pub cart_count: i64,
    pub unread_messages: i64,
    pub quota: QuotaSummary,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredAccount {
    pub key: String,
    pub uid: i64,
    pub nickname: String,
    pub phone: String,
    pub avatar: String,
    pub is_vip: bool,
    pub vip_name: String,
    pub token: String,
    pub source: String,
    pub last_login_at: i64,
    #[serde(default)]
    pub saved_account: Option<String>,
    #[serde(default)]
    pub saved_password: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountSummary {
    pub key: String,
    pub uid: i64,
    pub nickname: String,
    pub phone_masked: String,
    pub avatar: String,
    pub is_vip: bool,
    pub vip_name: String,
    pub source: String,
    pub last_login_at: i64,
    pub active: bool,
    pub token_expired: bool,
    pub token_remaining: String,
    pub auto_renew_enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WechatQrSession {
    pub qr_url: String,
    pub wechat_flag: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WechatPollResult {
    pub logged_in: bool,
    pub account: Option<AccountSummary>,
    pub profile: Option<UserProfile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadOutcome {
    pub kind: String, // "file" | "baidu"
    pub local_path: Option<String>,
    pub file_name: Option<String>,
    pub size_bytes: u64,
    pub baidu_url: Option<String>,
    pub baidu_pw: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalDownloadEntry {
    pub id: String,
    pub product_id: i64,
    pub store_name: String,
    pub store_subject: String,
    pub store_type: String,
    pub district: String,
    pub format_key: String,
    pub format_label: String,
    pub file_name: String,
    pub local_path: String,
    pub size_bytes: u64,
    pub downloaded_at: i64,
    #[serde(default)]
    pub exists: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudLibraryPage {
    pub tab: String,
    pub items: Vec<ProductItem>,
    pub total: i64,
    pub page: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub download_dir: String,
    pub default_grade: String,
    pub default_subject: String,
    pub theme: String, // "system" | "light" | "dark"
    #[serde(default = "default_true")]
    pub auto_check_updates: bool,
    #[serde(default)]
    pub ignored_version: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            download_dir: String::new(),
            default_grade: String::new(),
            default_subject: String::new(),
            theme: "system".to_string(),
            auto_check_updates: true,
            ignored_version: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticsReport {
    pub platform: String,
    pub app_version: String,
    pub update_channel: String,
    pub api_reachable: bool,
    pub api_latency_ms: u64,
    pub app_data_dir: String,
    pub download_dir: String,
    pub saved_accounts: usize,
    pub cached_queries: usize,
    pub cached_details: usize,
    pub local_downloads: usize,
}

pub fn mask_phone(phone: &str) -> String {
    let digits: Vec<char> = phone.trim().chars().collect();
    if digits.len() >= 11 {
        let prefix: String = digits[..3].iter().collect();
        let suffix: String = digits[digits.len() - 4..].iter().collect();
        format!("{prefix}****{suffix}")
    } else if digits.is_empty() {
        "未绑定手机".to_string()
    } else {
        phone.trim().to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deserializes_flexible_php_json_types() {
        let raw = r#"{
            "id": "202857",
            "store_name": "2027海淀高一期末数学",
            "price": "19.00",
            "browse": "483",
            "if_download": 0,
            "is_pay": "1",
            "svip_free": true,
            "cart_id": null
        }"#;
        let item: ProductItem = serde_json::from_str(raw).unwrap();
        assert_eq!(item.id, 202857);
        assert!((item.price - 19.0).abs() < f64::EPSILON);
        assert_eq!(item.browse, 483);
        assert!(!item.if_download);
        assert!(item.is_pay);
        assert!(item.svip_free);
        assert_eq!(item.cart_id, 0);
        assert!(item.can_download_legitimately());
    }

    #[test]
    fn entitlement_blocks_unpaid_paid_items() {
        assert_eq!(
            ProductDetail::evaluate_entitlement(19.0, false, false),
            (false, EntitlementKind::RequiresPurchase)
        );
        assert_eq!(
            ProductDetail::evaluate_entitlement(0.0, false, false),
            (true, EntitlementKind::Free)
        );
        assert_eq!(
            ProductDetail::evaluate_entitlement(19.0, true, false),
            (true, EntitlementKind::Purchased)
        );
        assert_eq!(
            ProductDetail::evaluate_entitlement(19.0, false, true),
            (true, EntitlementKind::Entitled)
        );
    }

    #[test]
    fn masks_phone_cleanly() {
        assert_eq!(mask_phone("13812345678"), "138****5678");
        assert_eq!(mask_phone(""), "未绑定手机");
    }
}
