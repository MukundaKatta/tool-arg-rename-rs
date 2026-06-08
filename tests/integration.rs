//! Integration tests exercising the public API of `tool-arg-rename`.
//!
//! These complement the in-crate unit tests by driving the crate exactly as a
//! downstream consumer would (through the published surface only).

use serde_json::json;
use std::collections::HashMap;
use tool_arg_rename::{
    rename, rename_checked, to_camel, to_kebab, to_pascal, to_snake, RenameOptions,
};

// ---- string converters ----------------------------------------------------

#[test]
fn converters_round_trip_between_styles() {
    // snake -> camel -> kebab -> pascal -> snake should land back on snake.
    let snake = "user_full_name";
    let camel = to_camel(snake);
    assert_eq!(camel, "userFullName");
    let kebab = to_kebab(&camel);
    assert_eq!(kebab, "user-full-name");
    let pascal = to_pascal(&kebab);
    assert_eq!(pascal, "UserFullName");
    assert_eq!(to_snake(&pascal), snake);
}

#[test]
fn converters_are_idempotent_on_target_style() {
    assert_eq!(to_snake(&to_snake("userId")), "user_id");
    assert_eq!(to_camel(&to_camel("user_id")), "userId");
    assert_eq!(to_pascal(&to_pascal("user_id")), "UserId");
    assert_eq!(to_kebab(&to_kebab("userId")), "user-id");
}

#[test]
fn converters_handle_empty_string() {
    assert_eq!(to_snake(""), "");
    assert_eq!(to_camel(""), "");
    assert_eq!(to_pascal(""), "");
    assert_eq!(to_kebab(""), "");
}

#[test]
fn converters_handle_whitespace_separators() {
    assert_eq!(to_snake("  full   name  "), "full_name");
    assert_eq!(to_camel("full name"), "fullName");
}

#[test]
fn converters_keep_digits_attached_to_preceding_word() {
    // A digit does not begin a new token.
    assert_eq!(to_snake("fooBar123baz"), "foo_bar123baz");
    assert_eq!(to_snake("v2Api"), "v2_api");
}

#[test]
fn consecutive_uppercase_run_is_one_word() {
    // Documented behavior: an acronym run is a single token.
    assert_eq!(to_snake("HTTPServer"), "httpserver");
    assert_eq!(to_kebab("getHTTPResponse"), "get-httpresponse");
}

// ---- rename ----------------------------------------------------------------

#[test]
fn rename_with_no_options_is_noop() {
    let v = json!({"userId": 1, "Nested": {"aB": 2}});
    assert_eq!(rename(&v, &RenameOptions::default()), v);
}

#[test]
fn rename_applies_style_to_top_level_only_by_default() {
    let opts = RenameOptions::style("snake_case");
    let out = rename(&json!({"userId": {"innerKey": 1}}), &opts);
    // Top-level key renamed...
    assert!(out.get("user_id").is_some());
    // ...but nested key untouched without `.recursive()`.
    assert_eq!(out["user_id"]["innerKey"], json!(1));
}

#[test]
fn rename_recursive_descends_objects_and_arrays() {
    let opts = RenameOptions::style("snake_case").recursive();
    let out = rename(&json!({"outerKey": {"midKey": [{"leafKey": 7}]}}), &opts);
    assert_eq!(out["outer_key"]["mid_key"][0]["leaf_key"], json!(7));
}

#[test]
fn rename_precedence_skip_over_mapping_over_style() {
    let mut mapping = HashMap::new();
    mapping.insert("userId".to_string(), "uid".to_string());
    // "userId" is in both skip and mapping; skip must win.
    let opts = RenameOptions::style("snake_case")
        .with_mapping(mapping)
        .skip(["userId"]);
    let out = rename(&json!({"userId": 1, "fullName": "x"}), &opts);
    assert_eq!(out["userId"], json!(1)); // skip wins over mapping + style
    assert_eq!(out["full_name"], json!("x")); // style still applies elsewhere
}

#[test]
fn rename_mapping_beats_style_when_not_skipped() {
    let mut mapping = HashMap::new();
    mapping.insert("userId".to_string(), "uid".to_string());
    let opts = RenameOptions::style("snake_case").with_mapping(mapping);
    let out = rename(&json!({"userId": 1, "fullName": "y"}), &opts);
    assert_eq!(out["uid"], json!(1));
    assert_eq!(out["full_name"], json!("y"));
}

#[test]
fn rename_preserves_non_object_scalars() {
    let opts = RenameOptions::style("snake_case").recursive();
    let out = rename(&json!({"keyName": [1, "two", true, null, 3.5]}), &opts);
    assert_eq!(out["key_name"], json!([1, "two", true, null, 3.5]));
}

#[test]
fn rename_unknown_style_is_noop_not_error() {
    // `rename` never fails; an unknown style leaves keys unchanged.
    let opts = RenameOptions::style("no-such-style");
    let out = rename(&json!({"userId": 1}), &opts);
    assert_eq!(out, json!({"userId": 1}));
}

#[test]
fn rename_top_level_array_needs_recursive() {
    // Without recursion, a top-level array is returned untouched.
    let opts = RenameOptions::style("snake_case");
    let out = rename(&json!([{"userId": 1}]), &opts);
    assert_eq!(out, json!([{"userId": 1}]));

    // With recursion, elements are renamed.
    let opts = opts.recursive();
    let out = rename(&json!([{"userId": 1}]), &opts);
    assert_eq!(out, json!([{"user_id": 1}]));
}

// ---- rename_checked --------------------------------------------------------

#[test]
fn rename_checked_accepts_all_valid_styles() {
    for style in ["snake_case", "camelCase", "PascalCase", "kebab-case"] {
        let opts = RenameOptions::style(style);
        assert!(
            rename_checked(&json!({"userId": 1}), &opts).is_ok(),
            "style {style} should be accepted"
        );
    }
}

#[test]
fn rename_checked_accepts_none_style() {
    // Default has style == None, which is valid.
    let opts = RenameOptions::default();
    assert!(rename_checked(&json!({"userId": 1}), &opts).is_ok());
}

#[test]
fn rename_checked_rejects_invalid_style_with_message() {
    let opts = RenameOptions::style("Snake_Case"); // wrong casing
    let err = rename_checked(&json!({"a": 1}), &opts).unwrap_err();
    assert!(
        err.contains("Snake_Case"),
        "error should name the bad style: {err}"
    );
}

#[test]
fn rename_checked_matches_rename_on_valid_input() {
    let opts = RenameOptions::style("camelCase").recursive();
    let value = json!({"user_id": 1, "nested_obj": {"inner_key": 2}});
    assert_eq!(
        rename_checked(&value, &opts).unwrap(),
        rename(&value, &opts)
    );
}
