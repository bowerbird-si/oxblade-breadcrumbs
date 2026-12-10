# Plan: port diglactic/laravel-breadcrumbs 10.1.0 to Laravel for Rust and oxblade

Status: second draft, after the Codex `gpt-6.2-sol` review (verdict: build after the listed changes; every finding
is folded in below). Internal; not published on the docs site.

Upstream: `diglactic/laravel-breadcrumbs` v10.1.0, commit `64245821155ccfe721832898840408ee6136db31`, MIT
(translation allowed; `NOTICE` keeps its licence). Crate `oxblade-breadcrumbs`, Linear GIN-3257.
Only this breadcrumbs API; no tabuna/breadcrumbs. No Go port.

## 1. What the PHP package does

- `Breadcrumbs::for($name, $callback)` registers a definition; a used name throws `DuplicateBreadcrumbException`.
  `before()` and `after()` register callbacks that run around every trail.
- A definition receives a `Generator` (the `$trail`): `parent($name, ...$params)` calls another definition,
  `push($title, $url = null, $data = [])` appends an object with `title`, `url` and the custom data. `array_merge`
  keeps a data key's position when `title` or `url` overwrites it, and drops integer keys. Both methods return the
  generator, so calls chain.
- `generate($name = null, ...$params)` returns the collection. Without a name it is route-bound and the passed
  parameters are discarded: `setCurrentRoute()` first, else the router's current route (`errors.404` when there is
  none), else `UnnamedRouteException` for a route without a name. Parameters are the route's declared parameter
  names in order (domain first), reading each value, so an absent optional parameter is `null`.
- Manager semantics: `before` runs even when the root name is missing; a missing ancestor uses the switch of the
  original call and discards the partial trail when suppressed; `exists(null)` is `false` for an unnamed route
  whatever the switches and runs no callback; `current()` skips only a boolean `false`; `render()` checks the
  configured view with PHP truthiness (`""` and `"0"` throw `ViewNotSetException`) before generating anything.
- `view($view, $name, ...$params)` makes a view with `breadcrumbs`. `current()`, `setCurrentRoute()`,
  `clearCurrentRoute()`, and the `Macroable` operations `macro`, `mixin`, `hasMacro`, `flushMacros`.
- Three switches choose between an exception and an empty collection: `unnamed-route-exception`,
  `missing-route-bound-breadcrumb-exception`, `invalid-named-breadcrumb-exception` (all `true`). Seven config keys
  in all: also `view` (`breadcrumbs::bootstrap5`), `files` (`routes/breadcrumbs.php`), `manager-class`,
  `generator-class`.
- Exceptions on `BaseException`: duplicate, invalid (with a route-bound flag), unnamed route, view not set; each
  offers an Ignition solution.
- Eight views in `breadcrumbs::`: bootstrap4, bootstrap5, bulma, foundation6, json-ld (a PHP view), materialize,
  tailwind, uikit. JSON-LD uses `Request::fullUrl()` when a URL is PHP-falsy and `image` from data.
- The provider is deferred (`provides()` names the Manager), merges config, binds the Manager singleton and a
  replaceable Generator, registers the `breadcrumbs::` namespace, publishes config and views under the tags
  `breadcrumbs-config` and `breadcrumbs-views`, and loads `files` (a string or a list; empty disables; the default
  file is skipped when missing). Composer's `extra.laravel` supplies the provider and the `Breadcrumbs` alias.
- In Blade, `{{ Breadcrumbs::render(..) }}` prints the view's HTML unescaped.

## 2. Verified framework facts (laravel-rust 0.2.0, oxblade 0.3.2, oxblade-laravel 0.3.2)

Probed in this crate before this plan.

- A route is identified by its handler's path (`app::http::handlers::posts::show`). One handler can serve several
  routes. A route without a handler is described with a space in it: `view contact`,
  `redirect 302 Found → /new`. Handler paths never contain a space. A fallback has a handler.
- `Request::current_route()` gives `handler()`, `uri()` (the pattern), `domain()`, `params()`: supplied values only,
  domain parameters first (lower-cased by the framework), then path parameters. Bound models are not on the route.
- Route patterns: `{name}`, `{name:field}`, a trailing `{name?}`, `{*wildcard}`; text may precede a placeholder in a
  segment (`post-{id}`); a placeholder ends its segment; `{{` and `}}` are literal braces. A domain pattern has
  `{name}` labels. Only trailing parameters may be optional.
- Synchronous code that renders a view cannot read the matched route through a supported call: `Context` exports
  only `current()`, `scope()` and `is_request()`; a view `Engine` gets no route. `laravel::context::add_hidden` /
  `get_hidden` are public, synchronous and scoped to the context, and `get_hidden` panics outside an application.
- Hidden context values are copied into queue job payloads, so a worker sees the values of the request that
  dispatched the job.
- Middleware in the `web` group sees `current_route()`. It does not run for a 404, a 405, or routes registered
  outside every group, and not when an earlier middleware ends the request.
- `request.full_url()` gives `http://localhost/posts/7/edit`, with the query string when there is one. There is no
  public synchronous accessor for the current request's URL.
- A package embeds views with `laravel::embed!` and registers them with `app.views().namespace(..)`. An application
  overrides one in `resources/views/vendor/<namespace>/`.
- `Container::resolve` is async. `app.instance(..)` in a provider's `register` shares a handle with application
  providers (`boot`, `Inject<T>`), never with a synchronous template callback.
- Each `Engine::render` call gets a fresh render budget, so a helper that renders a view re-enters the engine
  without inheriting the outer limits. A directive that forwards its request through
  `render_view_with_request` recurses until the stack overflows in a debug build, before `Limits::depth`
  (64) stops it (probed on 0.3.2, and again on 0.5.2: a limit of 16 ends with the depth error, 24 overflows
  the 8 MiB of a test thread). That is bowerbird-si/oxblade#179; the package bounds nesting itself at 8.
- oxblade: helpers are synchronous (`Fn(&[Value]) -> Result<Value>`); a function name in a template is looked up
  as a helper after its parts are joined with `::`. Lists have `is_empty()`, `loop.last` exists, `php::boolval`
  gives PHP truthiness, and `{{ }}` prints a trusted `Value::html(..)` as is. `oxblade::encode::json` is PHP's
  `json_encode` with `JsonFlags`. `helper_with_signature` and `directive_fn_with_signature` declare types to
  `blade:check`.

## 3. Framework gaps (sent to the orchestrator, generic wording)

1. A view `Engine` and its helpers cannot read the matched route synchronously through a supported call.
2. `CurrentRoute` neither says whether the route has a handler nor lists its methods.
3. Already-bound models are not reachable synchronously without naming their type.

## 4. Design

One crate `oxblade-breadcrumbs`: `laravel-rust = { version = "0.2", default-features = false }`, `oxblade = "0.3"`,
`oxblade-laravel = "0.3"`, `serde`, `serde_json` (`preserve_order`).

### 4.1 Core (tested without an application)

- `Breadcrumb { title: String, url: Option<String>, data: Map<String, Value> }` and `to_value()`: data keys in
  order, `title` and `url` overwriting in place, integer keys numbered from zero in their order, as PHP's
  `array_merge` leaves them.
- Parameters are JSON: `Params<'a>` wraps `&'a [serde_json::Value]`. Callers pass `&[json!(post)]`, `&[json!("1")]`
  or `&[]`. A definition reads `params.string(0)?`, `params.value(0)?` or `params.typed::<Post>(0)?`
  (deserialized). Template calls, route parameters and overrides use the same representation.
- `Trail<'a>`: `push(title)`, `push_link(title, url)`, `push_with(title, url: Option<_>, data)`, each returning
  `&mut Self`; `parent(name, params) -> Result<&mut Self>`.
- `Definition = Fn(&mut Trail<'_>, &Params<'_>) -> Result<()>`; synchronous, so a definition does no I/O.
- `Definitions` (`for`, `before`, `after`) behind a copy-on-write `Arc`. Callbacks run outside any lock; a
  definition registered during a run is invisible to `parent()` in that run, as in PHP.
- `Generator` trait: `generate(&self, definitions, name, params) -> Result<Vec<Breadcrumb>>`; `TrailGenerator` is
  the default. Injected once at construction (`Breadcrumbs::with_generator(..)`); all clones of the handle share it.
- A parent chain deeper than 32 fails with `RecursionLimit` (PHP exhausts its memory).

### 4.2 The handle (PHP's Manager)

`Breadcrumbs::new()`, `for_` (PHP `for`; a Rust keyword), `before`, `after`, `exists(name: Option<&str>) -> bool`,
`generate(Option<&str>, &[Value]) -> Result<Vec<Breadcrumb>>`, `view(view, Option<&str>, &[Value]) ->
Result<laravel::view::View>`, `render(Option<&str>, &[Value]) -> Result<laravel::view::View>`,
`current() -> Result<Option<Breadcrumb>>`, `set_current_route(name, &[Value])`, `clear_current_route()`.

- `BreadcrumbsConfig` is a `Config` section the provider defaults: `view` and the three switches, read at each call.
  PHP's runtime `Config::set('breadcrumbs.view', ..)` has no equivalent; `view(view, ..)` chooses a view per call.
- `Error` (`#[non_exhaustive]`): `DuplicateBreadcrumb { name }`, `InvalidBreadcrumb { name, route_bound }`,
  `UnnamedRoute { method, uri }`, `ViewNotSet`, `RecursionLimit`, `MissingParameter { index }`, `NotAString { index }`,
  `WrongParameter { index }`, `Callback(Box<dyn Error + Send + Sync>)`, `Framework(laravel::Error)`, `Encode`,
  `NestedRenderLimit`. PHP's messages, except `ViewNotSet` (says "set the breadcrumbs view").
- Route identity: a definition matches the current route when its name equals the handler path, or contains `::`
  and the handler path ends with `::` + the name. The longest match wins. A name without `::` never matches a
  route, so adding a definition cannot change which trail another route gets unless it names that route more
  specifically. A route without a handler is unnamed.
- Capture: the provider appends `share_current_route` to the `web` group. The middleware keeps, in one hidden
  context value, only what a route-bound call needs: the handler's path; the route's parameters, when a
  definition is bound to that handler; the method and the URI pattern, only for a route without a handler.
  Never the URL, which the framework would copy into the payloads of queued jobs.
  `capture_current_route(&request)` keeps everything, from a handler or another group. Stored values are read
  only in a request context (`Context::is_request()`), so a queued job never sees a request's route. The
  middleware passes the URL to the request's handling as a task-local, which `full_url()` reads in a request
  only: a job the request runs inline (`dispatch_sync`, a new context on the same task) does not get it.
  Without a stored route the request matched no route and the name is `errors.404`. When a fresh
  `Request::from_http(..).current_route()` (a public call, used for this diagnosis only) shows that a route
  did match, the `errors.404` failure carries a help text naming the route and the middleware. A definition
  registered after the middleware ran, during the request, takes the route's parameters from that same read.
- One snapshot of the definitions gives a route-bound call its name and builds its trail, so a definition
  registered meanwhile cannot name one the generator does not have.
- Parameters: the declared names of the domain pattern then the URI pattern, each with its value or `null`.
- `set_current_route` stores name and parameters the same way: the override lasts for the request, and is
  set and read in a web request only.
- Views: `resources/views/*.blade.html`, translated with a provenance comment, embedded, registered as
  `breadcrumbs::*`.
- JSON-LD: `json_ld(&[Breadcrumb], full_url)` builds the document and encodes it with
  `oxblade::encode::json(.., Some(JsonFlags::HEX_TAG), None)`. The helper takes the URL of the request's
  handling and otherwise the application origin. `json_ld_of` reads a trail as JSON the way the PHP view
  does: `foreach` gives a list's indices and an object's integer keys, and the position is that plus one. A
  key that is not an integer, which fails PHP with a `TypeError`, or an encoding failure gives an empty
  document.
- Template helpers: `breadcrumbs::render([name, params..])` and `breadcrumbs::view(view, [name, params..])` stand
  for `{{ Breadcrumbs::render(..) }}` and `{{ Breadcrumbs::view(..) }}` and return trusted HTML;
  `breadcrumbs::generate([name, params..])` returns the list, `breadcrumbs::exists([name])` a bool,
  `breadcrumbs::current()` the object or null, `breadcrumbs::json_ld(breadcrumbs)` trusted HTML. The two that
  render do so through one function guarded by a thread-local re-entrancy counter: a chain of nested renders
  deeper than 8 fails with `NestedRenderLimit` (probed; a view that renders itself ends in an error, not a
  stack overflow). Every helper captures a clone of its provider's handle and declares a checker signature.

## 5. Differences from PHP (`diverged` rows)

| Row | Difference | Reason |
| --- | --- | --- |
| `view.json-ld.script-escaping` | `<` and `>` become `\u003C` and `\u003E` | PHP escapes `/`, so a title cannot close the element, but `<!--` in the data still changes the HTML tokenizer's script state |
| `generator.recursion` | A parent cycle stops at depth 32 | PHP runs out of memory; Rust would overflow the stack |
| `route-bound.model-binding` | String parameters only | Bound models are not on the route; pass the model |
| `route-bound.identity` | A route is named by its handler path: one handler serving several routes gets one trail, a fallback counts as named, domain values are lower-cased, route defaults are not recovered | The framework has no separate route names |
| `manager.macros` | No `macro`, `mixin`, `hasMacro`, `flushMacros` | No dynamic method dispatch in Rust |
| `manager.set-current-route-lifetime` | The override lasts for the request | Shared state must not leak between requests |
| `exception.view-not-set-message` | Names the setting, not `config/breadcrumbs.php` | The PHP path does not exist here |
| `exception.ignition-solutions` | No Ignition solutions | No Ignition |
| `config.view-runtime` | No runtime `Config::set` | Configuration is fixed after boot |
| `config.files` | No definition files | Definitions are Rust code |
| `config.manager-class`, `config.generator-class` | No class names from configuration; a generator returns breadcrumbs, not an arbitrary collection | Rust has no class substitution |
| `provider.deferred` | No deferred provider and no `provides()` | Nothing is loaded lazily |
| `provider.discovery` | The application registers the provider; `Inject<Breadcrumbs>` replaces the alias | Laravel for Rust has no package discovery |
| `provider.publish-config`, `provider.publish-views` | No `vendor:publish` tags | Application configuration and `resources/views/vendor/breadcrumbs` |
| `provider.register-breadcrumbs`, `provider.custom-child` | No file loader and no provider subclass | Definitions are registered in a provider's `boot` |

## 6. Coverage matrix (`parity.toml`)

58 rows: 40 covered, 18 diverged, 0 planned. Level `full` once every covered row names its tests; until then those
rows are `planned`.

Core: `manager.for`, `manager.generate`, `manager.render`, `manager.view`, `manager.exists`, `manager.current`,
`generator.push`, `generator.parent`, `generator.generate`, `config.view`, the three switches, the four exceptions,
`view.bootstrap5`, `view.tailwind`, `view.json-ld`, `route-bound.render`, `route-bound.errors-404`, `provider.views`.

| Group | Covered | Diverged |
| --- | --- | --- |
| Manager | `for`, `before`, `after`, `exists`, `generate`, `view`, `render`, `current`, `set-current-route`, `clear-current-route` | `macros`, `set-current-route-lifetime` |
| Generator | `generate`, `parent`, `push`, `breadcrumb-object`, `replace` | `recursion` |
| Exceptions | `duplicate`, `invalid`, `unnamed-route`, `view-not-set`, `base` | `view-not-set-message`, `ignition-solutions` |
| Config | `view`, `unnamed-route-exception`, `missing-route-bound-breadcrumb-exception`, `invalid-named-breadcrumb-exception` | `view-runtime`, `files`, `manager-class`, `generator-class` |
| Provider | `register`, `views` (namespace and application override), `other-package` | `deferred`, `discovery`, `publish-config`, `publish-views`, `register-breadcrumbs`, `custom-child` |
| Views | `bootstrap4`, `bootstrap5`, `bulma`, `foundation6`, `json-ld`, `materialize`, `tailwind`, `uikit` | `json-ld.script-escaping` |
| Route-bound | `render`, `parameters`, `errors-404` | `model-binding`, `identity` |
| Facade | `templates` (the `breadcrumbs::` helpers) | |
| Blade | `output` (a page view prints the trail unescaped) | |

## 7. Oracle

`conformance/php` pins `diglactic/laravel-breadcrumbs` 10.1.0 and `laravel/framework` 13.45.0 with a committed lock
file. `generate.php` boots a fresh Laravel application per case, by hand (no Testbench): a base path with `config/`
files, Composer package discovery for the provider and the alias, named routes, requests through the HTTP kernel.
A rethrowing exception handler serves exception cases; the normal handler serves the 404 page case. Where Blade
wraps an error, the previous exception is recorded. Deferred loading is observed before and after the first
resolution. Inputs live in `conformance/cases/`, outputs in `conformance/fixtures/`; both hold only data and this
oracle's own views and classes, never the upstream's templates, views or test classes.

Groups: `generate`, `render` (eight views × empty, one without URL, link, mixed, last with URL, escaping, falsy
URLs, five levels, Unicode, newline, custom data; JSON-LD with `image` as a string, a nested map, a float, an int,
a bool and null), `route` (render, generate, custom view, `exists`, 404 page, each switch on and off, two
parameters, optional parameters, domain and path parameters, a bound model, before/after with `?page=2`,
`current`, override set, clear, params discarded, a missing parent, a static view route with and without a name, a
fallback, one handler behind two routes), `exceptions`, `config` (defaults, runtime view change, custom generator,
custom manager, single and multiple files, empty files, deferred loading), `provider` (view existence, publish
tags, a second provider, a child provider, the alias, an application view override), and Blade output inside
`generate`.

## 8. Security

`security_sensitive = true`. `design/threat-model.md` is written before the first feature. It covers: titles,
URLs and data from route parameters and users; JSON inside a `script` element; URL schemes left to the application,
as in PHP; a stored full URL and parameters travelling into queue payloads and being ignored off-request; nested
renders bounded by the engine's depth limit; the parent depth cap. Fuzz targets: the JSON-LD document builder with
the encoder, and the route-pattern name parser. The packaged crate is checked to contain the views and `NOTICE`.

## 9. Build order

1. Threat model. Oracle: cases, generator, fixtures in the pinned image.
2. Core, the provider, the middleware, one route-bound flow with Bootstrap 5, end to end.
3. The other views, exceptions and switches, template directives, JSON-LD.
4. Matrix, docs, README (Opus for prose), fuzz targets. `kit ci` green.
5. Release audits on the release candidate (Codex sol, Codex astra), release 0.1.0, docs listing, tracker entry.
