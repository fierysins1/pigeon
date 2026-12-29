use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

static ID_COUNTER: AtomicU64 = AtomicU64::new(1);

pub const MAX_HISTORY_ENTRIES: usize = 50;
pub const MAX_HISTORY_PREVIEW_BYTES: usize = 4096;

/// Generates a lightweight, Git-friendly unique identifier without external crates.
pub fn generate_id(prefix: &str) -> String {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let seq = ID_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}_{millis:x}_{seq}")
}

/// Formats current UTC time as `YYYY-MM-DD HH:MM:SS` in pure `std` (zero extra crates).
pub fn current_utc_timestamp() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let days = (secs / 86_400) as i64;
    let sod = secs % 86_400;
    let hour = sod / 3_600;
    let min = (sod % 3_600) / 60;
    let sec = sod % 60;

    // Howard Hinnant's civil_from_days algorithm (days since 1970-01-01).
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };

    format!("{year:04}-{m:02}-{d:02} {hour:02}:{min:02}:{sec:02}")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum HttpMethod {
    #[default]
    GET,
    POST,
    PUT,
    PATCH,
    DELETE,
}

impl HttpMethod {
    pub const ALL: [HttpMethod; 5] = [
        HttpMethod::GET,
        HttpMethod::POST,
        HttpMethod::PUT,
        HttpMethod::PATCH,
        HttpMethod::DELETE,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            HttpMethod::GET => "GET",
            HttpMethod::POST => "POST",
            HttpMethod::PUT => "PUT",
            HttpMethod::PATCH => "PATCH",
            HttpMethod::DELETE => "DELETE",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            HttpMethod::GET => "GET",
            HttpMethod::POST => "POST",
            HttpMethod::PUT => "PUT",
            HttpMethod::PATCH => "PTCH",
            HttpMethod::DELETE => "DEL",
        }
    }

    pub fn to_reqwest(self) -> reqwest::Method {
        match self {
            HttpMethod::GET => reqwest::Method::GET,
            HttpMethod::POST => reqwest::Method::POST,
            HttpMethod::PUT => reqwest::Method::PUT,
            HttpMethod::PATCH => reqwest::Method::PATCH,
            HttpMethod::DELETE => reqwest::Method::DELETE,
        }
    }
}

impl fmt::Display for HttpMethod {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyValue {
    pub enabled: bool,
    pub key: String,
    pub value: String,
}

impl KeyValue {
    pub fn new(key: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            enabled: true,
            key: key.into(),
            value: value.into(),
        }
    }

    pub fn empty() -> Self {
        Self {
            enabled: true,
            key: String::new(),
            value: String::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum FormFieldType {
    #[default]
    Text,
    File,
}

impl FormFieldType {
    pub fn label(self) -> &'static str {
        match self {
            FormFieldType::Text => "Text",
            FormFieldType::File => "File",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormField {
    pub enabled: bool,
    pub key: String,
    #[serde(default)]
    pub field_type: FormFieldType,
    pub value: String,
}

impl FormField {
    pub fn text(key: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            enabled: true,
            key: key.into(),
            field_type: FormFieldType::Text,
            value: value.into(),
        }
    }

    pub fn file(key: impl Into<String>, path: impl Into<String>) -> Self {
        Self {
            enabled: true,
            key: key.into(),
            field_type: FormFieldType::File,
            value: path.into(),
        }
    }

    pub fn empty() -> Self {
        Self::text("", "")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum BodyMode {
    #[default]
    RawJson,
    MultipartFormData {
        #[serde(default)]
        fields: Vec<FormField>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AuthConfig {
    #[default]
    None,
    Bearer {
        #[serde(default)]
        token: String,
    },
    Basic {
        #[serde(default)]
        username: String,
        #[serde(default)]
        password: String,
    },
    ApiKey {
        #[serde(default)]
        key: String,
        #[serde(default)]
        value: String,
        #[serde(default = "default_true")]
        add_to_header: bool,
    },
}

fn default_true() -> bool {
    true
}

impl AuthConfig {
    pub fn label(&self) -> &'static str {
        match self {
            AuthConfig::None => "No Auth",
            AuthConfig::Bearer { .. } => "Bearer Token",
            AuthConfig::Basic { .. } => "Basic Auth",
            AuthConfig::ApiKey { .. } => "API Key",
        }
    }

    pub fn is_active(&self) -> bool {
        !matches!(self, AuthConfig::None)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApiRequest {
    pub id: String,
    pub name: String,
    pub method: HttpMethod,
    pub url: String,
    #[serde(default)]
    pub params: Vec<KeyValue>,
    #[serde(default)]
    pub headers: Vec<KeyValue>,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub body_mode: BodyMode,
    #[serde(default)]
    pub auth: AuthConfig,
}

impl ApiRequest {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            id: generate_id("req"),
            name: name.into(),
            method: HttpMethod::GET,
            url: String::new(),
            params: Vec::new(),
            headers: vec![KeyValue::new("Accept", "application/json")],
            body: String::new(),
            body_mode: BodyMode::RawJson,
            auth: AuthConfig::None,
        }
    }

    pub fn has_body_content(&self) -> bool {
        match &self.body_mode {
            BodyMode::RawJson => !self.body.trim().is_empty(),
            BodyMode::MultipartFormData { fields } => {
                fields.iter().any(|f| f.enabled && !f.key.trim().is_empty())
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ApiResponse {
    pub status: u16,
    pub duration_ms: u128,
    pub size_bytes: usize,
    pub headers: Vec<(String, String)>,
    pub body: String,
    pub error: Option<String>,
}

impl ApiResponse {
    pub fn error_response(message: impl Into<String>, duration_ms: u128) -> Self {
        Self {
            status: 0,
            duration_ms,
            size_bytes: 0,
            headers: Vec::new(),
            body: String::new(),
            error: Some(message.into()),
        }
    }

    pub fn status_reason(&self) -> &'static str {
        reqwest::StatusCode::from_u16(self.status)
            .ok()
            .and_then(|code| code.canonical_reason())
            .unwrap_or("")
    }

    pub fn formatted_size(&self) -> String {
        if self.size_bytes >= 1024 * 1024 {
            format!("{:.2} MB", self.size_bytes as f64 / (1024.0 * 1024.0))
        } else if self.size_bytes >= 1024 {
            format!("{:.2} KB", self.size_bytes as f64 / 1024.0)
        } else {
            format!("{} B", self.size_bytes)
        }
    }

    /// Returns pretty-printed JSON if the body is valid JSON, otherwise the raw body.
    pub fn pretty_body(&self) -> (String, bool) {
        let trimmed = self.body.trim();
        if trimmed.is_empty() {
            return (String::new(), false);
        }
        match serde_json::from_str::<serde_json::Value>(trimmed) {
            Ok(val) => match serde_json::to_string_pretty(&val) {
                Ok(pretty) => (pretty, true),
                Err(_) => (self.body.clone(), false),
            },
            Err(_) => (self.body.clone(), false),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: String,
    pub timestamp: String,
    pub request: ApiRequest,
    #[serde(default)]
    pub status: Option<u16>,
    #[serde(default)]
    pub duration_ms: u128,
    #[serde(default)]
    pub size_bytes: usize,
    #[serde(default)]
    pub response_preview: Option<String>,
}

impl HistoryEntry {
    pub fn from_execution(request: ApiRequest, response: &ApiResponse) -> Self {
        let status = if response.error.is_none() && response.status > 0 {
            Some(response.status)
        } else {
            None
        };

        let preview_src = if let Some(err) = response.error.as_deref() {
            Some(err)
        } else if !response.body.is_empty() {
            Some(response.body.as_str())
        } else {
            None
        };

        let response_preview =
            preview_src.map(|s| truncate_utf8_bytes(s, MAX_HISTORY_PREVIEW_BYTES));

        Self {
            id: generate_id("hist"),
            timestamp: current_utc_timestamp(),
            request,
            status,
            duration_ms: response.duration_ms,
            size_bytes: response.size_bytes,
            response_preview,
        }
    }
}

/// Inserts a new history entry at the front and caps the list at `MAX_HISTORY_ENTRIES` (50).
pub fn push_history_entry(history: &mut Vec<HistoryEntry>, entry: HistoryEntry) {
    history.insert(0, entry);
    if history.len() > MAX_HISTORY_ENTRIES {
        history.truncate(MAX_HISTORY_ENTRIES);
    }
}

/// Truncates a string to at most `max_bytes` on a valid UTF-8 character boundary.
pub fn truncate_utf8_bytes(s: &str, max_bytes: usize) -> String {
    if s.len() <= max_bytes {
        return s.to_string();
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_string()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Collection {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub requests: Vec<ApiRequest>,
}

impl Collection {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            id: generate_id("col"),
            name: name.into(),
            requests: Vec::new(),
        }
    }

    pub fn sample_default() -> Self {
        let get_post = ApiRequest {
            id: "sample_get_post".to_string(),
            name: "Get Sample Post".to_string(),
            method: HttpMethod::GET,
            url: "{{BASE_URL}}/posts/1".to_string(),
            params: vec![KeyValue {
                enabled: false,
                key: "_embed".to_string(),
                value: "comments".to_string(),
            }],
            headers: vec![KeyValue::new("Accept", "application/json")],
            body: String::new(),
            body_mode: BodyMode::RawJson,
            auth: AuthConfig::None,
        };

        let create_post = ApiRequest {
            id: "sample_create_post".to_string(),
            name: "Create Post".to_string(),
            method: HttpMethod::POST,
            url: "{{BASE_URL}}/posts".to_string(),
            params: Vec::new(),
            headers: vec![
                KeyValue::new("Content-Type", "application/json"),
                KeyValue::new("Accept", "application/json"),
            ],
            body: "{\n  \"title\": \"Hello from Pigeon\",\n  \"body\": \"Fast, offline-first Rust API client\",\n  \"userId\": 1\n}"
                .to_string(),
            body_mode: BodyMode::RawJson,
            auth: AuthConfig::None,
        };

        Self {
            id: "getting-started".to_string(),
            name: "Getting Started".to_string(),
            requests: vec![get_post, create_post],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Environment {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub variables: Vec<KeyValue>,
}

impl Environment {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            id: generate_id("env"),
            name: name.into(),
            variables: Vec::new(),
        }
    }

    pub fn sample_default() -> Self {
        Self {
            id: "default".to_string(),
            name: "Default".to_string(),
            variables: vec![
                KeyValue::new("BASE_URL", "https://jsonplaceholder.typicode.com"),
                KeyValue {
                    enabled: false,
                    key: "API_TOKEN".to_string(),
                    value: "your-token-here".to_string(),
                },
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_caps_at_50_entries_fifo() {
        let mut history = Vec::new();
        for i in 0..75 {
            let mut req = ApiRequest::new(format!("Req {i}"));
            req.url = format!("https://example.com/{i}");
            let resp = ApiResponse {
                status: 200,
                duration_ms: 10,
                size_bytes: 5,
                headers: Vec::new(),
                body: "hello".into(),
                error: None,
            };
            push_history_entry(&mut history, HistoryEntry::from_execution(req, &resp));
        }

        assert_eq!(history.len(), MAX_HISTORY_ENTRIES);
        assert_eq!(history[0].request.name, "Req 74");
        assert_eq!(history[49].request.name, "Req 25");
    }

    #[test]
    fn history_preview_truncates_safely_to_4kb() {
        let big_body = "é".repeat(5000); // 10,000 UTF-8 bytes
        let req = ApiRequest::new("Big");
        let resp = ApiResponse {
            status: 200,
            duration_ms: 50,
            size_bytes: big_body.len(),
            headers: Vec::new(),
            body: big_body,
            error: None,
        };
        let entry = HistoryEntry::from_execution(req, &resp);
        let preview = entry.response_preview.expect("preview should exist");
        assert!(preview.len() <= MAX_HISTORY_PREVIEW_BYTES);
        assert!(preview.len() >= MAX_HISTORY_PREVIEW_BYTES - 4);
    }
}
