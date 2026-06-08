# tool-arg-rename

[![CI](https://github.com/MukundaKatta/tool-arg-rename-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/MukundaKatta/tool-arg-rename-rs/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/tool-arg-rename.svg)](https://crates.io/crates/tool-arg-rename)
[![license](https://img.shields.io/badge/license-MIT-blue.svg)](#license)

Convert LLM tool-call argument key names between `snake_case`, `camelCase`,
`PascalCase`, and `kebab-case` — with optional explicit key mapping, recursive
descent into nested objects/arrays, and a skip list.

## Why

LLMs are inconsistent about the casing of the JSON keys they emit for tool
calls. A model may produce `{"userId": 123}` when your tool schema expects
`{"user_id": 123}`. Rather than handling every casing variant in your handler,
normalize the arguments to one convention first:

```rust
use tool_arg_rename::{rename, RenameOptions};
use serde_json::json;

let opts = RenameOptions::style("snake_case");
let normalized = rename(&json!({"userId": 1, "fullName": "Ada"}), &opts);
assert_eq!(normalized, json!({"user_id": 1, "full_name": "Ada"}));
```

## Install

Add it to your `Cargo.toml`:

```toml
[dependencies]
tool-arg-rename = "0.1"
serde_json = "1"
```

Or with cargo:

```sh
cargo add tool-arg-rename serde_json
```

## Usage

### Standalone string converters

The four case converters work on any string and are convention-agnostic on
input — they split on `_`, `-`, whitespace, and camel/Pascal humps:

```rust
use tool_arg_rename::{to_snake, to_camel, to_pascal, to_kebab};

assert_eq!(to_snake("userId"),    "user_id");
assert_eq!(to_camel("user_id"),   "userId");
assert_eq!(to_pascal("user-id"),  "UserId");
assert_eq!(to_kebab("fullName"),  "full-name");
```

### Renaming object keys by style

```rust
use tool_arg_rename::{rename, RenameOptions};
use serde_json::json;

let opts = RenameOptions::style("camelCase");
let out = rename(&json!({"user_id": 1, "full_name": "x"}), &opts);
assert_eq!(out, json!({"userId": 1, "fullName": "x"}));
```

### Explicit mapping (and how it interacts with style)

An explicit `mapping` takes precedence over the `style` conversion for the keys
it lists; remaining keys still get the style applied:

```rust
use tool_arg_rename::RenameOptions;
use std::collections::HashMap;

let mut mapping = HashMap::new();
mapping.insert("userId".to_string(), "uid".to_string());

let opts = RenameOptions::style("snake_case").with_mapping(mapping);
// "userId" -> "uid" (mapping), "fullName" -> "full_name" (style)
```

### Recursive descent and skip list

By default only top-level keys are renamed. Call `.recursive()` to descend into
nested objects and array elements, and `.skip([...])` to leave specific keys
untouched:

```rust
use tool_arg_rename::{rename, RenameOptions};
use serde_json::json;

let opts = RenameOptions::style("snake_case").recursive().skip(["apiKey"]);
let out = rename(
    &json!({"apiKey": "k", "data": {"userId": 1, "items": [{"itemId": 2}]}}),
    &opts,
);
assert_eq!(out["apiKey"], json!("k"));              // skipped
assert_eq!(out["data"]["user_id"], json!(1));       // nested + renamed
assert_eq!(out["data"]["items"][0]["item_id"], json!(2));
```

Per-key precedence is: **skip** (left unchanged) → **mapping** (explicit
rename) → **style** (case conversion). If none apply, the key is kept as-is.

### Validating the style

`rename` never fails — an unknown `style` string is treated as a no-op. If you
want an explicit error for a bad style, use `rename_checked`:

```rust
use tool_arg_rename::{rename_checked, RenameOptions};
use serde_json::json;

let opts = RenameOptions::style("not-a-style");
assert!(rename_checked(&json!({"a": 1}), &opts).is_err());
```

## API

| Item | Description |
| --- | --- |
| `to_snake(&str) -> String` | Convert a string to `snake_case`. |
| `to_camel(&str) -> String` | Convert a string to `camelCase`. |
| `to_pascal(&str) -> String` | Convert a string to `PascalCase`. |
| `to_kebab(&str) -> String` | Convert a string to `kebab-case`. |
| `rename(&Value, &RenameOptions) -> Value` | Rewrite object keys; never fails. |
| `rename_checked(&Value, &RenameOptions) -> Result<Value, String>` | Like `rename`, but errors on an invalid style. |
| `RenameOptions` | Configuration: `style`, `mapping`, `recursive`, `skip`. |

`RenameOptions` builder methods:

- `RenameOptions::style(s)` — set the target style.
- `.with_mapping(HashMap<String, String>)` — explicit key renames.
- `.recursive()` — descend into nested objects and arrays.
- `.skip(iter_of_keys)` — keys to leave unchanged.

Valid `style` values: `"snake_case"`, `"camelCase"`, `"PascalCase"`,
`"kebab-case"`.

## Behavior notes

- Conversions are ASCII-oriented (`is_ascii_uppercase` / `is_ascii_lowercase`).
- A run of consecutive uppercase letters is treated as a **single** word, so an
  embedded acronym like `HTTPServer` becomes `httpserver`, not `http_server`.
- Digits do not start a new word: `fooBar123baz` → `foo_bar123baz`.
- Non-object JSON values (numbers, strings, booleans, null, and — unless
  `recursive` is set — arrays) are returned unchanged.

## Testing

```sh
cargo test
```

This runs the unit tests, the integration tests in `tests/`, and the doc-tests
in the README-style examples.

## License

Licensed under the [MIT License](https://opensource.org/licenses/MIT).
