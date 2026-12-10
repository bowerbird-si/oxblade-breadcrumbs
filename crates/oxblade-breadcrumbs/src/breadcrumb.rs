use serde::{Serialize, Serializer, ser::SerializeMap};
use serde_json::{Map, Value};

/// One breadcrumb: what PHP's `Generator::push` adds to the trail.
///
/// A view receives it as an object with the custom data first, then `title` and `url`. Keys named
/// `title` or `url` in the data are dropped, as PHP overwrites them with the arguments. PHP keeps
/// such a key's position; here the two always come last.
///
/// ```
/// use oxblade_breadcrumbs::Trail;
///
/// trail.push_with("Home", Some("/".to_owned()), [("icon", serde_json::json!("home.png"))]);
///
/// assert_eq!(
///     trail.crumbs()[0].to_value(),
///     serde_json::json!({ "icon": "home.png", "title": "Home", "url": "/" })
/// );
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Breadcrumb {
    /// The page's title.
    pub title: String,
    /// The page's URL, or `None` when the breadcrumb does not link.
    pub url: Option<String>,
    /// Custom data, in the order it was added.
    pub data: Map<String, Value>,
}

impl Breadcrumb {
    /// Makes a breadcrumb with custom data.
    pub fn new(title: impl Into<String>, url: Option<String>, data: Map<String, Value>) -> Self {
        Self {
            title: title.into(),
            url,
            data,
        }
    }

    /// A value of a custom data key.
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.data.get(key)
    }

    /// The object a view receives: the data, then `title` and `url`.
    pub fn to_value(&self) -> Value {
        let mut object = self.data.clone();
        object.insert("title".to_owned(), Value::String(self.title.clone()));
        object.insert(
            "url".to_owned(),
            self.url.clone().map_or(Value::Null, Value::String),
        );
        Value::Object(object)
    }
}

impl Serialize for Breadcrumb {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.data.len() + 2))?;
        for (key, value) in &self.data {
            map.serialize_entry(key, value)?;
        }
        map.serialize_entry("title", &self.title)?;
        map.serialize_entry("url", &self.url)?;
        map.end()
    }
}
