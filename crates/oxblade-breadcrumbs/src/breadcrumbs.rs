use std::sync::Arc;

use laravel::context::Context;
use serde_json::{Value, json};

use crate::{Definitions, Error, Generator, Params, Trail, TrailGenerator, route};

/// The package's configuration: PHP's `config/breadcrumbs.php`.
///
/// The provider registers the defaults as a `Config` section; an application replaces them in
/// its own configuration:
///
/// ```no_run
/// # use oxblade_breadcrumbs::BreadcrumbsConfig;
/// # fn configure(app: &mut laravel::Application) {
/// let mut config = BreadcrumbsConfig::default();
/// config.view = "partials.breadcrumbs".to_owned();
/// // In `with_config(|config, _| config.set(config))`, before the application boots.
/// # let _ = (app, config);
/// # }
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BreadcrumbsConfig {
    /// The view `render` uses: PHP's `breadcrumbs.view`.
    pub view: String,
    /// Whether a route-bound call on a route without a name fails: PHP's
    /// `breadcrumbs.unnamed-route-exception`. Off, it returns no breadcrumbs.
    pub unnamed_route_exception: bool,
    /// Whether a route-bound call fails when no definition matches the route: PHP's
    /// `breadcrumbs.missing-route-bound-breadcrumb-exception`. Off, it returns no breadcrumbs.
    pub missing_route_bound_breadcrumb_exception: bool,
    /// Whether a call with a name fails when no definition has it: PHP's
    /// `breadcrumbs.invalid-named-breadcrumb-exception`. Off, it returns no breadcrumbs.
    pub invalid_named_breadcrumb_exception: bool,
}

impl Default for BreadcrumbsConfig {
    fn default() -> Self {
        Self {
            view: "breadcrumbs::bootstrap5".to_owned(),
            unnamed_route_exception: true,
            missing_route_bound_breadcrumb_exception: true,
            invalid_named_breadcrumb_exception: true,
        }
    }
}

impl BreadcrumbsConfig {
    /// The application's configuration, or the defaults outside an application.
    pub fn current() -> Self {
        Context::current()
            .and_then(|_| laravel::config().get::<Self>().cloned())
            .unwrap_or_default()
    }
}

/// The registry of an application's breadcrumbs: PHP's `Manager`, reached in PHP through the
/// `Breadcrumbs` facade.
///
/// The provider registers one in the container, so a handler takes it as `Inject<Breadcrumbs>`
/// and an application provider resolves it in `boot`:
///
/// ```no_run
/// # use oxblade_breadcrumbs::{Breadcrumbs, Params};
/// # async fn boot(app: &laravel::container::Container) -> laravel::Result<()> {
/// let breadcrumbs = app.resolve::<Breadcrumbs>().await?;
/// breadcrumbs.for_("home", |trail, _params| {
///     trail.push_link("Home", "/");
///     Ok(())
/// })?;
/// # Ok(())
/// # }
/// ```
///
/// A clone shares the definitions, the hooks and the generator.
#[derive(Clone)]
pub struct Breadcrumbs {
    registry: Arc<crate::registry::Registry>,
    generator: Arc<dyn Generator>,
}

impl Default for Breadcrumbs {
    fn default() -> Self {
        Self::new()
    }
}

impl Breadcrumbs {
    /// An empty registry with the default generator.
    pub fn new() -> Self {
        Self::with_generator(Arc::new(TrailGenerator))
    }

    /// An empty registry with another generator: PHP's `breadcrumbs.generator-class`.
    pub fn with_generator(generator: Arc<dyn Generator>) -> Self {
        Self {
            registry: Default::default(),
            generator,
        }
    }

    /// Registers the definition of a page: PHP `Breadcrumbs::for($name, $callback)`.
    ///
    /// A definition adds the page's breadcrumb after its parents', with [`Trail`].
    ///
    /// # Errors
    ///
    /// `Error::DuplicateBreadcrumb` when the name is registered already.
    pub fn for_(
        &self,
        name: &str,
        definition: impl Fn(&mut Trail<'_>, &Params<'_>) -> Result<(), Error> + Send + Sync + 'static,
    ) -> Result<(), Error> {
        self.registry.register(name, Arc::new(definition))
    }

    /// Registers a hook that runs before every trail: PHP `Breadcrumbs::before($callback)`.
    pub fn before(&self, hook: impl Fn(&mut Trail<'_>) -> Result<(), Error> + Send + Sync + 'static) {
        self.registry.add_before(Arc::new(hook));
    }

    /// Registers a hook that runs after every trail: PHP `Breadcrumbs::after($callback)`.
    pub fn after(&self, hook: impl Fn(&mut Trail<'_>) -> Result<(), Error> + Send + Sync + 'static) {
        self.registry.add_after(Arc::new(hook));
    }

    /// The definitions and hooks of this moment.
    pub fn definitions(&self) -> Definitions {
        self.registry.snapshot()
    }

    /// Whether a definition has the name: PHP `Breadcrumbs::exists($name)`.
    ///
    /// `None` takes the name from the current route. A request that matched no route, or a route
    /// without a name, has none, whatever the configuration says.
    pub fn exists(&self, name: Option<&str>) -> bool {
        match name {
            Some(name) => self.definitions().contains(name),
            None => {
                let definitions = self.registry.snapshot();
                match route::current(&definitions) {
                    Ok(current) => definitions.contains(&definition_name(&definitions, &current)),
                    Err(_) => false,
                }
            }
        }
    }

    /// Builds a trail: PHP `Breadcrumbs::generate($name, ...$params)`.
    ///
    /// `None` takes the name and the parameters from the current route, and discards `params`.
    ///
    /// # Errors
    ///
    /// `Error::InvalidBreadcrumb` when no definition has the name, a parent's name or the
    /// route's, unless the matching switch in [`BreadcrumbsConfig`] is off; `Error::UnnamedRoute`
    /// for a route without a name, unless `unnamed_route_exception` is off; and whatever a
    /// definition returns.
    pub fn generate(&self, name: Option<&str>, params: &[Value]) -> Result<Vec<crate::Breadcrumb>, Error> {
        // One snapshot gives the current route its definition and builds the trail: a definition
        // registered meanwhile cannot name a definition the generator does not have.
        let definitions = self.registry.snapshot();
        let (name, params, route_bound) = match name {
            Some(name) => (name.to_owned(), params.to_vec(), false),
            None => match route::current(&definitions) {
                Ok(current) => {
                    let name = definition_name(&definitions, &current);
                    (name, current.params, true)
                }
                Err(error @ Error::UnnamedRoute { .. }) => {
                    return if BreadcrumbsConfig::current().unnamed_route_exception {
                        Err(error)
                    } else {
                        Ok(Vec::new())
                    };
                }
                Err(error) => return Err(error),
            },
        };
        match self
            .generator
            .generate(&definitions, &name, &Params::new(&params))
        {
            Ok(crumbs) => Ok(crumbs),
            Err(Error::InvalidBreadcrumb { name, .. }) => self.missing(name, route_bound),
            Err(error) => Err(error),
        }
    }

    /// Makes a view of a trail: PHP `Breadcrumbs::view($view, $name, ...$params)`.
    ///
    /// The view receives `breadcrumbs`.
    ///
    /// # Errors
    ///
    /// What [`generate`](Self::generate) returns.
    pub fn view(
        &self,
        view: &str,
        name: Option<&str>,
        params: &[Value],
    ) -> Result<laravel::view::View, Error> {
        let breadcrumbs = self.generate(name, params)?;
        Ok(laravel::view::view(view, json!({ "breadcrumbs": breadcrumbs })))
    }

    /// Makes a view of a trail with the configured view: PHP `Breadcrumbs::render($name, ...$params)`.
    ///
    /// # Errors
    ///
    /// `Error::ViewNotSet` when no view is configured, then what [`view`](Self::view) returns.
    pub fn render(&self, name: Option<&str>, params: &[Value]) -> Result<laravel::view::View, Error> {
        let view = BreadcrumbsConfig::current().view;
        if view.is_empty() || view == "0" {
            return Err(Error::ViewNotSet);
        }
        self.view(&view, name, params)
    }

    /// The last breadcrumb that is the current page: PHP `Breadcrumbs::current()`.
    ///
    /// That is the last breadcrumb whose `current` data is not `false`.
    ///
    /// # Errors
    ///
    /// What [`generate`](Self::generate) returns for the current route.
    pub fn current(&self) -> Result<Option<crate::Breadcrumb>, Error> {
        let crumbs = self.generate(None, &[])?;
        Ok(crumbs
            .into_iter()
            .rev()
            .find(|crumb| crumb.data.get("current") != Some(&Value::Bool(false))))
    }

    /// Overrides the current route for the rest of the web request: PHP
    /// `Breadcrumbs::setCurrentRoute($name, ...$params)`. The name is looked up as it is given.
    /// In a command, a job or outside a request, it does nothing: the override is read in a web
    /// request only.
    pub fn set_current_route(&self, name: &str, params: &[Value]) {
        route::set_current(name, params);
    }

    /// Removes the override of [`set_current_route`](Self::set_current_route): PHP
    /// `Breadcrumbs::clearCurrentRoute()`.
    pub fn clear_current_route(&self) {
        route::clear_current();
    }

    /// What a missing name does: PHP fails, or returns no breadcrumbs when the switch is off.
    fn missing(&self, name: String, route_bound: bool) -> Result<Vec<crate::Breadcrumb>, Error> {
        let config = BreadcrumbsConfig::current();
        let fail = if route_bound {
            config.missing_route_bound_breadcrumb_exception
        } else {
            config.invalid_named_breadcrumb_exception
        };
        if fail {
            Err(Error::InvalidBreadcrumb { name, route_bound })
        } else {
            Ok(Vec::new())
        }
    }
}

/// The definition a route-bound call looks up: the override's name as it is, as PHP looks
/// up what `setCurrentRoute` gave, or the definition the handler's path names in `definitions`.
fn definition_name(definitions: &Definitions, current: &route::Current) -> String {
    if current.exact {
        current.name.clone()
    } else {
        bound_name(definitions, &current.name).unwrap_or_else(|| current.name.clone())
    }
}

/// The definition a route's handler path names in `definitions`: the definition with the
/// handler's full path, or else the longest one whose name ends the path after a `::` and keeps
/// a `::` of its own. `photos::show` names the handler `show` of a module `photos`; `show` on
/// its own names nothing, as it is for calls that name their trail.
pub(crate) fn bound_name(definitions: &Definitions, handler: &str) -> Option<String> {
    if definitions.contains(handler) {
        return Some(handler.to_owned());
    }
    let mut cuts = handler.match_indices("::").map(|(index, _)| index).peekable();
    while let Some(index) = cuts.next() {
        // The last `::` leaves a bare name, which is never bound to a route.
        if cuts.peek().is_none() {
            break;
        }
        let candidate = &handler[index + 2..];
        if definitions.contains(candidate) {
            return Some(candidate.to_owned());
        }
    }
    None
}
