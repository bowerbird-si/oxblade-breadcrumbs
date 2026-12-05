# Plan: port diglactic/laravel-breadcrumbs 10.1.0 to Laravel for Rust and oxblade

Status: draft for the Codex plan review. Internal; not published on the docs site.

Upstream: `diglactic/laravel-breadcrumbs` v10.1.0, commit `64245821155ccfe721832898840408ee6136db31`, MIT
(translation allowed; `NOTICE` keeps its licence). Crate `oxblade-breadcrumbs`, Linear GIN-3257.
Only this breadcrumbs API; no tabuna/breadcrumbs. No Go port.

## 1. What the PHP package does

- `Breadcrumbs::for($name, $callback)` registers a definition; a used name throws
  `DuplicateBreadcrumbException`. `before()` and `after()` register callbacks that run around every trail.
- A definition receives a `Generator` (the `$trail`): `parent($name, ...$params)` calls another definition,
  `push($title, $url = null, $data = [])` appends an object with `title`, `url` and the custom data merged
  before them (`title` and `url` overwrite data keys of the same name). Both return the generator, so calls chain.
- `Manager::generate($name = null, ...$params)` returns the collection. Without a name it is route-bound:
  `setCurrentRoute()` first, else the router's current route (`errors.404` when there is none), else
  `UnnamedRouteException` when the route has no name. Parameters are the route's parameters in parameter-name
  order (domain parameters first), after route model binding.
- `view($view, $name, ...$params)` makes a view with `breadcrumbs`; `render()` uses `config('breadcrumbs.view')`
  and throws `ViewNotSetException` when it is empty. `exists()`, `current()` (last breadcrumb whose `current`
  data is not `false`), `setCurrentRoute()`, `clearCurrentRoute()`, macros.
- Three switches choose between an exception and an empty collection: `unnamed-route-exception`,
  `missing-route-bound-breadcrumb-exception`, `invalid-named-breadcrumb-exception` (all `true`).
- Exceptions: `DuplicateBreadcrumbException`, `InvalidBreadcrumbException` (with a route-bound flag),
  `UnnamedRouteException`, `ViewNotSetException`, all on `BaseException`; each offers an Ignition solution.
- Eight views in the `breadcrumbs::` namespace: bootstrap4, bootstrap5, bulma, foundation6, json-ld (a PHP
  view), materialize, tailwind, uikit. JSON-LD uses `Request::fullUrl()` when a URL is falsy and `image` from data.
- The provider: deferred; merges config; singleton Manager; Generator binding; the `breadcrumbs::` view
  namespace; publishes config and views; loads `config('breadcrumbs.files')` in `registerBreadcrumbs()`.
- In Blade, `{{ Breadcrumbs::render(..) }}` prints the view's HTML unescaped (it is `Htmlable`).

## 2. Verified framework facts (laravel-rust 0.2.0, oxblade 0.3.0, oxblade-laravel 0.3.0)

Probed in this crate before writing this plan.

- Routes have no names of their own. A route is identified by its handler's path (`app::http::handlers::posts::show`);
  `url::route` and MiniJinja's `route()` also accept an unambiguous `::` suffix. A route without a handler is
  described: `view contact`, `redirect 302 Found → /new`. Handler paths never contain a space.
- `Request::current_route()` gives `handler()`, `uri()` (the pattern), `domain()`, `params()`: names and string
  values, domain parameters first, then path parameters in URI order. An optional parameter the request left out
  is absent. Bound models are not on the route.
- Synchronous code that renders a view cannot read the matched route: `Context` internals are not exported and a
  view `Engine` gets no route. `laravel::context::add_hidden` / `get_hidden` are public, synchronous and scoped to
  the request. A middleware in the `web` group sees `current_route()`; it does not run for a 404, a 405, or routes
  registered outside every group.
- `request.full_url()` gives `http://localhost/posts/7/edit`, with the query string when there is one.
- A package embeds views with `laravel::embed!` and registers them with `app.views().namespace(..)` from its
  provider's `register`. An application overrides one in `resources/views/vendor/<namespace>/`.
- oxblade: helpers are synchronous (`Fn(&[Value]) -> Result<Value>`); a function name in a template is joined with
  `::` and looked up as a helper (`str::limit`), so `breadcrumbs::render(..)` can be a registered helper. Lists
  have `is_empty()`, `loop.last` exists, `php::boolval` gives PHP truthiness, and `{{ }}` prints a trusted
  `Value::html(..)` as is. A helper can render a view with `laravel::view::view(..).render()` while another view
  is rendering. `helper_with_signature` declares a helper's types to `blade:check`.
- Packages register helpers with `oxblade_laravel::register_blade_extensions` in the provider's `config` hook;
  `app.instance(..)` and `Container::resolve::<T>()` share the handle with application providers.

## 3. Framework gaps (sent to the orchestrator, generic wording)

1. Synchronous code that renders a view (a template helper in a custom engine) cannot read the matched route.
   Workaround: the package's middleware stores handler, URI, method, parameters and full URL in a hidden context value.
2. `CurrentRoute` does not say whether the route has a handler, nor list its methods. Workaround: a description
   with a space is a route without a handler; the request method stands in for the route's first method.
3. Bound models are not on `CurrentRoute`. Workaround: pass the model to `render` explicitly.

## 4. Design

One crate `oxblade-breadcrumbs`: `laravel-rust = { version = "0.2", default-features = false }`, `oxblade = "0.3"`,
`oxblade-laravel = "0.3"`, `serde`, `serde_json` (`preserve_order`). Framework-free logic is tested without an app;
nothing needs a second crate.

### 4.1 Core

```rust
pub struct Breadcrumb { pub title: String, pub url: Option<String>, pub data: Map<String, Value> }
```
Its JSON form lists the data keys first, then `title`, `url` (PHP's `array_merge` order), so a template reads
`breadcrumb.title`, `breadcrumb.url` and `breadcrumb.icon`.

```rust
pub trait BreadcrumbParam: private::Sealed { /* as_any, to_json */ }   // blanket impl for T: Serialize + 'static
pub type Params<'a> = &'a [&'a dyn BreadcrumbParam];
```
A parameter keeps its type for Rust callers (`params.typed::<Post>(0)?` borrows it) and its JSON for templates
(`params.value(0)?`, `params.string(0)?`). Callers write `&[&post]`, `&[&"1"]`, `&[]`.

```rust
pub struct Trail<'a> { .. }            // PHP's Generator, as the callbacks see it
trail.push("About");                                    // push($title)
trail.push_link("Home", "/");                           // push($title, $url)
trail.push_with("Home", Some("/"), [("icon", json!("home.png"))]);   // push($title, $url, $data)
trail.parent("home", &[])?;                             // parent($name, ...$params)
```
`push*` return `&mut Self` and cannot fail; `parent` returns `Result<&mut Self>` (`InvalidBreadcrumb` when the name
is not registered). `data` keys `title` and `url` are overwritten by the arguments.

```rust
type Definition = dyn for<'a, 'p> Fn(&mut Trail<'a>, Params<'p>) -> Result<()> + Send + Sync;
pub trait Generator: Send + Sync {
    fn generate(&self, definitions: &Definitions, name: &str, params: Params<'_>) -> Result<Vec<Breadcrumb>>;
}
```
`TrailGenerator` is the default: the `before` callbacks, the definition, the `after` callbacks, each on one
`Trail`. `Definitions` holds `for`, `before`, `after` behind a copy-on-write `Arc`, so a definition registered while
a trail is being generated is not visible to `parent()` in that run, as in PHP (the generator receives a copy).

A parent chain deeper than 32 fails with `Error::RecursionLimit`. PHP recurses until it runs out of memory.

### 4.2 Laravel integration

```rust
pub struct Breadcrumbs { definitions, generator: Arc<dyn Generator>, .. }   // cheap to clone; PHP's Manager
breadcrumbs.for_("post", |trail, params| { .. })?;      // Breadcrumbs::for; `for` is a Rust keyword
breadcrumbs.before(..);  breadcrumbs.after(..);
breadcrumbs.exists("post")                              // bool; None for the current route, as PHP's null
breadcrumbs.generate("post", &[&post])?                // Vec<Breadcrumb>; None for the current route
breadcrumbs.view("partials.breadcrumbs", "post", &[&post])?;   // laravel::view::View
breadcrumbs.render("post", &[&post])?;                 // the configured view
breadcrumbs.current()?                                 // Option<Breadcrumb>
breadcrumbs.set_current_route("post", &[&post]);  breadcrumbs.clear_current_route();
breadcrumbs.replace_generator(Arc::new(MyGenerator));
```
`name` is `impl Into<Option<&str>>`, so `"post"` names a definition and `None` is route-bound.

- `BreadcrumbsConfig` is a `Config` section the provider defaults and the application overrides: `view`
  (`breadcrumbs::bootstrap5`) and the three switches. It is read at each call, as PHP reads `config()` each time.
- `Error` is `#[non_exhaustive]`: `DuplicateBreadcrumb { name }`, `InvalidBreadcrumb { name, route_bound }`,
  `UnnamedRoute { method, uri }`, `ViewNotSet`, `RecursionLimit`, `MissingParameter { index }`,
  `WrongParameter { index }`, `Callback(Box<dyn Error + Send + Sync>)`, `Framework(laravel::Error)`, `Encode`.
  Messages are PHP's: `Breadcrumb name "x" has already been registered`,
  `Breadcrumb not found with name "x"`, `The current route (GET /blog) is not named`.
- Route-bound detection: the provider appends `ShareCurrentRoute` to the `web` group. The middleware stores
  handler, URI pattern, method, parameters and full URL in a hidden context value; `share_current_route(&request)`
  does the same from a handler. The current name is the handler path when it has no space, else the route is
  unnamed. A definition matches the current route when its name equals the handler path or ends it after a `::`
  boundary; the longest match wins. Parameters are the route's, in parameter-name order, with `null` where an
  optional parameter is absent. `set_current_route` stores its name and parameters the same way, so the override
  lasts for the request (PHP keeps it until cleared). Without a captured route the name is `errors.404`.
- Views: `resources/views/*.blade.html`, translated from the PHP views with a provenance comment, embedded with
  `laravel::embed!`, registered as `breadcrumbs::*`. `view()` passes `breadcrumbs` to the application's view.
- JSON-LD: `json_ld(&[Breadcrumb], full_url)` builds the document with PHP's `json_encode` escaping (escaping
- JSON-LD: `json_ld(&[Breadcrumb], full_url)` builds the document with PHP's `json_encode` escaping (escaping
  `/`, control characters and non-ASCII as PHP does), except that `<` and `>` become `\u003C` and `\u003E`. It is
  also a template helper that reads the captured full URL (`http://localhost` outside a request). The view is one
  oxblade line calling it.
  URL (`http://localhost` outside a request). The view is one oxblade line calling it.
- Template helpers: `breadcrumbs::render([name, params..])` and `breadcrumbs::view(view, [name, params..])` return
  trusted HTML, `breadcrumbs::generate` the list, `breadcrumbs::exists` a bool, `breadcrumbs::current` the object
  or null, `breadcrumbs::json_ld(breadcrumbs)` trusted HTML. Each declares a checker signature.

## 5. Differences from PHP (`diverged` rows)

| Row | Difference | Reason |
| --- | --- | --- |
| `view.json-ld.script-escaping` | `<` and `>` are written as `\u003C` and `\u003E` (PHP's `JSON_HEX_TAG`) | PHP's output lets a title end the `script` element |
| `generator.recursion` | A parent cycle stops with an error at depth 32 | PHP runs until it runs out of memory; Rust would overflow the stack |
| `route-bound.model-binding` | Route-bound definitions get string parameters | Bound models are not on the route; pass the model explicitly |
| `manager.macros` | No macros, `mixin`, `hasMacro`, `flushMacros` | Rust has no dynamic method dispatch; write a function |
| `exception.ignition-solutions` | No Ignition solutions | Laravel for Rust has no Ignition |
| `config.files` | No definition files | Definitions are Rust code registered in a provider |
| `provider.deferred` | Nothing is loaded lazily | Same |
| `provider.register-breadcrumbs`, `provider.custom-child`, `config.manager-class` | No provider subclass and no Manager subclass | Rust has no subclassing; `Definitions` and `replace_generator` are the extension points |
| `provider.publish-config`, `provider.publish-views` | No `vendor:publish` | Application configuration and `resources/views/vendor/breadcrumbs` replace it |

`ViewNotSet` says `Breadcrumbs view not specified (set the breadcrumbs view)` instead of naming `config/breadcrumbs.php`.

## 6. Coverage matrix (`parity.toml`)

Core: `manager.for`, `manager.generate`, `manager.render`, `manager.view`, `manager.exists`, `manager.current`,
`generator.push`, `generator.parent`, `generator.generate`, `config.view`, the three switches, the four exceptions,
`view.bootstrap5`, `view.tailwind`, `view.json-ld`, `route-bound.render`, `route-bound.errors-404`, `provider.views`.

| Group | Rows | Plan |
| --- | --- | --- |
| Manager | `for`, `before`, `after`, `exists`, `generate`, `view`, `render`, `current`, `set-current-route`, `clear-current-route`, `get-current-route` | covered |
| Manager | `macros` | diverged |
| Generator | `generate`, `parent`, `push`, `breadcrumb-object` | covered |
| Exceptions | `duplicate`, `invalid`, `unnamed-route`, `view-not-set`, `base` | covered |
| Exceptions | `ignition-solutions` | diverged |
| Config | `view`, `unnamed-route-exception`, `missing-route-bound-breadcrumb-exception`, `invalid-named-breadcrumb-exception`, `generator-class` | covered |
| Config | `files`, `manager-class` | diverged |
| Provider | `register`, `views`, `other-package` | covered |
| Provider | `deferred`, `publish-config`, `publish-views`, `register-breadcrumbs`, `custom-child` | diverged |
| Views | `bootstrap4`, `bootstrap5`, `bulma`, `foundation6`, `json-ld`, `materialize`, `tailwind`, `uikit` | covered, byte for byte |
| Views | `json-ld.script-escaping` | diverged |
| Route-bound | `render`, `errors-404` | covered |
52 rows: 40 covered, 12 diverged, 0 planned. Level `full`.
| Generator | `recursion` | diverged |
| Facade | `static-access` (the `Breadcrumbs` handle and the `breadcrumbs::` template helpers) | covered |
| Blade | `output` (a page view prints the trail unescaped) | covered |

53 rows: 38 covered, 15 diverged, 0 planned. Level `full`.

## 7. Oracle

`conformance/php` is a Composer project pinning `diglactic/laravel-breadcrumbs` 10.1.0 and Laravel 13, bootstrapped
by hand (no Testbench): a base path with `config/` files, the package provider in `app.providers`, the `Breadcrumbs`
alias in `app.aliases`, named routes, and requests dispatched through the HTTP kernel with an exception handler that
rethrows. Fixtures record outputs only: the collection as JSON, rendered HTML byte for byte, exception class and
message, config values. The upstream's templates, test views and test classes are never copied into the repository.

Groups and cases:

- `generate`: home; four levels with parents; no URL; custom data; `title`/`url` in data overwritten; before and
  after; repeated push; recursive call; chained calls; two parameters; current flag; missing name, missing parent,
  each with its switch off; `current()` with and without an ignored breadcrumb; `exists`.
- `render`: eight views × empty, one without URL, the upstream test shape (link, no URL, last with URL), escaping
  (`<b>&"'`, a URL with a query string), falsy URLs (`""`, `"0"`), five levels. JSON-LD with and without `image`,
  with unicode, slashes, quotes, newlines and `</script>` in titles, outside a request.
- `route-bound`: render, generate, a custom view, `exists` for existing, missing and unnamed routes, the 404 page,
  missing and unnamed with each switch on and off, two parameters, optional parameters, a domain parameter,
  a bound model, before/after with `?page=2`, `current()`.
- `exceptions`, `config` (defaults, runtime view change, custom generator, custom manager, single and multiple
  files, empty files, missing default file, deferred loading), `provider` (view namespace, a second package's
  provider, a child provider), `blade` (a page view and a section).

Rust tests compare against these fixtures and print the case id on failure.

## 8. Security

`security_sensitive = true`: titles, URLs and custom data often come from route parameters and users, and the
package encodes them itself into JSON inside a `script` element. `design/threat-model.md` before the first feature;
one fuzz target for the JSON-LD encoder with a committed corpus. The Blade views escape with `{{ }}`; URL schemes
are the application's to validate, as in PHP (documented).

## 9. Build order

1. Oracle: cases, generator, fixtures in the pinned image.
2. Core, the provider, the middleware, one route-bound flow with Bootstrap 5, end to end.
3. The other views, exceptions and switches, template helpers, JSON-LD.
4. Matrix, docs, README (Opus for prose), threat model, fuzz target. `kit ci` green.
5. Release audits (Codex sol, Codex astra), release 0.1.0, docs listing, tracker entry.
