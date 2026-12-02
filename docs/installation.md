---
title: Installation
description: Check the requirements, install Laravel Cross Eloquent Search with Composer or Cross Model Search with Cargo, and declare the result type of your searches.
---

# Installation

## Requirements {#requirements}

Laravel Cross Eloquent Search for Laravel PHP and Cross Model Search for Laravel Rust have the following requirements:

| Dependency | Laravel PHP | Laravel Rust |
| --- | --- | --- |
| Language | PHP 8.3 or higher | Rust 1.99 or higher, edition 2024 |
| Framework | Laravel 12.0 or higher | Laravel Rust 0.1 |
| Database | MySQL 8.0+, PostgreSQL 12+, or SQLite 3.8+ | MySQL 8.0+, PostgreSQL 12+, or SQLite 3 |

Sounds Like on PostgreSQL requires the `pg_trgm` extension. A Laravel Rust application enables its database driver through one of Laravel Rust's `database-sqlite`, `database-postgres`, or `database-mysql` features.

## Installing the Package {#installing-the-package}

Install Laravel Cross Eloquent Search with Composer, or Cross Model Search with Cargo:

::: code-group

```bash [Laravel PHP]
composer require protonemedia/laravel-cross-eloquent-search
```

```bash [Laravel Rust]
cargo add laravel-cross-model-search@0.1.0-beta.3
```

:::

Laravel discovers the package's service provider, which registers the `Search` facade. The Laravel Rust package needs no registration, because a search starts from your [result type](#declaring-the-result-type).

> [!WARNING]
> Cross Model Search for Laravel Rust is in beta. Releases before 1.0 may include breaking changes to its API, which the [upgrade guide](/upgrade-guide) lists.

## Declaring the Result Type {#declaring-the-result-type}

A Laravel PHP search returns an Eloquent collection, which may hold any model. A Laravel Rust search returns a list of one type, so you declare that type once: an enum with a variant for each model you search through. Derive `SearchResult` on it, and place it next to your models, such as in `src/models/hit.rs`:

::: code-group

```rust [Laravel Rust]
// src/models/hit.rs
use cross_model_search::SearchResult;
use serde::Serialize;

use crate::models::{Blog, Comment, Page, Post, Video};

#[derive(SearchResult, Serialize)]
#[serde(tag = "type")]
pub enum Hit {
    Post(Post),
    Video(Video),
    Comment(Comment),
    Blog(Blog),
    Page(Page),
}
```

:::

Re-export it from `src/models/mod.rs` with `pub use hit::Hit;`, so your handlers import it from `crate::models`, as they do your models.

Each variant holds one model, and each model has one variant. The derive gives the enum a `search` function, so `Hit::search("howto")` starts a search that returns `Hit` values. A search that adds a model the enum doesn't hold fails to compile.

`Serialize` and `#[serde(tag = "type")]` are optional. They add the model type to the JSON of each result, as described in [Model Identifier](/results#model-identifier).

## Agent Skill {#agent-skill}

The repository includes a skill for coding agents that covers the Laravel Rust API and its differences from Laravel PHP. Laravel Rust applications keep their skills in `.agents/skills`, so download it there from your application's root:

```bash
mkdir -p .agents/skills && curl -sL https://github.com/protonemedia/laravel-rust-cross-model-search/archive/refs/heads/main.tar.gz \
    | tar -xz -C .agents/skills --strip-components=2 laravel-rust-cross-model-search-main/skills/laravel-cross-model-search
```

## The Example Models {#models-in-the-examples}

The examples in this documentation search the same models in Laravel PHP and Laravel Rust:

| Model | Columns | Relationships |
| --- | --- | --- |
| `Post` | `title`, `body`, `framework`, `published_at`, `deleted_at` | `comments`, `user` |
| `Video` | `title`, `subtitle`, `description`, `framework`, `views`, `released_at` | `posts`, `likes` |
| `Comment` | `body`, `deleted_at` | |
| `User` | `biography` | |
| `Blog` | `title`, `subtitle`, `body` | |
| `Page` | `title` | `posts`, `sections` |

`Post` and `Comment` use [soft deletes](/columns-and-relationships#soft-deleted-models), and `Post` has a `published` scope. In Laravel PHP, the scope is the `scopePublished` method. In Laravel Rust, it's a function that returns a condition, named `is_published` because `#[model]` already uses each field's name for its column:

<!-- php-check: lint -->
::: code-group

```php [Laravel PHP]
use Illuminate\Database\Eloquent\Builder;

class Post extends Model
{
    public function scopePublished(Builder $query): void
    {
        $query->whereNotNull('published_at');
    }
}
```

<!-- rust-check: in-prelude -->
```rust [Laravel Rust]
use laravel::db::Condition;

impl Post {
    pub fn is_published() -> Condition {
        Post::published_at.is_not_null()
    }
}
```

:::

In Laravel Rust, `Post::title` is the column that `#[model]` generates for the `title` field, and `Post::comments` is the relationship it generates for the `comments` field. The Laravel Rust examples run in an `async` function that returns a `laravel::Result`, so they may use `.await?`.
