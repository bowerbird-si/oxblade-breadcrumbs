use serde_json::{Map, Value, json};

use crate::Breadcrumb;

/// Builds the JSON-LD document of the `breadcrumbs::json-ld` view, without a view.
///
/// This is PHP's `resources/views/json-ld.php`: a `BreadcrumbList` whose items take the
/// breadcrumb's URL, or `full_url` when it has none (PHP's `Request::fullUrl()`), and the
/// `image` of its custom data. The document is encoded as PHP's `json_encode`, except that `<`
/// and `>` are escaped (`\u003C`, `\u003E`), so a title cannot change the HTML tokenizer's
/// script state. When encoding fails, the result is empty, as PHP prints nothing then.
pub fn json_ld(breadcrumbs: &[Breadcrumb], full_url: &str) -> String {
    let crumbs: Vec<Value> = breadcrumbs
        .iter()
        .map(|breadcrumb| {
            json!({
                "title": breadcrumb.title,
                "url": breadcrumb.url,
                "image": breadcrumb.data.get("image"),
            })
        })
        .collect();
    document(&Value::Array(crumbs), full_url)
}

/// Builds the same document from the trail as a template holds it, the objects
/// `breadcrumbs::generate` returned as JSON.
///
/// Like the PHP view, this reads each breadcrumb loosely: a missing `title` or `image` gives
/// `null`, a breadcrumb that is not an object takes the request's URL and `null` fields, and a
/// trail that is not a list gives an empty one. When the document cannot be encoded, the result
/// is empty.
pub fn json_ld_of(breadcrumbs: &Value, full_url: &str) -> String {
    document(breadcrumbs, full_url)
}

/// PHP's loop over the breadcrumbs, then `json_encode`.
fn document(breadcrumbs: &Value, full_url: &str) -> String {
    let items: Vec<Value> = crumbs_of(breadcrumbs)
        .iter()
        .enumerate()
        .map(|(index, crumb)| {
            let field = |name: &str| crumb.and_then(|crumb| crumb.get(name));
            json!({
                "@type": "ListItem",
                "position": index + 1,
                "item": {
                    // `$breadcrumb->url ?: Request::fullUrl()`
                    "@id": field("url")
                        .filter(|url| truthy(url))
                        .cloned()
                        .unwrap_or_else(|| Value::String(full_url.to_owned())),
                    "name": field("title").cloned().unwrap_or(Value::Null),
                    "image": field("image").cloned().unwrap_or(Value::Null),
                },
            })
        })
        .collect();
    let mut document = Map::new();
    document.insert("@context".to_owned(), json!("https://schema.org"));
    document.insert("@type".to_owned(), json!("BreadcrumbList"));
    document.insert("itemListElement".to_owned(), Value::Array(items));
    oxblade::encode::json(
        &Value::Object(document),
        Some(oxblade::encode::JsonFlags::HEX_TAG),
        None,
    )
    .unwrap_or_default()
}

/// The breadcrumbs of a trail as PHP's `foreach` sees them: a list's items, an object's values,
/// and nothing for any other value.
fn crumbs_of(breadcrumbs: &Value) -> Vec<Option<&Value>> {
    match breadcrumbs {
        Value::Array(crumbs) => crumbs.iter().map(Some).collect(),
        Value::Object(crumbs) => crumbs.values().map(Some).collect(),
        _ => Vec::new(),
    }
}

/// PHP's truthiness of a JSON value: `null`, `false`, `0`, `""`, `"0"` and an empty list are false.
fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(value) => *value,
        Value::Number(value) => value.as_f64().is_some_and(|value| value != 0.0),
        Value::String(value) => !value.is_empty() && value != "0",
        Value::Array(value) => !value.is_empty(),
        Value::Object(_) => true,
    }
}
