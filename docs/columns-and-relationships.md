---
title: Columns and Relationships
description: Constrain each model of a search, search multiple columns and nested relationships, use full-text search, and eager load relationships.
---

# Columns and Relationships

## Constraints and Scoped Queries {#constraints-and-scoped-queries}

To constrain a model, pass a query instead of the model's class name to the `add` method. The query may use [constraints and scopes](https://laravel.com/docs/master/eloquent#query-scopes). In Laravel Rust, pass the query and the columns to the `add_query` method, and constrain the query with `filter`:

::: code-group

```php [Laravel PHP]
Search::add(Post::published(), 'title')
    ->add(Video::where('views', '>', 2500), 'title')
    ->search('compile');
```

```rust [Laravel Rust]
Hit::search("compile")
    .add_query(Post::query().filter(Post::is_published()), Post::title)
    .add_query(Video::query().filter(Video::views.gt(2500)), Video::title)
    .get()
    .await?;
```

:::

The search uses the query you pass to find the matching models, and again to load them. A Laravel Rust search runs on the connection of the first model's `#[model(connection)]` attribute, or on the default connection.

### Soft-Deleted Models {#soft-deleted-models}

Laravel PHP leaves soft-deleted models out of a search, because the `SoftDeletes` trait adds a global scope to every query of the model. Laravel Rust has no global scopes, so a search also finds the models you soft deleted. To leave them out, filter the query on its `deleted_at` column:

::: code-group

```php [Laravel PHP]
Search::add(Post::class, 'title')
    ->search('compile');
```

```rust [Laravel Rust]
Hit::search("compile")
    .add_query(Post::query().filter(Post::deleted_at.is_null()), Post::title)
    .get()
    .await?;
```

:::

The same goes for relationships: `through(Post::comments, Comment::body)` also matches the bodies of soft-deleted comments. Give the relationship a `filter`, and search through it as before:

<!-- rust-check: compile-only -->
```rust
# use laravel::model::{HasMany, model};
# use crate::models::Comment;
#[model]
pub struct Post {
#     pub id: i64,
    // ...
    #[has_many(filter = Comment::deleted_at.is_null())]
    pub comments: HasMany<Comment>,
}
```

## Multiple Columns per Model {#multiple-columns-per-model}

To search through several columns of a model, pass an array of columns in Laravel PHP, or a tuple of columns in Laravel Rust:

::: code-group

```php [Laravel PHP]
Search::add(Post::class, ['title', 'body'])
    ->add(Video::class, ['title', 'subtitle'])
    ->search('eloquent');
```

```rust [Laravel Rust]
Hit::search("eloquent")
    .add((Post::title, Post::body))
    .add((Video::title, Video::subtitle))
    .get()
    .await?;
```

:::

A Laravel Rust tuple holds up to twelve columns, and an array or a `Vec` holds more. Each column is a `String` or an `Option<String>` field. Laravel PHP also searches JSON paths, such as `'title->nl'`.

## Search Through (Nested) Relationships {#search-through-nested-relationships}

You may also search through relationships, and through the relationships of those relationships. Laravel PHP names them with *dot* notation. In Laravel Rust, the `through` function takes a relationship and the columns of the related model, and nests for deeper relationships:

::: code-group

```php [Laravel PHP]
Search::add(Post::class, ['comments.body'])
    ->add(Video::class, ['posts.user.biography'])
    ->search('solution');
```

```rust [Laravel Rust]
use cross_model_search::through;

Hit::search("solution")
    .add(through(Post::comments, Comment::body))
    .add(through(Video::posts, through(Post::user, User::biography)))
    .get()
    .await?;
```

:::

A model matches when at least one of its related models matches. The Laravel Rust compiler checks each step, so `through(Post::comments, Video::title)` doesn't compile. You may mix a model's own columns with its relationships, such as `['title', 'comments.body']` or `(Post::title, through(Post::comments, Comment::body))`.

Laravel PHP doesn't support ordering by relevance when you search through relationships, and Laravel Rust counts only the model's own columns. See [Ordering by Relevance](/searching#ordering-by-relevance) for details.

## Full-Text Search {#full-text-search}

The `addFullText` method searches a model with your database's native full-text search, and its options choose how the database reads the terms, such as MySQL's boolean mode. In Laravel Rust, the `add_full_text` method takes the model's columns, as `add` does, and the `add_full_text_with` method also takes a function that configures the framework's `db::search` condition. To constrain the model, pass a query first to `add_full_text_query` or `add_full_text_query_with`:

::: code-group

```php [Laravel PHP]
Search::new()
    ->add(Post::class, 'title')
    ->addFullText(Video::class, 'title', ['mode' => 'boolean'])
    ->addFullText(Blog::class, ['title', 'subtitle', 'body'], ['mode' => 'boolean'])
    ->search('framework -css');
```

```rust [Laravel Rust]
use laravel::db;

Hit::search("framework -css")
    .add(Post::title)
    .add_full_text_with(Video::title, db::Search::boolean)
    .add_full_text_with((Blog::title, Blog::subtitle, Blog::body), db::Search::boolean)
    .get()
    .await?;
```

:::

The columns you list together need one full-text index, such as `$table->fullText(['title', 'subtitle', 'body'])` in a Laravel PHP migration or `table.full_text(["title", "subtitle", "body"])` in a Laravel Rust migration. Laravel Rust's `add_full_text` method searches with the database's default mode.

### Searching Relationships {#searching-relationships}

To search through relationships with full-text search, pass an array whose keys are the relationships and whose values are their columns in Laravel PHP. In Laravel Rust, pass `through` with the related columns:

::: code-group

```php [Laravel PHP]
Search::new()
    ->addFullText(Page::class, [
        'posts' => ['title', 'body'],
        'sections' => ['title', 'subtitle', 'body'],
    ])
    ->search('framework -css');
```

```rust [Laravel Rust]
use cross_model_search::through;

Hit::search("framework -css")
    .add_full_text(
        (
            through(Page::posts, (Post::title, Post::body)),
            through(Page::sections, (Section::title, Section::subtitle, Section::body)),
        ),
    )
    .get()
    .await?;
```

:::

The search matches each relationship's columns together, in their own `exists` subquery, so each relationship needs one full-text index on its table. In Laravel Rust, you may add the model's own columns to the same tuple, such as `(Page::title, through(Page::posts, ...))`.

### Database Differences {#database-differences}

Each database reads a full-text search in its own way:

| Database | Laravel PHP | Laravel Rust |
| --- | --- | --- |
| MySQL | `MATCH ... AGAINST` through Laravel's `whereFullText`, with the `mode` option | `MATCH ... AGAINST` through `db::search`. `db::Search::boolean` and `db::Search::expanded` choose the mode. |
| PostgreSQL | Each word becomes a prefix match, and a word with a `-` in front is excluded, as in `to_tsquery('english', 'framework:* & !css:*')`. The `mode` option has no effect. | `plainto_tsquery` by default, or `websearch_to_tsquery` and `phraseto_tsquery` through `db::Search::websearch` and `db::Search::phrase`. These match whole, stemmed words. `db::Search::boolean` fails. |
| SQLite | Each word must appear in one of the columns, and a word with a `-` in front must appear in none. A row whose column is `NULL` doesn't match. | Each word must appear in one of the columns, and a word with a `-` in front must appear in none. A `NULL` column counts as not containing the word. |

On PostgreSQL, Laravel Rust reads the same `-word` syntax through `db::Search::websearch`:

::: code-group

<!-- rust-check: compile-only -->
```rust [Laravel Rust]
use laravel::db;

Hit::search("framework -css")
    .add(Post::title)
    .add_full_text_with(Video::title, db::Search::websearch)
    .add_full_text_with((Blog::title, Blog::subtitle, Blog::body), db::Search::websearch)
    .get()
    .await?;
```

:::

Laravel Rust passes the search term to the database as you give it, without splitting it into keywords or adding wildcards.

## Sounds Like {#sounds-like}

In Laravel PHP, the `soundsLike` method searches for terms that sound similar. Laravel Rust has no phonetic match that works the same on each database, but on MySQL you may filter each model's query with `soundex`, which is what `SOUNDS LIKE` compares:

::: code-group

```php [Laravel PHP]
Search::new()
    ->add(Post::class, 'framework')
    ->add(Video::class, 'framework')
    ->soundsLike()
    ->search('larafel');
```

<!-- rust-check: compile-only -->
```rust [Laravel Rust]
use laravel::db;

let term = "larafel";

Hit::search("")
    .add_query(Post::query().filter(db::raw!("soundex(framework) = soundex({term})")), ())
    .add_query(Video::query().filter(db::raw!("soundex(framework) = soundex({term})")), ())
    .get()
    .await?;
```

:::

The Laravel PHP search matches sounds differently on each database. PostgreSQL compares `similarity(column, term) > 0.3`, which requires the `pg_trgm` extension. SQLite compares the lowercased column with a few spelling variants of the term, such as `ph` for `f`, and with the term's first three and last two letters. MySQL has the native `SOUNDS LIKE` operator.

In the Laravel Rust example, `db::raw!` binds `{term}` as a parameter. A model added without columns isn't filtered by the search term, so the search runs with an empty one. PostgreSQL offers `soundex` through its `fuzzystrmatch` extension, and SQLite only when it's compiled with `SQLITE_SOUNDEX`.

## Eager Loading Relationships {#eager-loading-relationships}

Eager loading relationships is fully supported as well. Add the relationships to the query you pass to `add` in Laravel PHP, or to `add_query` in Laravel Rust:

::: code-group

```php [Laravel PHP]
Search::add(Post::with('comments'), 'title')
    ->add(Video::with('likes'), 'title')
    ->search('guitar');
```

```rust [Laravel Rust]
Hit::search("guitar")
    .add_query(Post::query().with(Post::comments), Post::title)
    .add_query(Video::query().with(Video::likes), Video::title)
    .get()
    .await?;
```

:::

The search loads each model type with one query, which runs that model's eager loads. In Laravel Rust, the query may also count a relationship without loading it, such as `Video::query().with_count(Video::likes)`.

Laravel Rust never loads a relationship lazily. Reading one that the model's query didn't load, such as `post.comments` after `add(Post::title)`, panics with the `with` call to add. A result that you serialize, such as in Inertia props, leaves out the relationships it didn't load.
