# Changelog

All notable changes to this package. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow the package standards'
versioning rules: while the version is `0.x`, a minor release may break, a patch never does.

## [Unreleased]

## [0.1.0] - 2026-12-10

First release: a port of [diglactic/laravel-breadcrumbs](https://github.com/diglactic/laravel-breadcrumbs)
10.1.0 for Laravel for Rust and oxblade.

### Added

- Breadcrumb definitions with parents, parameters and custom data, the `before` and `after` hooks, and
  `Breadcrumbs::generate`, `view`, `render`, `exists` and `current`.
- Calls that take their name and parameters from the current route: the `share_current_route` middleware,
  `set_current_route` and `capture_current_route`.
- `BreadcrumbsServiceProvider`: the handle in the container, the `breadcrumbs::` views and template helpers,
  the configuration and its defaults.
- The eight bundled views as oxblade templates: Bootstrap 4, Bootstrap 5, Bulma, Foundation 6, Materialize,
  Tailwind, UIKit 3 and JSON-LD. The seven HTML views match PHP's byte for byte; JSON-LD escapes `<` and `>`.
- `json_ld` and `json_ld_of`, which build the JSON-LD document without a view.
- `Trail`, which a definition builds a trail with, and the exceptions, with PHP's messages (`ViewNotSet` says
  how to set the view).
- 204 fixtures that PHP 8.4 generated in a pinned image, and a test that runs each of them. `parity.toml`
  lists 59 abilities of the PHP package: 40 behave as in PHP and 19 differ on purpose, each with its reason
  and a test.
- Fuzz targets for the JSON-LD document and the route-pattern parser.
