//! Fuzz target: arbitrary breadcrumbs and full URL into `json_ld`. It must not panic, and a
//! successful result parses as JSON and contains no `<`.
#![no_main]

use libfuzzer_sys::fuzz_target;
use oxblade_breadcrumbs::{Breadcrumb, json_ld};
use serde_json::Value;

fuzz_target!(|bytes: &[u8]| {
    let Ok(input) = std::str::from_utf8(bytes) else {
        return;
    };
    let Ok(document) = serde_json::from_str::<Vec<Value>>(input) else {
        return;
    };
    let crumbs: Vec<Breadcrumb> = document
        .iter()
        .map(|item| {
            let object = item.as_object();
            Breadcrumb {
                title: item
                    .get("title")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
                url: item.get("url").and_then(Value::as_str).map(str::to_owned),
                data: object
                    .map(|fields| {
                        fields
                            .iter()
                            .filter(|(key, _)| key.as_str() != "title" && key.as_str() != "url")
                            .map(|(key, value)| (key.clone(), value.clone()))
                            .collect()
                    })
                    .unwrap_or_default(),
            }
        })
        .collect();
    let encoded = json_ld(&crumbs, input);
    if !encoded.is_empty() {
        let parsed: Value = serde_json::from_str(&encoded).expect("json_ld writes JSON");
        assert_eq!(parsed["itemListElement"].as_array().map(Vec::len), Some(crumbs.len()));
        assert!(!encoded.contains('<'), "{encoded}");
    }
});
