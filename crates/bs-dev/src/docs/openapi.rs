//! Compact pure-Rust OpenAPI 3.x / Swagger 2.x (JSON & common YAML subset) -> Markdown converter.

use serde_json::{Map, Value};

const HTTP_METHODS: &[&str] = &[
    "get", "post", "put", "patch", "delete", "head", "options", "trace",
];

/// Returns `true` when content, path, or content type indicates an OpenAPI / Swagger document.
#[must_use]
pub fn is_openapi_spec(content: &str, url_or_path: &str, content_type: &str) -> bool {
    let path = url_or_path
        .split(['?', '#'])
        .next()
        .unwrap_or(url_or_path)
        .to_ascii_lowercase();
    let ct = content_type.to_ascii_lowercase();
    let has_spec_ext = path.ends_with(".json") || path.ends_with(".yaml") || path.ends_with(".yml");
    let is_json_or_yaml =
        has_spec_ext || ct.contains("json") || ct.contains("yaml") || ct.contains("openapi");

    if !is_json_or_yaml {
        return false;
    }

    let mut head_end = content.len().min(2_048);
    while head_end > 0 && !content.is_char_boundary(head_end) {
        head_end -= 1;
    }
    let head = &content[..head_end];
    head.contains("\"openapi\"")
        || head.contains("\"swagger\"")
        || head.contains("openapi:")
        || head.contains("swagger:")
}

/// Converts an OpenAPI 3.x or Swagger 2.x JSON or YAML specification into compact Markdown.
#[must_use]
pub fn openapi_to_markdown(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let root = if trimmed.starts_with('{') {
        serde_json::from_str::<Value>(trimmed).ok()?
    } else {
        parse_simple_yaml_openapi(trimmed)?
    };
    render_openapi_value(&root)
}

fn render_openapi_value(root: &Value) -> Option<String> {
    let obj = root.as_object()?;
    let spec_version = obj
        .get("openapi")
        .or_else(|| obj.get("swagger"))
        .and_then(Value::as_str)?;

    let mut out = String::new();
    let title = root
        .pointer("/info/title")
        .and_then(Value::as_str)
        .unwrap_or("API Reference");
    let api_ver = root
        .pointer("/info/version")
        .and_then(Value::as_str)
        .unwrap_or("");
    if api_ver.is_empty() {
        out.push_str(&format!("# {title}\n\n"));
    } else {
        out.push_str(&format!("# {title} (v{api_ver})\n\n"));
    }
    out.push_str(&format!("Spec: OpenAPI/Swagger `{spec_version}`\n"));

    if let Some(desc) = root.pointer("/info/description").and_then(Value::as_str)
        && !desc.trim().is_empty()
    {
        out.push_str(&format!("\n{}\n", desc.trim()));
    }

    // Servers (OpenAPI 3) or host/basePath (Swagger 2).
    if let Some(servers) = obj.get("servers").and_then(Value::as_array) {
        let urls: Vec<&str> = servers
            .iter()
            .filter_map(|s| s.get("url").and_then(Value::as_str))
            .collect();
        if !urls.is_empty() {
            out.push_str(&format!("Servers: {}\n", urls.join(", ")));
        }
    } else if let Some(host) = obj.get("host").and_then(Value::as_str) {
        let base = obj.get("basePath").and_then(Value::as_str).unwrap_or("");
        out.push_str(&format!("Server: `{host}{base}`\n"));
    }

    if let Some(paths) = obj.get("paths").and_then(Value::as_object) {
        for (path, item) in paths {
            let Some(item_obj) = item.as_object() else {
                continue;
            };
            for (method, op) in item_obj {
                let method_lc = method.to_ascii_lowercase();
                if !HTTP_METHODS.contains(&method_lc.as_str()) {
                    continue;
                }
                let Some(op_obj) = op.as_object() else {
                    continue;
                };
                let summary = op_obj
                    .get("summary")
                    .or_else(|| op_obj.get("operationId"))
                    .and_then(Value::as_str)
                    .unwrap_or("");
                if summary.is_empty() {
                    out.push_str(&format!("\n## {} {path}\n", method_lc.to_ascii_uppercase()));
                } else {
                    out.push_str(&format!(
                        "\n## {} {path} — {summary}\n",
                        method_lc.to_ascii_uppercase()
                    ));
                }
                if let Some(desc) = op_obj.get("description").and_then(Value::as_str)
                    && !desc.trim().is_empty()
                {
                    out.push_str(&format!("{}\n", desc.trim()));
                }
                if let Some(tags) = op_obj.get("tags").and_then(Value::as_array) {
                    let names: Vec<&str> = tags.iter().filter_map(Value::as_str).collect();
                    if !names.is_empty() {
                        out.push_str(&format!("Tags: {}\n", names.join(", ")));
                    }
                }
                if let Some(params) = op_obj.get("parameters").and_then(Value::as_array)
                    && !params.is_empty()
                {
                    out.push_str("\nParameters:\n");
                    for p in params {
                        if let Some(name) = p.get("name").and_then(Value::as_str) {
                            let loc = p.get("in").and_then(Value::as_str).unwrap_or("query");
                            let req = if p.get("required").and_then(Value::as_bool) == Some(true) {
                                "required"
                            } else {
                                "optional"
                            };
                            let desc = p.get("description").and_then(Value::as_str).unwrap_or("");
                            if desc.is_empty() {
                                out.push_str(&format!("- `{name}` ({loc}, {req})\n"));
                            } else {
                                out.push_str(&format!("- `{name}` ({loc}, {req}): {desc}\n"));
                            }
                        }
                    }
                }
                if let Some(responses) = op_obj.get("responses").and_then(Value::as_object)
                    && !responses.is_empty()
                {
                    let mut codes: Vec<String> = responses
                        .iter()
                        .map(|(code, val)| {
                            let d = val.get("description").and_then(Value::as_str).unwrap_or("");
                            if d.is_empty() {
                                code.clone()
                            } else {
                                format!("{code} ({d})")
                            }
                        })
                        .collect();
                    codes.sort();
                    out.push_str(&format!("\nResponses: {}\n", codes.join(", ")));
                }
            }
        }
    }

    // Compact components/schemas or definitions summary.
    let schemas = root
        .pointer("/components/schemas")
        .or_else(|| obj.get("definitions"))
        .and_then(Value::as_object);
    if let Some(schemas) = schemas
        && !schemas.is_empty()
    {
        out.push_str("\n## Schemas\n");
        for (name, schema) in schemas.iter().take(40) {
            let props = schema
                .get("properties")
                .and_then(Value::as_object)
                .map(|m| m.keys().take(12).cloned().collect::<Vec<_>>().join(", "));
            if let Some(p) = props
                && !p.is_empty()
            {
                out.push_str(&format!("- `{name}`: {p}\n"));
            } else {
                out.push_str(&format!("- `{name}`\n"));
            }
        }
    }

    Some(out.trim().to_string())
}

/// Lightweight indentation-based YAML subset parser for OpenAPI/Swagger specs
/// (zero external YAML crate dependency).
fn parse_simple_yaml_openapi(raw: &str) -> Option<Value> {
    let mut tokens: Vec<(usize, &str)> = Vec::new();
    for line in raw.lines() {
        let without_cr = line.trim_end_matches('\r');
        let trimmed = without_cr.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed == "---" || trimmed == "..." {
            continue;
        }
        let indent = without_cr.chars().take_while(|c| *c == ' ').count();
        tokens.push((indent, trimmed));
    }
    let (val, _) = parse_yaml_node(&tokens, 0, 0)?;
    Some(val)
}

fn parse_yaml_node(
    tokens: &[(usize, &str)],
    start: usize,
    min_indent: usize,
) -> Option<(Value, usize)> {
    let &(indent, first) = tokens.get(start)?;
    if indent < min_indent {
        return None;
    }
    if first.starts_with("- ") || first == "-" {
        parse_yaml_seq(tokens, start, indent)
    } else {
        parse_yaml_map(tokens, start, indent)
    }
}

fn parse_yaml_seq(
    tokens: &[(usize, &str)],
    mut i: usize,
    base_indent: usize,
) -> Option<(Value, usize)> {
    let mut arr = Vec::new();
    while i < tokens.len() {
        let (indent, line) = tokens[i];
        if indent < base_indent || (!line.starts_with("- ") && line != "-") {
            break;
        }
        let rest = line.strip_prefix("- ").unwrap_or("").trim();
        if rest.is_empty() {
            if let Some((child, next_i)) = parse_yaml_node(tokens, i + 1, indent + 1) {
                arr.push(child);
                i = next_i;
            } else {
                i += 1;
            }
        } else if let Some((k, v)) = split_yaml_kv(rest) {
            let mut map = Map::new();
            if v.is_empty() {
                if let Some((child, next_i)) = parse_yaml_node(tokens, i + 1, indent + 1) {
                    map.insert(k.to_string(), child);
                    i = next_i;
                } else {
                    map.insert(k.to_string(), Value::Null);
                    i += 1;
                }
            } else {
                map.insert(k.to_string(), parse_yaml_scalar(v));
                i += 1;
            }
            // Merge sibling keys indented beneath the `- key: val` line.
            while i < tokens.len() && tokens[i].0 > indent && !tokens[i].1.starts_with("- ") {
                if let Some((sk, sv)) = split_yaml_kv(tokens[i].1) {
                    if sv.is_empty() {
                        if let Some((child, next_i)) =
                            parse_yaml_node(tokens, i + 1, tokens[i].0 + 1)
                        {
                            map.insert(sk.to_string(), child);
                            i = next_i;
                        } else {
                            map.insert(sk.to_string(), Value::Null);
                            i += 1;
                        }
                    } else {
                        map.insert(sk.to_string(), parse_yaml_scalar(sv));
                        i += 1;
                    }
                } else {
                    i += 1;
                }
            }
            arr.push(Value::Object(map));
        } else {
            arr.push(parse_yaml_scalar(rest));
            i += 1;
        }
    }
    Some((Value::Array(arr), i))
}

fn parse_yaml_map(
    tokens: &[(usize, &str)],
    mut i: usize,
    base_indent: usize,
) -> Option<(Value, usize)> {
    let mut map = Map::new();
    while i < tokens.len() {
        let (indent, line) = tokens[i];
        if indent < base_indent || line.starts_with("- ") {
            break;
        }
        let Some((key, val)) = split_yaml_kv(line) else {
            i += 1;
            continue;
        };
        if val.is_empty() {
            if let Some((child, next_i)) = parse_yaml_node(tokens, i + 1, indent + 1) {
                map.insert(key.to_string(), child);
                i = next_i;
            } else {
                map.insert(key.to_string(), Value::Null);
                i += 1;
            }
        } else if val == "|" || val == ">" {
            let mut lines = Vec::new();
            let mut j = i + 1;
            while j < tokens.len() && tokens[j].0 > indent {
                lines.push(tokens[j].1);
                j += 1;
            }
            map.insert(key.to_string(), Value::String(lines.join(" ")));
            i = j;
        } else {
            map.insert(key.to_string(), parse_yaml_scalar(val));
            i += 1;
        }
    }
    Some((Value::Object(map), i))
}

fn split_yaml_kv(line: &str) -> Option<(&str, &str)> {
    let idx = line.find(':')?;
    let after = line.as_bytes().get(idx + 1).copied();
    if after.is_some() && !matches!(after, Some(b' ' | b'\t')) {
        return None;
    }
    let key = line[..idx].trim().trim_matches(['"', '\'']);
    if key.is_empty() {
        return None;
    }
    let val = line[idx + 1..].trim();
    Some((key, val))
}

fn parse_yaml_scalar(raw: &str) -> Value {
    let s = raw.trim();
    if s.starts_with('[') && s.ends_with(']') {
        let items: Vec<Value> = s[1..s.len() - 1]
            .split(',')
            .map(str::trim)
            .filter(|x| !x.is_empty())
            .map(parse_yaml_scalar)
            .collect();
        return Value::Array(items);
    }
    let unquoted = if (s.starts_with('"') && s.ends_with('"') && s.len() >= 2)
        || (s.starts_with('\'') && s.ends_with('\'') && s.len() >= 2)
    {
        &s[1..s.len() - 1]
    } else {
        s
    };
    match unquoted {
        "true" => Value::Bool(true),
        "false" => Value::Bool(false),
        "null" | "~" => Value::Null,
        other => Value::String(other.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_openapi_json_to_compact_markdown() {
        let spec = r#"{
            "openapi": "3.1.0",
            "info": { "title": "Widget API", "version": "2.0.0", "description": "Manage widgets." },
            "servers": [{ "url": "https://api.example.dev/v2" }],
            "paths": {
                "/widgets": {
                    "get": {
                        "summary": "List widgets",
                        "parameters": [
                            { "name": "limit", "in": "query", "required": false, "description": "Max rows" }
                        ],
                        "responses": {
                            "200": { "description": "OK" }
                        }
                    }
                }
            },
            "components": {
                "schemas": {
                    "Widget": {
                        "type": "object",
                        "properties": { "id": {}, "name": {} }
                    }
                }
            }
        }"#;
        assert!(is_openapi_spec(spec, "openapi.json", "application/json"));
        let md = openapi_to_markdown(spec).unwrap();
        assert!(md.contains("# Widget API (v2.0.0)"));
        assert!(md.contains("## GET /widgets — List widgets"));
        assert!(md.contains("`limit` (query, optional): Max rows"));
        assert!(md.contains("Responses: 200 (OK)"));
        assert!(md.contains("- `Widget`: id, name"));
    }

    #[test]
    fn converts_openapi_yaml_to_compact_markdown() {
        let yaml = "\
openapi: 3.0.3
info:
  title: Pet API
  version: 1.2.0
paths:
  /pets:
    post:
      summary: Create pet
      parameters:
        - name: dry_run
          in: query
          required: false
      responses:
        '201':
          description: Created
";
        assert!(is_openapi_spec(yaml, "api.yaml", "application/yaml"));
        let md = openapi_to_markdown(yaml).unwrap();
        assert!(md.contains("# Pet API (v1.2.0)"));
        assert!(md.contains("## POST /pets — Create pet"));
        assert!(md.contains("`dry_run` (query, optional)"));
        assert!(md.contains("Responses: 201 (Created)"));
    }

    #[test]
    fn is_openapi_spec_handles_multibyte_utf8_near_boundary() {
        let mut s = " ".repeat(2_047);
        s.push('é'); // 2-byte UTF-8 char straddling byte index 2_048
        s.push_str("\nopenapi: 3.1.0");
        assert!(!is_openapi_spec(&s, "spec.yaml", "application/yaml"));

        let mut s2 = "openapi: 3.1.0\n".to_string();
        s2.push_str(&"a".repeat(2_032));
        s2.push('é');
        assert!(is_openapi_spec(&s2, "spec.yaml", "application/yaml"));
    }
}
