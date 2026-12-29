use std::collections::HashMap;
use std::path::Path;
use std::str::FromStr;
use std::time::{Duration, Instant};

use reqwest::header::{HeaderMap, HeaderName, HeaderValue};

use crate::models::{ApiRequest, ApiResponse, AuthConfig, BodyMode, Environment, FormFieldType};

/// Builds a single shared, low-memory `reqwest::Client` with modest connection pooling.
pub fn build_shared_client() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent("Pigeon/0.1 (Native Rust API Client)")
        .pool_max_idle_per_host(2)
        .pool_idle_timeout(Duration::from_secs(30))
        .timeout(Duration::from_secs(60))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
}

/// Substitutes `{{VARIABLE}}` placeholders in `input` using enabled variables from `env`.
///
/// Single-pass scanner: prevents recursive expansion loops and preserves unknown placeholders.
pub fn substitute_variables(input: &str, env: Option<&Environment>) -> String {
    let Some(env) = env else {
        return input.to_string();
    };

    if !input.contains("{{") {
        return input.to_string();
    }

    let vars: HashMap<&str, &str> = env
        .variables
        .iter()
        .filter(|kv| kv.enabled && !kv.key.trim().is_empty())
        .map(|kv| (kv.key.trim(), kv.value.as_str()))
        .collect();

    if vars.is_empty() {
        return input.to_string();
    }

    let mut output = String::with_capacity(input.len());
    let mut rest = input;

    while let Some(open_idx) = rest.find("{{") {
        output.push_str(&rest[..open_idx]);
        let after_open = &rest[open_idx + 2..];

        if let Some(close_idx) = after_open.find("}}") {
            let raw_key = &after_open[..close_idx];
            let trimmed_key = raw_key.trim();

            if let Some(value) = vars.get(trimmed_key) {
                output.push_str(value);
            } else {
                output.push_str("{{");
                output.push_str(raw_key);
                output.push_str("}}");
            }
            rest = &after_open[close_idx + 2..];
        } else {
            output.push_str(&rest[open_idx..]);
            return output;
        }
    }

    output.push_str(rest);
    output
}

/// Executes an `ApiRequest` asynchronously on the background Tokio runtime, applying
/// `{{VARIABLE}}` substitution across URL, query params, headers, auth, and body / form-data.
pub async fn execute_request(
    client: reqwest::Client,
    request: ApiRequest,
    env: Option<Environment>,
) -> ApiResponse {
    let start = Instant::now();
    let env_ref = env.as_ref();

    let mut url = substitute_variables(&request.url, env_ref)
        .trim()
        .to_string();

    if url.is_empty() {
        return ApiResponse::error_response("URL cannot be empty.", start.elapsed().as_millis());
    }

    if !url.contains("://") {
        url = format!("http://{url}");
    }

    let is_multipart = matches!(request.body_mode, BodyMode::MultipartFormData { .. });

    // Build headers with variable substitution.
    let mut header_map = HeaderMap::new();
    let mut has_content_type = false;

    for kv in &request.headers {
        if !kv.enabled || kv.key.trim().is_empty() {
            continue;
        }
        let key_str = substitute_variables(&kv.key, env_ref);
        let key_trimmed = key_str.trim();
        let val_str = substitute_variables(&kv.value, env_ref);

        let name = match HeaderName::from_str(key_trimmed) {
            Ok(n) => n,
            Err(err) => {
                return ApiResponse::error_response(
                    format!("Invalid header name '{key_trimmed}': {err}"),
                    start.elapsed().as_millis(),
                );
            }
        };

        // Do not override multipart boundary header when sending MultipartFormData.
        if is_multipart && name == reqwest::header::CONTENT_TYPE {
            continue;
        }

        let value = match HeaderValue::from_str(val_str.trim()) {
            Ok(v) => v,
            Err(err) => {
                return ApiResponse::error_response(
                    format!("Invalid header value for '{key_trimmed}': {err}"),
                    start.elapsed().as_millis(),
                );
            }
        };

        if name == reqwest::header::CONTENT_TYPE {
            has_content_type = true;
        }
        header_map.append(name, value);
    }

    // Build query params with variable substitution.
    let mut query_params: Vec<(String, String)> = request
        .params
        .iter()
        .filter(|kv| kv.enabled && !kv.key.trim().is_empty())
        .map(|kv| {
            (
                substitute_variables(&kv.key, env_ref).trim().to_string(),
                substitute_variables(&kv.value, env_ref),
            )
        })
        .collect();

    // Apply authentication configuration with {{VARIABLE}} substitution.
    let mut basic_auth_creds: Option<(String, String)> = None;
    match &request.auth {
        AuthConfig::None => {}
        AuthConfig::Bearer { token } => {
            let resolved_token = substitute_variables(token, env_ref);
            let trimmed = resolved_token.trim();
            if !trimmed.is_empty() {
                match HeaderValue::from_str(&format!("Bearer {trimmed}")) {
                    Ok(v) => {
                        header_map.insert(reqwest::header::AUTHORIZATION, v);
                    }
                    Err(err) => {
                        return ApiResponse::error_response(
                            format!("Invalid Bearer token header value: {err}"),
                            start.elapsed().as_millis(),
                        );
                    }
                }
            }
        }
        AuthConfig::Basic { username, password } => {
            let resolved_user = substitute_variables(username, env_ref);
            let resolved_pass = substitute_variables(password, env_ref);
            if !resolved_user.is_empty() || !resolved_pass.is_empty() {
                basic_auth_creds = Some((resolved_user, resolved_pass));
            }
        }
        AuthConfig::ApiKey {
            key,
            value,
            add_to_header,
        } => {
            let resolved_key = substitute_variables(key, env_ref).trim().to_string();
            let resolved_val = substitute_variables(value, env_ref);
            if !resolved_key.is_empty() {
                if *add_to_header {
                    let name = match HeaderName::from_str(&resolved_key) {
                        Ok(n) => n,
                        Err(err) => {
                            return ApiResponse::error_response(
                                format!("Invalid API Key header name '{resolved_key}': {err}"),
                                start.elapsed().as_millis(),
                            );
                        }
                    };
                    let val = match HeaderValue::from_str(resolved_val.trim()) {
                        Ok(v) => v,
                        Err(err) => {
                            return ApiResponse::error_response(
                                format!("Invalid API Key header value for '{resolved_key}': {err}"),
                                start.elapsed().as_millis(),
                            );
                        }
                    };
                    header_map.insert(name, val);
                } else {
                    query_params.push((resolved_key, resolved_val));
                }
            }
        }
    }

    // Prepare body payload depending on BodyMode.
    let mut raw_body_payload: Option<String> = None;
    let mut multipart_form: Option<reqwest::multipart::Form> = None;

    match &request.body_mode {
        BodyMode::RawJson => {
            let resolved_body = substitute_variables(&request.body, env_ref);
            if !resolved_body.trim().is_empty()
                && !has_content_type
                && serde_json::from_str::<serde_json::Value>(resolved_body.trim()).is_ok()
            {
                header_map.insert(
                    reqwest::header::CONTENT_TYPE,
                    HeaderValue::from_static("application/json"),
                );
            }
            if !resolved_body.is_empty() {
                raw_body_payload = Some(resolved_body);
            }
        }
        BodyMode::MultipartFormData { fields } => {
            let mut form = reqwest::multipart::Form::new();
            let mut any_field = false;

            for field in fields {
                if !field.enabled {
                    continue;
                }
                let resolved_key = substitute_variables(&field.key, env_ref).trim().to_string();
                if resolved_key.is_empty() {
                    continue;
                }
                any_field = true;

                match field.field_type {
                    FormFieldType::Text => {
                        let resolved_val = substitute_variables(&field.value, env_ref);
                        form = form.text(resolved_key, resolved_val);
                    }
                    FormFieldType::File => {
                        let resolved_path =
                            substitute_variables(&field.value, env_ref).trim().to_string();
                        if resolved_path.is_empty() {
                            return ApiResponse::error_response(
                                format!("File path is empty for form field '{resolved_key}'."),
                                start.elapsed().as_millis(),
                            );
                        }
                        let path = Path::new(&resolved_path);
                        let bytes = match std::fs::read(path) {
                            Ok(b) => b,
                            Err(err) => {
                                return ApiResponse::error_response(
                                    format!("Could not read file '{resolved_path}': {err}"),
                                    start.elapsed().as_millis(),
                                );
                            }
                        };
                        let file_name = path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("upload.bin")
                            .to_string();
                        let part = reqwest::multipart::Part::bytes(bytes).file_name(file_name);
                        form = form.part(resolved_key, part);
                    }
                }
            }

            if any_field {
                multipart_form = Some(form);
            }
        }
    }

    let mut builder = client
        .request(request.method.to_reqwest(), &url)
        .headers(header_map);

    if let Some((user, pass)) = basic_auth_creds {
        builder = builder.basic_auth(user, Some(pass));
    }

    if !query_params.is_empty() {
        builder = builder.query(&query_params);
    }

    if let Some(form) = multipart_form {
        builder = builder.multipart(form);
    } else if let Some(body) = raw_body_payload {
        builder = builder.body(body);
    }

    match builder.send().await {
        Ok(resp) => {
            let status = resp.status().as_u16();
            let headers: Vec<(String, String)> = resp
                .headers()
                .iter()
                .map(|(name, val)| {
                    (
                        name.as_str().to_string(),
                        val.to_str().unwrap_or("<binary>").to_string(),
                    )
                })
                .collect();

            match resp.bytes().await {
                Ok(bytes) => {
                    let duration_ms = start.elapsed().as_millis();
                    let size_bytes = bytes.len();
                    let body = String::from_utf8_lossy(&bytes).into_owned();

                    ApiResponse {
                        status,
                        duration_ms,
                        size_bytes,
                        headers,
                        body,
                        error: None,
                    }
                }
                Err(err) => ApiResponse::error_response(
                    format!("Failed to read response body: {err}"),
                    start.elapsed().as_millis(),
                ),
            }
        }
        Err(err) => ApiResponse::error_response(
            format!("Request failed: {err}"),
            start.elapsed().as_millis(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::KeyValue;

    fn sample_env() -> Environment {
        Environment {
            id: "test".into(),
            name: "Test".into(),
            variables: vec![
                KeyValue::new("HOST", "https://api.example.com"),
                KeyValue::new("VERSION", "v2"),
                KeyValue::new("TOKEN", "secret-123"),
                KeyValue {
                    enabled: false,
                    key: "DISABLED".into(),
                    value: "should-not-apply".into(),
                },
            ],
        }
    }

    #[test]
    fn substitutes_url_headers_and_body() {
        let env = sample_env();
        assert_eq!(
            substitute_variables("{{HOST}}/{{VERSION}}/users", Some(&env)),
            "https://api.example.com/v2/users"
        );
        assert_eq!(
            substitute_variables("Bearer {{ TOKEN }}", Some(&env)),
            "Bearer secret-123"
        );
        assert_eq!(
            substitute_variables("{\"token\": \"{{TOKEN}}\"}", Some(&env)),
            "{\"token\": \"secret-123\"}"
        );
    }

    #[test]
    fn preserves_disabled_and_unknown_variables() {
        let env = sample_env();
        assert_eq!(
            substitute_variables("{{DISABLED}}/{{UNKNOWN}}", Some(&env)),
            "{{DISABLED}}/{{UNKNOWN}}"
        );
    }

    #[test]
    fn handles_unclosed_braces_and_no_env() {
        let env = sample_env();
        assert_eq!(
            substitute_variables("{{HOST}}/{{UNCLOSED", Some(&env)),
            "https://api.example.com/{{UNCLOSED"
        );
        assert_eq!(
            substitute_variables("{{HOST}}/users", None),
            "{{HOST}}/users"
        );
    }

    #[test]
    fn legacy_request_json_without_auth_or_body_mode_deserializes() {
        let legacy_json = r#"{
            "id": "legacy_1",
            "name": "Legacy",
            "method": "GET",
            "url": "https://example.com"
        }"#;
        let parsed: ApiRequest = serde_json::from_str(legacy_json).expect("should deserialize");
        assert_eq!(parsed.auth, AuthConfig::None);
        assert_eq!(parsed.body_mode, BodyMode::RawJson);
    }
}
