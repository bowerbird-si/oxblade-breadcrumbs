use serde_json::{Value, json};

use crate::Breadcrumb;

/// Builds the JSON-LD document of the `breadcrumbs::json-ld` view, without a view.
///
/// This is PHP's `resources/views/json-ld.php`: a `BreadcrumbList` whose items take the
/// breadcrumb's URL, or `full_url` when it has none (PHP's `Request::fullUrl()`), and the
/// `image` of its custom data. The document is encoded as PHP's `json_encode`, except that `<`
/// and `>` are escaped (`\u003C`, `\u003E`), so a title cannot change the HTML tokenizer's
/// script state. When encoding fails, the result is empty, as PHP prints nothing then.
pub fn json_ld(breadcrumbs: &[Breadcrumb], full_url: &str) -> String {
    let items: Vec<Value> = breadcrumbs
        .iter()
        .enumerate()
        .map(|(index, breadcrumb)| {
            let url = breadcrumb
                .url
                .as_deref()
                .filter(|url| !url.is_empty() && *url != "0");
            json!({
                "@type": "ListItem",
                "position": index + 1,
                "item": {
                    "@id": url.unwrap_or(full_url),
                    "name": &breadcrumb.title,
                    "image": breadcrumb.data.get("image"),
                },
            })
        })
        .collect();
    let document = json!({
        "@context": "https://schema.org",
        "@type": "BreadcrumbList",
        "itemListElement": items,
    });
    oxblade::encode::json(&document, Some(oxblade::encode::JsonFlags::HEX_TAG), None).unwrap_or_default()
}
