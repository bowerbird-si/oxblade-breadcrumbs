# Plan: port diglactic/laravel-breadcrumbs 10.1.0 to Laravel for Rust and oxblade

Status: draft, awaiting the Codex plan review. Internal; not published on the docs site.

Upstream: `diglactic/laravel-breadcrumbs` v10.1.0, commit `64245821155ccfe721832898840408ee6136db31`, MIT.
Crate `oxblade-breadcrumbs`, Linear GIN-3257. Only this breadcrumbs API; no tabuna/breadcrumbs.

## What the PHP package does

- `Breadcrumbs::for($name, $callback)` registers a definition. `before()` and `after()` add callbacks that run
  around every trail.
- A definition receives a `Generator` (the `$trail`): `parent($name, ...$params)` calls another definition,
  `push($title, $url = null, $data = [])` appends a breadcrumb object (`title`, `url`, custom data merged,
  `title`/`url` overwriting data keys of the same name).
- `Manager::generate($name = null, ...$params)` returns the collection. With no name it is route-bound:
  `setCurrentRoute()` first, else the router's current route (`errors.404` when there is none), else
  `UnnamedRouteException` when the route has no name; parameters are the route parameters in parameter-name
  order.
- `view($view, $name, ...$params)` makes a view with `breadcrumbs`; `render()` uses `config('breadcrumbs.view')`
  (`ViewNotSetException` when empty). `exists()`, `current()` (last breadcrumb whose `current` data is not
  `false`), `setCurrentRoute()`, `clearCurrentRoute()`, macros.
- Three switches decide between an exception and an empty collection: `unnamed-route-exception`,
  `missing-route-bound-breadcrumb-exception`, `invalid-named-breadcrumb-exception` (all `true`).
- Exceptions: `DuplicateBreadcrumbException`, `InvalidBreadcrumbException` (with a route-bound flag),
  `UnnamedRouteException`, `ViewNotSetException`; Ignition solutions on each.
- Eight views in the `breadcrumbs::` namespace: bootstrap4, bootstrap5, bulma, foundation6, json-ld (PHP),
  materialize, tailwind, uikit. JSON-LD uses `Request::fullUrl()` when a URL is empty and `image` from data.
- The provider: deferred; merges config; singleton Manager; Generator binding; `breadcrumbs::` view namespace;
  publishes config and views; loads `config('breadcrumbs.files')` in `registerBreadcrumbs()`.

## Framework facts this plan rests on (laravel-rust 0.2.0, oxblade 0.2.0, oxblade-laravel 0.2.0)

- Routes have no names of their own: a route is identified by its handler's path, such as
  `app::http::handlers::posts::show`. `url::route` and MiniJinja's `route()` also accept an unambiguous `::`
  suffix of that path. Routes without a handler (view, redirect, Inertia) are described (`view about`).
- `Request::current_route()` gives `handler()`, `uri()`, `domain()`, `param(name)`, `params()` (domain first,
  then path, in URI order). It is only reachable from code that holds a `Request`.
- Nothing public lets synchronous code read the matched route during a view render: `Context` internals are not
  exported, and an `Engine`'s `Template` carries no route. `laravel::context::add_hidden` / `get_hidden` are
  public, synchronous and request-scoped.
- Bound models are not on the route; handlers get them through `Bound<T>` / `request.model()`.
- Packages embed views with `laravel::embed!` and register them with `app.views().namespace(..)`. An application
  overrides one in `resources/views/vendor/<namespace>/`.
- oxblade: helpers are synchronous (`Fn(&[Value]) -> Result<Value>`), function names in templates are joined
  with `::` and looked up as helper names (`str::limit`), lists have `is_empty()`, `loop.last` exists, `{{ }}`
  echoes a trusted `Value::html(..)` unescaped. Packages register helpers through
  `oxblade_laravel::register_blade_extensions` in a provider's `config` hook.

## Framework gaps to send to the orchestrator (generic wording, no package names)

1. Synchronous code that renders a view (a template helper in a custom engine) cannot read the matched route:
   no public accessor for the current route's handler and parameters from `Context`, and `Template` carries no
   route. Workaround here: the package's middleware stores handler, URI, method, parameters and full URL in a
   hidden context value.
2. `CurrentRoute` does not say whether the matched route has a handler (only its description text does), and
   carries no method list. Workaround here: a description with a space is a route without a handler; the
   request method stands in for the route's first method.

## Design

One crate `oxblade-breadcrumbs` (depends on `laravel-rust 0.2`, `oxblade 0.2`, `oxblade-laravel 0.2`).

### Core (no framework needed to test)

- `Breadcrumb { title: String, url: Option<String>, data: Map<String, Value> }`; its JSON form lists the data
  keys first, then `title`, `url` (PHP's `array_merge` order).
- `BreadcrumbParam`: object-safe trait with a blanket impl (`T: Serialize + 'static`), so a parameter keeps its
  type for Rust callers and its JSON for templates. `Params<'a> = &[&'a dyn BreadcrumbParam]` with typed
  accessors (`typed::<T>(i)`, `string(i)`, `value(i)`).
- `Trail<'_>`: `push(title)`, `push_link(title, url)`, `push_with(title, url, data)` (PHP `push` with its
  optional arguments), `parent(name, params)`. Each returns `&mut Self` or an error, so calls chain.
- `Generator` trait (`generate(definitions, name, params)`) with the default implementation that runs the
  `before` callbacks, the definition and the `after` callbacks (PHP's `generator-class`).
- `Definitions`: `for`, `before`, `after`. `for` on a used name fails. Generation takes one snapshot, so a
  definition registered while a trail is being generated is not visible to `parent()` in that run (as in PHP).

### Laravel integration

- `Breadcrumbs`: the handle apps use (the PHP `Manager`). `for`, `before`, `after`, `exists`, `generate`,
  `view`, `render`, `current`, `set_current_route`, `clear_current_route`, `replace_generator`. Registered in
  the container by the provider.
- `BreadcrumbsConfig` (a `Config` section with defaults): `view` (`breadcrumbs::bootstrap5`) and the three
  exception switches. Read at each call, as PHP reads `config()` each time.
- `Error` (non-exhaustive): duplicate, invalid (with the route-bound flag), unnamed route, view not set,
  parent depth limit, callback failure, framework failure. Messages match PHP where the text still fits.
- Route-bound detection: a package middleware (`web` group by default) stores `{ handler, uri, method, params,
  full_url }` in a hidden context value. `set_current_route` stores its override the same way, so it lasts for
  the request. A definition matches the current route when its name equals the handler path or ends it after a
  `::` boundary; the longest match wins. Parameters are the route's parameters as strings.
- Templates: `resources/views/*.blade.html`, translated from the PHP views with a provenance comment, embedded
  with `laravel::embed!`, registered as `breadcrumbs::*`. JSON-LD is an oxblade view that calls a package
  helper, which builds the document with PHP's `json_encode` escaping.
- Template helpers: `breadcrumbs::render`, `breadcrumbs::view`, `breadcrumbs::generate`, `breadcrumbs::exists`,
  `breadcrumbs::current`, `breadcrumbs::json_ld` (the PHP facade, in templates).

## Differences from PHP (to record as `diverged` rows)

- JSON-LD writes `<` and `>` as `\u003C` and `\u003E` (PHP's `JSON_HEX_TAG`), so a title cannot end the
  script element. PHP writes them raw.
- A parent cycle stops with an error at a depth limit; PHP runs until it runs out of memory.
- Route model binding: route-bound definitions get the route's string parameters; a bound model is passed
  explicitly.
- Definitions are synchronous Rust closures registered in a provider; there are no files to load
  (`config('breadcrumbs.files')`), no class to subclass (`manager-class`, `registerBreadcrumbs()`), no
  `vendor:publish` (application config and `resources/views/vendor/breadcrumbs` replace it), no macros and no
  Ignition solutions.
- `ViewNotSet` names the config setting instead of `config/breadcrumbs.php`.

## Build order

1. The oracle: `conformance/php` with Laravel 13 and the package; cases for every ability; fixtures generated in
   the pinned image.
2. Core, the provider, the middleware, one real route-bound flow end to end with the Bootstrap 5 view.
3. The other views byte for byte, the exceptions and switches, the template helpers, JSON-LD.
4. Coverage matrix, README (Opus for prose), docs, threat model, fuzz target for the JSON-LD encoder.
5. Release audits (Codex sol, Codex astra), release 0.1.0.
