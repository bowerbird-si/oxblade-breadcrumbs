<?php
/**
 * The PHP oracle for oxblade-breadcrumbs.
 *
 * Boots a fresh Laravel application for every case in ../cases, runs it through diglactic/laravel-breadcrumbs
 * and writes ../fixtures/<group>.json. Run it with `scripts/kit parity regenerate`.
 *
 * The application is bootstrapped by hand: the Composer project is the base path, so package discovery supplies the
 * package's provider and the `Breadcrumbs` alias, and requests go through the HTTP kernel. Exception cases use
 * a handler that rethrows; the 404 page case uses Laravel's own handler. Only outputs are recorded.
 */

require __DIR__ . '/vendor/autoload.php';

use BreadcrumbsOracle\OraclePost;
use Diglactic\Breadcrumbs\Breadcrumbs;
use Diglactic\Breadcrumbs\Exceptions\BaseException;
use Diglactic\Breadcrumbs\Exceptions\DuplicateBreadcrumbException;
use Diglactic\Breadcrumbs\Exceptions\InvalidBreadcrumbException;
use Diglactic\Breadcrumbs\Exceptions\UnnamedRouteException;
use Diglactic\Breadcrumbs\Exceptions\ViewNotSetException;
use Diglactic\Breadcrumbs\Generator;
use Diglactic\Breadcrumbs\Manager;
use Diglactic\Breadcrumbs\ServiceProvider;
use Illuminate\Contracts\Console\Kernel as ConsoleKernelContract;
use Illuminate\Contracts\Debug\ExceptionHandler;
use Illuminate\Contracts\Http\Kernel as HttpKernelContract;
use Illuminate\Foundation\Application;
use Illuminate\Foundation\Bootstrap\{BootProviders, LoadConfiguration, RegisterFacades, RegisterProviders, SetRequestForConsole};
use Illuminate\Foundation\Console\Kernel as ConsoleKernel;
use Illuminate\Foundation\Exceptions\Handler;
use Illuminate\Foundation\Http\Kernel as HttpKernel;
use Illuminate\Http\Request;
use Illuminate\Routing\Middleware\SubstituteBindings;
use Illuminate\Support\Facades\{Config, Route, View};

const BASE_PATH = __DIR__;
const VIEWS = ['bootstrap4', 'bootstrap5', 'bulma', 'foundation6', 'json-ld', 'materialize', 'tailwind', 'uikit'];

// --- The application -------------------------------------------------------------------------------------------

/** Rethrows every exception, as Orchestra's `withoutExceptionHandling()` does. */
class RethrowingHandler extends Handler
{
    public function report(Throwable $e): void {}

    public function render($request, Throwable $e)
    {
        throw $e;
    }
}

/** Renders Laravel's own error pages without logging them. */
class QuietHandler extends Handler
{
    public function report(Throwable $e): void {}
}

final class World
{
    public Application $app;

    /** Boots the application; `$options` holds what an application sets before its providers load. */
    public static function boot(array $options = []): self
    {
        $world = new self;
        $app = new Application(BASE_PATH);
        $app->singleton(HttpKernelContract::class, HttpKernel::class);
        $app->singleton(ConsoleKernelContract::class, ConsoleKernel::class);
        $app->singleton(ExceptionHandler::class, ($options['handleExceptions'] ?? false) ? QuietHandler::class : RethrowingHandler::class);

        $app->bootstrapWith([LoadConfiguration::class, RegisterFacades::class, SetRequestForConsole::class]);
        // A skeleton lists these providers in config/app.php; views, and so the Manager and the error pages,
        // need them.
        $app->register(Illuminate\Filesystem\FilesystemServiceProvider::class);
        $app->register(Illuminate\View\ViewServiceProvider::class);
        foreach ($options['config'] ?? [] as $key => $value) {
            $app['config']->set($key, replace_base($value));
        }
        (new RegisterProviders)->bootstrap($app);
        (new BootProviders)->bootstrap($app);

        $world->app = $app;

        return $world;
    }

    /** Sends a request through the HTTP kernel, as a browser would; exceptions reach the caller. */
    public function request(string $uri, string $method = 'GET'): array
    {
        $response = $this->app->make(HttpKernelContract::class)->handle(Request::create($uri, $method));

        return ['status' => $response->getStatusCode(), 'body' => $response->getContent()];
    }
}

// --- Shared scenario library: the Rust tests register the same definitions, routes and handlers ---------------

/** Replaces `{base}` in case configuration with the application's base path. */
function replace_base(mixed $value): mixed
{
    if (is_array($value)) {
        return array_map(replace_base(...), $value);
    }

    return is_string($value) ? str_replace('{base}', BASE_PATH, $value) : $value;
}

/** Decodes case data the way an application holds it: maps become objects, lists stay lists. */
function objects(mixed $value): mixed
{
    return json_decode(json_encode($value), false);
}

/** The case's `params` (or `items`, or `with`) as variadic arguments. */
function params(array $case, string $key = 'params'): array
{
    return array_map(objects(...), $case[$key] ?? []);
}

function register_definitions(string $set): void
{
    $home = fn (Generator $trail) => $trail->push('Home', route('home'));

    switch ($set) {
        case 'override-suffix':
            Breadcrumbs::for('pages::home', fn (Generator $trail) => $trail->push('Home', '/'));
            break;
        case 'basic':
            Breadcrumbs::for('home', $home);
            Breadcrumbs::for('about', fn (Generator $trail) => $trail->parent('home')->push('About', route('about')));
            Breadcrumbs::for('blog', fn (Generator $trail) => $trail->parent('home')->push('Blog', route('blog')));
            Breadcrumbs::for('category', fn (Generator $trail, $category) => $trail->parent('blog')->push($category->title, route('category', $category->id)));
            Breadcrumbs::for('post', fn (Generator $trail, $post) => $trail->parent('category', $post->category)->push($post->title, route('post', $post->id)));
            break;
        case 'output':
            Breadcrumbs::for('home', fn (Generator $trail) => $trail->push('Home', url('/')));
            Breadcrumbs::for('blog', fn (Generator $trail) => $trail->parent('home')->push('Blog'));
            Breadcrumbs::for('category', fn (Generator $trail, $category) => $trail->parent('blog')->push($category->title, url("blog/category/{$category->id}")));
            break;
        case 'list':
            Breadcrumbs::for('list', function (Generator $trail, $items) {
                foreach ($items as $item) {
                    $trail->push($item->title, $item->url ?? null, isset($item->data) ? (array) $item->data : []);
                }
            });
            break;
        case 'noop':
            Breadcrumbs::for('noop', function (Generator $trail) {});
            break;
        case 'home':
            Breadcrumbs::for('home', fn (Generator $trail) => $trail->push('Home', url('/')));
            break;
        case 'ancestors':
            Breadcrumbs::for('blog', fn (Generator $trail) => $trail->push('Blog', url('/')));
            Breadcrumbs::for('category', function (Generator $trail, $category) {
                $trail->parent('blog');
                foreach ($category->ancestors ?? [] as $ancestor) {
                    $trail->push($ancestor->title, url("category/{$ancestor->id}"));
                }
                $trail->push($category->title, url("category/{$category->id}"));
            });
            break;
        case 'recursive':
            Breadcrumbs::for('blog', fn (Generator $trail) => $trail->push('Blog', url('/')));
            Breadcrumbs::for('category', function (Generator $trail, $category) {
                if ($category->parent) {
                    $trail->parent('category', $category->parent);
                } else {
                    $trail->parent('blog');
                }
                $trail->push($category->title, url("category/{$category->id}"));
            });
            break;
        case 'chain':
            Breadcrumbs::for('home', fn (Generator $trail) => $trail->push('Some Data')->push('Another Set'));
            Breadcrumbs::for('blog.index', fn (Generator $trail) => $trail->parent('home')->push('Yet Another'));
            break;
        case 'two':
            Breadcrumbs::for('sample', fn (Generator $trail, $a, $b) => $trail->push("Sample $a, $b"));
            Breadcrumbs::for('items', fn (Generator $trail, $a, $b) => $trail->push("Items $a, $b"));
            Breadcrumbs::for('opt', fn (Generator $trail, $a, $b) => $trail->push("Opt $a, $b"));
            Breadcrumbs::for('domain', fn (Generator $trail, $account, $id) => $trail->push("Account $account, page $id"));
            break;
        case 'current-flag':
            Breadcrumbs::for('home', $home);
            Breadcrumbs::for('post', function (Generator $trail, $post) {
                $trail->push('Home', route('home'));
                $trail->push($post->title, route('post', $post->id));
                $trail->push('Page 2', null, ['current' => false]);
            });
            break;
        case 'flags':
            Breadcrumbs::for('flags', function (Generator $trail, $flag) {
                $trail->push('Home', url('/'));
                $trail->push('Last', null, ['current' => $flag]);
            });
            break;
        case 'page':
            Breadcrumbs::for('home', $home);
            Breadcrumbs::for('page', fn (Generator $trail, $id) => $trail->parent('home')->push("Page $id", route('page', $id)));
            break;
        case 'bound':
            Breadcrumbs::for('home', $home);
            Breadcrumbs::for('bound', function (Generator $trail, $post) {
                $trail->parent('home')->push($post->title, "/post/{$post->id}");
            });
            break;
        case 'hooks':
            Breadcrumbs::before(fn (Generator $trail) => $trail->push('Before'));
            Breadcrumbs::for('home', $home);
            Breadcrumbs::after(function (Generator $trail) {
                $page = (int) request('page', 1);
                if ($page > 1) {
                    $trail->push("Page $page");
                }
            });
            break;
        case 'empty-root':
            Breadcrumbs::before(fn (Generator $trail) => $trail->push('Before'));
            Breadcrumbs::for('home', function (Generator $trail) {});
            Breadcrumbs::after(fn (Generator $trail) => $trail->push('After'));
            break;
        case 'missing-parent':
            Breadcrumbs::for('child', fn (Generator $trail) => $trail->parent('nope')->push('Child'));
            break;
        case 'cycle':
            Breadcrumbs::for('a', fn (Generator $trail) => $trail->parent('b')->push('A'));
            Breadcrumbs::for('b', fn (Generator $trail) => $trail->parent('a')->push('B'));
            break;
        case 'deep':
            Breadcrumbs::for('level0', fn (Generator $trail) => $trail->push('Level 0'));
            for ($level = 1; $level <= 40; $level++) {
                Breadcrumbs::for("level$level", function (Generator $trail) use ($level) {
                    $trail->parent('level' . ($level - 1))->push("Level $level");
                });
            }
            break;
        case 'errors-404':
            Breadcrumbs::for('home', $home);
            Breadcrumbs::for('errors.404', fn (Generator $trail) => $trail->parent('home')->push('Not Found'));
            break;
        case 'contact':
            Breadcrumbs::for('contact', fn (Generator $trail) => $trail->push('Contact', '/contact'));
            break;
        case 'shared':
            Breadcrumbs::for('first', fn (Generator $trail) => $trail->push('First', '/first'));
            Breadcrumbs::for('second', fn (Generator $trail) => $trail->push('Second', '/second'));
            break;
        default:
            throw new InvalidArgumentException("unknown definition set {$set}");
    }
}

function register_routes(?string $set, array $case): Closure
{
    $handler = handler($case);
    $empty = function () {};

    switch ($set) {
        case null:
            break;
        case 'basic':
            Route::name('home')->get('/', $empty);
            Route::name('about')->get('about', $empty);
            Route::name('blog')->get('blog', $empty);
            Route::name('category')->get('blog/category/{category}', $empty);
            Route::name('post')->get('blog/post/{post}', $empty);
            break;
        case 'page':
            Route::name('home')->get('/', $empty);
            Route::name('page')->get('/page/{id}', $handler);
            break;
        case 'home':
            Route::name('home')->get('/', $handler);
            break;
        case 'items':
            Route::name('home')->get('/', $empty);
            Route::name('items')->get('/items/{a}/{b}', $handler);
            break;
        case 'opt':
            Route::name('home')->get('/', $empty);
            Route::name('opt')->get('/opt/{a?}/{b?}', $handler);
            break;
        case 'domain':
            Route::name('home')->get('/', $empty);
            Route::domain('{account}.example.com')->name('domain')->get('/d/{id}', $handler);
            break;
        case 'unnamed':
            Route::get($case['routeUri'], $handler);
            break;
        case 'named':
            Route::name($case['routeName'])->get($case['routeUri'], $handler);
            break;
        case 'shared':
            Route::name('first')->get('/first', $handler);
            Route::name('second')->get('/second', $handler);
            break;
        case 'view':
            $route = Route::view($case['routeUri'], 'static');
            if (isset($case['routeName'])) {
                $route->name($case['routeName']);
            }
            break;
        case 'fallback':
            Route::fallback($handler);
            break;
        case 'bound-explicit':
            Route::name('home')->get('/', $empty);
            Route::model('post', OraclePost::class);
            Route::name('bound')->middleware(SubstituteBindings::class)->get('/post/{post}', function ($post) use ($handler) {
                return $handler();
            });
            break;
        case 'bound-implicit':
            Route::name('home')->get('/', $empty);
            Route::name('bound')->middleware(SubstituteBindings::class)->get('/post/{post}', function (OraclePost $post) use ($handler) {
                return $handler();
            });
            break;
        default:
            throw new InvalidArgumentException("unknown route set {$set}");
    }

    return $handler;
}

/** What a route-bound handler does. */
function handler(array $case): Closure
{
    $items = params($case, 'items');
    $view = $case['view'] ?? '';

    return match ($case['handler'] ?? 'render') {
        'render' => function () {
            return Breadcrumbs::render();
        },
        'view' => function () use ($view) {
            return Breadcrumbs::view($view);
        },
        'view-list' => function () use ($view, $items) {
            return Breadcrumbs::view($view, 'list', $items);
        },
        'generate' => function () {
            return response()->json(Breadcrumbs::generate()->all());
        },
        'exists' => function () {
            return response()->json(['exists' => Breadcrumbs::exists()]);
        },
        'exists-home' => function () {
            return response()->json(['exists' => Breadcrumbs::exists('home')]);
        },
        'current' => function () {
            return response()->json(Breadcrumbs::current());
        },
        'current-title' => function () {
            return Breadcrumbs::current()->title;
        },
        'override-set' => function () {
            Breadcrumbs::setCurrentRoute('home');

            return Breadcrumbs::render();
        },
        'override-params' => function () {
            Breadcrumbs::setCurrentRoute('sample', 1, 2);

            return Breadcrumbs::render();
        },
        'override-clear' => function () {
            Breadcrumbs::setCurrentRoute('home');
            Breadcrumbs::clearCurrentRoute();

            return Breadcrumbs::render();
        },
        'override-discard' => function () {
            Breadcrumbs::setCurrentRoute('home');

            return response()->json(Breadcrumbs::generate(null, 'ignored')->all());
        },
        default => throw new InvalidArgumentException("unknown handler {$case['handler']}"),
    };
}

// --- Cases ------------------------------------------------------------------------------------------------------

/** The exception that caused a failure: Blade wraps errors raised while a view renders. */
function described(Throwable $e): array
{
    $e = $e->getPrevious() ?: $e;

    return ['class' => get_class($e), 'message' => $e->getMessage()];
}

function config_defaults(): array
{
    // The package merges its defaults when its deferred provider boots, which the first resolution of the
    // Manager triggers, as in a real application.
    app(Manager::class);
    $config = Config::get('breadcrumbs');
    $config['files'] = str_replace(BASE_PATH . DIRECTORY_SEPARATOR, '', $config['files']);

    return $config;
}

/** Deferred loading: is the definitions file read before and after the manager is first resolved? */
function deferred_loading(): array
{
    $marker = storage_path('loaded-marker');
    @unlink($marker);
    $before = file_exists($marker);
    $exception = null;
    try {
        Breadcrumbs::clearCurrentRoute();
    } catch (Throwable $e) {
        $exception = described($e);
    }

    return ['loaded_before' => $before, 'loaded_after' => file_exists($marker), 'exception' => $exception];
}

/** `setCurrentRoute` (and optionally `clearCurrentRoute`), then the case's call. */
function set_current_route(array $case, bool $clear): mixed
{
    Breadcrumbs::setCurrentRoute($case['name'], ...params($case));
    if ($clear) {
        Breadcrumbs::clearCurrentRoute();
    }

    // `with` holds what the later call passes: a route-bound call discards it.
    $with = params($case, 'with');

    return match ($case['then'] ?? 'generate') {
        'generate' => Breadcrumbs::generate(null, ...$with)->all(),
        'render' => Breadcrumbs::render(null, ...$with)->render(),
        'current' => Breadcrumbs::current(),
        'view' => view($case['view'])->render(),
    };
}
/** Boots the package, as the first resolution of its deferred provider does in a real application. */
function boot_package(Application $app): void
{
    $app->make(Manager::class);
}


function duplicate(): string
{
    Breadcrumbs::for('duplicate', function (Generator $trail) {});
    Breadcrumbs::for('duplicate', function (Generator $trail) {});

    return 'registered twice';
}

function alias(): string
{
    \Breadcrumbs::for('alias', fn (Generator $trail) => $trail->push('Alias', '/alias'));

    return Breadcrumbs::render('alias')->render();
}

function dispatch(array $case): mixed
{
    $world = World::boot($case['app'] ?? []);
    register_routes($case['routes'] ?? null, $case);
    if (isset($case['defs'])) {
        register_definitions($case['defs']);
    }

    return match ($case['fn']) {
        'generate' => Breadcrumbs::generate($case['name'] ?? null, ...params($case))->all(),
        'current' => Breadcrumbs::current(),
        'exists' => Breadcrumbs::exists($case['name'] ?? null),
        'render' => Breadcrumbs::view($case['view'], $case['name'] ?? null, ...params($case))->render(),
        'render-trail-object' => boot_package($world->app) ?: view($case['view'], ['breadcrumbs' => objects($case['trail'])])->render(),
        'render-default' => Breadcrumbs::render($case['name'] ?? null, ...params($case))->render(),
        'set-current-route' => set_current_route($case, false),
        'set-current-route-clear' => set_current_route($case, true),
        'get' => $world->request($case['uri'], $case['method'] ?? 'GET'),
        'view' => view($case['view'])->render(),
        'exceptions' => match ($case['probe']) {
            'duplicate' => duplicate(),
            'base' => [
                'duplicate' => new DuplicateBreadcrumbException('x') instanceof BaseException,
                'invalid' => new InvalidBreadcrumbException('x') instanceof BaseException,
                'unnamed-route' => new UnnamedRouteException(new Illuminate\Routing\Route(['GET'], '/x', fn () => null)) instanceof BaseException,
                'view-not-set' => new ViewNotSetException instanceof BaseException,
                'invalid-message' => (new InvalidBreadcrumbException('x'))->getMessage(),
                'route-bound-flag' => method_exists(InvalidBreadcrumbException::class, 'setIsRouteBound'),
            ],
            'render' => Breadcrumbs::render($case['name'] ?? 'home')->render(),
        },
        'config' => match ($case['probe']) {
            'defaults' => config_defaults(),
            'runtime-view' => Config::set('breadcrumbs.view', $case['view']) ?: Breadcrumbs::render($case['name'] ?? 'home')->render(),
            'generator-binding' => boot_package($world->app) ?: get_class($world->app->make(Generator::class)),
            'generate' => Breadcrumbs::generate()->all(),
            'render' => Breadcrumbs::render($case['name'] ?? 'home')->render(),
            'exists' => Breadcrumbs::exists($case['name'] ?? 'home'),
            'deferred' => deferred_loading(),
        },
        'provider' => match ($case['probe']) {
            'views' => boot_package($world->app) ?: array_combine($names = array_map(fn ($view) => "breadcrumbs::{$view}", $case['views']), array_map(fn ($name) => View::exists($name), $names)),
            'publish' => boot_package($world->app) ?: [
                'groups' => array_values(array_filter(array_keys(ServiceProvider::$publishGroups), fn ($group) => str_starts_with($group, 'breadcrumbs-'))),
                'views' => array_map('basename', array_keys(ServiceProvider::pathsToPublish(ServiceProvider::class, 'breadcrumbs-views'))),
                'config' => array_map('basename', array_keys(ServiceProvider::pathsToPublish(ServiceProvider::class, 'breadcrumbs-config'))),
            ],
            'alias' => alias(),
            'render' => Breadcrumbs::render($case['name'] ?? 'home')->render(),
        },
        default => throw new InvalidArgumentException("unknown fn {$case['fn']}"),
    };
}

/** A `shape` names a trail in the document's `shapes`; it becomes the case's items and first parameter. */
function run_case(array $case, array $shapes): array
{
    if (isset($case['shape'])) {
        $case['items'] = $shapes[$case['shape']];
        $case['params'] = [$shapes[$case['shape']]];
    } elseif (isset($case['items'])) {
        $case['params'] = [$case['items']];
    }

    try {
        return ['id' => $case['id'], 'out' => dispatch($case)];
    } catch (Throwable $e) {
        return ['id' => $case['id'], 'exception' => described($e)];
    }
}

// --- Main -------------------------------------------------------------------------------------------------------

$casesDir = dirname(__DIR__) . '/cases';
$outDir = dirname(__DIR__) . '/fixtures';
@mkdir($outDir, 0o755, true);
@mkdir(BASE_PATH . '/storage/framework/views', 0o755, true);

$installed = json_decode((string) file_get_contents(__DIR__ . '/vendor/composer/installed.json'), true);
$versions = [];
foreach ($installed['packages'] ?? $installed as $package) {
    $versions[$package['name']] = $package['version'];
}
ksort($versions);

foreach (glob($casesDir . '/*.json') ?: [] as $file) {
    $group = basename($file, '.json');
    $document = json_decode((string) file_get_contents($file), true, flags: JSON_THROW_ON_ERROR);
    $out = array_map(fn ($case) => run_case($case, $document['shapes'] ?? []), $document['cases']);
    $fixture = [
        'generated_by' => [
            'generator' => 'conformance/php/generate.php',
            'php' => PHP_VERSION,
            'packages' => $versions,
        ],
        'group' => $group,
        'cases' => $out,
    ];
    file_put_contents("$outDir/$group.json", json_encode($fixture, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE) . "\n");
    print("$group: " . count($out) . " cases\n");
}
