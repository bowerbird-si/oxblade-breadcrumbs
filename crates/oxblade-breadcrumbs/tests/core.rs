#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used)]
//! The pieces that need no application: trails, parameters, definitions, the generator, the
//! route pattern parser and the JSON-LD document.

use std::sync::Arc;

use oxblade_breadcrumbs::{
    Breadcrumb, Breadcrumbs, BreadcrumbsConfig, Definitions, Error, Generator, MAX_PARENT_DEPTH, Params,
    Trail, json_ld, json_ld_of, parameter_names,
};
use serde_json::{Map, Value, json};

#[test]
fn push_adds_a_breadcrumb_with_its_data_before_title_and_url() {
    let mut trail = Trail::detached();
    trail.push_link("Home", "/").push("About").push_with(
        "Home",
        Some("/real".to_owned()),
        [("title", json!("Ignored")), ("icon", json!("x"))],
    );
    assert_eq!(trail.crumbs().len(), 3);
    assert_eq!(
        trail.crumbs()[2].to_value(),
        json!({ "icon": "x", "title": "Home", "url": "/real" })
    );
    assert_eq!(
        json!(trail.crumbs()[2]),
        json!({ "icon": "x", "title": "Home", "url": "/real" })
    );
}

/// PHP's `(object) array_merge($data, ['title' => .., 'url' => ..])`: a data key named `title`
/// or `url` keeps its place, with the argument's value. These are the orders PHP prints.
#[test]
fn title_and_url_take_the_place_of_the_data_keys_they_overwrite() {
    let mut trail = Trail::detached();
    trail
        .push_with(
            "T",
            Some("/u".to_owned()),
            [
                ("title", json!("Ignored")),
                ("url", json!("ignored")),
                ("icon", json!("x")),
            ],
        )
        .push_with(
            "T",
            Some("/u".to_owned()),
            [
                ("url", json!("ignored")),
                ("icon", json!("x")),
                ("title", json!("Ignored")),
            ],
        )
        // A key given twice keeps its place with the last value, as in a PHP array literal.
        .push_with("T", None, [("icon", json!("first")), ("icon", json!("x"))]);
    assert_eq!(
        serde_json::to_string(&trail.crumbs()).unwrap(),
        concat!(
            r#"[{"title":"T","url":"/u","icon":"x"},"#,
            r#"{"url":"/u","icon":"x","title":"T"},"#,
            r#"{"icon":"x","title":"T","url":null}]"#
        )
    );
    assert_eq!(trail.crumbs()[0].data.keys().collect::<Vec<_>>(), ["icon"]);
    assert_eq!(trail.crumbs()[0].get("title"), None);
}

/// PHP numbers the integer keys of an array from zero, in their order. `"-0"`, `"+1"`, `"1.5"`
/// and `" 1"` are strings, as PHP's `[$key => ..]` keeps them.
#[test]
fn integer_keys_are_numbered_from_zero_in_their_order() {
    let crumb = crumb(
        "T",
        Some("/u"),
        &[
            ("2", json!("b")),
            ("icon", json!("i")),
            ("0", json!("a")),
            ("08", json!("text")),
            ("9223372036854775807", json!("max")),
        ],
    );
    assert_eq!(
        serde_json::to_string(&json!(crumb)).unwrap(),
        concat!(
            r#"{"0":"b","icon":"i","1":"a","08":"text","2":"max","#,
            r#""title":"T","url":"/u"}"#
        )
    );
    assert_eq!(crumb.get("2"), Some(&json!("max")));
}

#[test]
fn params_are_read_by_position() {
    let values = [json!("a"), json!(1)];
    let params = Params::new(&values);
    assert_eq!(params.len(), 2);
    assert_eq!(params.string(0).unwrap(), "a");
    assert_eq!(params.typed::<i64>(1).unwrap(), 1);
    assert!(matches!(params.string(1), Err(Error::NotAString { index: 1 })));
    assert!(matches!(
        params.value(2),
        Err(Error::MissingParameter { index: 2 })
    ));
    assert!(matches!(
        params.typed::<String>(1),
        Err(Error::WrongParameter { index: 1, .. })
    ));
    assert!(Params::default().is_empty());
}

#[test]
fn a_parent_without_a_definition_fails() {
    let mut trail = Trail::detached();
    let error = trail.parent("nope", &[]).unwrap_err();
    assert_eq!(error.to_string(), "Breadcrumb not found with name \"nope\"");
}

#[test]
fn for_rejects_a_name_twice() {
    let breadcrumbs = Breadcrumbs::new();
    breadcrumbs
        .for_("home", |_: &mut Trail, _: &Params| Ok(()))
        .unwrap();
    let error = breadcrumbs
        .for_("home", |_: &mut Trail, _: &Params| Ok(()))
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        "Breadcrumb name \"home\" has already been registered"
    );
}

#[test]
fn a_trail_keeps_the_definitions_it_started_with() {
    let breadcrumbs = Arc::new(Breadcrumbs::new());
    let registry = Arc::downgrade(&breadcrumbs);
    breadcrumbs
        .for_("a", move |trail: &mut Trail, _: &Params| {
            let breadcrumbs = registry.upgrade().unwrap();
            breadcrumbs.for_("b", |trail: &mut Trail, _: &Params| {
                trail.push("B");
                Ok(())
            })?;
            trail.parent("b", &[])?;
            Ok(())
        })
        .unwrap();
    let error = breadcrumbs.generate(Some("a"), &[]).unwrap_err();
    assert!(matches!(error, Error::InvalidBreadcrumb { name, route_bound: false } if name == "b"));
    assert_eq!(
        json!(breadcrumbs.generate(Some("b"), &[]).unwrap()),
        json!([{ "title": "B", "url": null }])
    );
}

#[test]
fn another_generator_replaces_the_trail() {
    struct Fixed;
    impl Generator for Fixed {
        fn generate(&self, _: &Definitions, _: &str, _: &Params<'_>) -> Result<Vec<Breadcrumb>, Error> {
            Ok(vec![Breadcrumb::new("Fixed", None, Map::new())])
        }
    }
    let breadcrumbs = Breadcrumbs::with_generator(Arc::new(Fixed));
    assert_eq!(
        json!(breadcrumbs.generate(Some("anything"), &[]).unwrap()),
        json!([{ "title": "Fixed", "url": null }])
    );
}

#[test]
fn the_depth_limit_is_the_parent_depth() {
    assert_eq!(MAX_PARENT_DEPTH, 32);
}

#[test]
fn parameter_names_follow_the_route_pattern_grammar() {
    assert_eq!(parameter_names(None, "/users/{user}"), ["user"]);
    assert_eq!(parameter_names(None, "/post-{id}/{page?}"), ["id", "page"]);
    assert_eq!(parameter_names(None, "/files/{*path}"), ["path"]);
    assert_eq!(parameter_names(None, "/posts/{post:slug}"), ["post"]);
    assert_eq!(parameter_names(None, "/{{literal}}/{name}"), ["name"]);
    assert_eq!(parameter_names(None, "/plain"), Vec::<String>::new());
    assert_eq!(parameter_names(None, "/no{text}trailing"), Vec::<String>::new());
    assert_eq!(
        parameter_names(Some("{account}.example.com"), "/d/{id}"),
        ["account", "id"]
    );

    // A placeholder without a name gives no parameter. The fuzzer found these patterns.
    assert_eq!(parameter_names(None, "/o/{o/{}/"), Vec::<String>::new());
    assert_eq!(parameter_names(None, "/{{a}w:{}/bslug}"), Vec::<String>::new());
    assert_eq!(parameter_names(Some("{}.example.com"), "/"), Vec::<String>::new());
    assert_eq!(parameter_names(None, "/users/{}//{id}"), ["id"]);
}

#[test]
fn json_ld_takes_the_url_or_the_full_url_and_the_image() {
    let crumbs = vec![
        crumb(
            "Home",
            Some("http://localhost"),
            &[("image", json!({"url": "http://localhost/i.png"}))],
        ),
        crumb("Now", Some(""), &[]),
        crumb("Zero", Some("0"), &[]),
    ];
    assert_eq!(
        json_ld(&crumbs, "http://localhost/now"),
        concat!(
            "{\"@context\":\"https:\\/\\/schema.org\",\"@type\":\"BreadcrumbList\",\"itemListElement\":[",
            "{\"@type\":\"ListItem\",\"position\":1,\"item\":{\"@id\":\"http:\\/\\/localhost\",\"name\":\"Home\",\"image\":{\"url\":\"http:\\/\\/localhost\\/i.png\"}}},",
            "{\"@type\":\"ListItem\",\"position\":2,\"item\":{\"@id\":\"http:\\/\\/localhost\\/now\",\"name\":\"Now\",\"image\":null}},",
            "{\"@type\":\"ListItem\",\"position\":3,\"item\":{\"@id\":\"http:\\/\\/localhost\\/now\",\"name\":\"Zero\",\"image\":null}}]}"
        )
    );
    assert_eq!(
        json_ld(&[], "http://localhost"),
        "{\"@context\":\"https:\\/\\/schema.org\",\"@type\":\"BreadcrumbList\",\"itemListElement\":[]}"
    );
}

#[test]
fn json_ld_is_empty_when_encoding_fails() {
    let mut nested = Value::Null;
    for _ in 0..600 {
        nested = Value::Array(vec![nested]);
    }
    let crumb = crumb("Deep", None, &[("image", nested)]);
    assert_eq!(json_ld(&[crumb], "http://localhost"), "");
}

/// A breadcrumb with data, as a definition adds one.
fn crumb(title: &str, url: Option<&str>, data: &[(&str, Value)]) -> Breadcrumb {
    Breadcrumb::new(
        title,
        url.map(str::to_owned),
        data.iter()
            .map(|(key, value)| ((*key).to_owned(), value.clone()))
            .collect(),
    )
}

#[test]
fn the_defaults_match_php() {
    let document: Value = serde_json::from_str(
        &std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../conformance/fixtures/config.json"
        ))
        .unwrap(),
    )
    .unwrap();
    let php = document["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["id"] == "defaults")
        .unwrap()["out"]
        .clone();
    let config = BreadcrumbsConfig::default();
    assert_eq!(php["view"], config.view);
    assert_eq!(php["unnamed-route-exception"], config.unnamed_route_exception);
    assert_eq!(
        php["missing-route-bound-breadcrumb-exception"],
        config.missing_route_bound_breadcrumb_exception
    );
    assert_eq!(
        php["invalid-named-breadcrumb-exception"],
        config.invalid_named_breadcrumb_exception
    );
}

/// `data` is public. Whatever becomes of it, the object a view receives keeps `title` and `url`.
#[test]
fn a_breadcrumb_keeps_its_title_and_url_when_its_data_changes() {
    let text = |crumb: &Breadcrumb| serde_json::to_string(&json!(crumb)).unwrap();

    let mut first = crumb(
        "Page",
        None,
        &[
            ("title", json!("Ignored")),
            ("url", json!("ignored")),
            ("icon", json!("x")),
        ],
    );
    assert_eq!(text(&first), r#"{"title":"Page","url":null,"icon":"x"}"#);
    first.data.clear();
    assert_eq!(text(&first), r#"{"title":"Page","url":null}"#);
    first.data.insert("icon".to_owned(), json!("y"));
    assert_eq!(text(&first), r#"{"title":"Page","url":null,"icon":"y"}"#);

    // `title` and `url` took the place of keys that came after the data.
    let mut second = crumb(
        "Page",
        Some("/page"),
        &[
            ("icon", json!("x")),
            ("title", json!("Ignored")),
            ("url", json!("ignored")),
        ],
    );
    assert_eq!(text(&second), r#"{"icon":"x","title":"Page","url":"/page"}"#);
    second.data.clear();
    assert_eq!(text(&second), r#"{"title":"Page","url":"/page"}"#);

    // A `title` or `url` put into the data since is not a data key: they cannot replace the
    // fields, nor be printed twice.
    let mut third = crumb(
        "Page",
        Some("/page"),
        &[("title", json!("Ignored")), ("icon", json!("x"))],
    );
    third.data.insert("title".to_owned(), json!("other"));
    third.data.insert("url".to_owned(), json!("/other"));
    assert_eq!(text(&third), r#"{"title":"Page","icon":"x","url":"/page"}"#);
    assert_eq!(third.to_value()["title"], json!("Page"));
}

/// The PHP view reads each breadcrumb loosely, and so does the document built from JSON.
#[test]
fn json_ld_of_reads_any_json_like_the_php_view() {
    let full_url = "http://localhost/page?q=1";
    let document = |crumbs: Value| {
        serde_json::from_str::<Value>(&json_ld_of(&crumbs, full_url)).unwrap()["itemListElement"].clone()
    };
    assert_eq!(document(json!("not a list")), json!([]));
    assert_eq!(document(Value::Null), json!([]));
    assert_eq!(
        document(json!([7, { "url": "0", "title": "T" }, { "url": 5, "image": "a.png" }])),
        json!([
            { "@type": "ListItem", "position": 1, "item": { "@id": full_url, "name": null, "image": null } },
            { "@type": "ListItem", "position": 2, "item": { "@id": full_url, "name": "T", "image": null } },
            { "@type": "ListItem", "position": 3, "item": { "@id": 5, "name": null, "image": "a.png" } },
        ])
    );
    // PHP-falsy URLs give the request's URL; an empty list as a URL is false as well.
    assert_eq!(
        document(json!([{ "url": [] }, { "url": "/" }, { "url": 0 }, { "url": "0.0" }])),
        json!([
            { "@type": "ListItem", "position": 1, "item": { "@id": full_url, "name": null, "image": null } },
            { "@type": "ListItem", "position": 2, "item": { "@id": "/", "name": null, "image": null } },
            { "@type": "ListItem", "position": 3, "item": { "@id": full_url, "name": null, "image": null } },
            { "@type": "ListItem", "position": 4, "item": { "@id": "0.0", "name": null, "image": null } },
        ])
    );
}

#[test]
fn json_ld_of_counts_an_objects_values_from_their_keys() {
    let full_url = "http://localhost/page?q=1";
    let document = |crumbs: Value| {
        serde_json::from_str::<Value>(&json_ld_of(&crumbs, full_url)).unwrap()["itemListElement"].clone()
    };
    let item = |position: i64, name: &str| json!({ "@type": "ListItem", "position": position, "item": { "@id": full_url, "name": name, "image": null } });

    // PHP's `foreach` hands the loop an object's keys, and the view prints `$i + 1`.
    assert_eq!(
        document(json!({ "-2": { "title": "Y" }, "7": { "title": "X" } })),
        json!([item(-1, "Y"), item(8, "X")])
    );
    // A key that is not an integer fails PHP with a `TypeError`: there is no document to print.
    assert_eq!(json_ld_of(&json!({ "a": { "title": "X" } }), full_url), "");
    assert_eq!(
        json_ld_of(
            &json!({ "1": { "title": "X" }, "01": { "title": "Y" } }),
            full_url
        ),
        ""
    );
    // A sum too large for an integer is a float, as in PHP.
    assert_eq!(
        document(json!({ "9223372036854775807": { "title": "X" } }))[0]["position"].as_f64(),
        Some(9223372036854775808.0)
    );
}
