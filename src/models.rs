use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

static ID_COUNTER: AtomicU64 = AtomicU64::new(1);

/// Generates a lightweight, Git-friendly unique identifier without external crates.
pub fn generate_id(prefix: &str) -> String {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let seq = ID_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}_{millis:x}_{seq}")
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
            auth: AuthConfig::None,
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
