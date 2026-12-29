use crate::http_client::substitute_variables;
use crate::models::{
    ApiRequest, AuthConfig, BodyMode, Environment, FormFieldType, HttpMethod, KeyValue, generate_id,
};

/// Parses a `curl` command (single-line or multiline with Unix `\` or Windows `^` continuations,
/// including Chrome/Firefox DevTools output) into an `ApiRequest`.
pub fn parse_curl(input: &str) -> Result<ApiRequest, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("Paste a cURL command to import.".to_string());
    }

    let tokens = tokenize_shell(trimmed)?;
    if tokens.is_empty() {
        return Err("No tokens found in cURL command.".to_string());
    }

    let mut idx = 0;
    if tokens[0].eq_ignore_ascii_case("curl") || tokens[0].eq_ignore_ascii_case("curl.exe") {
        idx = 1;
    }

    let mut raw_url: Option<String> = None;
    let mut method: Option<HttpMethod> = None;
    let mut headers: Vec<KeyValue> = Vec::new();
    let mut body_parts: Vec<String> = Vec::new();
    let mut auth = AuthConfig::None;

    while idx < tokens.len() {
        let tok = &tokens[idx];

        // --- Explicit URL flag ---
        if tok == "--url" {
            let val = next_arg(&tokens, &mut idx, "--url")?;
            raw_url = Some(val);
        } else if let Some(val) = tok.strip_prefix("--url=") {
            raw_url = Some(val.to_string());
        }
        // --- HTTP Method ---
        else if tok == "-X" || tok == "--request" {
            let val = next_arg(&tokens, &mut idx, tok)?;
            method = Some(parse_http_method(&val)?);
        } else if let Some(val) = tok.strip_prefix("--request=") {
            method = Some(parse_http_method(val)?);
        } else if tok.starts_with("-X") && tok.len() > 2 {
            method = Some(parse_http_method(&tok[2..])?);
        }
        // --- Headers ---
        else if tok == "-H" || tok == "--header" {
            let val = next_arg(&tokens, &mut idx, tok)?;
            apply_header_line(&val, &mut headers, &mut auth);
        } else if let Some(val) = tok.strip_prefix("--header=") {
            apply_header_line(val, &mut headers, &mut auth);
        }
        // --- Request Body ---
        else if matches!(
            tok.as_str(),
            "-d" | "--data" | "--data-raw" | "--data-binary" | "--data-ascii" | "--data-urlencode"
        ) {
            let val = next_arg(&tokens, &mut idx, tok)?;
            body_parts.push(val);
        } else if let Some(val) = tok
            .strip_prefix("--data=")
            .or_else(|| tok.strip_prefix("--data-raw="))
            .or_else(|| tok.strip_prefix("--data-binary="))
            .or_else(|| tok.strip_prefix("--data-ascii="))
            .or_else(|| tok.strip_prefix("--data-urlencode="))
        {
            body_parts.push(val.to_string());
        }
        // --- Basic Auth ---
        else if tok == "-u" || tok == "--user" {
            let val = next_arg(&tokens, &mut idx, tok)?;
            auth = parse_basic_auth(&val);
        } else if let Some(val) = tok.strip_prefix("--user=") {
            auth = parse_basic_auth(val);
        }
        // --- Common DevTools Header Shortcuts ---
        else if tok == "-A" || tok == "--user-agent" {
            let val = next_arg(&tokens, &mut idx, tok)?;
            headers.push(KeyValue::new("User-Agent", val));
        } else if tok == "-b" || tok == "--cookie" {
            let val = next_arg(&tokens, &mut idx, tok)?;
            headers.push(KeyValue::new("Cookie", val));
        }
        // --- Safely Ignored Value-Less Flags ---
        else if matches!(
            tok.as_str(),
            "--compressed"
                | "-i"
                | "--include"
                | "-s"
                | "--silent"
                | "-S"
                | "--show-error"
                | "-k"
                | "--insecure"
                | "-L"
                | "--location"
                | "-v"
                | "--verbose"
                | "-f"
                | "--fail"
                | "-g"
                | "--globoff"
                | "--http1.1"
                | "--http2"
                | "--raw"
                | "-4"
                | "-6"
                | "-N"
                | "--no-buffer"
        ) {
            // No argument; ignore cleanly.
        }
        // --- Safely Ignored Flags With Arguments ---
        else if matches!(
            tok.as_str(),
            "-o" | "--output"
                | "-m"
                | "--max-time"
                | "--connect-timeout"
                | "-e"
                | "--referer"
                | "--cacert"
                | "--cert"
                | "--key"
                | "-x"
                | "--proxy"
        ) {
            if idx + 1 < tokens.len() {
                idx += 1;
            }
        }
        // --- Unknown Flag ---
        else if tok.starts_with('-') {
            // Skip unknown flags cleanly without crashing.
        }
        // --- Positional URL Argument ---
        else if raw_url.is_none()
            || (!looks_like_url(raw_url.as_deref().unwrap_or("")) && looks_like_url(tok))
        {
            raw_url = Some(tok.clone());
        }

        idx += 1;
    }

    let raw_url = raw_url
        .map(|u| u.trim().to_string())
        .filter(|u| !u.is_empty())
        .ok_or_else(|| "Could not find a URL in the cURL command.".to_string())?;

    let (base_url, params) = split_url_and_params(&raw_url);

    let has_body = !body_parts.is_empty();
    let final_method = method.unwrap_or(if has_body {
        HttpMethod::POST
    } else {
        HttpMethod::GET
    });

    let raw_body = body_parts.join("&");
    let body = if raw_body.trim().is_empty() {
        String::new()
    } else {
        match serde_json::from_str::<serde_json::Value>(raw_body.trim()) {
            Ok(val) => serde_json::to_string_pretty(&val).unwrap_or(raw_body),
            Err(_) => raw_body,
        }
    };

    let name = derive_request_name(final_method, &base_url);

    Ok(ApiRequest {
        id: generate_id("req"),
        name,
        method: final_method,
        url: base_url,
        params,
        headers,
        body,
        body_mode: BodyMode::RawJson,
        auth,
    })
}

/// Generates a clean, copy-pasteable multiline `curl` command from an `ApiRequest`,
/// applying `{{VARIABLE}}` substitution when an active `Environment` is provided.
pub fn to_curl(req: &ApiRequest, env: Option<&Environment>) -> String {
    let base_url = substitute_variables(&req.url, env).trim().to_string();

    // Collect enabled query params + ApiKey query param if configured.
    let mut query_pairs: Vec<(String, String)> = req
        .params
        .iter()
        .filter(|kv| kv.enabled && !kv.key.trim().is_empty())
        .map(|kv| {
            (
                substitute_variables(&kv.key, env).trim().to_string(),
                substitute_variables(&kv.value, env),
            )
        })
        .collect();

    if let AuthConfig::ApiKey {
        key,
        value,
        add_to_header: false,
    } = &req.auth
    {
        let resolved_key = substitute_variables(key, env).trim().to_string();
        if !resolved_key.is_empty() {
            let resolved_val = substitute_variables(value, env);
            query_pairs.push((resolved_key, resolved_val));
        }
    }

    let full_url = if query_pairs.is_empty() {
        base_url
    } else {
        let encoded_query: Vec<String> = query_pairs
            .iter()
            .map(|(k, v)| format!("{}={}", percent_encode_component(k), percent_encode_component(v)))
            .collect();
        let sep = if base_url.contains('?') { '&' } else { '?' };
        format!("{base_url}{sep}{}", encoded_query.join("&"))
    };

    let mut lines = Vec::new();
    lines.push(format!(
        "curl -X {} {}",
        req.method.as_str(),
        shell_single_quote(&full_url)
    ));

    let mut has_auth_header = false;
    for kv in &req.headers {
        if !kv.enabled || kv.key.trim().is_empty() {
            continue;
        }
        let k = substitute_variables(&kv.key, env).trim().to_string();
        let v = substitute_variables(&kv.value, env).trim().to_string();
        if k.eq_ignore_ascii_case("authorization") {
            has_auth_header = true;
        }
        lines.push(format!("-H {}", shell_single_quote(&format!("{k}: {v}"))));
    }

    match &req.auth {
        AuthConfig::None => {}
        AuthConfig::Bearer { token } => {
            let resolved = substitute_variables(token, env).trim().to_string();
            if !resolved.is_empty() && !has_auth_header {
                lines.push(format!(
                    "-H {}",
                    shell_single_quote(&format!("Authorization: Bearer {resolved}"))
                ));
            }
        }
        AuthConfig::Basic { username, password } => {
            let u = substitute_variables(username, env);
            let p = substitute_variables(password, env);
            if !u.is_empty() || !p.is_empty() {
                lines.push(format!("-u {}", shell_single_quote(&format!("{u}:{p}"))));
            }
        }
        AuthConfig::ApiKey {
            key,
            value,
            add_to_header: true,
        } => {
            let k = substitute_variables(key, env).trim().to_string();
            let v = substitute_variables(value, env).trim().to_string();
            if !k.is_empty() {
                lines.push(format!("-H {}", shell_single_quote(&format!("{k}: {v}"))));
            }
        }
        AuthConfig::ApiKey {
            add_to_header: false,
            ..
        } => {
            // Already appended to URL query string above.
        }
    }

    match &req.body_mode {
        BodyMode::RawJson => {
            let resolved_body = substitute_variables(&req.body, env);
            if !resolved_body.is_empty() {
                lines.push(format!("-d {}", shell_single_quote(&resolved_body)));
            }
        }
        BodyMode::MultipartFormData { fields } => {
            for field in fields {
                if !field.enabled {
                    continue;
                }
                let k = substitute_variables(&field.key, env).trim().to_string();
                if k.is_empty() {
                    continue;
                }
                let v = substitute_variables(&field.value, env);
                let arg = match field.field_type {
                    FormFieldType::Text => format!("{k}={v}"),
                    FormFieldType::File => format!("{k}=@{}", v.trim()),
                };
                lines.push(format!("-F {}", shell_single_quote(&arg)));
            }
        }
    }

    lines.join(" \\\n  ")
}

/// Returns `true` if `text` looks like a pasted cURL command (e.g. `curl https://...`).
pub fn looks_like_curl_command(text: &str) -> bool {
    let trimmed = text.trim_start();
    if trimmed.len() < 5 {
        return false;
    }
    let prefix = &trimmed[..4];
    if !prefix.eq_ignore_ascii_case("curl") {
        return false;
    }
    let rest = &trimmed[4..];
    rest.starts_with(char::is_whitespace)
        || rest
            .strip_prefix(".exe")
            .or_else(|| rest.strip_prefix(".EXE"))
            .is_some_and(|after| after.starts_with(char::is_whitespace))
}

// --- Internal Parsing & Escaping Helpers ---

fn next_arg(tokens: &[String], idx: &mut usize, flag: &str) -> Result<String, String> {
    if *idx + 1 >= tokens.len() {
        return Err(format!("Missing value after `{flag}`."));
    }
    *idx += 1;
    Ok(tokens[*idx].clone())
}

fn parse_http_method(raw: &str) -> Result<HttpMethod, String> {
    match raw.trim().to_ascii_uppercase().as_str() {
        "GET" => Ok(HttpMethod::GET),
        "POST" => Ok(HttpMethod::POST),
        "PUT" => Ok(HttpMethod::PUT),
        "PATCH" => Ok(HttpMethod::PATCH),
        "DELETE" => Ok(HttpMethod::DELETE),
        other => Err(format!("Unsupported HTTP method `{other}`.")),
    }
}

fn parse_basic_auth(raw: &str) -> AuthConfig {
    match raw.split_once(':') {
        Some((u, p)) => AuthConfig::Basic {
            username: u.to_string(),
            password: p.to_string(),
        },
        None => AuthConfig::Basic {
            username: raw.to_string(),
            password: String::new(),
        },
    }
}

fn apply_header_line(raw: &str, headers: &mut Vec<KeyValue>, auth: &mut AuthConfig) {
    let Some((k, v)) = raw.split_once(':') else {
        return;
    };
    let key = k.trim();
    let val = v.trim();
    if key.is_empty() {
        return;
    }

    // Map `Authorization: Bearer <token>` into `AuthConfig::Bearer` when no auth is set yet.
    if key.eq_ignore_ascii_case("authorization")
        && matches!(auth, AuthConfig::None)
        && val.len() >= 7
        && val[..7].eq_ignore_ascii_case("bearer ")
    {
        *auth = AuthConfig::Bearer {
            token: val[7..].trim().to_string(),
        };
        return;
    }

    headers.push(KeyValue::new(key, val));
}

fn looks_like_url(s: &str) -> bool {
    s.starts_with("http://") || s.starts_with("https://") || s.starts_with("{{")
}

fn split_url_and_params(raw_url: &str) -> (String, Vec<KeyValue>) {
    let Some((base, query_and_frag)) = raw_url.split_once('?') else {
        return (raw_url.to_string(), Vec::new());
    };

    // Preserve fragment if any, stripping it from the query string.
    let query_part = query_and_frag
        .split_once('#')
        .map_or(query_and_frag, |(q, _)| q);

    let mut params = Vec::new();
    for pair in query_part.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (raw_k, raw_v) = pair.split_once('=').unwrap_or((pair, ""));
        let key = percent_decode_component(raw_k);
        let val = percent_decode_component(raw_v);
        if !key.is_empty() {
            params.push(KeyValue::new(key, val));
        }
    }

    (base.to_string(), params)
}

fn derive_request_name(method: HttpMethod, base_url: &str) -> String {
    let without_scheme = base_url
        .split_once("://")
        .map_or(base_url, |(_, rest)| rest);

    let label = match without_scheme.find('/') {
        Some(slash_idx) if slash_idx + 1 < without_scheme.len() => &without_scheme[slash_idx..],
        _ => without_scheme,
    };

    let clean = label.trim_end_matches('/');
    let display = if clean.is_empty() { base_url } else { clean };
    let full = format!("{} {display}", method.as_str());
    if full.chars().count() > 42 {
        let truncated: String = full.chars().take(39).collect();
        format!("{truncated}...")
    } else {
        full
    }
}

/// Shell-style tokenizer supporting:
/// - Unix (`\`) and Windows (`^`) line continuations
/// - Single quotes `'...'` (literal) and ANSI-C `$'...'`
/// - Double quotes `"..."` (with `\"`, `\\`, `\n`, `\t`, `\r`)
/// - Unquoted tokens with `\` and Windows CMD `^` escapes
/// - Adjacent token concatenation (e.g. `'it'\''s'` -> `it's`)
fn tokenize_shell(input: &str) -> Result<Vec<String>, String> {
    let chars: Vec<char> = input.chars().collect();
    let len = chars.len();
    let mut i = 0;

    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_token = false;

    while i < len {
        let c = chars[i];

        // Skip whitespace separating tokens
        if c.is_whitespace() {
            if in_token {
                tokens.push(std::mem::take(&mut current));
                in_token = false;
            }
            i += 1;
            continue;
        }

        // Line continuations outside quotes: `\` or `^` followed by optional spaces + newline
        if (c == '\\' || c == '^') && let Some(next_i) = skip_line_continuation(&chars, i) {
            i = next_i;
            continue;
        }

        // ANSI-C single-quoted string `$'...'`
        if c == '$' && i + 1 < len && chars[i + 1] == '\'' {
            in_token = true;
            i += 2;
            let mut closed = false;
            while i < len {
                let ch = chars[i];
                if ch == '\'' {
                    closed = true;
                    i += 1;
                    break;
                }
                if ch == '\\' && i + 1 < len {
                    i += 1;
                    match chars[i] {
                        'n' => current.push('\n'),
                        'r' => current.push('\r'),
                        't' => current.push('\t'),
                        '\\' => current.push('\\'),
                        '\'' => current.push('\''),
                        '"' => current.push('"'),
                        other => {
                            current.push('\\');
                            current.push(other);
                        }
                    }
                    i += 1;
                } else {
                    current.push(ch);
                    i += 1;
                }
            }
            if !closed {
                return Err("Unterminated $'...' single-quoted string in cURL command.".to_string());
            }
            continue;
        }

        // Standard single-quoted string `'...'` (completely literal until closing `'`)
        if c == '\'' {
            in_token = true;
            i += 1;
            let mut closed = false;
            while i < len {
                if chars[i] == '\'' {
                    closed = true;
                    i += 1;
                    break;
                }
                current.push(chars[i]);
                i += 1;
            }
            if !closed {
                return Err("Unterminated single-quoted string in cURL command.".to_string());
            }
            continue;
        }

        // Double-quoted string `"..."`
        if c == '"' {
            in_token = true;
            i += 1;
            let mut closed = false;
            while i < len {
                let ch = chars[i];
                if ch == '"' {
                    closed = true;
                    i += 1;
                    break;
                }
                // Handle Unix line continuation inside double quotes
                if ch == '\\' && let Some(next_i) = skip_line_continuation(&chars, i) {
                    i = next_i;
                    continue;
                }
                if ch == '\\' && i + 1 < len {
                    let next = chars[i + 1];
                    match next {
                        '"' => {
                            current.push('"');
                            i += 2;
                        }
                        '\\' => {
                            current.push('\\');
                            i += 2;
                        }
                        'n' => {
                            current.push('\n');
                            i += 2;
                        }
                        'r' => {
                            current.push('\r');
                            i += 2;
                        }
                        't' => {
                            current.push('\t');
                            i += 2;
                        }
                        _ => {
                            current.push('\\');
                            i += 1;
                        }
                    }
                } else if ch == '^' && i + 1 < len && matches!(chars[i + 1], '"' | '&' | '%' | '^')
                {
                    // Windows CMD Copy-as-cURL escape inside double quotes (e.g. ^" or ^&)
                    current.push(chars[i + 1]);
                    i += 2;
                } else {
                    current.push(ch);
                    i += 1;
                }
            }
            if !closed {
                return Err("Unterminated double-quoted string in cURL command.".to_string());
            }
            continue;
        }

        // Unquoted escape character (`\` or Windows CMD `^`)
        if (c == '\\' || c == '^') && i + 1 < len {
            in_token = true;
            current.push(chars[i + 1]);
            i += 2;
            continue;
        }

        // Normal unquoted character
        in_token = true;
        current.push(c);
        i += 1;
    }

    if in_token {
        tokens.push(current);
    }

    Ok(tokens)
}

fn skip_line_continuation(chars: &[char], pos: usize) -> Option<usize> {
    let mut j = pos + 1;
    while j < chars.len() && (chars[j] == ' ' || chars[j] == '\t') {
        j += 1;
    }
    if j < chars.len() && chars[j] == '\r' {
        j += 1;
    }
    if j < chars.len() && chars[j] == '\n' {
        Some(j + 1)
    } else {
        None
    }
}

fn shell_single_quote(s: &str) -> String {
    let escaped = s.replace('\'', "'\\''");
    format!("'{escaped}'")
}

fn percent_encode_component(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for byte in s.bytes() {
        let is_unreserved = byte.is_ascii_alphanumeric()
            || matches!(byte, b'-' | b'_' | b'.' | b'~' | b'{' | b'}');
        if is_unreserved {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn percent_decode_component(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                    out.push((hi << 4) | lo);
                    i += 3;
                } else {
                    out.push(b'%');
                    i += 1;
                }
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_simple_get_with_query_params() {
        let cmd = "curl 'https://api.example.com/v1/items?page=2&search=hello%20world&active=true'";
        let req = parse_curl(cmd).expect("should parse simple GET");

        assert_eq!(req.method, HttpMethod::GET);
        assert_eq!(req.url, "https://api.example.com/v1/items");
        assert_eq!(req.params.len(), 3);
        assert_eq!(req.params[0], KeyValue::new("page", "2"));
        assert_eq!(req.params[1], KeyValue::new("search", "hello world"));
        assert_eq!(req.params[2], KeyValue::new("active", "true"));
        assert!(req.body.is_empty());
        assert_eq!(req.auth, AuthConfig::None);
    }

    #[test]
    fn parses_chrome_devtools_multiline_post_json() {
        let cmd = r#"curl 'https://api.example.com/v1/posts' \
  -H 'Accept: application/json' \
  -H 'Authorization: Bearer my-secret-jwt' \
  -H 'Content-Type: application/json' \
  --data-raw '{"title":"Hello","count":3}' \
  --compressed"#;

        let req = parse_curl(cmd).expect("should parse multiline Chrome DevTools POST");

        assert_eq!(req.method, HttpMethod::POST);
        assert_eq!(req.url, "https://api.example.com/v1/posts");
        assert_eq!(
            req.auth,
            AuthConfig::Bearer {
                token: "my-secret-jwt".to_string()
            }
        );
        assert!(
            req.headers
                .iter()
                .any(|h| h.key == "Accept" && h.value == "application/json")
        );
        assert!(
            req.headers
                .iter()
                .any(|h| h.key == "Content-Type" && h.value == "application/json")
        );
        // Body should be pretty-printed JSON
        assert!(req.body.contains("\n  \"title\": \"Hello\""));
        assert!(req.body.contains("\"count\": 3"));
    }

    #[test]
    fn parses_windows_cmd_multiline_continuation() {
        let cmd = "curl ^\r\n  -X PATCH ^\r\n  \"https://api.example.com/users/1\" ^\r\n  -H \"X-Api-Key: abc\" ^\r\n  -d \"{\\\"active\\\":true}\"";
        let req = parse_curl(cmd).expect("should parse Windows CMD continuation");

        assert_eq!(req.method, HttpMethod::PATCH);
        assert_eq!(req.url, "https://api.example.com/users/1");
        assert!(
            req.headers
                .iter()
                .any(|h| h.key == "X-Api-Key" && h.value == "abc")
        );
        assert!(req.body.contains("\"active\": true"));
    }

    #[test]
    fn parses_basic_auth_and_roundtrips_to_curl() {
        let mut original = ApiRequest::new("Basic Test");
        original.method = HttpMethod::PUT;
        original.url = "{{BASE}}/accounts/42".to_string();
        original.params = vec![KeyValue::new("notify", "yes")];
        original.headers = vec![KeyValue::new("X-Custom", "it's working")];
        original.auth = AuthConfig::Basic {
            username: "admin".to_string(),
            password: "p@ss:word".to_string(),
        };
        original.body = "{\n  \"role\": \"owner\"\n}".to_string();

        let env = Environment {
            id: "dev".into(),
            name: "Dev".into(),
            variables: vec![KeyValue::new("BASE", "https://api.test.local")],
        };

        let generated = to_curl(&original, Some(&env));
        assert!(generated.contains("curl -X PUT 'https://api.test.local/accounts/42?notify=yes'"));
        assert!(generated.contains("-u 'admin:p@ss:word'"));

        let reparsed = parse_curl(&generated).expect("round-trip parse should succeed");
        assert_eq!(reparsed.method, HttpMethod::PUT);
        assert_eq!(reparsed.url, "https://api.test.local/accounts/42");
        assert_eq!(reparsed.params, vec![KeyValue::new("notify", "yes")]);
        assert_eq!(
            reparsed.headers,
            vec![KeyValue::new("X-Custom", "it's working")]
        );
        assert_eq!(
            reparsed.auth,
            AuthConfig::Basic {
                username: "admin".to_string(),
                password: "p@ss:word".to_string(),
            }
        );
        assert_eq!(reparsed.body, original.body);
    }
}
