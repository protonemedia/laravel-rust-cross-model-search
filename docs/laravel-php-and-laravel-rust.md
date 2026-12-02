---
title: Laravel PHP and Laravel Rust
description: Compare the setup, syntax, behavior, defaults, and features of Laravel Cross Eloquent Search for Laravel PHP and Cross Model Search for Laravel Rust.
---

# Laravel PHP and Laravel Rust

Choose **Laravel PHP** or **Laravel Rust** above a code example. Your choice applies to every example and is remembered when you change pages.

Both implementations search several models with one union query, sort and paginate the combined rows in the database, and then load each model type with its own query. Each follows the conventions of its framework: Laravel PHP returns Eloquent models in a collection, and Laravel Rust returns a typed result with a variant per model.

## Setup {#setup}

| | Laravel PHP | Laravel Rust |
| --- | --- | --- |
| Package | Laravel Cross Eloquent Search | Cross Model Search for Laravel Rust |
| Status | Stable, version 3 | Beta, version 0.1.0-beta.3 |
| [Install](/installation#installing-the-package) | `composer require protonemedia/laravel-cross-eloquent-search` | `cargo add laravel-cross-model-search@0.1.0-beta.3` |
| Register | Laravel discovers the service provider, which registers the `Search` facade | Nothing to register |
| [Result type](/installation#declaring-the-result-type) | Eloquent models in a collection | An enum with a variant per model and `#[derive(SearchResult)]` |
| Database driver | The application's Laravel connection | The application's Laravel Rust connection, with the `database-sqlite`, `database-postgres`, or `database-mysql` feature |

## Syntax {#syntax}

| Task | Laravel PHP | Laravel Rust |
| --- | --- | --- |
| [Start a search](/searching#basic-usage) | `Search::add(...)` or `Search::new()` | `Hit::search("howto")` or `Search::<Hit>::new("howto")` |
| Add a model | `add(Post::class, 'title')` | `add(Post::title)` |
| [Constrain a model](/columns-and-relationships#constraints-and-scoped-queries) | `add(Post::published(), 'title')` | `add_query(Post::query().filter(Post::is_published()), Post::title)` |
| [Several columns](/columns-and-relationships#multiple-columns-per-model) | `['title', 'body']` | `(Post::title, Post::body)` |
| [Relationships](/columns-and-relationships#search-through-nested-relationships) | `'posts.user.biography'` | `through(Video::posts, through(Post::user, User::biography))` |
| [Full-text relationships](/columns-and-relationships#searching-relationships) | `['posts' => ['title', 'body']]` | `through(Page::posts, (Post::title, Post::body))` |
| [Order column](/searching#ordering-by-a-column) | Third argument of `add`, or `orderBy('published_at')` after `add` | `order_by(Post::published_at)` |
| [Order by model](/searching#ordering-by-model-type) | `orderByModel([Post::class, Video::class])` | `order_by_model::<(Post, Video)>()` |
| [Full-text mode](/columns-and-relationships#full-text-search) | `addFullText(Video::class, 'title', ['mode' => 'boolean'])` | `add_full_text_with(Video::title, db::Search::boolean)` |
| [Options](/searching#matching-terms) | `beginWithWildcard()`, `endWithWildcard(false)`, `ignoreCase()` | `begin_with_wildcard()`, `dont_end_with_wildcard()`, `ignore_case()` |
| [Optional values](/searching#conditional-clauses) | `when($value, fn ($search, $value) => ...)` | `when_some(value, \|search, value\| ...)` |
| [Paginate](/searching#pagination) | `paginate($perPage = 15, $pageName = 'page', $page = null)` before `search` | `paginate(15).page_name("page").page(1)`, then `.await` |
| [Search without a term](/results#getting-results-without-searching) | `add(Post::class)` and `search()` | `add(Post::title)` and `Hit::search("")` |
| Run | `search('howto')` returns a collection or a paginator | `get().await?` returns a `Vec<Hit>`, and `paginate(15).await?` a `Paginator<Hit>` |
| [Count](/results#counting-records) | `count('compile')` returns an `int` | `count().await?` returns a `u64` |
| [Parse terms](/results#standalone-parser) | `Search::parseTerms($terms, $callback)` returns a collection | `parse_terms(terms)` returns a `Vec<String>` |

## Behavior and Defaults {#behavior-and-defaults}

| | Laravel PHP | Laravel Rust |
| --- | --- | --- |
| [Default order column](/searching#basic-usage) | The model's *updated* column, which the model may customize, or else its primary key | The model's `updated_at` field, or else its primary key |
| [`%` and `_` in a term](/searching#wildcards) | Wildcards | Match only themselves |
| [Case in `LIKE` matches](/searching#wildcards) | Ignored on MySQL and SQLite with their default collations, and compared on PostgreSQL unless you call `ignoreCase` | Ignored on every database |
| [Both wildcards off](/searching#wildcards) | `column LIKE 'term'` | `lower(column) = lower(term)` |
| [Soft-deleted models](/columns-and-relationships#soft-deleted-models) | Left out by the `SoftDeletes` scope | Found, unless the query or relationship filters on `deleted_at` |
| [Ties in the order](/searching#ordering-by-a-column) | Left to the database | Broken by the order of adding, then by key |
| [Order columns on PostgreSQL](/searching#ordering-by-a-column) | Compared as text | Compared as text |
| [Relevance through relationships](/searching#ordering-by-relevance) | `OrderByRelevanceException` | Counts the model's own columns only |
| [Relevance of full-text models](/searching#ordering-by-relevance) | Term occurrences, as for every other model | The database's own score on MySQL and PostgreSQL |
| [Full-text search on PostgreSQL](/columns-and-relationships#database-differences) | A prefix match of each word with `to_tsquery` | Whole, stemmed words with `plainto_tsquery`, `websearch_to_tsquery`, or `phraseto_tsquery` |
| [Full-text search on SQLite](/columns-and-relationships#database-differences) | `LIKE` matches that leave out rows with a `NULL` column | `LIKE` matches that keep rows with a `NULL` column |
| [Query string in page links](/searching#query-string-parameters) | Kept after calling `withQueryString` | Always kept, and extended with `appends` |
| [Model identifier](/results#model-identifier) | `includeModelType('type')` and the model's `searchType` method | `#[serde(tag = "type")]` and `#[serde(rename = "...")]` on the enum |
| [Missing model at load time](/how-it-works#errors) | `null` in the results | `MissingModelError` |
| [No models added](/how-it-works#errors) | `Error` from the empty union | `NoModelsError` |
| Connection | The first model's connection | The first model's `#[model(connection)]`, or the default connection |

## Feature Availability {#feature-availability}

<a id="features-not-in-laravel-rust"></a>
<a id="only-in-laravel-rust"></a>

Most features are available in both. These are available in one of them:

| Feature | Laravel PHP | Laravel Rust |
| --- | --- | --- |
| [Sounds Like](/columns-and-relationships#sounds-like) | `soundsLike` | No. On MySQL, filter with `soundex` through `db::raw!`. |
| [Tapping into the searcher](/searching#tapping-into-the-searcher) | `tap` | No. Pass the search to a function, or use `when(true, ...)`. |
| Adding many models in one call | `addMany` | No. Chain `add`. |
| [JSON path columns](/columns-and-relationships#multiple-columns-per-model), such as `'title->nl'` | Yes | No |
| Table prefixes | Yes | No, because Laravel Rust connections have no table prefix |
| [Prefix matches in PostgreSQL full-text search](/columns-and-relationships#database-differences) | Yes | No |
| Customizing the *updated* column | Yes | No |
| [Typed results with an exhaustive `match`](/searching#handling-the-results) | No | Yes |
| [Compile-time checks of columns and relationships](/columns-and-relationships#search-through-nested-relationships) | No | Yes |
| [Inspecting the union without running it](/how-it-works#debugging-queries) | No. Use Laravel's query log. | `to_sql` |
| Keys of any type on PostgreSQL, such as UUIDs | No. The union types the key columns as `bigint`. | Yes |
| [Stable order of ties](/searching#ordering-by-a-column) | No | Yes |
