# tool-arg-rename

Convert LLM tool-argument key names between `snake_case`, `camelCase`, `PascalCase`, and `kebab-case`.

LLMs frequently emit tool-call arguments whose key casing does not match your
schema — for example `{"userId": 123}` when your tool expects `user_id`. This
small Rust crate rewrites the keys of a `serde_json::Value` so they line up with
the convention your code expects, with optional explicit overrides, key
skipping, and recursive descent into nested objects and arrays.

## Features

- Case converters for `snake_case`, `camelCase`, `PascalCase`, and `kebab-case`.
- Robust word splitting that handles mixed input (camelCase, separators, digits).
- `rename` over any `serde_json::Value` with configurable options:
  - `style` — target naming convention applied to every key.
  - `mapping` — explicit per-key overrides that take precedence over `style`.
  - `recursive` — descend into nested objects and array elements.
  - `skip` — leave specific keys untouched.
- `rename_checked` variant that returns an error for an unknown style string.

## Installation

Add the crate to your `Cargo.toml`:

```toml
[dependencies]
tool-arg-rename = "0.1"
serde_json = "1"
```

## Usage

### Standalone case conversion

```rust
use tool_arg_rename::{to_snake, to_camel, to_pascal, to_kebab};

assert_eq!(to_snake("userId"), "user_id");
assert_eq!(to_camel("user_id"), "userId");
assert_eq!(to_pascal("user_id"), "UserId");
assert_eq!(to_kebab("userId"), "user-id");
```

### Renaming JSON keys

```rust
use tool_arg_rename::{rename, RenameOptions};
use serde_json::json;

let opts = RenameOptions::style("snake_case");
let out = rename(&json!({"userId": 1, "fullName": "x"}), &opts);
assert_eq!(out, json!({"user_id": 1, "full_name": "x"}));
```

### Explicit mappings, skipping, and recursion

```rust
use tool_arg_rename::{rename, RenameOptions};
use serde_json::json;
use std::collections::HashMap;

// Explicit mapping overrides the style for matched keys.
let mut mapping = HashMap::new();
mapping.insert("userId".to_owned(), "uid".to_owned());

let opts = RenameOptions::style("snake_case")
    .with_mapping(mapping)
    .skip(["keepMe"])
    .recursive();

let out = rename(
    &json!({"userId": 1, "keepMe": 2, "data": {"itemId": 3}}),
    &opts,
);

assert_eq!(out["uid"], json!(1));           // mapped
assert_eq!(out["keepMe"], json!(2));        // skipped
assert_eq!(out["data"]["item_id"], json!(3)); // recursed + styled
```

### Validating the style

`rename_checked` behaves like `rename` but returns `Err` if `style` is set to a
value other than one of the four supported conventions:

```rust
use tool_arg_rename::{rename_checked, RenameOptions};
use serde_json::json;

let opts = RenameOptions::style("UNKNOWN");
assert!(rename_checked(&json!({"a": 1}), &opts).is_err());
```

## How options combine

For each key, the new name is chosen in this order of precedence:

1. If the key is in `skip`, it is left unchanged.
2. Else if the key has an explicit `mapping` entry, the mapped name is used.
3. Else if a `style` is set, the key is converted to that convention.
4. Otherwise the key is left unchanged.

Values are only descended into when `recursive` is enabled.

## Tech stack

- Rust (edition 2021)
- [`serde_json`](https://crates.io/crates/serde_json) for the JSON value model

## Development

```bash
cargo build
cargo test
```

## License

Licensed under the MIT License.
