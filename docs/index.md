# oxblade-breadcrumbs

Breadcrumb trails for Laravel for Rust and oxblade, ported from `diglactic/laravel-breadcrumbs` 10.1 with eight bundled views.

Community package, not affiliated with Laravel.

This is a port of [diglactic/laravel-breadcrumbs](https://github.com/diglactic/laravel-breadcrumbs) 10.1: you define
a trail as code, each page after its parents', and render it with a bundled view or one of your own. Eight views
come with the package, Bootstrap 5 by default: the seven HTML views match PHP's byte for byte, and the eighth is
JSON-LD, which escapes `<` and `>`.

## Start

| If you want to… | Read |
| --- | --- |
| Install the package, define two trails and render with Bootstrap 5 | [Getting started](getting-started.md) |

## Guides

| If you want to… | Read |
| --- | --- |
| Define trails with parents, JSON parameters, custom data and hooks | [Defining breadcrumbs](defining-breadcrumbs.md) |
| Match trails automatically from the active Laravel for Rust route | [Route-bound breadcrumbs](route-bound.md) |
| Choose a bundled HTML/JSON-LD view or write a custom oxblade view | [Views](views.md) |
| Review escaping, depth bounds and request-context trust boundaries | [Security](security.md) |

## Cookbook

| If you want to… | Read |
| --- | --- |
| Follow complete recipes for nested pages, pagination and modular trails | [Cookbook](cookbook.md) |

## Reference

| If you want to… | Read |
| --- | --- |
| Look up configuration, calls, template helpers, errors and limits | [Reference](reference.md) |
| Fix missing trails, duplicate definitions, cycles and route-binding errors | [Troubleshooting](troubleshooting.md) |

## Migrating

| If you want to… | Read |
| --- | --- |
| Move calls, views and config from `diglactic/laravel-breadcrumbs` | [Migrating from PHP](migrating-from-php.md) |

The [README](https://github.com/bowerbird-si/oxblade-breadcrumbs#readme) shows the parity table: 40 of the PHP
package's 59 abilities behave as PHP does, each checked against fixtures PHP generated, and 19 differ on purpose.
