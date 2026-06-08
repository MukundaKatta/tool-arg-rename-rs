/*!
tool-arg-rename: convert LLM tool arg key names between naming conventions.

LLMs sometimes emit `{"userId": 123}` when your schema expects `user_id`.
This crate converts dict keys between `snake_case`, `camelCase`,
`PascalCase`, and `kebab-case`, with optional explicit mapping and
recursive support.

```rust
use tool_arg_rename::{rename, to_snake, to_camel, RenameOptions};
use serde_json::json;

assert_eq!(to_snake("userId"), "user_id");
assert_eq!(to_camel("user_id"), "userId");

let opts = RenameOptions::style("snake_case");
let out = rename(&json!({"userId": 1, "fullName": "x"}), &opts);
assert_eq!(out, json!({"user_id": 1, "full_name": "x"}));
```
*/

use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};

// ---- case converters -------------------------------------------------------

/// Split a string into lowercase word tokens regardless of naming convention.
///
/// Boundaries are detected at `_`, `-`, and ASCII whitespace separators, and
/// at lower/digit-to-upper transitions within a part (e.g. `userId` and
/// `v2Api`). A run of consecutive uppercase letters is treated as a single
/// token, so an embedded acronym such as `HTTPServer` becomes one word
/// (`httpserver`) rather than `http` + `server`.
fn split_words(s: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    // Split on separator chars first, then handle camelCase/PascalCase within each part
    for part in s.split(|c: char| c == '_' || c == '-' || c.is_ascii_whitespace()) {
        if part.is_empty() {
            continue;
        }
        let chars: Vec<char> = part.chars().collect();
        let mut current = String::new();
        for (i, &ch) in chars.iter().enumerate() {
            if ch.is_ascii_uppercase() && i > 0 {
                let prev = chars[i - 1];
                if (prev.is_ascii_lowercase() || prev.is_ascii_digit()) && !current.is_empty() {
                    out.push(current.to_ascii_lowercase());
                    current = String::new();
                }
            }
            current.push(ch);
        }
        if !current.is_empty() {
            out.push(current.to_ascii_lowercase());
        }
    }
    out
}

/// Convert to `snake_case`.
///
/// ```
/// assert_eq!(tool_arg_rename::to_snake("userId"), "user_id");
/// ```
pub fn to_snake(s: &str) -> String {
    split_words(s).join("_")
}

/// Convert to `kebab-case`.
///
/// ```
/// assert_eq!(tool_arg_rename::to_kebab("userId"), "user-id");
/// ```
pub fn to_kebab(s: &str) -> String {
    split_words(s).join("-")
}

/// Convert to `camelCase`.
///
/// ```
/// assert_eq!(tool_arg_rename::to_camel("user_id"), "userId");
/// ```
pub fn to_camel(s: &str) -> String {
    let parts = split_words(s);
    if parts.is_empty() {
        return String::new();
    }
    let mut out = parts[0].clone();
    for p in &parts[1..] {
        let mut chars = p.chars();
        if let Some(first) = chars.next() {
            out.push(first.to_ascii_uppercase());
            out.extend(chars);
        }
    }
    out
}

/// Convert to `PascalCase`.
///
/// ```
/// assert_eq!(tool_arg_rename::to_pascal("user_id"), "UserId");
/// ```
pub fn to_pascal(s: &str) -> String {
    split_words(s)
        .iter()
        .map(|p| {
            let mut chars = p.chars();
            match chars.next() {
                None => String::new(),
                Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
            }
        })
        .collect()
}

// ---- RenameOptions --------------------------------------------------------

/// Options for the `rename` function.
#[derive(Debug, Default, Clone)]
pub struct RenameOptions {
    /// Target naming style: `"snake_case"`, `"camelCase"`, `"PascalCase"`, `"kebab-case"`.
    pub style: Option<String>,
    /// Explicit key mapping applied after `style`.
    pub mapping: HashMap<String, String>,
    /// Recurse into nested dicts and list elements.
    pub recursive: bool,
    /// Keys to leave unchanged.
    pub skip: HashSet<String>,
}

impl RenameOptions {
    pub fn style(s: &str) -> Self {
        Self {
            style: Some(s.to_owned()),
            ..Default::default()
        }
    }

    pub fn with_mapping(mut self, m: HashMap<String, String>) -> Self {
        self.mapping = m;
        self
    }

    pub fn recursive(mut self) -> Self {
        self.recursive = true;
        self
    }

    pub fn skip(mut self, keys: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.skip = keys.into_iter().map(|k| k.into()).collect();
        self
    }
}

// ---- rename ---------------------------------------------------------------

/// Rewrite object keys via style, explicit mapping, or both.
///
/// Renaming precedence for each key is: [`RenameOptions::skip`] (left
/// unchanged) → [`RenameOptions::mapping`] (explicit rename) →
/// [`RenameOptions::style`] (case conversion). When none apply the key is
/// kept as-is. Non-object values are returned unchanged.
///
/// This function never fails: an unrecognized [`RenameOptions::style`] is
/// treated as a no-op. Use [`rename_checked`] if you want an error returned
/// for an invalid style instead.
///
/// ```
/// use tool_arg_rename::{rename, RenameOptions};
/// use serde_json::json;
///
/// let opts = RenameOptions::style("snake_case");
/// let out = rename(&json!({"userId": 1}), &opts);
/// assert_eq!(out, json!({"user_id": 1}));
/// ```
pub fn rename(value: &Value, opts: &RenameOptions) -> Value {
    walk(value, opts)
}

/// Same as [`rename`] but validates [`RenameOptions::style`] first.
///
/// Returns `Err` with a descriptive message if `style` is set to a value
/// other than `"snake_case"`, `"camelCase"`, `"PascalCase"`, or
/// `"kebab-case"`. A `None` style is always accepted.
///
/// ```
/// use tool_arg_rename::{rename_checked, RenameOptions};
/// use serde_json::json;
///
/// let opts = RenameOptions::style("does-not-exist");
/// assert!(rename_checked(&json!({"a": 1}), &opts).is_err());
/// ```
pub fn rename_checked(value: &Value, opts: &RenameOptions) -> Result<Value, String> {
    if let Some(style) = &opts.style {
        let valid = ["snake_case", "camelCase", "PascalCase", "kebab-case"];
        if !valid.contains(&style.as_str()) {
            return Err(format!(
                "unknown style {:?}; expected one of {:?}",
                style, valid
            ));
        }
    }
    Ok(walk(value, opts))
}

fn convert_key(key: &str, style: &str) -> String {
    match style {
        "snake_case" => to_snake(key),
        "camelCase" => to_camel(key),
        "PascalCase" => to_pascal(key),
        "kebab-case" => to_kebab(key),
        _ => key.to_owned(),
    }
}

fn walk(value: &Value, opts: &RenameOptions) -> Value {
    match value {
        Value::Object(map) => {
            let mut out = Map::new();
            for (k, v) in map {
                let new_key = if opts.skip.contains(k) {
                    k.clone()
                } else if let Some(mapped) = opts.mapping.get(k) {
                    mapped.clone()
                } else if let Some(style) = &opts.style {
                    convert_key(k, style)
                } else {
                    k.clone()
                };
                let new_val = if opts.recursive {
                    walk(v, opts)
                } else {
                    v.clone()
                };
                out.insert(new_key, new_val);
            }
            Value::Object(out)
        }
        Value::Array(arr) if opts.recursive => {
            Value::Array(arr.iter().map(|v| walk(v, opts)).collect())
        }
        other => other.clone(),
    }
}

// ---- tests ----------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    // ---- split_words ---------------------------------------------------
    #[test]
    fn split_snake() {
        assert_eq!(split_words("user_id"), vec!["user", "id"]);
    }
    #[test]
    fn split_camel() {
        assert_eq!(split_words("userId"), vec!["user", "id"]);
    }
    #[test]
    fn split_pascal() {
        assert_eq!(split_words("UserId"), vec!["user", "id"]);
    }
    #[test]
    fn split_kebab() {
        assert_eq!(split_words("user-id"), vec!["user", "id"]);
    }
    #[test]
    fn split_empty() {
        assert_eq!(split_words(""), Vec::<String>::new());
    }

    // ---- to_snake ---------------------------------------------------
    #[test]
    fn to_snake_camel() {
        assert_eq!(to_snake("userId"), "user_id");
    }
    #[test]
    fn to_snake_pascal() {
        assert_eq!(to_snake("UserName"), "user_name");
    }
    #[test]
    fn to_snake_kebab() {
        assert_eq!(to_snake("user-id"), "user_id");
    }
    #[test]
    fn to_snake_already_snake() {
        assert_eq!(to_snake("user_id"), "user_id");
    }

    // ---- to_camel ---------------------------------------------------
    #[test]
    fn to_camel_snake() {
        assert_eq!(to_camel("user_id"), "userId");
    }
    #[test]
    fn to_camel_pascal() {
        assert_eq!(to_camel("UserName"), "userName");
    }
    #[test]
    fn to_camel_kebab() {
        assert_eq!(to_camel("user-id"), "userId");
    }
    #[test]
    fn to_camel_single_word() {
        assert_eq!(to_camel("name"), "name");
    }

    // ---- to_pascal --------------------------------------------------
    #[test]
    fn to_pascal_snake() {
        assert_eq!(to_pascal("user_id"), "UserId");
    }
    #[test]
    fn to_pascal_camel() {
        assert_eq!(to_pascal("userId"), "UserId");
    }

    // ---- to_kebab ---------------------------------------------------
    #[test]
    fn to_kebab_snake() {
        assert_eq!(to_kebab("user_id"), "user-id");
    }
    #[test]
    fn to_kebab_camel() {
        assert_eq!(to_kebab("userId"), "user-id");
    }

    // ---- rename -------------------------------------------------------
    #[test]
    fn rename_to_snake() {
        let opts = RenameOptions::style("snake_case");
        let out = rename(&json!({"userId": 1, "fullName": "x"}), &opts);
        assert_eq!(out["user_id"], json!(1));
        assert_eq!(out["full_name"], json!("x"));
    }

    #[test]
    fn rename_to_camel() {
        let opts = RenameOptions::style("camelCase");
        let out = rename(&json!({"user_id": 1}), &opts);
        assert_eq!(out["userId"], json!(1));
    }

    #[test]
    fn rename_explicit_mapping() {
        let mut mapping = HashMap::new();
        mapping.insert("X".to_owned(), "x".to_owned());
        let opts = RenameOptions::default().with_mapping(mapping);
        let out = rename(&json!({"X": 1}), &opts);
        assert_eq!(out["x"], json!(1));
    }

    #[test]
    fn rename_mapping_overrides_style() {
        let mut mapping = HashMap::new();
        mapping.insert("userId".to_owned(), "uid".to_owned());
        let opts = RenameOptions::style("snake_case").with_mapping(mapping);
        let out = rename(&json!({"userId": 1, "fullName": "y"}), &opts);
        assert_eq!(out["uid"], json!(1)); // mapping overrides style
        assert_eq!(out["full_name"], json!("y")); // style applies to others
    }

    #[test]
    fn rename_recursive() {
        let opts = RenameOptions::style("snake_case").recursive();
        let out = rename(
            &json!({"data": {"userId": 1, "items": [{"itemId": 2}]}}),
            &opts,
        );
        assert_eq!(out["data"]["user_id"], json!(1));
        assert_eq!(out["data"]["items"][0]["item_id"], json!(2));
    }

    #[test]
    fn rename_non_recursive_leaves_nested() {
        let opts = RenameOptions::style("snake_case");
        let out = rename(&json!({"data": {"userId": 1}}), &opts);
        // top-level key renamed
        assert!(out.get("data").is_some());
        // nested key NOT renamed (recursive=false)
        assert_eq!(out["data"]["userId"], json!(1));
    }

    #[test]
    fn rename_skip() {
        let opts = RenameOptions::style("snake_case").skip(["userId"]);
        let out = rename(&json!({"userId": 1, "fullName": "x"}), &opts);
        assert_eq!(out["userId"], json!(1)); // skipped
        assert_eq!(out["full_name"], json!("x")); // renamed
    }

    #[test]
    fn rename_non_dict_unchanged() {
        let opts = RenameOptions::style("snake_case");
        let out = rename(&json!(42), &opts);
        assert_eq!(out, json!(42));
    }

    #[test]
    fn rename_checked_invalid_style() {
        let opts = RenameOptions::style("UNKNOWN");
        assert!(rename_checked(&json!({"a": 1}), &opts).is_err());
    }

    #[test]
    fn rename_checked_valid_style() {
        let opts = RenameOptions::style("snake_case");
        assert!(rename_checked(&json!({"userId": 1}), &opts).is_ok());
    }

    #[test]
    fn rename_array_recursive() {
        let opts = RenameOptions::style("snake_case").recursive();
        let out = rename(&json!([{"userId": 1}, {"fullName": "x"}]), &opts);
        assert_eq!(out[0]["user_id"], json!(1));
        assert_eq!(out[1]["full_name"], json!("x"));
    }

    #[test]
    fn rename_no_style_no_mapping_unchanged() {
        let opts = RenameOptions::default();
        let v = json!({"userId": 1});
        let out = rename(&v, &opts);
        assert_eq!(out, v);
    }
}
