# Changelog

All notable changes to `laravel-cross-model-search` will be documented in this file.

## Unreleased

## 0.3.0-beta.2 - 2026-12-27

- Support Laravel Rust 0.6 and 0.7, next to 0.5.

## 0.3.0-beta.1 - 2026-12-22

- Require Laravel Rust 0.5. Applications on Laravel Rust 0.3 should stay on 0.2.0-beta.1.

## 0.2.0-beta.1 - 2026-12-11

- Require Laravel Rust 0.3. Applications on Laravel Rust 0.1 should stay on 0.1.0-beta.4.
- Take Laravel Rust's `db::Row` instead of `db::AnyRow` in `SearchResult::decode_key` and `Key::decode`. A hand-written `SearchResult` implementation needs the new `decode_key` signature, while `#[derive(SearchResult)]` needs no change.

## 0.1.0-beta.4 - 2026-12-02

- Document how to leave out soft-deleted models, which Laravel Rust doesn't filter with a global scope.
- Document that SQLite timestamps written by Laravel PHP and Laravel Rust don't sort together.
- Add a skill for coding agents in `skills/laravel-cross-model-search`.

## 0.1.0-beta.3 - 2026-12-02

- Remove the `bool` argument from `begin_with_wildcard` and `ignore_case`. Call `begin_with_wildcard()` instead of `begin_with_wildcard(true)`, and `ignore_case()` instead of `ignore_case(true)`.
- Replace `end_with_wildcard(false)` with `dont_end_with_wildcard()`.
- Order by relevance through a `through` relation instead of failing. Relevance counts the terms in each model's own columns only, so a model that matches only through a relation ranks last. Remove `OrderByRelevanceError`.

## 0.1.0-beta.2 - 2026-12-02

- Add a required `query` method to `FromModel`, which starts the query that `add` searches through. The derive generates it from each model's `query` method. Add it to each `FromModel` implementation you wrote by hand.
- Mark `OrderByRelevanceError`, `NoModelsError` and `MissingModelError` as `#[non_exhaustive]`, so a new field is no longer a breaking change. Check for them with `error.is::<NoModelsError>()` instead of constructing them.

## 0.1.0-beta.1 - 2026-12-01

The first beta of Cross Model Search for Laravel Rust. Releases before 1.0 may include breaking changes to its API.

* Search through multiple models at once with `Hit::search(terms)`, where `Hit` is an enum that derives `SearchResult` with a variant for each model.
* Add a model with `add(Post::title)`, or constrain it and eager load its relationships with `add_query`.
* Search through one or more columns, and through (nested) relationships with `through`.
* Full-text search on MySQL and PostgreSQL with `add_full_text`, and a `LIKE` fallback on SQLite.
* Sort by each model's order column, by relevance, or by model type.
* Pagination and simple pagination that read the page from the request and keep its query string.
* Count the results with `count`, and inspect the query with `to_sql`.
* Wildcards, exact matches, case-insensitive matching, and the `parse_terms` parser.
