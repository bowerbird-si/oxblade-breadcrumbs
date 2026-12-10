# Security

What the package does with the data a trail carries: what it enforces, what it keeps of a request, what it
leaves to the application, and how to report a problem.

A trail is built from definitions the application wrote, then printed by a view. The definitions, the
configuration and every view are application code and sit inside the application's trust boundary. What
crosses that boundary is the data a trail carries and the route the package reads. The full analysis is in
the repository, in [`design/threat-model.md`](../design/threat-model.md).

## Trust boundaries

| Input | Where it comes from | Trust |
| --- | --- | --- |
| Titles, URLs and custom data | Application records and route parameters | Untrusted |
| Route parameters, method and URI pattern | The matched request, kept by `share_current_route` | Untrusted text, bounded by the server's request limits |
| The request's full URL | The matched request, for JSON-LD | Untrusted text, bounded by the server's request limits |
| Definition names | Application code, and the handler path of the current route | Trusted, unless a forged context value |
| The view name a template gives `breadcrumbs::view` | The template | Trusted while the application fixes it |
| The arguments of the `breadcrumbs::` helpers | View data, some of it request-derived | Untrusted |

## What the package enforces

- **Escaping in the bundled views.** The seven HTML views print titles and URLs with `{{ }}`. A title
  cannot create markup, and a URL cannot leave its quoted `href` attribute.
- **JSON-LD inside a script element.** The `breadcrumbs::json-ld` view writes its document with the
  escaping of PHP's `json_encode`, and `<` and `>` as `\u003C` and `\u003E`. A string cannot end the JSON
  string it is in, `</script` cannot appear, and a comment opener in the data cannot change the HTML
  tokenizer's script state. When the document cannot be encoded, the element is left empty, as PHP leaves it.
- **Bounded work.** Parents may nest 32 levels deep (`Error::RecursionLimit`), and the helpers may render
  views 8 levels inside each other (`Error::NestedRenderLimit`). A render the second limit rejects costs
  nothing: the next render has all eight levels again.
- **Little kept of a request.** `share_current_route` keeps, in the hidden context, the handler's path of
  the route, the route's parameters when a definition is bound to that handler, and the method and the URI
  pattern of a route without a handler. The package reads these during a web request only.
- **The request's URL is not stored.** JSON-LD takes it for a breadcrumb without a URL from the request's
  own handling, where no queued job can carry it. A job the request runs inline (`dispatch_sync`) runs
  under a new context on the request's task, and does not get it.

## What the application must still do

- **Check URL schemes.** The views escape a URL, but they do not judge it. A definition that builds a URL
  from untrusted input can produce `javascript:`, as it can in PHP. Allow the schemes and hosts you expect
  before you put a URL in a trail.
- **Escape in a view of your own.** Print `crumb.title` and `crumb.url` with `{{ }}`, never with a raw
  echo. The two helpers that render a view return trusted HTML: pass it through as it is, in the body of
  an HTML page, and do not build trusted HTML from a title.
- **Keep view names fixed.** `breadcrumbs::view(view, ..)` renders any view the application can resolve
  and prints what it returns as trusted HTML. A name a request chooses, a query parameter for example,
  lets that request render any page of the application. Keep the names a template passes fixed, or check
  them against a list you allow.
- **Keep JSON-LD in its element.** Put the text of `breadcrumbs::json_ld(breadcrumbs)` in a
  `<script type="application/ld+json">` element only, as the bundled view does.
- **Mind what a queued job carries.** The framework copies the hidden values of a request's context into
  the jobs it dispatches. From this package that is the handler's path of the page requested and, when a
  definition is bound to it, the route's parameters: a secret in the path of such a route then lives as
  long as the job does. A route without a definition of its own keeps its path only. The override of
  `set_current_route` carries the name and the parameters the application gave it, in the web request
  only. `capture_current_route`, the capture by hand, keeps the request's full URL as well. The package
  ignores every one of these values outside a web request, and never logs them.
- **Keep the definition names yours.** Any code that runs in a request can write the stored route. That
  chooses which registered definition runs, which parameters it receives and, for a breadcrumb without a
  URL, which URL JSON-LD names. The handler path only picks application code, so a forged value goes no
  further than your own definitions.
- **Bound what a definition adds.** Nothing limits how many breadcrumbs one definition pushes. A
  definition that pushes in a loop a request drives, over a page number for example, stops where the
  application makes it stop.

## Reporting a vulnerability

Report privately, on the repository's **Security** tab: [Security policy](../SECURITY.md). Don't open a
public issue.
