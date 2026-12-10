# oxblade-breadcrumbs

Breadcrumb trails for Laravel for Rust, rendered with oxblade. Define a trail once for each page, and every page
that names it gets the same breadcrumbs.

Community package, not affiliated with Laravel.

This is a port of [diglactic/laravel-breadcrumbs](https://github.com/diglactic/laravel-breadcrumbs) 10.1: you define
a trail as code, each page after its parents', and render it with a bundled view or one of your own. Eight views
come with the package, Bootstrap 5 by default: the seven HTML views match PHP's byte for byte, and the eighth is
JSON-LD, which escapes `<` and `>`.

| If you want to… | Read |
| --- | --- |
| Install the package and render a first trail | [Getting started](getting-started.md) |
| Define trails with parents, parameters and data | [Defining breadcrumbs](defining-breadcrumbs.md) |
| Let a page find its trail from the current route | [Route-bound breadcrumbs](route-bound.md) |
| Choose a bundled view, write your own or add JSON-LD | [Views](views.md) |
| Follow complete recipes | [Cookbook](cookbook.md) |
| Look up configuration, errors and limits | [Reference](reference.md) |
| Move a PHP Laravel application across | [Migrating from PHP](migrating-from-php.md) |
| Fix a failure | [Troubleshooting](troubleshooting.md) |
| Know what the package trusts and what it leaves to you | [Security](security.md) |

The [README](https://github.com/bowerbird-si/oxblade-breadcrumbs#readme) shows the parity table: 40 of the PHP
package's 59 abilities behave as PHP does, each checked against fixtures PHP generated, and 19 differ on purpose.
