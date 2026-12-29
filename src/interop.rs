use serde_json::{Map, Value, json};

use crate::models::{
    ApiRequest, AuthConfig, BodyMode, Collection, FormField, FormFieldType, HttpMethod, KeyValue,
    generate_id,
};

pub const POSTMAN_V2_1_SCHEMA: &str =
    "https://schema.getpostman.com/json/collection/v2.1.0/collection.json";

/// Imports a Postman Collection v2.1 JSON document into a Pigeon `Collection`.
pub fn import_postman_v2_1(json_str: &str) -> Result<Collection, String> {
    let root: Value = serde_json::from_str(json_str.trim())
        .map_err(|e| format!("Invalid JSON in Postman collection: {e}"))?;

    let info = root
        .get("info")
        .and_then(Value::as_object)
        .ok_or_else(|| "Missing `info` object (not a valid Postman v2.1 collection).".to_string())?;

    let col_name = info
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Imported Collection")
        .to_string();

    let mut requests = Vec::new();
    if let Some(items) = root.get("item").and_then(Value::as_array) {
        collect_postman_items(items, None, &mut requests);
    }

    if requests.is_empty() {
        return Err("No requests found inside Postman collection `item` array.".to_string());
    }

    Ok(Collection {
        id: generate_id("col"),
        name: col_name,
        requests,
    })
}

/// Exports a Pigeon `Collection` to a pretty-printed Postman Collection v2.1 JSON string.
pub fn export_postman_v2_1(collection: &Collection) -> Result<String, String> {
    let items: Vec<Value> = collection
        .requests
        .iter()
        .map(export_postman_item)
        .collect();

    let doc = json!({
        "info": {
            "_postman_id": collection.id,
            "name": collection.name,
            "schema": POSTMAN_V2_1_SCHEMA,
        },
        "item": items,
    });

    serde_json::to_string_pretty(&doc)
        .map_err(|e| format!("Failed to serialize Postman v2.1 JSON: {e}"))
}

fn collect_postman_items(items: &[Value], folder_prefix: Option<&str>, out: &mut Vec<ApiRequest>) {
    for item in items {
        let Some(obj) = item.as_object() else {
            continue;
        };

        let item_name = obj
            .get("name")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Untitled Request");

        let full_name = match folder_prefix {
            Some(prefix) => format!("{prefix} / {item_name}"),
            None => item_name.to_string(),
        };

        // Nested folder (`item` array without `request`)
        if let Some(children) = obj.get("item").and_then(Value::as_array) {
            collect_postman_items(children, Some(&full_name), out);
            continue;
        }

        if let Some(req_val) = obj.get("request")
            && let Some(req) = parse_postman_request(&full_name, req_val)
        {
            out.push(req);
        }
    }
}

fn parse_postman_request(name: &str, req_val: &Value) -> Option<ApiRequest> {
    // Postman allows shorthand `"request": "https://example.com"`
    if let Some(url_str) = req_val.as_str() {
        let (base_url, params) = split_inline_query(url_str);
        return Some(ApiRequest {
            id: generate_id("req"),
            name: name.to_string(),
            method: HttpMethod::GET,
            url: base_url,
            params,
            headers: Vec::new(),
            body: String::new(),
            body_mode: BodyMode::RawJson,
            auth: AuthConfig::None,
        });
    }

    let obj = req_val.as_object()?;

    let method = obj
        .get("method")
        .and_then(Value::as_str)
        .map(parse_method)
        .unwrap_or(HttpMethod::GET);

    let (url, params) = parse_postman_url(obj.get("url"));

    let mut headers = Vec::new();
    if let Some(header_arr) = obj.get("header").and_then(Value::as_array) {
        for h in header_arr {
            if let Some(hobj) = h.as_object() {
                let key = hobj
                    .get("key")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let value = hobj
                    .get("value")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let disabled = hobj
                    .get("disabled")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                if !key.is_empty() {
                    headers.push(KeyValue {
                        enabled: !disabled,
                        key,
                        value,
                    });
                }
            }
        }
    }

    let auth = obj
        .get("auth")
        .map(parse_postman_auth)
        .unwrap_or(AuthConfig::None);

    let (body, body_mode) = obj
        .get("body")
        .map(parse_postman_body)
        .unwrap_or_else(|| (String::new(), BodyMode::RawJson));

    Some(ApiRequest {
        id: generate_id("req"),
        name: name.to_string(),
        method,
        url,
        params,
        headers,
        body,
        body_mode,
        auth,
    })
}

fn parse_method(s: &str) -> HttpMethod {
    match s.trim().to_ascii_uppercase().as_str() {
        "POST" => HttpMethod::POST,
        "PUT" => HttpMethod::PUT,
        "PATCH" => HttpMethod::PATCH,
        "DELETE" => HttpMethod::DELETE,
        _ => HttpMethod::GET,
    }
}

fn parse_postman_url(url_val: Option<&Value>) -> (String, Vec<KeyValue>) {
    let Some(val) = url_val else {
        return (String::new(), Vec::new());
    };

    if let Some(raw) = val.as_str() {
        return split_inline_query(raw);
    }

    let Some(obj) = val.as_object() else {
        return (String::new(), Vec::new());
    };

    let raw = obj.get("raw").and_then(Value::as_str).unwrap_or("");
    let mut params = Vec::new();

    if let Some(q_arr) = obj.get("query").and_then(Value::as_array) {
        for q in q_arr {
            if let Some(qobj) = q.as_object() {
                let key = qobj
                    .get("key")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let value = qobj
                    .get("value")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let disabled = qobj
                    .get("disabled")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                if !key.is_empty() {
                    params.push(KeyValue {
                        enabled: !disabled,
                        key,
                        value,
                    });
                }
            }
        }
        // Strip inline query portion from `raw` so params aren't duplicated on send.
        let base = raw.split_once('?').map_or(raw, |(b, _)| b).to_string();
        return (base, params);
    }

    split_inline_query(raw)
}

fn split_inline_query(raw: &str) -> (String, Vec<KeyValue>) {
    let Some((base, query_and_frag)) = raw.split_once('?') else {
        return (raw.to_string(), Vec::new());
    };
    let query = query_and_frag
        .split_once('#')
        .map_or(query_and_frag, |(q, _)| q);
    let mut params = Vec::new();
    for pair in query.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        if !k.is_empty() {
            params.push(KeyValue::new(k, v));
        }
    }
    (base.to_string(), params)
}

fn parse_postman_auth(auth_val: &Value) -> AuthConfig {
    let Some(obj) = auth_val.as_object() else {
        return AuthConfig::None;
    };
    let auth_type = obj.get("type").and_then(Value::as_str).unwrap_or("noauth");

    let lookup_kv = |arr_name: &str, key_name: &str| -> String {
        obj.get(arr_name)
            .and_then(Value::as_array)
            .and_then(|arr| {
                arr.iter().find_map(|entry| {
                    let e = entry.as_object()?;
                    if e.get("key")?.as_str()? == key_name {
                        Some(e.get("value").and_then(Value::as_str).unwrap_or("").to_string())
                    } else {
                        None
                    }
                })
            })
            .unwrap_or_default()
    };

    match auth_type {
        "bearer" => AuthConfig::Bearer {
            token: lookup_kv("bearer", "token"),
        },
        "basic" => AuthConfig::Basic {
            username: lookup_kv("basic", "username"),
            password: lookup_kv("basic", "password"),
        },
        "apikey" => {
            let key = lookup_kv("apikey", "key");
            let value = lookup_kv("apikey", "value");
            let loc = lookup_kv("apikey", "in");
            AuthConfig::ApiKey {
                key,
                value,
                add_to_header: !loc.eq_ignore_ascii_case("query"),
            }
        }
        _ => AuthConfig::None,
    }
}

fn parse_postman_body(body_val: &Value) -> (String, BodyMode) {
    let Some(obj) = body_val.as_object() else {
        return (String::new(), BodyMode::RawJson);
    };

    let mode = obj.get("mode").and_then(Value::as_str).unwrap_or("raw");
    match mode {
        "formdata" => {
            let mut fields = Vec::new();
            if let Some(arr) = obj.get("formdata").and_then(Value::as_array) {
                for item in arr {
                    let Some(fobj) = item.as_object() else {
                        continue;
                    };
                    let key = fobj
                        .get("key")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    let disabled = fobj
                        .get("disabled")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    let ftype = fobj.get("type").and_then(Value::as_str).unwrap_or("text");
                    let (field_type, value) = if ftype.eq_ignore_ascii_case("file") {
                        let src = fobj
                            .get("src")
                            .and_then(|v| {
                                v.as_str().map(str::to_string).or_else(|| {
                                    v.as_array()
                                        .and_then(|a| a.first())
                                        .and_then(Value::as_str)
                                        .map(str::to_string)
                                })
                            })
                            .unwrap_or_default();
                        (FormFieldType::File, src)
                    } else {
                        let val = fobj
                            .get("value")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string();
                        (FormFieldType::Text, val)
                    };
                    if !key.is_empty() || !value.is_empty() {
                        fields.push(FormField {
                            enabled: !disabled,
                            key,
                            field_type,
                            value,
                        });
                    }
                }
            }
            (String::new(), BodyMode::MultipartFormData { fields })
        }
        _ => {
            let raw = obj
                .get("raw")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            (raw, BodyMode::RawJson)
        }
    }
}

fn export_postman_item(req: &ApiRequest) -> Value {
    let query_items: Vec<Value> = req
        .params
        .iter()
        .map(|kv| {
            json!({
                "key": kv.key,
                "value": kv.value,
                "disabled": !kv.enabled,
            })
        })
        .collect();

    let raw_url = if req.params.iter().any(|p| p.enabled && !p.key.is_empty()) {
        let qs: Vec<String> = req
            .params
            .iter()
            .filter(|p| p.enabled && !p.key.is_empty())
            .map(|p| format!("{}={}", p.key, p.value))
            .collect();
        let sep = if req.url.contains('?') { '&' } else { '?' };
        format!("{}{sep}{}", req.url, qs.join("&"))
    } else {
        req.url.clone()
    };

    let mut url_obj = Map::new();
    url_obj.insert("raw".into(), Value::String(raw_url));
    if !query_items.is_empty() {
        url_obj.insert("query".into(), Value::Array(query_items));
    }

    let headers: Vec<Value> = req
        .headers
        .iter()
        .map(|kv| {
            json!({
                "key": kv.key,
                "value": kv.value,
                "disabled": !kv.enabled,
            })
        })
        .collect();

    let mut req_obj = Map::new();
    req_obj.insert("method".into(), Value::String(req.method.as_str().into()));
    req_obj.insert("header".into(), Value::Array(headers));
    req_obj.insert("url".into(), Value::Object(url_obj));

    if let Some(auth_val) = export_postman_auth(&req.auth) {
        req_obj.insert("auth".into(), auth_val);
    }

    if let Some(body_val) = export_postman_body(req) {
        req_obj.insert("body".into(), body_val);
    }

    json!({
        "name": req.name,
        "request": Value::Object(req_obj),
        "response": [],
    })
}

fn export_postman_auth(auth: &AuthConfig) -> Option<Value> {
    match auth {
        AuthConfig::None => None,
        AuthConfig::Bearer { token } => Some(json!({
            "type": "bearer",
            "bearer": [{ "key": "token", "value": token, "type": "string" }],
        })),
        AuthConfig::Basic { username, password } => Some(json!({
            "type": "basic",
            "basic": [
                { "key": "username", "value": username, "type": "string" },
                { "key": "password", "value": password, "type": "string" },
            ],
        })),
        AuthConfig::ApiKey {
            key,
            value,
            add_to_header,
        } => Some(json!({
            "type": "apikey",
            "apikey": [
                { "key": "key", "value": key, "type": "string" },
                { "key": "value", "value": value, "type": "string" },
                { "key": "in", "value": if *add_to_header { "header" } else { "query" }, "type": "string" },
            ],
        })),
    }
}

fn export_postman_body(req: &ApiRequest) -> Option<Value> {
    match &req.body_mode {
        BodyMode::RawJson => {
            if req.body.is_empty() {
                None
            } else {
                Some(json!({
                    "mode": "raw",
                    "raw": req.body,
                    "options": { "raw": { "language": "json" } },
                }))
            }
        }
        BodyMode::MultipartFormData { fields } => {
            let arr: Vec<Value> = fields
                .iter()
                .map(|f| match f.field_type {
                    FormFieldType::Text => json!({
                        "key": f.key,
                        "value": f.value,
                        "type": "text",
                        "disabled": !f.enabled,
                    }),
                    FormFieldType::File => json!({
                        "key": f.key,
                        "src": f.value,
                        "type": "file",
                        "disabled": !f.enabled,
                    }),
                })
                .collect();
            Some(json!({
                "mode": "formdata",
                "formdata": arr,
            }))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn postman_v2_1_roundtrip_preserves_requests_auth_and_multipart() {
        let mut col = Collection::new("Pigeon API");

        let mut req1 = ApiRequest::new("Get Items");
        req1.method = HttpMethod::GET;
        req1.url = "https://api.example.com/items".into();
        req1.params = vec![
            KeyValue::new("limit", "20"),
            KeyValue {
                enabled: false,
                key: "debug".into(),
                value: "1".into(),
            },
        ];
        req1.headers = vec![KeyValue::new("Accept", "application/json")];
        req1.auth = AuthConfig::Bearer {
            token: "{{API_TOKEN}}".into(),
        };

        let mut req2 = ApiRequest::new("Upload Avatar");
        req2.method = HttpMethod::POST;
        req2.url = "https://api.example.com/upload".into();
        req2.headers.clear();
        req2.auth = AuthConfig::ApiKey {
            key: "X-API-Key".into(),
            value: "secret-key".into(),
            add_to_header: true,
        };
        req2.body_mode = BodyMode::MultipartFormData {
            fields: vec![
                FormField::text("caption", "hello"),
                FormField::file("avatar", "/tmp/pic.png"),
            ],
        };

        col.requests = vec![req1.clone(), req2.clone()];

        let exported = export_postman_v2_1(&col).expect("export should succeed");
        assert!(exported.contains(POSTMAN_V2_1_SCHEMA));

        let imported = import_postman_v2_1(&exported).expect("import should succeed");
        assert_eq!(imported.name, "Pigeon API");
        assert_eq!(imported.requests.len(), 2);

        assert_eq!(imported.requests[0].name, req1.name);
        assert_eq!(imported.requests[0].method, req1.method);
        assert_eq!(imported.requests[0].url, req1.url);
        assert_eq!(imported.requests[0].params, req1.params);
        assert_eq!(imported.requests[0].headers, req1.headers);
        assert_eq!(imported.requests[0].auth, req1.auth);

        assert_eq!(imported.requests[1].name, req2.name);
        assert_eq!(imported.requests[1].method, req2.method);
        assert_eq!(imported.requests[1].auth, req2.auth);
        assert_eq!(imported.requests[1].body_mode, req2.body_mode);
    }

    #[test]
    fn imports_nested_postman_folders_and_basic_auth() {
        let raw = r#"{
            "info": { "name": "Nested Demo", "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json" },
            "item": [
                {
                    "name": "Users",
                    "item": [
                        {
                            "name": "Create User",
                            "request": {
                                "method": "POST",
                                "url": "https://api.test/users?dry=true",
                                "auth": {
                                    "type": "basic",
                                    "basic": [
                                        { "key": "username", "value": "alice" },
                                        { "key": "password", "value": "pw123" }
                                    ]
                                },
                                "body": { "mode": "raw", "raw": "{\"name\":\"Alice\"}" }
                            }
                        }
                    ]
                }
            ]
        }"#;

        let col = import_postman_v2_1(raw).expect("nested import should succeed");
        assert_eq!(col.name, "Nested Demo");
        assert_eq!(col.requests.len(), 1);
        assert_eq!(col.requests[0].name, "Users / Create User");
        assert_eq!(col.requests[0].url, "https://api.test/users");
        assert_eq!(col.requests[0].params, vec![KeyValue::new("dry", "true")]);
        assert_eq!(
            col.requests[0].auth,
            AuthConfig::Basic {
                username: "alice".into(),
                password: "pw123".into(),
            }
        );
        assert_eq!(col.requests[0].body, "{\"name\":\"Alice\"}");
    }
}
