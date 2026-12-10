//! Fuzz target: an arbitrary JSON trail and a full URL into `json_ld_of`, the document the
//! `breadcrumbs::json_ld` helper prints. It must not panic, and a result that is not empty parses
//! as JSON, has an item per breadcrumb and contains no `<`.
#![no_main]

use libfuzzer_sys::fuzz_target;
use oxblade_breadcrumbs::json_ld_of;
use serde_json::Value;

fuzz_target!(|bytes: &[u8]| {
    let Ok(input) = std::str::from_utf8(bytes) else {
        return;
    };
    let Ok(crumbs) = serde_json::from_str::<Value>(input) else {
        return;
    };
    let encoded = json_ld_of(&crumbs, input);
    if !encoded.is_empty() {
        let parsed: Value = serde_json::from_str(&encoded).expect("json_ld_of writes JSON");
        let items = parsed["itemListElement"].as_array().map(Vec::len);
        assert_eq!(items, Some(crumbs_of(&crumbs)), "{encoded}");
        assert!(!encoded.contains('<'), "{encoded}");
    }
});

/// How many items PHP's `foreach` visits.
fn crumbs_of(crumbs: &Value) -> usize {
    match crumbs {
        Value::Array(crumbs) => crumbs.len(),
        Value::Object(crumbs) => crumbs.len(),
        _ => 0,
    }
}
