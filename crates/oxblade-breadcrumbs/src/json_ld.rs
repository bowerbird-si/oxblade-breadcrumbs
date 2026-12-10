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
/// trail that is not a list gives an empty one. An object's keys give the positions, as PHP's
/// `foreach` hands them to the loop: the key plus one. When the loop cannot count a key, which
/// fails PHP with a `TypeError`, or the document cannot be encoded, the result is empty.
pub fn json_ld_of(breadcrumbs: &Value, full_url: &str) -> String {
    document(breadcrumbs, full_url)
}

/// PHP's loop over the breadcrumbs, then `json_encode`.
fn document(breadcrumbs: &Value, full_url: &str) -> String {
    let Some(crumbs) = crumbs_of(breadcrumbs) else {
        return String::new();
    };
    let items: Vec<Value> = crumbs
        .iter()
        .map(|(key, crumb)| {
            let field = |name: &str| crumb.and_then(|crumb| crumb.get(name));
            // `$i + 1`: PHP turns a sum too large for an integer into a float.
            let position = match key.checked_add(1) {
                Some(position) => Value::from(position),
                None => json!((*key as f64) + 1.0),
            };
            json!({
                "@type": "ListItem",
                "position": position,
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

/// The breadcrumbs of a trail as PHP's `foreach` sees them, each with the key its loop counts
/// from: a list's items by their index, an object's values by their key. `None` when the loop
/// cannot count: PHP fails with a `TypeError` on an object's key that is not an integer. Any
/// other value is no trail.
fn crumbs_of(breadcrumbs: &Value) -> Option<Vec<(i64, Option<&Value>)>> {
    match breadcrumbs {
        Value::Array(crumbs) => Some(
            crumbs
                .iter()
                .enumerate()
                .map(|(index, crumb)| (index as i64, Some(crumb)))
                .collect(),
        ),
        Value::Object(crumbs) => crumbs
            .iter()
            .map(|(key, crumb)| Some((integer_key(key)?, Some(crumb))))
            .collect(),
        _ => Some(Vec::new()),
    }
}

/// The integer PHP keeps a JSON object's key as, as `{"2": ..}` gives the array key `2`.
fn integer_key(key: &str) -> Option<i64> {
    key.parse::<i64>()
        .ok()
        .filter(|integer| integer.to_string() == key)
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
