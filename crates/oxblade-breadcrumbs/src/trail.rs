use serde_json::{Map, Value};

use crate::{Breadcrumb, Definitions, Error, MAX_PARENT_DEPTH, Params, Result};

/// What a definition builds the trail with: PHP's `Generator`, named `$trail` in the documentation.
///
/// `push` adds the current page's breadcrumb; `parent` runs another definition first, so its
/// breadcrumbs come before. Every method returns the trail, so calls chain:
///
/// ```
/// use oxblade_breadcrumbs::Trail;
///
/// let mut trail = Trail::detached();
/// trail.push_link("Home", "/").push("Blog");
///
/// assert_eq!(trail.crumbs().len(), 2);
/// ```
#[derive(Debug)]
pub struct Trail<'a> {
    definitions: Option<&'a Definitions>,
    crumbs: Vec<Breadcrumb>,
    depth: usize,
}

impl Trail<'_> {
    /// A trail no definition can add parents to.
    pub fn detached() -> Trail<'static> {
        Trail {
            definitions: None,
            crumbs: Vec::new(),
            depth: 0,
        }
    }

    pub(crate) fn new(definitions: &Definitions) -> Trail<'_> {
        Trail {
            definitions: Some(definitions),
            crumbs: Vec::new(),
            depth: 0,
        }
    }

    /// Adds a breadcrumb without a URL: PHP `Generator::push($title)`.
    pub fn push(&mut self, title: impl Into<String>) -> &mut Self {
        self.crumbs.push(Breadcrumb {
            title: title.into(),
            url: None,
            data: Map::new(),
        });
        self
    }

    /// Adds a linked breadcrumb: PHP `Generator::push($title, $url)`.
    pub fn push_link(&mut self, title: impl Into<String>, url: impl Into<String>) -> &mut Self {
        self.crumbs.push(Breadcrumb {
            title: title.into(),
            url: Some(url.into()),
            data: Map::new(),
        });
        self
    }

    /// Adds a breadcrumb with custom data: PHP `Generator::push($title, $url, $data)`.
    ///
    /// Data keys named `title` or `url` are dropped, as PHP overwrites them with the arguments.
    /// For a link without data, [`push_link`](Self::push_link) takes the URL as text.
    pub fn push_with<K: Into<String>>(
        &mut self,
        title: impl Into<String>,
        url: Option<String>,
        data: impl IntoIterator<Item = (K, Value)>,
    ) -> &mut Self {
        let mut fields = Map::new();
        for (key, value) in data {
            let key = key.into();
            if key != "title" && key != "url" {
                fields.insert(key, value);
            }
        }
        self.crumbs.push(Breadcrumb::new(title, url, fields));
        self
    }

    /// Adds the breadcrumbs of another definition first: PHP `Generator::parent($name, ...$params)`.
    ///
    /// # Errors
    ///
    /// `Error::InvalidBreadcrumb` when no definition has the name, and `Error::RecursionLimit`
    /// when the parents nest deeper than [`MAX_PARENT_DEPTH`]. An error of that definition
    /// propagates.
    pub fn parent(&mut self, name: &str, params: &[Value]) -> Result<&mut Self> {
        if self.depth >= MAX_PARENT_DEPTH {
            return Err(Error::RecursionLimit {
                name: name.to_owned(),
            });
        }
        let definition = self
            .definitions
            .and_then(|definitions| definitions.definition(name))
            .ok_or_else(|| Error::InvalidBreadcrumb {
                name: name.to_owned(),
                route_bound: false,
            })?;
        self.depth += 1;
        let result = definition(self, &Params::new(params));
        self.depth -= 1;
        result?;
        Ok(self)
    }

    /// The breadcrumbs added so far.
    pub fn crumbs(&self) -> &[Breadcrumb] {
        &self.crumbs
    }

    pub(crate) fn into_crumbs(self) -> Vec<Breadcrumb> {
        self.crumbs
    }
}
