---
title: Introduction
description: Search through multiple models at once with Laravel PHP or Laravel Rust, and sort, paginate, and eager load one combined result.
---

# Introduction

[![Latest Version on Packagist](https://img.shields.io/packagist/v/protonemedia/laravel-cross-eloquent-search.svg?style=flat-square)](https://packagist.org/packages/protonemedia/laravel-cross-eloquent-search)
![run-tests](https://github.com/protonemedia/laravel-cross-eloquent-search/workflows/run-tests/badge.svg)
[![Total Downloads](https://img.shields.io/packagist/dt/protonemedia/laravel-cross-eloquent-search.svg?style=flat-square)](https://packagist.org/packages/protonemedia/laravel-cross-eloquent-search)
[![Buy us a tree](https://img.shields.io/badge/Treeware-%F0%9F%8C%B3-lightgreen)](https://plant.treeware.earth/protonemedia/laravel-cross-eloquent-search)

Laravel Cross Eloquent Search for Laravel PHP and Cross Model Search for Laravel Rust let you search through multiple models at once. They support sorting, pagination, scoped queries, eager loading, and searching through single or multiple columns, and they return the results of every model as one list.

> [!WARNING]
> Cross Model Search for Laravel Rust is in beta, like Laravel Rust itself. Releases before 1.0 may include breaking changes to its API.

## Quick Example {#quick-example}

A search starts with the models you'd like to search through and the column to search in each of them. This example searches the titles of posts and videos for "howto":

::: code-group

```php [Laravel PHP]
use ProtoneMedia\LaravelCrossEloquentSearch\Search;

$results = Search::add(Post::class, 'title')
    ->add(Video::class, 'title')
    ->search('howto');
```

```rust [Laravel Rust]
let hits = Hit::search("howto")
    .add(Post::query(), Post::title)
    .add(Video::query(), Video::title)
    .get()
    .await?;
```

:::

Laravel PHP returns an Eloquent collection of `Post` and `Video` models. Laravel Rust returns a `Vec<Hit>`, where `Hit` is an enum with a variant for each model, which you declare once during [installation](/installation#declaring-the-result-type).

## Features {#features}

* Search through one or more [models](https://laravel.com/docs/master/eloquent).
* Paginate the combined results of every model with [cross-model pagination](/searching#pagination).
* Search through [single or multiple columns](/columns-and-relationships#multiple-columns-per-model).
* Search through [nested relationships](/columns-and-relationships#search-through-nested-relationships).
* Search with [full-text search](/columns-and-relationships#full-text-search), even through relationships.
* Order by cross-model columns or [by relevance](/searching#ordering-by-relevance).
* Use [constraints and scoped queries](/columns-and-relationships#constraints-and-scoped-queries).
* [Eager load relationships](/columns-and-relationships#eager-loading-relationships) for each model.
* Sort the combined result [in the database](/searching#sorting).
* Works with MySQL, PostgreSQL, and SQLite.

Laravel PHP has no third-party dependencies. Laravel Rust depends on `thiserror`, and its derive macro on `syn`, `quote`, and `proc-macro2`. The [Laravel PHP and Laravel Rust](/laravel-php-and-laravel-rust#feature-availability) page lists the features that only one of them offers, such as [Sounds Like](/columns-and-relationships#sounds-like) in Laravel PHP and typed results in Laravel Rust.

## Database Support {#database-support}

Full-text search and Sounds Like use database-specific implementations, and the package detects your connection to choose one. MySQL uses its native full-text indexes, PostgreSQL uses `tsquery`, and SQLite uses `LIKE`-based alternatives. Sounds Like on PostgreSQL requires the `pg_trgm` extension.

See [Full-Text Search](/columns-and-relationships#database-differences) for the differences between Laravel PHP and Laravel Rust on each database.

## Learning More {#learning-more}

<a id="live-stream"></a>
<a id="blog-post"></a>

📺 Want to watch an implementation of this package? Rewatch the live stream (skip to 13:44 for the good stuff): [https://youtu.be/WigAaQsPgSA](https://youtu.be/WigAaQsPgSA)

To learn more about the package's background, read [the blog post](https://protone.media/blog/search-through-multiple-eloquent-models-with-our-latest-laravel-package).

## Sponsor Us {#sponsor-us}

[<img src="https://inertiaui.com/visit-card.jpg" />](https://inertiaui.com/inertia-table?utm_source=github&utm_campaign=laravel-cross-eloquent-search)

❤️ We proudly support the community by developing Laravel packages and giving them away for free. Please consider [sponsoring the maintenance and development](https://github.com/sponsors/pascalbaljet) when this package saves you time or you rely on it professionally, and check out our latest premium package: [Inertia Table](https://inertiaui.com/inertia-table?utm_source=github&utm_campaign=laravel-cross-eloquent-search). Keeping track of issues and pull requests takes time, but we're happy to help!
