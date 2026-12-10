# Breadcrumbs threat model

`oxblade-breadcrumbs` builds a trail from definitions the application wrote, then gives it to a view. The
definitions, the configuration and any view that overrides `resources/views/*` are application code and sit
inside the application's trust boundary. What crosses that boundary is the data a trail carries, the route
the package reads, the request's URL, and the names a template gives the helpers.

## Assets and inputs

| Input | Where it comes from | Trust |
| --- | --- | --- |
| Titles, URLs, custom data | Application records and route parameters | Untrusted |
| Route parameters, method, URI pattern | The matched request, kept by `share_current_route` | Untrusted strings, bounded by the server's request limits |
| The request's full URL | The matched request, for JSON-LD | Untrusted string, bounded by the server's request limits |
| Definition names | Application code; the current route's handler path | Trusted, except a forged context value |
| View names given to `breadcrumbs::view` | The template | Trusted while the application fixes them |
| Template arguments of `breadcrumbs::` helpers | View data, some of it request-derived | Untrusted |

## Flows

- **HTML views.** The seven bundled HTML views print titles and URLs with `{{ }}`, so a title cannot create
  markup and a URL cannot leave its quoted attribute. The URL's scheme is not checked: a definition that
  builds a URL from untrusted input can still produce `javascript:`, as it can in PHP. The application
  validates schemes, as oxblade's template-safety guide says. `""` and `"0"` are treated as no URL, as PHP
  does.
- **Trusted markup from helpers.** `breadcrumbs::render` and `breadcrumbs::view` return the HTML of the view
  they rendered as trusted markup, as PHP's `{{ Breadcrumbs::render() }}` does. `breadcrumbs::view(view, ..)`
  resolves any view the application can, with the request's shared view data. A view name that a request
  chooses lets the request render any page of the application: the application keeps these names fixed or
  allow-lists them, as it must for any view a request selects.
- **JSON-LD.** `json_ld` and `json_ld_of` build the document and encode it with `oxblade::encode::json` and
  `JsonFlags::HEX_TAG`: PHP's `json_encode` plus `\u003C` for `<` and `\u003E` for `>`. A string cannot end
  the JSON string it is in (`"` and `\` are escaped), `/` is escaped so `</script` cannot appear, and `<`
  cannot put the HTML tokenizer's script state into a different mode (`<!--`). The rest of the output is
  PHP's. When encoding fails (a non-finite float or a structure nested deeper than 512 in `image`), PHP
  prints nothing inside the element; so does the port. The helper reads the trail the way PHP's view does,
  whatever JSON it is given: a missing `title` gives `null`, a trail that is not a list gives an empty one,
  and a trail the template engine cannot convert gives an empty document.
- **Route capture.** The middleware writes one hidden context value, and no more of the route than a
  route-bound call needs: the handler's path; the route's parameters, only when a definition is bound to
  that handler; the method and the URI pattern, only for a route without a handler. The framework copies
  hidden values into the payloads of the jobs a request dispatches, so a request's parameters reach its
  jobs only on a route that has a definition, and its URL never does. The package reads the value in a web
  request only, so a queued job never renders the route of the request that dispatched it. A definition
  registered after the middleware ran, during the request, takes the route's parameters from the
  request's context then, in a web request only; nothing more is stored. The value is never logged.
- **The request's URL.** JSON-LD takes the request's full URL, query string included, for a breadcrumb
  without one (PHP's `Request::fullUrl()`). The middleware passes it to the request's handling as a
  task-local, which no job payload carries. It is read during a web request only. A job the request runs
  inline (`dispatch_sync`) runs under a new context on the same task, where the task-local is still
  reachable, and names the origin instead. An error page the framework renders for a route in the `web`
  group still has it. A 404 page, where no route ran the middleware, a task the application spawns on its
  own under the application's context, and code outside a request name the application's origin instead.
- **Capture by hand.** `capture_current_route` keeps everything, the full URL included, in the hidden
  context. It is the application's call to make, for a route outside the `web` group, and the job payloads
  of that request then carry the URL.
- **Forged route.** Any code in the request can write the hidden keys. That chooses which registered
  definition runs, which parameters it receives and, for a breadcrumb without a URL, which URL JSON-LD
  names. The handler path only selects a registered definition, so a forged value goes no further than the
  application's own definitions: the worst cases are the wrong trail and an `InvalidBreadcrumb` error whose
  message repeats the name.
- **Override.** `set_current_route` uses the same channel with the name and the parameters the application
  gave, and only in a web request: elsewhere it does nothing, so a command or a job stores nothing a
  payload would carry. The name is looked up as it is given, as PHP does.
- **Unbounded work.** A parent chain longer than 32 stops with `RecursionLimit`; PHP exhausts its memory
  there. A helper that renders a view re-enters the engine, and each entry gets a fresh render budget, so a
  chain of nested renders is capped at 8 (`NestedRenderLimit`). The counter moves only for a render that is
  allowed, so a rejected render leaves the thread its whole budget. A definition that pushes in a loop is
  bounded only by its own logic, as in PHP: a definition a request drives stops where the application makes
  it stop.

## Decisions

- A route-bound failure says when a route matched but no middleware captured it, so a missing
  `share_current_route` is a loud error rather than a silently wrong trail.
- The request's URL is kept out of the hidden context, at the price of JSON-LD naming the origin for a
  breadcrumb without a URL on a 404 page and outside a request. A framework accessor for the request's
  URL, reachable by synchronous code, would remove that and `capture_current_route`'s full URL.
- A name bound to a handler keeps a `::` of its own (`pages::show`), and an override is looked up as it is
  given: a name for calls that name their trail never runs for a route.
- The framework gaps this model works around are listed in `design/PLAN.md`, section 3.

## Fuzz targets

- `fuzz/fuzz_targets/json_ld.rs`: an arbitrary JSON trail and full URL into `json_ld_of`, the document the
  `breadcrumbs::json_ld` helper prints; it must not panic, and a result that is not empty parses as JSON,
  has an item per breadcrumb and contains no `<`.
- `fuzz/fuzz_targets/route_names.rs`: arbitrary domain and URI patterns into the parameter-name parser; it
  must not panic, and every name is non-empty.
