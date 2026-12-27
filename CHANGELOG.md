# Changelog

All notable changes to this package. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow the package standards'
versioning rules: while the version is `0.x`, a minor release may break, a patch never does.

## [Unreleased]

## [0.5.0] - 2026-12-27

Requires `oxblade` 0.9 (was 0.8) and `laravel-rust` 0.7 (was 0.5).

### Changed

- **Breaking:** requires `oxblade` 0.9 (was 0.8) and `laravel-rust` 0.7 (was 0.5).

### Migration from 0.4
Update your dependencies in `Cargo.toml`.
Before:

```toml
[dependencies]
oxblade = "0.8"
laravel-rust = "0.5"
oxblade-breadcrumbs = "0.4"
```

After:

```toml
[dependencies]
oxblade = "0.9"
laravel-rust = "0.7"
oxblade-breadcrumbs = "0.5"
```

## [0.4.0] - 2026-12-22

Requires `oxblade` 0.8 (was 0.7) and `laravel-rust` 0.5 (was 0.4).

### Changed

- **Breaking:** requires `oxblade` 0.8 (was 0.7) and `laravel-rust` 0.5 (was 0.4).

### Added

- A Discord community badge, a "Questions and help" contact in the issue chooser and `SUPPORT.md`.

### Fixed

- The install commands and requirement lines in the README and the guides name the current versions.

### Migration from 0.3

Update your dependencies in `Cargo.toml`.

Before:

```toml
[dependencies]
oxblade = "0.7"
laravel-rust = "0.4"
oxblade-breadcrumbs = "0.3"
```

After:

```toml
[dependencies]
oxblade = "0.8"
laravel-rust = "0.5"
oxblade-breadcrumbs = "0.4"
```

## [0.3.0] - 2026-12-17

Requires `oxblade` 0.7 (was 0.6) and `laravel-rust` 0.4 (was 0.3).

### Changed

- **Breaking:** requires `oxblade` 0.7 (was 0.6) and `laravel-rust` 0.4 (was 0.3).

### Migration from 0.2

Update your dependencies in `Cargo.toml`.

Before:

```toml
[dependencies]
oxblade = "0.6"
laravel-rust = "0.3"
oxblade-breadcrumbs = "0.2"
```

After:

```toml
[dependencies]
oxblade = "0.7"
laravel-rust = "0.4"
oxblade-breadcrumbs = "0.3"
```


## [0.2.1] - 2026-12-12

### Changed

- Expanded PHP parity coverage for route overrides and JSON-LD, and verified definition snapshots during trail generation.

## [0.2.0] - 2026-12-11

Requires `oxblade` 0.6, `oxblade-laravel` 0.6 and `laravel-rust` 0.3.

### Changed

- **Breaking:** requires `oxblade` 0.6, `oxblade-laravel` 0.6 and `laravel-rust` 0.3 (were 0.5, 0.5 and 0.2).

### Migration from 0.1

Update the dependencies in `Cargo.toml`:

Before

```toml
[dependencies]
laravel-rust = "0.2"
oxblade-breadcrumbs = "0.1"
oxblade-laravel = "0.5"
```

After

```toml
[dependencies]
laravel-rust = "0.3"
oxblade-breadcrumbs = "0.2"
oxblade-laravel = "0.6"
```

No changes to breadcrumb definitions, views or service provider registration are needed.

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
