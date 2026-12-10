//! Fuzz target: an arbitrary JSON trail and a full URL into `json_ld_of`, the document the
//! `breadcrumbs::json_ld` helper prints. It must not panic, and a result that is not empty parses
//! as JSON, has an item per breadcrumb, positions each as PHP's `$i + 1` and contains no `<`.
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
    if encoded.is_empty() {
        return;
    }
    let parsed: Value = serde_json::from_str(&encoded).expect("json_ld_of writes JSON");
    let items = parsed["itemListElement"].as_array().expect("a list of items");
    assert!(!encoded.contains('<'), "{encoded}");
    match &crumbs {
        Value::Array(crumbs) => {
            assert_eq!(items.len(), crumbs.len(), "{encoded}");
            for (index, item) in items.iter().enumerate() {
                assert_eq!(item["position"], Value::from(index as u64 + 1), "{encoded}");
            }
        }
        Value::Object(crumbs) => {
            // PHP's `foreach` hands the loop the keys; one that is not an integer gives no document.
            assert_eq!(items.len(), crumbs.len(), "{encoded}");
            for (key, item) in crumbs.keys().zip(items) {
                let key: i64 = key.parse().expect("an integer key, or no document");
                let position = key.checked_add(1).map_or_else(|| Value::from(key as f64 + 1.0), Value::from);
                assert_eq!(item["position"], position, "{encoded}");
            }
        }
        _ => assert!(items.is_empty(), "{encoded}"),
    }
});
