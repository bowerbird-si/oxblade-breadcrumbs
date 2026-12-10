<?php
// Loaded on purpose: records that it ran, then fails as the upstream's own test file does.
file_put_contents(dirname(__DIR__) . '/storage/loaded-marker', 'yes');
throw new LogicException('Breadcrumbs were loaded too early');
