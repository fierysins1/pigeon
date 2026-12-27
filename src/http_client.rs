use std::collections::HashMap;
use std::str::FromStr;
use std::time::Instant;

use reqwest::header::{HeaderMap, HeaderName, HeaderValue};

use crate::models::{ApiRequest, ApiResponse, AuthConfig, Environment};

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
            // Unclosed `{{` — emit the remainder verbatim.
            output.push_str(&rest[open_idx..]);
            return output;
        }
    }

    output.push_str(rest);
    output
}

/// Executes an `ApiRequest` asynchronously on the Tokio runtime, applying `{{VARIABLE}}`
/// substitution across URL, query params, headers, and body.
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

    // Ergonomic default: if user enters `localhost:8080/health` without scheme, prepend `http://`.
    if !url.contains("://") {
        url = format!("http://{url}");
    }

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

    // Substitute body variables.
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

    let mut builder = client
        .request(request.method.to_reqwest(), &url)
        .headers(header_map);

    if let Some((user, pass)) = basic_auth_creds {
        builder = builder.basic_auth(user, Some(pass));
    }

    if !query_params.is_empty() {
        builder = builder.query(&query_params);
    }

    if !resolved_body.is_empty() {
        builder = builder.body(resolved_body);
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
    fn legacy_request_json_without_auth_deserializes_to_none() {
        let legacy_json = r#"{
            "id": "legacy_1",
            "name": "Legacy",
            "method": "GET",
            "url": "https://example.com"
        }"#;
        let parsed: ApiRequest = serde_json::from_str(legacy_json).expect("should deserialize");
        assert_eq!(parsed.auth, AuthConfig::None);
    }
}
