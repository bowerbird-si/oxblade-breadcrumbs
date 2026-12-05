<?php
// The oracle application's configuration: a minimal Laravel application, as `php artisan app:install` starts one.
return [
    'name' => 'Breadcrumbs oracle',
    'env' => 'testing',
    'debug' => false,
    'url' => 'http://localhost',
    'timezone' => 'UTC',
    'locale' => 'en',
    'fallback_locale' => 'en',
    'faker_locale' => 'en_US',
    'key' => null,
    'cipher' => 'AES-256-CBC',
    'maintenance' => ['driver' => 'file'],
    'providers' => [],
    'aliases' => [],
];
