# Security

What the package does with the data a trail carries: what it enforces, what it leaves to the application,
and how to report a problem.

A trail is built from definitions the application wrote, then printed by a view. The definitions, the
configuration and every view are application code and sit inside the application's trust boundary. What
crosses that boundary is the data a trail carries and the route the package reads. The full analysis is in
the repository, in [`design/threat-model.md`](../design/threat-model.md).

## Trust boundaries

| Input | Where it comes from | Trust |
| --- | --- | --- |
| Titles, URLs and custom data | Application records and route parameters | Untrusted |
| Route parameters, method, URI pattern and full URL | The matched request, copied by `share_current_route` | Untrusted text, bounded by the server's request limits |
| Definition names | Application code, and the handler path of the current route | Trusted, unless a forged context value |
| The arguments of the `breadcrumbs::` helpers | View data, some of it request-derived | Untrusted |

## What the package enforces

- **Escaping in the bundled views.** The seven HTML views print titles and URLs with `{{ }}`. A title
  cannot create markup, and a URL cannot leave its quoted `href` attribute.
- **JSON-LD inside a script element.** The `breadcrumbs::json-ld` view writes its document with the
  escaping of PHP's `json_encode`, and `<` and `>` as `\u003C` and `\u003E`. A string cannot end the JSON
  string it is in, `</script` cannot appear, and a comment opener in the data cannot change the HTML
  tokenizer's script state. When encoding fails, the element is left empty.
- **Bounded work.** Parents may nest 32 levels deep (`Error::RecursionLimit`), and the helpers may render
  views 8 levels inside each other (`Error::NestedRenderLimit`).
- **The route of one request stays in that request.** `share_current_route` stores the matched route in the
  request's context, and the package reads it only during a web request.
- **No network calls and no telemetry.** The package sends nothing and logs nothing.

## What the application must still do

- **Check URL schemes.** The views escape a URL, but they do not judge it. A definition that builds a URL
  from untrusted input can produce `javascript:`, as it can in PHP. Allow the schemes and hosts you expect
  before you put a URL in a trail.
- **Escape in a view of your own.** Print `crumb.title` and `crumb.url` with `{{ }}`, never with a raw
  echo. The two helpers that render a view return trusted HTML: pass it through as it is, and do not build
  trusted HTML from a title.
- **Keep JSON-LD in its element.** Put the text of `breadcrumbs::json_ld(breadcrumbs)` in a
  `<script type="application/ld+json">` element only, as the bundled view does.
- **Mind what a queued job carries.** The framework copies the hidden values of a request's context into
  the jobs it dispatches, and the stored route is one of them: its parameters and the request's full URL,
  query string included, live as long as the job. The package ignores the value outside a web request, and
  never logs it.
- **Keep the definition names yours.** Any code that runs in a request can write the stored route. The
  worst it can do is select another registered definition or fail with `Error::InvalidBreadcrumb`: the
  handler path only picks application code.

## Reporting a vulnerability

Report privately, on the repository's **Security** tab: [Security policy](../SECURITY.md). Don't open a
public issue.
