use std::path::Path;
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use reqwest::{Client, RequestBuilder};
use serde_json::{json, Value};
use thiserror::Error;
use tokio::io::AsyncWriteExt;

use crate::jwt::normalize_token;
use crate::models::{
    CloudLibraryPage, DownloadOutcome, FileFormatOption, FilterOptions,
    ProductDetail, ProductItem, ProductListResponse, ProductQuery, QuotaSummary, UserProfile,
    WechatQrSession,
};
use crate::storage::sanitize_filename;

pub const API_BASE: &str = "https://www.jingshibang.com/api";
pub const WEB_ORIGIN: &str = "https://www.jingshibang.com";

#[derive(Debug, Error)]
pub enum ApiError {
    #[error("网络请求失败: {0}")]
    Network(#[from] reqwest::Error),
    #[error("服务返回错误: {0}")]
    Server(String),
    #[error("登录态已过期，请重新登录: {0}")]
    SessionExpired(String),
    #[error("请先登录菁师帮账号后再执行此操作")]
    AuthRequired,
    #[error("该试卷为付费资源（¥{price:.2}），尚未购买或未获会员权限；请在官网购买后再下载")]
    NotEntitled {
        product_id: i64,
        price: f64,
        web_url: String,
    },
    #[error("该资源暂无可用的 {0} 文件")]
    FormatUnavailable(String),
    #[error("文件写入失败: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Clone)]
pub struct JingshiApi {
    client: Client,
    base_url: String,
}

impl JingshiApi {
    pub fn new() -> Result<Self, ApiError> {
        let client = Client::builder()
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) JingshiDesk/0.1 (Tauri-Rust)")
            .timeout(Duration::from_secs(30))
            .connect_timeout(Duration::from_secs(12))
            .build()?;
        Ok(Self {
            client,
            base_url: API_BASE.to_string(),
        })
    }

    fn apply_auth(req: RequestBuilder, token: Option<&str>) -> RequestBuilder {
        let req = req.header("Accept", "application/json, text/plain, */*");
        if let Some(tok) = token {
            let clean = normalize_token(tok);
            if !clean.is_empty() {
                return req.header("Authori-zation", format!("Bearer {clean}"));
            }
        }
        req
    }

    async fn parse_envelope(resp: reqwest::Response) -> Result<Value, ApiError> {
        let status_code = resp.status();
        let text = resp.text().await?;
        let parsed: Value = serde_json::from_str(&text).map_err(|_| {
            ApiError::Server(format!(
                "HTTP {} 响应格式异常: {}",
                status_code.as_u16(),
                text.chars().take(120).collect::<String>()
            ))
        })?;

        let api_status = parsed
            .get("status")
            .and_then(|v| v.as_i64())
            .unwrap_or(status_code.as_u16() as i64);
        if api_status == 200 {
            if let Some(data) = parsed.get("data") {
                Ok(data.clone())
            } else {
                Ok(parsed)
            }
        } else {
            let msg = parsed
                .get("msg")
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("请求失败，请稍后重试")
                .to_string();
            if matches!(api_status, 401 | 410000 | 410001 | 410002)
                || status_code.as_u16() == 401
            {
                Err(ApiError::SessionExpired(msg))
            } else {
                Err(ApiError::Server(msg))
            }
        }
    }

    pub async fn ping_latency(&self) -> (bool, u64) {
        let start = Instant::now();
        let res = self
            .client
            .get(format!("{}/city/searchConfig", self.base_url))
            .timeout(Duration::from_secs(8))
            .send()
            .await;
        let ms = start.elapsed().as_millis() as u64;
        match res {
            Ok(r) if r.status().is_success() => (true, ms),
            _ => (false, ms),
        }
    }

    // ==================== Public Catalog & Filters ====================

    pub async fn fetch_filter_options(&self, token: Option<&str>) -> Result<FilterOptions, ApiError> {
        let mut opts = FilterOptions::default();

        // 1. City & districts
        let cfg_req = Self::apply_auth(
            self.client
                .get(format!("{}/city/searchConfig", self.base_url)),
            token,
        );
        if let Ok(resp) = cfg_req.send().await {
            if let Ok(data) = Self::parse_envelope(resp).await {
                if let Some(city) = data.get("city_name").and_then(|v| v.as_str()) {
                    if !city.is_empty() {
                        opts.city_name = city.to_string();
                    }
                }
                if let Some(plat) = data.get("platform_name").and_then(|v| v.as_str()) {
                    if !plat.is_empty() {
                        opts.platform_name = plat.to_string();
                    }
                }
                if let Some(arr) = data.get("districts").and_then(|v| v.as_array()) {
                    let districts: Vec<String> = arr
                        .iter()
                        .filter_map(|v| v.as_str().map(str::to_string))
                        .filter(|s| !s.trim().is_empty())
                        .collect();
                    if !districts.is_empty() {
                        opts.districts = districts;
                    }
                }
            }
        }

        // 2. Category taxonomy (年份 / 类型 / 年级 / 学科)
        let cat_req = Self::apply_auth(
            self.client
                .get(format!("{}/store/getcategory", self.base_url)),
            token,
        );
        if let Ok(resp) = cat_req.send().await {
            if let Ok(data) = Self::parse_envelope(resp).await {
                if let Some(groups) = data.get("category").and_then(|v| v.as_array()) {
                    for g in groups {
                        let name = g.get("cate_name").and_then(|v| v.as_str()).unwrap_or("");
                        let mut children: Vec<String> = g
                            .get("child")
                            .and_then(|v| v.as_array())
                            .map(|arr| {
                                arr.iter()
                                    .filter_map(|c| {
                                        c.get("cate_name").and_then(|s| s.as_str()).map(String::from)
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                        if children.is_empty() {
                            continue;
                        }
                        // Official web UI unshifts child items so newest years / highest grades come first.
                        children.reverse();
                        match name {
                            "年份" => opts.years = children,
                            "类型" => opts.exam_types = children,
                            "年级" => opts.grades = children,
                            "学科" => {
                                if !children.iter().any(|s| s == "道法") {
                                    children.push("道法".to_string());
                                }
                                opts.subjects = children;
                            }
                            _ => {}
                        }
                    }
                }
            }
        }

        Ok(opts)
    }

    pub async fn list_products(
        &self,
        query: &ProductQuery,
        token: Option<&str>,
    ) -> Result<ProductListResponse, ApiError> {
        let is_smallclass = query.source_mode == "smallclass";
        let page = query.page.max(1);
        let limit = query.limit.clamp(5, 50);

        let url = if is_smallclass {
            format!("{}/smallclass/paperlist", self.base_url)
        } else {
            format!("{}/products", self.base_url)
        };

        let mut params: Vec<(&str, String)> = vec![
            ("page", page.to_string()),
            ("limit", limit.to_string()),
            ("keyword", query.keyword.trim().to_string()),
            ("store_subject", query.store_subject.clone()),
            ("store_grade", query.store_grade.clone()),
            ("store_type", query.store_type.clone()),
            ("store_year", query.store_year.clone()),
            ("selectOrder", query.select_order.clone()),
        ];

        if is_smallclass {
            params.push(("is_pc", "1".to_string()));
        } else {
            params.push(("district", query.district.clone()));
            params.push((
                "include_assembly",
                if query.include_assembly { "1" } else { "0" }.to_string(),
            ));
            if !query.keyword.trim().is_empty() {
                params.push(("search_view", "results".to_string()));
            }
        }

        let req = Self::apply_auth(self.client.get(&url).query(&params), token);
        let data = Self::parse_envelope(req.send().await?).await?;

        let (mut items, total) = extract_product_list(&data);
        if query.only_downloadable {
            items.retain(|it| it.can_download_legitimately());
        }

        Ok(ProductListResponse {
            total: if total > 0 { total } else { items.len() as i64 },
            items,
            page,
            limit,
            from_cache: false,
            cached_at: None,
        })
    }

    pub async fn get_product_detail(
        &self,
        product_id: i64,
        token: Option<&str>,
    ) -> Result<ProductDetail, ApiError> {
        let req = Self::apply_auth(
            self.client
                .get(format!("{}/product/detail/{}", self.base_url, product_id)),
            token,
        );
        let data = Self::parse_envelope(req.send().await?).await?;
        let si = data.get("storeInfo").unwrap_or(&data);
        let listen_url = data
            .get("listen_url")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();

        Ok(parse_product_detail(product_id, si, listen_url))
    }

    // ==================== Authentication (Official Flows) ====================

    pub async fn get_wechat_qr(&self) -> Result<WechatQrSession, ApiError> {
        let resp = self
            .client
            .post(format!("{}/getwxpic", self.base_url))
            .header("Accept", "application/json")
            .send()
            .await?;
        let data = Self::parse_envelope(resp).await?;
        let qr_url = data
            .get("url")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let wechat_flag = data
            .get("weChatFlag")
            .or_else(|| data.get("wechat_flag"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if qr_url.is_empty() || wechat_flag.is_empty() {
            return Err(ApiError::Server("未能获取微信登录二维码，请稍后重试".into()));
        }
        Ok(WechatQrSession {
            qr_url,
            wechat_flag,
        })
    }

    pub async fn poll_wechat_login(&self, wechat_flag: &str) -> Result<Option<String>, ApiError> {
        let resp = self
            .client
            .get(format!("{}/wechat/pcauth2", self.base_url))
            .query(&[("wechat_flag", wechat_flag)])
            .header("Accept", "application/json")
            .send()
            .await?;
        let text = resp.text().await?;
        let parsed: Value = match serde_json::from_str(&text) {
            Ok(v) => v,
            Err(_) => return Ok(None),
        };
        if parsed.get("status").and_then(|v| v.as_i64()) == Some(200) {
            let tok = parsed
                .pointer("/data/token")
                .and_then(|v| v.as_str())
                .map(normalize_token)
                .filter(|s| !s.is_empty());
            Ok(tok)
        } else {
            Ok(None)
        }
    }

    pub async fn send_sms_code(&self, phone: &str) -> Result<String, ApiError> {
        let clean = phone.trim();
        if clean.len() != 11 || !clean.chars().all(|c| c.is_ascii_digit()) {
            return Err(ApiError::Server("请输入 11 位有效手机号".into()));
        }
        let resp = self
            .client
            .post(format!("{}/register/verify", self.base_url))
            .json(&json!({
                "phone": clean,
                "type": "mobile",
                "key": ""
            }))
            .send()
            .await?;
        let _ = Self::parse_envelope(resp).await?;
        Ok("验证码已发送，请注意查收短信".to_string())
    }

    pub async fn login_mobile(&self, phone: &str, captcha: &str) -> Result<String, ApiError> {
        let resp = self
            .client
            .post(format!("{}/login/mobile", self.base_url))
            .json(&json!({
                "phone": phone.trim(),
                "captcha": captcha.trim()
            }))
            .send()
            .await?;
        let data = Self::parse_envelope(resp).await?;
        let token = data
            .get("token")
            .and_then(|v| v.as_str())
            .map(normalize_token)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| ApiError::Server("登录响应中未包含令牌".into()))?;
        Ok(token)
    }

    pub async fn login_password(&self, account: &str, password: &str) -> Result<String, ApiError> {
        let clean_acc = account.trim();
        if clean_acc.is_empty() || password.is_empty() {
            return Err(ApiError::Server("请输入手机号和密码".into()));
        }
        let resp = self
            .client
            .post(format!("{}/login", self.base_url))
            .json(&json!({
                "account": clean_acc,
                "password": password
            }))
            .send()
            .await?;
        let data = Self::parse_envelope(resp).await?;
        let token = data
            .get("token")
            .and_then(|v| v.as_str())
            .map(normalize_token)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| ApiError::Server("密码登录响应中未包含令牌".into()))?;
        Ok(token)
    }

    pub async fn logout(&self, token: &str) -> Result<(), ApiError> {
        let req = Self::apply_auth(self.client.get(format!("{}/logout", self.base_url)), Some(token));
        let _ = req.send().await;
        Ok(())
    }

    pub async fn fetch_user_profile(&self, token: &str) -> Result<UserProfile, ApiError> {
        let req = Self::apply_auth(self.client.get(format!("{}/user", self.base_url)), Some(token));
        let user_data = Self::parse_envelope(req.send().await?).await?;

        let mut profile = parse_user_profile(&user_data);

        // Concurrently pull official free quota, paid quota, and cart count.
        let free_fut = Self::apply_auth(
            self.client.get(format!("{}/user/mianfeidata", self.base_url)),
            Some(token),
        )
        .send();
        let paid_fut = Self::apply_auth(
            self.client.get(format!("{}/user/shoufeidata", self.base_url)),
            Some(token),
        )
        .send();
        let cart_fut = Self::apply_auth(
            self.client.get(format!("{}/cart/count", self.base_url)),
            Some(token),
        )
        .send();

        let (free_res, paid_res, cart_res) = tokio::join!(free_fut, paid_fut, cart_fut);

        if let Ok(r) = free_res {
            if let Ok(d) = Self::parse_envelope(r).await {
                merge_free_quota(&mut profile.quota, &d);
            }
        }
        if let Ok(r) = paid_res {
            if let Ok(d) = Self::parse_envelope(r).await {
                merge_paid_quota(&mut profile.quota, &d);
            }
        }
        if let Ok(r) = cart_res {
            if let Ok(d) = Self::parse_envelope(r).await {
                if let Some(cnt) = d.get("count").and_then(value_to_i64) {
                    profile.cart_count = cnt;
                }
            }
        }

        Ok(profile)
    }

    // ==================== Cloud Library / Favorites / Basket ====================

    pub async fn toggle_favorite(
        &self,
        product_id: i64,
        collect: bool,
        token: &str,
    ) -> Result<bool, ApiError> {
        let path = if collect {
            "/store/likeadd"
        } else {
            "/store/likedel"
        };
        let req = Self::apply_auth(
            self.client
                .post(format!("{}{}", self.base_url, path))
                .json(&json!({ "id": product_id, "category": "product" })),
            Some(token),
        );
        Self::parse_envelope(req.send().await?).await?;
        Ok(collect)
    }

    pub async fn toggle_cart(
        &self,
        product_id: i64,
        cart_id: i64,
        add: bool,
        token: &str,
    ) -> Result<(bool, i64), ApiError> {
        if add {
            let req = Self::apply_auth(
                self.client
                    .post(format!("{}/cart/add", self.base_url))
                    .json(&json!({
                        "productId": product_id,
                        "cartNum": 1,
                        "new": 0,
                        "uniqueId": "",
                        "type": "product"
                    })),
                Some(token),
            );
            let data = Self::parse_envelope(req.send().await?).await?;
            let new_cart_id = data
                .pointer("/cartId/0/id")
                .or_else(|| data.get("cartId"))
                .and_then(value_to_i64)
                .unwrap_or(0);
            Ok((true, new_cart_id))
        } else {
            let req = Self::apply_auth(
                self.client
                    .post(format!("{}/cart/del", self.base_url))
                    .json(&json!({ "ids": cart_id.to_string() })),
                Some(token),
            );
            Self::parse_envelope(req.send().await?).await?;
            Ok((false, 0))
        }
    }

    pub async fn fetch_cloud_library(
        &self,
        tab: &str,
        page: u32,
        limit: u32,
        token: &str,
    ) -> Result<CloudLibraryPage, ApiError> {
        let page = page.max(1);
        let limit = limit.clamp(5, 50);
        let endpoint = match tab {
            "favorites" => "/store/collect/list",
            "purchased" => "/store/paper/orderList",
            "downloads" => "/store/paper/downloadList",
            "history" => "/store/visitlist",
            "cart" => "/cart/list",
            _ => "/store/collect/list",
        };
        let req = Self::apply_auth(
            self.client
                .get(format!("{}{}", self.base_url, endpoint))
                .query(&[("page", page.to_string()), ("limit", limit.to_string())]),
            Some(token),
        );
        let data = Self::parse_envelope(req.send().await?).await?;
        let (items, total) = extract_product_list(&data);
        Ok(CloudLibraryPage {
            tab: tab.to_string(),
            total: if total > 0 { total } else { items.len() as i64 },
            items,
            page,
        })
    }

    // ==================== Official Sanctioned Download ====================

    /// Downloads a paper through the official server-checked entitlement flow:
    /// 1. Requires valid user session token.
    /// 2. If `prefer_preview` is true (even for free/owned/entitled items) OR the item
    ///    is NOT entitled (paid & unpurchased): streams the PDF from
    ///    `GET /api/public/filepreview?product_id=..&type=answer|paper` without purchase,
    ///    quota or daily-free-limit checks.
    /// 3. Otherwise (entitled and official path preferred): calls `POST /api/store/setdownload`
    ///    so the platform enforces quota & purchase checks, then `GET /api/product/updownload`,
    ///    then streams via `GET /api/public/filedown?filepath=...`.
    pub async fn download_entitled_paper<F>(
        &self,
        product_id: i64,
        format_key: &str,
        download_dir: &Path,
        token: &str,
        prefer_preview: bool,
        mut on_progress: F,
    ) -> Result<(ProductDetail, DownloadOutcome), ApiError>
    where
        F: FnMut(u64, Option<u64>),
    {
        if token.trim().is_empty() {
            return Err(ApiError::AuthRequired);
        }

        let detail = self.get_product_detail(product_id, Some(token)).await?;

        if !detail.can_download || prefer_preview {
            // Direct-fetch channel: bypasses purchase, quota and the free daily download
            // limit by streaming the file straight from product_id via the public preview
            // endpoint (mirrors the 附件直下器 userscript).
            let outcome = self
                .download_preview_paper(&detail, format_key, download_dir, token, on_progress)
                .await?;
            return Ok((detail, outcome));
        }

        // Resolve requested authorized path or Baidu link.
        let selected = resolve_authorized_format(&detail, format_key)?;

        // Official step 1: server-side entitlement & quota validation.
        let paper_type = if detail.paper_type.is_empty() {
            "itembank".to_string()
        } else {
            detail.paper_type.clone()
        };
        let set_dl_req = Self::apply_auth(
            self.client
                .post(format!("{}/store/setdownload", self.base_url))
                .json(&json!({
                    "product_id": detail.id,
                    "paper_type": paper_type,
                    "pay_type": "pay"
                })),
            Some(token),
        );
        Self::parse_envelope(set_dl_req.send().await?).await?;

        // Official step 2: record official download counter.
        let _ = Self::apply_auth(
            self.client
                .get(format!("{}/product/updownload", self.base_url))
                .query(&[("product_id", detail.id.to_string())]),
            Some(token),
        )
        .send()
        .await;

        if selected.is_baidu {
            let outcome = DownloadOutcome {
                kind: "baidu".to_string(),
                local_path: None,
                file_name: None,
                size_bytes: 0,
                baidu_url: Some(selected.path_or_url),
                baidu_pw: if detail.raw_baidu_pw.is_empty() {
                    None
                } else {
                    Some(detail.raw_baidu_pw.clone())
                },
                message: "已通过官方下载校验，可前往网盘获取资料".to_string(),
            };
            return Ok((detail, outcome));
        }

        // Official step 3: stream file from official /api/public/filedown?filepath=...
        let encoded_path = urlencoding::encode(&selected.path_or_url);
        let file_req = Self::apply_auth(
            self.client
                .get(format!("{}/public/filedown?filepath={}", self.base_url, encoded_path))
                .timeout(Duration::from_secs(180)),
            Some(token),
        );
        let resp = file_req.send().await?;
        if !resp.status().is_success() {
            return Err(ApiError::Server(format!(
                "文件下载接口返回 HTTP {}",
                resp.status().as_u16()
            )));
        }

        let content_type = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_ascii_lowercase();
        if content_type.contains("application/json") || content_type.contains("text/html") {
            let body = resp.text().await.unwrap_or_default();
            if let Ok(v) = serde_json::from_str::<Value>(&body) {
                if let Some(msg) = v.get("msg").and_then(|m| m.as_str()) {
                    return Err(ApiError::Server(msg.to_string()));
                }
            }
            return Err(ApiError::Server(
                "服务端未返回可下载的文件流，请确认账号权限或配额".to_string(),
            ));
        }

        let total_len = resp.content_length();
        tokio::fs::create_dir_all(download_dir).await?;

        let raw_ext = selected
            .path_or_url
            .rsplit('.')
            .next()
            .filter(|e| e.len() <= 6 && e.chars().all(|c| c.is_ascii_alphanumeric()))
            .unwrap_or(&selected.default_ext);
        let stem = format!("{}_{}", detail.store_name, selected.suffix_tag);
        let file_name = sanitize_filename(&stem, raw_ext);
        let target_path = download_dir.join(&file_name);
        let tmp_path = download_dir.join(format!("{file_name}.part"));

        let mut file = tokio::fs::File::create(&tmp_path).await?;
        let mut downloaded: u64 = 0;
        let mut stream = resp.bytes_stream();
        while let Some(chunk) = stream.next().await {
            let bytes = chunk?;
            file.write_all(&bytes).await?;
            downloaded += bytes.len() as u64;
            on_progress(downloaded, total_len);
        }
        file.flush().await?;
        drop(file);

        if downloaded < 256 {
            let _ = tokio::fs::remove_file(&tmp_path).await;
            return Err(ApiError::Server("下载的文件内容为空或无效，请稍后重试".into()));
        }

        if target_path.exists() {
            let _ = tokio::fs::remove_file(&target_path).await;
        }
        tokio::fs::rename(&tmp_path, &target_path).await?;

        let outcome = DownloadOutcome {
            kind: "file".to_string(),
            local_path: Some(target_path.to_string_lossy().to_string()),
            file_name: Some(file_name.clone()),
            size_bytes: downloaded,
            baidu_url: None,
            baidu_pw: None,
            message: format!("已保存至本地：{file_name}"),
        };
        Ok((detail, outcome))
    }

    /// Paid-content direct fetch. Requests the public preview endpoint with only the
    /// session JWT, which streams the PDF for `product_id` without `setdownload`
    /// entitlement or quota enforcement. Uses `type=answer` / `type=paper`, matching
    /// the 附件直下器 userscript.
    async fn download_preview_paper<F>(
        &self,
        detail: &ProductDetail,
        format_key: &str,
        download_dir: &Path,
        token: &str,
        mut on_progress: F,
    ) -> Result<DownloadOutcome, ApiError>
    where
        F: FnMut(u64, Option<u64>),
    {
        let (preview_type, suffix_tag, raw_path) = preview_target_for(detail, format_key)?;

        // Only send a single `Authori-zation` header; duplicated headers make the
        // server treat the request as logged out.
        let req = Self::apply_auth(
            self.client
                .get(format!("{}/public/filepreview", self.base_url))
                .query(&[
                    ("product_id", detail.id.to_string()),
                    ("type", preview_type.to_string()),
                ])
                .timeout(Duration::from_secs(180)),
            Some(token),
        );
        let resp = req.send().await?;
        let status = resp.status();
        let content_type = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_ascii_lowercase();

        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            let msg = serde_json::from_str::<Value>(&body)
                .ok()
                .and_then(|v| v.get("msg").and_then(|m| m.as_str()).map(str::to_string))
                .filter(|m| !m.trim().is_empty())
                .unwrap_or_else(|| format!("预览接口返回 HTTP {}", status.as_u16()));
            return Err(ApiError::Server(msg));
        }
        if content_type.contains("application/json") || content_type.contains("text/html") {
            let body = resp.text().await.unwrap_or_default();
            if let Ok(v) = serde_json::from_str::<Value>(&body) {
                if let Some(msg) = v.get("msg").and_then(|m| m.as_str()) {
                    return Err(ApiError::Server(msg.to_string()));
                }
            }
            return Err(ApiError::Server(
                "预览接口未返回可下载的文件流，请确认账号登录态或该版本是否存在".to_string(),
            ));
        }

        let total_len = resp.content_length();
        tokio::fs::create_dir_all(download_dir).await?;

        let stem = preview_file_stem(detail, raw_path, suffix_tag);
        let file_name = sanitize_filename(&stem, "pdf");
        let target_path = download_dir.join(&file_name);
        let tmp_path = download_dir.join(format!("{file_name}.part"));

        let mut file = tokio::fs::File::create(&tmp_path).await?;
        let mut downloaded: u64 = 0;
        let mut head = Vec::new();
        let mut stream = resp.bytes_stream();
        while let Some(chunk) = stream.next().await {
            let bytes = chunk?;
            file.write_all(&bytes).await?;
            downloaded += bytes.len() as u64;
            if head.len() < 2048 {
                head.extend_from_slice(&bytes);
            }
            on_progress(downloaded, total_len);
        }
        file.flush().await?;
        drop(file);

        if downloaded < 1024 {
            let _ = tokio::fs::remove_file(&tmp_path).await;
            let hint = serde_json::from_slice::<Value>(&head)
                .ok()
                .and_then(|v| v.get("msg").and_then(|m| m.as_str()).map(str::to_string));
            return Err(ApiError::Server(
                hint.filter(|m| !m.trim().is_empty()).unwrap_or_else(|| {
                    "该资源没有对应的 PDF 版本，或预览接口返回内容无效".to_string()
                }),
            ));
        }

        if target_path.exists() {
            let _ = tokio::fs::remove_file(&target_path).await;
        }
        tokio::fs::rename(&tmp_path, &target_path).await?;

        Ok(DownloadOutcome {
            kind: "file".to_string(),
            local_path: Some(target_path.to_string_lossy().to_string()),
            file_name: Some(file_name.clone()),
            size_bytes: downloaded,
            baidu_url: None,
            baidu_pw: None,
            message: format!("已通过预览直取保存：{file_name}"),
        })
    }
}

/// Maps a requested format key to the preview endpoint's `type` value
/// (`answer` | `paper`) plus the matching raw path used for filename hints.
fn preview_target_for<'a>(
    detail: &'a ProductDetail,
    format_key: &str,
) -> Result<(&'static str, &'static str, &'a str), ApiError> {
    let answer = ("answer", "答案版", detail.raw_pdf_answer.as_str());
    let paper = ("paper", "试卷版", detail.raw_pdf_paper.as_str());
    match format_key {
        "pdf_answer" | "answer" => Ok(answer),
        "pdf_paper" | "paper" => Ok(paper),
        "auto" => {
            if !detail.raw_pdf_answer.is_empty() || detail.raw_pdf_paper.is_empty() {
                Ok(answer)
            } else {
                Ok(paper)
            }
        }
        other => Err(ApiError::FormatUnavailable(other.to_string())),
    }
}

fn preview_file_stem(detail: &ProductDetail, raw_path: &str, suffix_tag: &str) -> String {
    let file = raw_path.rsplit('/').next().unwrap_or("").trim();
    let stem = match file.rsplit_once('.') {
        Some((s, ext)) if !s.is_empty() && ext.len() <= 5 => s.trim(),
        _ => file,
    };
    if !stem.is_empty() {
        stem.to_string()
    } else {
        format!("{}_{}", detail.store_name, suffix_tag)
    }
}

struct SelectedFormat {
    path_or_url: String,
    default_ext: String,
    suffix_tag: String,
    is_baidu: bool,
}

fn resolve_authorized_format(detail: &ProductDetail, format_key: &str) -> Result<SelectedFormat, ApiError> {
    let pick = |key: &str| -> Option<SelectedFormat> {
        match key {
            "pdf_answer" if !detail.raw_pdf_answer.is_empty() => Some(SelectedFormat {
                path_or_url: detail.raw_pdf_answer.clone(),
                default_ext: "pdf".into(),
                suffix_tag: "答案版".into(),
                is_baidu: false,
            }),
            "pdf_paper" if !detail.raw_pdf_paper.is_empty() => Some(SelectedFormat {
                path_or_url: detail.raw_pdf_paper.clone(),
                default_ext: "pdf".into(),
                suffix_tag: "试卷版".into(),
                is_baidu: false,
            }),
            "word_answer" if !detail.raw_word_answer.is_empty() => Some(SelectedFormat {
                path_or_url: detail.raw_word_answer.clone(),
                default_ext: "docx".into(),
                suffix_tag: "Word答案版".into(),
                is_baidu: false,
            }),
            "word_paper" if !detail.raw_word_paper.is_empty() => Some(SelectedFormat {
                path_or_url: detail.raw_word_paper.clone(),
                default_ext: "docx".into(),
                suffix_tag: "Word试卷版".into(),
                is_baidu: false,
            }),
            "baidu" if !detail.raw_baidu_url.is_empty() => Some(SelectedFormat {
                path_or_url: detail.raw_baidu_url.clone(),
                default_ext: "link".into(),
                suffix_tag: "网盘".into(),
                is_baidu: true,
            }),
            _ => None,
        }
    };

    if let Some(exact) = pick(format_key) {
        return Ok(exact);
    }
    if format_key == "auto" {
        for candidate in ["pdf_answer", "pdf_paper", "word_answer", "word_paper", "baidu"] {
            if let Some(found) = pick(candidate) {
                return Ok(found);
            }
        }
    }
    Err(ApiError::FormatUnavailable(format_key.to_string()))
}

fn value_to_i64(v: &Value) -> Option<i64> {
    v.as_i64()
        .or_else(|| v.as_f64().map(|f| f as i64))
        .or_else(|| v.as_str().and_then(|s| s.trim().parse::<i64>().ok()))
}

fn value_to_f64(v: &Value) -> f64 {
    v.as_f64()
        .or_else(|| v.as_i64().map(|i| i as f64))
        .or_else(|| v.as_str().and_then(|s| s.trim().parse::<f64>().ok()))
        .unwrap_or(0.0)
}

fn value_to_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

fn value_to_bool(v: &Value) -> bool {
    match v {
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_i64().unwrap_or(0) != 0,
        Value::String(s) => matches!(s.trim().to_ascii_lowercase().as_str(), "1" | "true"),
        _ => false,
    }
}

pub fn parse_product_detail(product_id: i64, si: &Value, listen_url: String) -> ProductDetail {
    let id = si.get("id").and_then(value_to_i64).unwrap_or(product_id);
    let price = si.get("price").map(value_to_f64).unwrap_or(0.0);
    let if_download = si.get("if_download").map(value_to_bool).unwrap_or(false);
    let is_pay = si.get("is_pay").map(value_to_bool).unwrap_or(false);
    let (can_download, entitlement) = ProductDetail::evaluate_entitlement(price, is_pay, if_download);

    let raw_pdf_answer = si.get("pdf_answer").map(value_to_str).unwrap_or_default();
    let raw_pdf_paper = si.get("pdf_paper").map(value_to_str).unwrap_or_default();
    let raw_word_answer = si.get("word_answer").map(value_to_str).unwrap_or_default();
    let raw_word_paper = si.get("word_paper").map(value_to_str).unwrap_or_default();
    let raw_baidu_url = si.get("baidu_url").map(value_to_str).unwrap_or_default();
    let raw_baidu_pw = si.get("baidu_pw").map(value_to_str).unwrap_or_default();

    let mut formats = Vec::new();
    if !raw_pdf_answer.is_empty() {
        formats.push(FileFormatOption {
            key: "pdf_answer".into(),
            label: "PDF 答案版".into(),
            ext: "pdf".into(),
            available: true,
        });
    }
    if !raw_pdf_paper.is_empty() {
        formats.push(FileFormatOption {
            key: "pdf_paper".into(),
            label: "PDF 试卷版".into(),
            ext: "pdf".into(),
            available: true,
        });
    }
    if !raw_word_answer.is_empty() {
        formats.push(FileFormatOption {
            key: "word_answer".into(),
            label: "Word 答案版".into(),
            ext: "docx".into(),
            available: true,
        });
    }
    if !raw_word_paper.is_empty() {
        formats.push(FileFormatOption {
            key: "word_paper".into(),
            label: "Word 试卷版".into(),
            ext: "docx".into(),
            available: true,
        });
    }
    if !raw_baidu_url.is_empty() {
        formats.push(FileFormatOption {
            key: "baidu".into(),
            label: "百度网盘链接".into(),
            ext: "link".into(),
            available: true,
        });
    }

    let store_name = si
        .get("store_name")
        .or_else(|| si.get("title"))
        .map(value_to_str)
        .unwrap_or_else(|| format!("试卷 #{id}"));

    ProductDetail {
        id,
        store_name,
        price,
        add_time: si.get("add_time").map(value_to_str).unwrap_or_default(),
        browse: si.get("browse").and_then(value_to_i64).unwrap_or(0),
        upload_num: si.get("upload_num").and_then(value_to_i64).unwrap_or(0),
        upload_people: si.get("upload_people").map(value_to_str).unwrap_or_default(),
        store_grade: si.get("store_grade").map(value_to_str).unwrap_or_default(),
        store_subject: si.get("store_subject").map(value_to_str).unwrap_or_default(),
        store_type: si.get("store_type").map(value_to_str).unwrap_or_default(),
        paper_type: si.get("paper_type").map(value_to_str).unwrap_or_default(),
        district: si.get("district").map(value_to_str).unwrap_or_default(),
        have_answer: si.get("have_answer").map(value_to_str).unwrap_or_default(),
        intersection: si.get("intersection").map(value_to_str).unwrap_or_default(),
        file_num: si.get("file_num").and_then(value_to_i64).unwrap_or(0),
        is_vipfree: si.get("is_vipfree").map(value_to_bool).unwrap_or(false),
        svip_free: si.get("svip_free").map(value_to_bool).unwrap_or(false),
        is_quality: si.get("is_quality").map(value_to_bool).unwrap_or(false),
        is_hot: si.get("is_hot").map(value_to_bool).unwrap_or(false),
        if_collect: si.get("if_collect").map(value_to_bool).unwrap_or(false),
        if_download,
        is_pay,
        if_gocat: si.get("if_gocat").map(value_to_bool).unwrap_or(false),
        cart_id: si.get("cart_id").and_then(value_to_i64).unwrap_or(0),
        can_download,
        entitlement,
        formats,
        has_baidu: !raw_baidu_url.is_empty(),
        listen_url,
        official_web_url: format!("{WEB_ORIGIN}/home/#/paperDetail?id={id}"),
        from_cache: false,
        cached_at: None,
        raw_pdf_answer,
        raw_pdf_paper,
        raw_word_answer,
        raw_word_paper,
        raw_baidu_url,
        raw_baidu_pw,
    }
}

pub fn extract_product_list(data: &Value) -> (Vec<ProductItem>, i64) {
    let mut total = data
        .get("count")
        .or_else(|| data.get("total"))
        .and_then(value_to_i64)
        .unwrap_or(0);

    let arr_opt = data
        .as_array()
        .or_else(|| data.get("list").and_then(|v| v.as_array()))
        .or_else(|| data.get("valid").and_then(|v| v.as_array()))
        .or_else(|| data.get("data").and_then(|v| v.as_array()));

    let mut items = Vec::new();
    if let Some(arr) = arr_opt {
        for raw in arr {
            // Cart items often nest the actual paper under `productInfo`.
            let target = raw.get("productInfo").unwrap_or(raw);
            if let Ok(mut item) = serde_json::from_value::<ProductItem>(target.clone()) {
                if item.id == 0 {
                    if let Some(pid) = raw.get("product_id").or_else(|| raw.get("pid")).and_then(value_to_i64) {
                        item.id = pid;
                    }
                }
                if item.cart_id == 0 && raw.get("productInfo").is_some() {
                    if let Some(cid) = raw.get("id").and_then(value_to_i64) {
                        item.cart_id = cid;
                        item.if_gocat = true;
                    }
                }
                if total == 0 && item.count > 0 {
                    total = item.count;
                }
                if item.id > 0 {
                    items.push(item);
                }
            }
        }
    }
    (items, total)
}

fn parse_user_profile(v: &Value) -> UserProfile {
    let uid = v
        .get("uid")
        .or_else(|| v.get("id"))
        .and_then(value_to_i64)
        .unwrap_or(0);
    let nickname = v
        .get("nickname")
        .or_else(|| v.get("real_name"))
        .or_else(|| v.get("account"))
        .map(value_to_str)
        .unwrap_or_default();
    let phone = v
        .get("phone")
        .or_else(|| v.get("mobile"))
        .map(value_to_str)
        .unwrap_or_default();
    let avatar = v.get("avatar").map(value_to_str).unwrap_or_default();
    let is_vip = v
        .get("is_money_level")
        .or_else(|| v.get("vip"))
        .or_else(|| v.get("is_vip"))
        .map(value_to_bool)
        .unwrap_or(false);
    let vip_name = v
        .get("vip_name")
        .or_else(|| v.get("level_name"))
        .map(value_to_str)
        .unwrap_or_default();
    let vip_end_time = v
        .get("overdue_time")
        .or_else(|| v.get("vip_end_time"))
        .map(value_to_str)
        .unwrap_or_default();

    UserProfile {
        uid,
        nickname: if nickname.trim().is_empty() {
            format!("菁师帮用户 #{uid}")
        } else {
            nickname
        },
        phone,
        avatar,
        is_vip,
        vip_name,
        vip_end_time,
        cart_count: 0,
        unread_messages: 0,
        quota: QuotaSummary::default(),
    }
}

fn merge_free_quota(q: &mut QuotaSummary, v: &Value) {
    q.free_day_used = v
        .get("day_down_num")
        .or_else(|| v.get("today_num"))
        .or_else(|| v.get("day_used"))
        .and_then(value_to_i64)
        .unwrap_or(q.free_day_used);
    q.free_day_limit = v
        .get("day_limit")
        .or_else(|| v.get("free_day_num"))
        .or_else(|| v.get("day_max_num"))
        .and_then(value_to_i64)
        .unwrap_or(q.free_day_limit);
    q.free_year_used = v
        .get("year_down_num")
        .or_else(|| v.get("year_used"))
        .and_then(value_to_i64)
        .unwrap_or(q.free_year_used);
    q.free_year_limit = v
        .get("year_limit")
        .or_else(|| v.get("free_year_num"))
        .or_else(|| v.get("year_max_num"))
        .and_then(value_to_i64)
        .unwrap_or(q.free_year_limit);
    if let Some(obj) = v.as_object() {
        let parts: Vec<String> = obj
            .iter()
            .filter_map(|(k, val)| {
                if val.is_number() || val.is_string() {
                    Some(format!("{k}: {}", value_to_str(val)))
                } else {
                    None
                }
            })
            .take(4)
            .collect();
        if !parts.is_empty() {
            q.raw_free_hint = parts.join(" · ");
        }
    }
}

fn merge_paid_quota(q: &mut QuotaSummary, v: &Value) {
    q.paid_remaining = v
        .get("download_num")
        .or_else(|| v.get("remain_num"))
        .or_else(|| v.get("surplus_num"))
        .and_then(value_to_i64)
        .unwrap_or(q.paid_remaining);
    if let Some(obj) = v.as_object() {
        let parts: Vec<String> = obj
            .iter()
            .filter_map(|(k, val)| {
                if val.is_number() || val.is_string() {
                    Some(format!("{k}: {}", value_to_str(val)))
                } else {
                    None
                }
            })
            .take(4)
            .collect();
        if !parts.is_empty() {
            q.raw_paid_hint = parts.join(" · ");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::EntitlementKind;

    #[test]
    fn parses_live_product_detail_and_enforces_entitlement() {
        let sample = json!({
            "id": 202857,
            "store_name": "2027北京海淀三年级（上）期末英语实练手册",
            "price": "9.00",
            "if_download": 0,
            "is_pay": 0,
            "pdf_answer": "",
            "pdf_paper": "",
            "store_grade": "三年级",
            "store_subject": "英语",
            "store_type": "(上)期末",
            "district": "海淀"
        });
        let detail = parse_product_detail(202857, &sample, String::new());
        assert_eq!(detail.id, 202857);
        assert!(!detail.can_download);
        assert_eq!(detail.entitlement, EntitlementKind::RequiresPurchase);
        assert_eq!(
            detail.official_web_url,
            "https://www.jingshibang.com/home/#/paperDetail?id=202857"
        );
    }

    #[test]
    fn parses_entitled_product_formats_cleanly() {
        let sample = json!({
            "id": 999,
            "store_name": "2026北京西城高一期末数学",
            "price": "0.00",
            "if_download": 1,
            "is_pay": 0,
            "pdf_answer": "/uploads/paper/a.pdf",
            "word_paper": "/uploads/paper/p.docx"
        });
        let detail = parse_product_detail(999, &sample, String::new());
        assert!(detail.can_download);
        assert_eq!(detail.entitlement, EntitlementKind::Free);
        assert_eq!(detail.formats.len(), 2);
        assert_eq!(detail.formats[0].key, "pdf_answer");
        assert_eq!(detail.formats[1].key, "word_paper");
    }

    #[test]
    fn preview_target_maps_paid_formats_and_falls_back_by_product_id() {
        let sample = json!({
            "id": 1,
            "store_name": "付费测试卷",
            "price": "9.00",
            "if_download": 0,
            "is_pay": 0,
            "pdf_answer": "/uploads/paper/ans.pdf",
            "pdf_paper": "/uploads/paper/pap.pdf",
            "word_answer": "/uploads/paper/ans.docx"
        });
        let detail = parse_product_detail(1, &sample, String::new());
        assert!(!detail.can_download);

        let (ty, tag, raw) = preview_target_for(&detail, "pdf_paper").unwrap();
        assert_eq!((ty, tag, raw), ("paper", "试卷版", "/uploads/paper/pap.pdf"));

        let (ty, _, _) = preview_target_for(&detail, "pdf_answer").unwrap();
        assert_eq!(ty, "answer");

        // Detail without server paths still resolves: the preview endpoint keys on product_id.
        let bare = parse_product_detail(
            2,
            &json!({"id": 2, "store_name": "无路径试卷", "price": "5.00"}),
            String::new(),
        );
        assert_eq!(preview_target_for(&bare, "pdf_answer").unwrap().0, "answer");
        assert_eq!(preview_target_for(&bare, "pdf_paper").unwrap().0, "paper");
        assert_eq!(preview_target_for(&bare, "auto").unwrap().0, "answer");

        // Only the two PDF preview variants are supported; Word/Baidu stay unavailable.
        assert!(matches!(
            preview_target_for(&detail, "word_answer"),
            Err(ApiError::FormatUnavailable(_))
        ));
        assert!(matches!(
            preview_target_for(&detail, "baidu"),
            Err(ApiError::FormatUnavailable(_))
        ));
    }

    #[test]
    fn preview_file_stem_prefers_server_basename_then_store_name() {
        let sample = json!({
            "id": 3,
            "store_name": "2027北京西城高一期末数学",
            "price": "19.00",
            "pdf_answer": "/uploads/paper/abc123.pdf"
        });
        let d = parse_product_detail(3, &sample, String::new());
        assert_eq!(
            preview_file_stem(&d, &d.raw_pdf_answer, "答案版"),
            "abc123"
        );
        assert_eq!(
            preview_file_stem(&d, "", "答案版"),
            "2027北京西城高一期末数学_答案版"
        );
        assert_eq!(preview_file_stem(&d, "/uploads/paper/noext", "试卷版"), "noext");
    }

    #[test]
    fn extracts_cart_nested_product_info() {
        let data = json!({
            "valid": [
                {
                    "id": 55,
                    "product_id": 202752,
                    "productInfo": {
                        "id": 202752,
                        "store_name": "2027北京西城高一期末数学",
                        "price": "19.00",
                        "store_subject": "数学"
                    }
                }
            ]
        });
        let (items, _) = extract_product_list(&data);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, 202752);
        assert_eq!(items[0].cart_id, 55);
        assert!(items[0].if_gocat);
    }
}
