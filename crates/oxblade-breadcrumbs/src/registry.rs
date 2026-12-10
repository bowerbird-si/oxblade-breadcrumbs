use std::{
    fmt,
    sync::{Arc, RwLock},
};

use crate::{Error, Params, Result, Trail};

/// A definition: the closure PHP passes to `Breadcrumbs::for`. It receives the trail and the
/// call's parameters, and adds the page's breadcrumbs after its parents'.
pub type Definition = dyn for<'a> Fn(&mut Trail<'a>, &Params<'_>) -> Result<()> + Send + Sync;

/// A `before` or `after` hook: a closure that adds breadcrumbs to every trail.
pub type Hook = dyn for<'a> Fn(&mut Trail<'a>) -> Result<()> + Send + Sync;

/// The definitions and hooks that existed when a trail started, as PHP passes a copy of them to
/// its generator. A [`Generator`](crate::Generator) receives one.
#[derive(Clone, Default)]
pub struct Definitions {
    inner: Arc<Inner>,
}

#[derive(Clone, Default)]
struct Inner {
    definitions: std::collections::BTreeMap<String, Arc<Definition>>,
    before: Vec<Arc<Hook>>,
    after: Vec<Arc<Hook>>,
}

impl fmt::Debug for Definitions {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_list().entries(self.names()).finish()
    }
}

impl Definitions {
    /// No definitions.
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether a definition has the name.
    pub fn contains(&self, name: &str) -> bool {
        self.inner.definitions.contains_key(name)
    }

    /// The registered names, in lexical order.
    pub fn names(&self) -> Vec<String> {
        self.inner.definitions.keys().cloned().collect()
    }

    /// The `before` hooks, in registration order.
    pub fn before(&self) -> Vec<Arc<Hook>> {
        self.inner.before.clone()
    }

    /// The `after` hooks, in registration order.
    pub fn after(&self) -> Vec<Arc<Hook>> {
        self.inner.after.clone()
    }

    /// Runs the definition `name` on the trail.
    ///
    /// # Errors
    ///
    /// `Error::InvalidBreadcrumb` when no definition has the name, and whatever the definition
    /// returns.
    pub fn call(&self, name: &str, params: &Params<'_>, trail: &mut Trail<'_>) -> Result<()> {
        let definition = self.definition(name).ok_or_else(|| Error::InvalidBreadcrumb {
            name: name.to_owned(),
            route_bound: false,
        })?;
        definition(trail, params)
    }

    pub(crate) fn definition(&self, name: &str) -> Option<Arc<Definition>> {
        self.inner.definitions.get(name).cloned()
    }
}

/// The live registrations behind a `Breadcrumbs` handle. Reading takes a copy, and a definition
/// or hook always runs outside the lock, so a definition may register another one.
#[derive(Default)]
pub(crate) struct Registry {
    current: RwLock<Definitions>,
}

impl Registry {
    /// The definitions and hooks of this moment.
    pub(crate) fn snapshot(&self) -> Definitions {
        self.current
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    pub(crate) fn register(&self, name: &str, definition: Arc<Definition>) -> Result<()> {
        let mut current = self
            .current
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if current.contains(name) {
            return Err(Error::DuplicateBreadcrumb {
                name: name.to_owned(),
            });
        }
        Arc::make_mut(&mut current.inner)
            .definitions
            .insert(name.to_owned(), definition);
        Ok(())
    }

    pub(crate) fn add_before(&self, hook: Arc<Hook>) {
        let mut current = self
            .current
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Arc::make_mut(&mut current.inner).before.push(hook);
    }

    pub(crate) fn add_after(&self, hook: Arc<Hook>) {
        let mut current = self
            .current
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Arc::make_mut(&mut current.inner).after.push(hook);
    }
}
