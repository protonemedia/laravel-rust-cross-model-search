//! The SQL that a search sends to PostgreSQL, MySQL and SQLite. No server runs these tests: the
//! `pgsql`, `mysql` and `sqlite` connections never connect, and the tests compare the compiled SQL
//! instead.

mod support;

use cross_model_search::{Search, through};
use laravel::db::{self, Value};

use support::{Blog, Comment, Hit, Page, Post, Video, app};

/// The SQL and bindings of `search` for `terms` on `connection`, or its error.
async fn compiled(
    connection: &str,
    search: impl FnOnce(&str) -> Search<Hit>,
    terms: &str,
) -> Result<(String, Vec<Value<'static>>), String> {
    let search = search(terms);
    let app = app();
    app.scope(async || {
        db::using_connection(connection.to_owned(), async { search.to_sql() })
            .await
            .map(|sql| (sql.text().to_owned(), sql.bindings().to_vec()))
            .map_err(|error| error.to_string())
    })
    .await
}

fn text(text: &str) -> Value<'static> {
    let text: Value<'static> = text.to_owned().into();
    text
}

fn posts_and_videos(terms: &str) -> Search<Hit> {
    Hit::search(terms)
        .add((Post::title, through(Post::comments, Comment::body)))
        .add((Video::title, Video::subtitle))
        .order_by_model::<(Video, Post)>()
        .order_by_desc()
        .when(true, |search| search)
}

#[tokio::test]
async fn postgres_types_the_null_keys_and_reads_the_order_columns_as_text() {
    let (sql, bindings) = compiled("pgsql", posts_and_videos, "foo").await.unwrap();

    assert_eq!(
        sql,
        concat!(
            r#"(select 0 as "__registration", 0 as "__variant", "posts"."id" as "__key_0", "#,
            r#"(select "videos"."id" from "videos" where 1 = 0) as "__key_1", "#,
            r#"cast("posts"."updated_at" as text) as "__order", 1 as "__rank" from "posts" "#,
            r#"where "posts"."title"::text ilike $1 or exists (select * from "comments" "#,
            r#"where "comments"."body"::text ilike $2 and "comments"."post_id" = "posts"."id")) "#,
            r#"union all "#,
            r#"(select 1 as "__registration", 1 as "__variant", "#,
            r#"(select "posts"."id" from "posts" where 1 = 0) as "__key_0", "videos"."id" as "__key_1", "#,
            r#"cast("videos"."updated_at" as text) as "__order", 0 as "__rank" from "videos" "#,
            r#"where "videos"."title"::text ilike $3 or "videos"."subtitle"::text ilike $4) "#,
            r#"order by "__rank" desc, "__order" desc, "__registration" asc, "__key_0" asc, "__key_1" asc"#,
        )
    );
    assert_eq!(
        bindings,
        [text("foo%"), text("foo%"), text("foo%"), text("foo%")]
    );
}

#[tokio::test]
async fn mysql_selects_plain_nulls_and_order_columns() {
    let (sql, bindings) = compiled("mysql", posts_and_videos, "foo").await.unwrap();

    assert_eq!(
        sql,
        concat!(
            "(select 0 as `__registration`, 0 as `__variant`, `posts`.`id` as `__key_0`, null as `__key_1`, ",
            "`posts`.`updated_at` as `__order`, 1 as `__rank` from `posts` ",
            "where `posts`.`title` like ? or exists (select * from `comments` ",
            "where `comments`.`body` like ? and `comments`.`post_id` = `posts`.`id`)) ",
            "union all ",
            "(select 1 as `__registration`, 1 as `__variant`, null as `__key_0`, `videos`.`id` as `__key_1`, ",
            "`videos`.`updated_at` as `__order`, 0 as `__rank` from `videos` ",
            "where `videos`.`title` like ? or `videos`.`subtitle` like ?) ",
            "order by `__rank` desc, `__order` desc, `__registration` asc, `__key_0` asc, `__key_1` asc",
        )
    );
    assert_eq!(
        bindings,
        [text("foo%"), text("foo%"), text("foo%"), text("foo%")]
    );
}

#[tokio::test]
async fn wildcards_escape_the_terms_and_bind_them() {
    let search = |terms: &str| {
        Hit::search(terms)
            .add(Post::title)
            .begin_with_wildcard()
            .when(true, |search| search)
    };

    let (_, bindings) = compiled("pgsql", &search, "100% snake_case").await.unwrap();

    assert_eq!(bindings, [text("%100\\%%"), text("%snake\\_case%")]);
}

#[tokio::test]
async fn whole_terms_and_exact_matches_ignoring_case_compare_lowercase_values() {
    let whole = |terms: &str| {
        Hit::search(terms)
            .add(Post::title)
            .dont_end_with_wildcard()
            .when(true, |search| search)
    };
    let exact = |terms: &str| {
        Hit::search(terms)
            .add(Post::title)
            .exact_match()
            .when(true, |search| search)
    };

    let (sql, bindings) = compiled("pgsql", &whole, "Foo").await.unwrap();
    assert!(
        sql.contains(r#"where lower("posts"."title") = $1"#),
        "{sql}"
    );
    assert_eq!(bindings, [text("foo")]);

    let (sql, bindings) = compiled("mysql", &exact, "Foo").await.unwrap();
    assert!(sql.contains("where `posts`.`title` = ?"), "{sql}");
    assert_eq!(bindings, [text("Foo")]);

    let (sql, bindings) = compiled("mysql", |terms: &str| exact(terms).ignore_case(), "Foo")
        .await
        .unwrap();
    assert!(sql.contains("where lower(`posts`.`title`) = ?"), "{sql}");
    assert_eq!(bindings, [text("foo")]);
}

#[tokio::test]
async fn postgres_full_text_searches_each_group_of_columns() {
    let search = |terms: &str| {
        Hit::search(terms)
            .add_full_text_with((Blog::title, Blog::body), db::Search::websearch)
            .add_full_text((
                Video::title,
                through(Video::pages, (Page::title, Page::body)),
            ))
            .when(true, |search| search)
    };

    let (sql, bindings) = compiled("pgsql", &search, "framework -css").await.unwrap();

    assert!(
        sql.contains(concat!(
            r#"from "blogs" where (to_tsvector('english', coalesce("blogs"."title", '')) || "#,
            r#"to_tsvector('english', coalesce("blogs"."body", ''))) @@ websearch_to_tsquery('english', $1))"#,
        )),
        "{sql}"
    );
    assert!(
        sql.contains(concat!(
            r#"from "videos" where (to_tsvector('english', coalesce("videos"."title", ''))) "#,
            r#"@@ plainto_tsquery('english', $2) or exists (select * from "pages" "#,
            r#"where (to_tsvector('english', coalesce("pages"."title", '')) || "#,
            r#"to_tsvector('english', coalesce("pages"."body", ''))) @@ plainto_tsquery('english', $3) "#,
            r#"and "pages"."video_id" = "videos"."id")"#,
        )),
        "{sql}"
    );
    assert_eq!(
        bindings,
        [
            text("framework -css"),
            text("framework -css"),
            text("framework -css")
        ]
    );
}

#[tokio::test]
async fn mysql_full_text_searches_in_boolean_mode_and_orders_by_its_score() {
    let search = |terms: &str| {
        Hit::search(terms)
            .add(Post::title)
            .add_full_text_with((Blog::title, Blog::body), db::Search::boolean)
            .order_by_relevance()
            .when(true, |search| search)
    };

    let (sql, bindings) = compiled("mysql", &search, "framework -css").await.unwrap();

    assert!(
        sql.contains(concat!(
            "coalesce(char_length(lower(`posts`.`title`)) - char_length(replace(lower(`posts`.`title`), ",
            "_utf8mb4 X'6672616d65776f726b', _utf8mb4 X'72616d65776f726b')), 0) + ",
            "coalesce(char_length(lower(`posts`.`title`)) - char_length(replace(lower(`posts`.`title`), ",
            "_utf8mb4 X'2d637373', _utf8mb4 X'637373')), 0) as `__relevance`",
        )),
        "{sql}"
    );
    assert!(
        sql.contains(concat!(
            "match (`blogs`.`title`, `blogs`.`body`) against (? in boolean mode) as `__relevance` from `blogs` ",
            "where match (`blogs`.`title`, `blogs`.`body`) against (? in boolean mode)",
        )),
        "{sql}"
    );
    assert!(
        sql.ends_with("order by `__relevance` desc, `__order` asc, `__registration` asc, `__key_0` asc, `__key_3` asc"),
        "{sql}"
    );
    assert_eq!(
        bindings,
        [
            text("framework%"),
            text("-css%"),
            text("framework -css"),
            text("framework -css")
        ]
    );
}

#[tokio::test]
async fn postgres_orders_full_text_searches_by_their_rank_and_escapes_counted_terms() {
    let search = |terms: &str| {
        Hit::search(terms)
            .add(Post::title)
            .add_full_text_with(Blog::title, db::Search::websearch)
            .order_by_relevance()
            .when(true, |search| search)
    };

    let (sql, _) = compiled("pgsql", &search, "o'brien").await.unwrap();

    assert!(
        sql.contains(concat!(
            r#"coalesce(char_length(lower("posts"."title")) - "#,
            r#"char_length(replace(lower("posts"."title"), E'o''brien', E'''brien')), 0) as "__relevance""#,
        )),
        "{sql}"
    );
    assert!(
        sql.contains(concat!(
            r#"ts_rank(to_tsvector('english', coalesce("blogs"."title", '')), "#,
            r#"websearch_to_tsquery('english', $2)) as "__relevance""#,
        )),
        "{sql}"
    );
}

#[tokio::test]
async fn a_full_text_mode_of_another_database_fails_to_compile() {
    let boolean = |terms: &str| {
        Hit::search(terms)
            .add_full_text_with(Blog::title, db::Search::boolean)
            .when(true, |search| search)
    };
    let websearch = |terms: &str| {
        Hit::search(terms)
            .add_full_text_with(Blog::title, db::Search::websearch)
            .when(true, |search| search)
    };

    assert_eq!(
        compiled("pgsql", &boolean, "framework").await.unwrap_err(),
        "`boolean` full-text search runs only on MySQL"
    );
    assert_eq!(
        compiled("mysql", &websearch, "framework")
            .await
            .unwrap_err(),
        "`websearch` full-text search runs only on PostgreSQL"
    );
}

#[tokio::test]
async fn sqlite_matches_full_text_terms_with_like() {
    let search = |terms: &str| {
        Hit::search(terms)
            .add_full_text_with((Blog::title, Blog::body), db::Search::boolean)
            .add_full_text(Page::subtitle)
            .when(true, |search| search)
    };

    let (sql, bindings) = compiled("sqlite", &search, "framework -css").await.unwrap();

    assert!(
        sql.contains(concat!(
            "from `blogs` where (`blogs`.`title` like ? escape '\\' or `blogs`.`body` like ? escape '\\') ",
            "and `blogs`.`title` not like ? escape '\\' and `blogs`.`body` not like ? escape '\\')",
        )),
        "{sql}"
    );
    assert!(
        sql.contains(concat!(
            "from `pages` where `pages`.`subtitle` like ? escape '\\' ",
            "and (`pages`.`subtitle` is null or `pages`.`subtitle` not like ? escape '\\')",
        )),
        "{sql}"
    );
    assert_eq!(
        bindings,
        [
            text("%framework%"),
            text("%framework%"),
            text("%css%"),
            text("%css%"),
            text("%framework%"),
            text("%css%")
        ]
    );
}

#[tokio::test]
async fn a_search_without_terms_selects_every_row() {
    let search = |terms: &str| {
        Hit::search(terms)
            .add_query(
                Post::query().filter(Post::published_at.is_not_null()),
                Post::title,
            )
            .when(true, |search| search)
    };

    let (sql, bindings) = compiled("pgsql", &search, "").await.unwrap();

    assert_eq!(
        sql,
        concat!(
            r#"(select 0 as "__registration", 0 as "__variant", "posts"."id" as "__key_0", "#,
            r#"cast("posts"."updated_at" as text) as "__order" from "posts" "#,
            r#"where "posts"."published_at" is not null) "#,
            r#"order by "__order" asc, "__registration" asc, "__key_0" asc"#,
        )
    );
    assert!(bindings.is_empty());
}

#[tokio::test]
async fn mysql_full_text_with_a_mode_takes_the_model_from_its_columns_or_a_query() {
    let inferred =
        |terms: &str| Hit::search(terms).add_full_text_with(Blog::title, db::Search::boolean);
    let queried = |terms: &str| {
        Hit::search(terms).add_full_text_query_with(Blog::query(), Blog::title, db::Search::boolean)
    };
    let constrained = |terms: &str| {
        Hit::search(terms).add_full_text_query_with(
            Blog::query().filter(Blog::id.gt(1)),
            Blog::title,
            db::Search::boolean,
        )
    };

    let (sql, _) = compiled("mysql", inferred, "framework -css").await.unwrap();

    assert!(sql.contains("in boolean mode"), "{sql}");
    assert_eq!(
        compiled("mysql", queried, "framework -css")
            .await
            .unwrap()
            .0,
        sql
    );

    let (sql, _) = compiled("mysql", constrained, "framework -css")
        .await
        .unwrap();

    assert!(sql.contains("in boolean mode"), "{sql}");
    assert!(sql.contains("`blogs`.`id` > ?"), "{sql}");
}
