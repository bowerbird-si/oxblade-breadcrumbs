use serde::{Serialize, Serializer, ser::SerializeMap};
use serde_json::{Map, Value};

/// One breadcrumb: what PHP's `Generator::push` adds to the trail.
///
/// A view receives it as an object. PHP builds that object with
/// `(object) array_merge($data, ['title' => $title, 'url' => $url])`, and so does
/// [`to_value`](Self::to_value): the custom data in its order, with `title` and `url` taking the
/// place of data keys of the same name, or coming after the data. A data key that is an integer,
/// such as `"2"`, is numbered from zero in its order, as PHP numbers the keys of an array.
///
/// ```
/// use oxblade_breadcrumbs::Trail;
/// let mut trail = Trail::detached();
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
    /// The custom data, in the order PHP's `push` leaves it.
    pub data: Map<String, Value>,
    /// Where `title` and `url` sit in the object a view receives: twice the number of data
    /// keys before the one each overwrites, plus its rank between the two. `None` when the
    /// data has no such key: they come after the data, `title` first.
    placed: [Option<usize>; 2],
}

/// A field of the object a view receives.
#[derive(Clone, Copy)]
enum Field<'a> {
    Title,
    Url,
    Data(&'a str, &'a Value),
}

impl Breadcrumb {
    /// Makes a breadcrumb with custom data as PHP's `push` does: `title` and `url` take the
    /// place of data keys of the same name, and integer keys are numbered from zero.
    pub fn new(title: impl Into<String>, url: Option<String>, data: Map<String, Value>) -> Self {
        let mut fields = Map::new();
        let mut placed = [None, None];
        let mut integers = 0;
        for (key, value) in data {
            let before = 2 * fields.len();
            match key.as_str() {
                "title" => placed[0] = Some(before + usize::from(placed[1] == Some(before))),
                "url" => placed[1] = Some(before + usize::from(placed[0] == Some(before))),
                _ => {
                    let key = if is_integer(&key) {
                        integers += 1;
                        (integers - 1).to_string()
                    } else {
                        key
                    };
                    fields.insert(key, value);
                }
            }
        }
        Self {
            title: title.into(),
            url,
            data: fields,
            placed,
        }
    }

    /// A value of a custom data key.
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.data.get(key)
    }

    /// The object a view receives, in PHP's order.
    pub fn to_value(&self) -> Value {
        let mut object = Map::new();
        for field in self.fields() {
            let (key, value) = match field {
                Field::Title => ("title", Value::String(self.title.clone())),
                Field::Url => ("url", self.url.clone().map_or(Value::Null, Value::String)),
                Field::Data(key, value) => (key, value.clone()),
            };
            object.insert(key.to_owned(), value);
        }
        Value::Object(object)
    }

    /// The object's fields in PHP's order: each data key in its place, and `title` and `url`
    /// where the data key they overwrite was, or after the data.
    fn fields(&self) -> impl Iterator<Item = Field<'_>> {
        // `title` and `url` are never data keys: a map changed since `new` cannot add one.
        let kept = |(key, _): &(&String, &Value)| *key != "title" && *key != "url";
        let len = self.data.iter().filter(kept).count();
        // A field that overwrites no data key, or whose key is gone since `data` is public, goes
        // after all of them, `title` before `url`.
        let order = move |field: usize| {
            self.placed[field]
                .filter(|at| at / 2 <= len)
                .unwrap_or(2 * len + field)
        };
        let (first, second) = if order(0) <= order(1) { (0, 1) } else { (1, 0) };
        let overwritten = move |place: usize| {
            [first, second].into_iter().filter_map(move |field| {
                (order(field) / 2 == place).then_some(if field == 0 { Field::Title } else { Field::Url })
            })
        };
        self.data
            .iter()
            .filter(kept)
            .enumerate()
            .flat_map(move |(place, (key, value))| overwritten(place).chain([Field::Data(key, value)]))
            .chain(overwritten(len))
    }
}

impl Serialize for Breadcrumb {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.data.len() + 2))?;
        for field in self.fields() {
            match field {
                Field::Title => map.serialize_entry("title", &self.title)?,
                Field::Url => map.serialize_entry("url", &self.url)?,
                Field::Data(key, value) => map.serialize_entry(key, value)?,
            }
        }
        map.end()
    }
}

/// Whether PHP takes the key for an integer, as `['2' => ..]` has the integer key `2`.
fn is_integer(key: &str) -> bool {
    key.parse::<i64>().is_ok_and(|integer| integer.to_string() == key)
}
