# Breadcrumbs threat model

`oxblade-breadcrumbs` builds a trail from definitions the application wrote, then gives it to a view. The
definitions, the configuration and any view that overrides `resources/views/*` are application code and sit
inside the application's trust boundary. What crosses that boundary is the data a trail carries and the route
the package reads.

## Assets and inputs

| Input | Where it comes from | Trust |
| --- | --- | --- |
| Titles, URLs, custom data | Application records and route parameters | Untrusted |
| Route parameters, method, URI pattern, full URL | The matched request, copied by `ShareCurrentRoute` | Untrusted strings, bounded by the server's request limits |
| Definition names | Application code; the current route's handler path | Trusted, except a forged context value |
| Template arguments of `breadcrumbs::` helpers | View data, some of it request-derived | Untrusted |

## Flows

- **HTML views.** The eight bundled views print titles and URLs with `{{ }}`, so a title cannot create markup and
  a URL cannot leave its quoted attribute. The URL's scheme is not checked: a definition that builds a URL from
  untrusted input can still produce `javascript:`, as it can in PHP. The application validates schemes, as oxblade's
  template-safety guide says. `""` and `"0"` are treated as no URL, as PHP does.
- **JSON-LD.** `json_ld` builds the document and encodes it with `oxblade::encode::json` and `JsonFlags::HEX_TAG`:
  PHP's `json_encode` plus `\u003C` for `<` and `\u003E` for `>`. A string cannot end the JSON string it is in
  (`"` and `\` are escaped), `/` is escaped so `</script` cannot appear, and `<` cannot put the HTML tokenizer's
  script state into a different mode (`<!--`). The rest of the output is PHP's. When encoding fails (a non-finite
  float or a structure nested deeper than 512 in `image`), PHP prints nothing inside the element; so does the port.
- **Route capture.** The middleware writes one hidden context value with the handler path, the URI pattern, the
  method, the parameters and the full URL. It is read only in a request context, so a queued job never renders
  the route of the request that dispatched it. The framework copies hidden values into job payloads: parameters
  and the query string live as long as the job does. A request whose query string carries a secret should not
  expect the package to keep it out of payloads it creates; that is the framework's behaviour for every hidden
  value. The value is never logged.
- **Forged route.** Any code in the request can write the same hidden key. The handler path only selects a
  registered definition, so the worst case is the wrong trail or an `InvalidBreadcrumb` error whose message
  repeats the name. Definitions stay application code either way.
- **Override.** `set_current_route` uses the same channel with the same request lifetime.
- **Unbounded work.** A parent chain longer than 32 stops with `RecursionLimit`; PHP exhausts its memory there.
  A helper that renders a view re-enters the engine, and each entry gets a fresh render budget, so a chain of
  nested renders is capped at 8 (`NestedRenderLimit`). A definition that pushes in a loop is bounded only by its
  own logic and by the engine's output limit, as in PHP.

## Decisions

- A route-bound failure says when a route matched but no middleware captured it, so a missing `ShareCurrentRoute`
  is a loud error rather than a silently wrong trail.
- The three framework gaps this model works around are listed in `design/PLAN.md`, section 3.

## Fuzz targets

- `fuzz/fuzz_targets/json_ld.rs`: arbitrary breadcrumbs and full URL into `json_ld`; it must not panic, and a
  successful result parses as JSON and contains neither `<` nor `</`.
- `fuzz/fuzz_targets/route_names.rs`: arbitrary domain and URI patterns into the parameter-name parser; it must
  not panic.
- `fuzz/fuzz_targets/template_params.rs`: arbitrary template values into the parameter conversion.
