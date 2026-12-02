---
name: laravel-cross-model-search
description: Searches several Laravel for Rust models at once with the laravel-cross-model-search crate (`cross_model_search`), returning one sorted, paginated list. Use when adding a search across models, declaring the `SearchResult` enum, searching through relationships, or porting a Laravel PHP app that uses protonemedia/laravel-cross-eloquent-search.
---

# Cross Model Search

Read the full documentation at https://protone.media/open-source-docs/laravel-cross-model-search/introduction, or all of it as one file at https://protone.media/open-source-docs/laravel-cross-model-search/llms-full.txt. The crate is named `laravel-cross-model-search`, and its library `cross_model_search`.

## The Result Enum

- Declare one enum with a variant per model, in `src/models/hit.rs`, and re-export it from `src/models/mod.rs` with `pub use hit::Hit;`.
- Derive `SearchResult`, and `Serialize` with `#[serde(tag = "type")]` when the results go to JSON or Inertia props, so each result carries its model type.

```rust
// src/models/hit.rs
use cross_model_search::SearchResult;
use serde::Serialize;

use crate::models::{Post, Video};

#[derive(SearchResult, Serialize)]
#[serde(tag = "type")]
pub enum Hit {
    Post(Post),
    Video(Video),
}
```

## Searching

- Start with `Hit::search(terms)`, add each model's columns, and finish with `.get().await?`, `.paginate(15).await?`, `.simple_paginate(15).await?` or `.count().await?`.
- `add(Post::title)` infers the model from its columns. Pass several columns as a tuple: `add((Post::title, Post::body))`.
- To constrain a model or eager load its relationships, pass a query: `add_query(Post::query().filter(Post::published_at.is_not_null()).with(Post::user), Post::title)`.
- Search through relationships with `through`: `add((Post::title, through(Post::comments, Comment::body)))`. Nest `through` for deeper relationships.
- Add models conditionally with `when(bool, |search| ...)` and `when_some(option, |search, value| ...)`, such as for a type filter from the request.
- Each term matches the start of a value by default. Call `begin_with_wildcard()` to match it anywhere, or `dont_end_with_wildcard()`, `exact_match()`, `ignore_case()` and `dont_parse_term()`. None of these take arguments.
- Full-text search: `add_full_text`, `add_full_text_query`, and the `_with` variants that configure the search last. SQLite falls back to `LIKE`.

## Sorting

- Results are sorted by each model's `updated_at` (or its key), oldest first. Call `order_by_desc()` for newest first.
- `order_by(Post::published_at)` sets the order column of that model only, wherever it appears in the chain. Give every model an order column of a comparable type.
- `order_by_relevance()` counts the terms in each model's own columns; columns reached with `through` don't count.
- `order_by_model::<(Post, Video)>()` groups the results by model type.

## Differences From Laravel PHP

- **Soft deletes:** there are no global scopes, so a search finds soft-deleted models. Filter them out with `add_query(Post::query().filter(Post::deleted_at.is_null()), ...)`, and give relationships a filter: `#[has_many(filter = Comment::deleted_at.is_null())]`.
- **Relationships never load lazily.** Reading `post.user` on a result whose query didn't call `.with(Post::user)` panics. Serialized results leave unloaded relationships out, so type them as optional in the frontend.
- `%` and `_` in a term match only themselves, and `LIKE` matches ignore case on every database.
- On SQLite, rows that Laravel PHP wrote (`2026-12-01 23:58:37`) and rows that Laravel Rust wrote (`2026-12-01T23:58:36+00:00`) don't sort together by time. Convert one format before relying on the order.
- Errors are values: `NoModelsError` when no model was added, and `MissingModelError` when a found model disappears before it loads. Check them with `error.is::<NoModelsError>()`.

## Testing

- Seed models of every type with interleaved `updated_at` values, and assert on the order of the result types, not only on their count.
- Call `to_sql()?` on a search to inspect the query it runs.
