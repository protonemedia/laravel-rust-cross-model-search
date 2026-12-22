//! The PHP package's `tests/SearchTest.php`, ported test by test, on in-memory SQLite. Each test
//! names the PHP test it ports.

mod support;

use cross_model_search::{Search, parse_terms, through};
use laravel::db::{self, Driver};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

use support::{Blog, Comment, Hit, Page, Post, Tag, Video, at, excluding_words, labels, run};

/// `it_can_search_two_models_and_orders_by_updated_at_by_default`
#[tokio::test]
async fn searches_two_models_and_orders_by_updated_at_by_default() -> laravel::Result<()> {
    run(async |app| {
        let post_a = create!(Post { title: "foo" }).await?;
        create!(Post { title: "bar" }).await?;
        app.travel_to(at("2026-11-02T09:00:00Z"));
        let video_a = create!(Video { title: "foo" }).await?;
        create!(Video { title: "bar" }).await?;

        let results = Hit::search("foo")
            .add(Post::title)
            .add(Video::title)
            .get()
            .await?;

        assert_eq!(
            labels(&results),
            [format!("Video{}", video_a.id), format!("Post{}", post_a.id)]
        );

        Ok(())
    })
    .await
}

/// `it_can_search_in_multiple_columns`
#[tokio::test]
async fn searches_in_multiple_columns() -> laravel::Result<()> {
    run(async |_| {
        create!(Post { title: "foo" }).await?;
        create!(Post { title: "bar" }).await?;
        create!(Video { title: "foo" }).await?;
        create!(Video {
            title: "bar",
            subtitle: "foo"
        })
        .await?;

        let results = Hit::search("foo")
            .add(Post::title)
            .add((Video::title, Video::subtitle))
            .get()
            .await?;

        assert_eq!(labels(&results), ["Post1", "Video1", "Video2"]);

        Ok(())
    })
    .await
}

/// `it_can_count_the_results`
#[tokio::test]
async fn counts_the_results() -> laravel::Result<()> {
    run(async |_| {
        create!(Post { title: "foo" }).await?;
        create!(Post { title: "bar" }).await?;
        create!(Video { title: "foo" }).await?;
        create!(Video {
            title: "bar",
            subtitle: "foo"
        })
        .await?;

        let count = Hit::search("foo")
            .add(Post::title)
            .add((Video::title, Video::subtitle))
            .count()
            .await?;

        assert_eq!(count, 3);

        Ok(())
    })
    .await
}

/// `it_can_search_for_a_phrase`
#[tokio::test]
async fn searches_for_a_phrase() -> laravel::Result<()> {
    run(async |_| {
        create!(Post { title: "foo" }).await?;
        let post_b = create!(Post { title: "bar bar" }).await?;
        create!(Video { title: "foo" }).await?;
        create!(Video { title: "bar" }).await?;

        let results = Hit::search("\"bar bar\"")
            .add(Post::title)
            .add(Video::title)
            .get()
            .await?;

        assert_eq!(labels(&results), [format!("Post{}", post_b.id)]);

        Ok(())
    })
    .await
}

/// `it_has_an_option_to_dont_split_the_search_term`
#[tokio::test]
async fn can_search_for_the_whole_term_without_splitting_it() -> laravel::Result<()> {
    run(async |_| {
        create!(Post { title: "foo" }).await?;
        let post_b = create!(Post { title: "bar bar" }).await?;
        create!(Video { title: "foo" }).await?;
        create!(Video { title: "bar" }).await?;

        let results = Hit::search("bar bar")
            .add(Post::title)
            .add(Video::title)
            .dont_parse_term()
            .get()
            .await?;

        assert_eq!(labels(&results), [format!("Post{}", post_b.id)]);

        Ok(())
    })
    .await
}

/// `it_has_an_option_to_ignore_the_case`
///
/// The PHP test searches a JSON path, and skips itself on SQLite and PostgreSQL. `like` already
/// ignores case here, so this port checks the option where it matters: an exact match. The default
/// collations of MySQL and MariaDB ignore case even without the option.
#[tokio::test]
async fn can_ignore_the_case_of_an_exact_match() -> laravel::Result<()> {
    run(async |_| {
        let collation_ignores_case = matches!(
            db::default_connection()?.driver(),
            Driver::MySql | Driver::MariaDb
        );
        create!(Post { title: "foo" }).await?;
        create!(Post { title: "bar bar" }).await?;
        create!(Video { title: "Foo" }).await?;
        create!(Video { title: "foobar" }).await?;

        let search = |terms: &str| {
            Hit::search(terms)
                .add(Post::title)
                .add(Video::title)
                .exact_match()
        };

        assert_eq!(
            labels(&search("FOO").get().await?),
            if collation_ignores_case {
                vec!["Post1", "Video1"]
            } else {
                vec![]
            }
        );
        assert_eq!(
            labels(&search("FOO").ignore_case().get().await?),
            ["Post1", "Video1"]
        );

        let prefixes = Hit::search("FOO")
            .add(Post::title)
            .add(Video::title)
            .begin_with_wildcard()
            .ignore_case()
            .get()
            .await?;
        assert_eq!(labels(&prefixes), ["Post1", "Video1", "Video2"]);

        Ok(())
    })
    .await
}

/// `it_has_a_method_to_parse_the_terms`
#[test]
fn parses_the_terms() {
    assert_eq!(parse_terms("foo"), ["foo"]);
    assert_eq!(parse_terms("foo "), ["foo"]);
    assert_eq!(parse_terms(" foo "), ["foo"]);
    assert_eq!(parse_terms("foo bar"), ["foo", "bar"]);
    assert_eq!(parse_terms("\"foo bar\""), ["foo bar"]);

    // PHP passes a callback; in Rust, iterate the terms.
    let keyed: Vec<String> = parse_terms("foo bar")
        .iter()
        .enumerate()
        .map(|(key, term)| format!("{key}{term}"))
        .collect();
    assert_eq!(keyed, ["0foo", "1bar"]);
}

/// `it_can_search_without_a_term`
#[tokio::test]
async fn searches_without_a_term() -> laravel::Result<()> {
    run(async |_| {
        create!(Post { title: "foo" }).await?;
        create!(Post { title: "bar" }).await?;
        create!(Video { title: "foo" }).await?;
        create!(Video { title: "bar" }).await?;

        let results = Hit::search("")
            .add_query(Post::query(), ())
            .order_by(Post::updated_at)
            .add_query(Video::query(), ())
            .order_by(Video::published_at)
            .get()
            .await?;

        assert_eq!(results.len(), 4);

        Ok(())
    })
    .await
}

/// `it_can_conditionally_add_queries`
#[tokio::test]
async fn adds_models_conditionally() -> laravel::Result<()> {
    run(async |_| {
        let post_a = create!(Post { title: "foo" }).await?;
        create!(Post { title: "bar" }).await?;
        create!(Video { title: "foo" }).await?;
        create!(Video { title: "bar" }).await?;

        let results = Hit::search("foo")
            .when(true, |search| search.add(Post::title))
            .when(false, |search| {
                search.add(Video::title).order_by(Video::published_at)
            })
            .get()
            .await?;

        assert_eq!(labels(&results), [format!("Post{}", post_a.id)]);

        Ok(())
    })
    .await
}

/// Not in the PHP tests: `when_some` applies its clauses with the value inside `Some`.
#[tokio::test]
async fn adds_models_for_an_optional_value() -> laravel::Result<()> {
    run(async |_| {
        create!(Post { title: "foo" }).await?;
        create!(Video { title: "foo" }).await?;

        let only = |model: Option<&str>| {
            Hit::search("foo")
                .add(Post::title)
                .when_some(model, |search, model| {
                    search.when(model == "video", |search| search.add(Video::title))
                })
        };

        assert_eq!(labels(&only(None).get().await?), ["Post1"]);
        assert_eq!(
            labels(&only(Some("video")).get().await?),
            ["Post1", "Video1"]
        );

        Ok(())
    })
    .await
}

/// `it_can_add_many_models_at_once`
///
/// `addMany` isn't ported; chaining `add` does the same, including the same model twice with
/// another order column.
#[tokio::test]
async fn adds_the_same_model_twice_with_its_own_order_column() -> laravel::Result<()> {
    run(async |_| {
        let video_a = create!(Video { title: "foo" }).await?;
        let video_b = create!(Video {
            title: "bar",
            subtitle: "foo"
        })
        .await?;

        let results = Hit::search("foo")
            .add(Video::title)
            .add(Video::subtitle)
            .order_by(Video::created_at)
            .get()
            .await?;

        assert_eq!(
            labels(&results),
            [
                format!("Video{}", video_a.id),
                format!("Video{}", video_b.id)
            ]
        );

        Ok(())
    })
    .await
}

/// `it_can_search_on_the_left_side_of_the_term`
#[tokio::test]
async fn matches_the_start_of_a_value_unless_the_end_wildcard_is_off() -> laravel::Result<()> {
    run(async |_| {
        create!(Video { title: "foo" }).await?;

        let search = |terms: &str| Hit::search(terms).add(Video::title);

        assert_eq!(search("fo").get().await?.len(), 1);
        assert_eq!(search("fo").dont_end_with_wildcard().get().await?.len(), 0);
        assert_eq!(search("FOO").dont_end_with_wildcard().get().await?.len(), 1);
        assert_eq!(search("oo").get().await?.len(), 0);
        assert_eq!(search("oo").begin_with_wildcard().get().await?.len(), 1);
        assert_eq!(
            search("o")
                .begin_with_wildcard()
                .dont_end_with_wildcard()
                .get()
                .await?
                .len(),
            1
        );

        Ok(())
    })
    .await
}

/// Not in the PHP tests: `%` and `_` in a term match only themselves, because the framework's
/// `starts_with` and `contains` escape them.
#[tokio::test]
async fn wildcards_in_terms_match_only_themselves() -> laravel::Result<()> {
    run(async |_| {
        create!(Video {
            title: "100% organic"
        })
        .await?;
        create!(Video {
            title: "100 organic"
        })
        .await?;
        create!(Video {
            title: "snake_case"
        })
        .await?;

        let search = |terms: &str| Hit::search(terms).add(Video::title);

        assert_eq!(labels(&search("100%").get().await?), ["Video1"]);
        assert_eq!(labels(&search("snake_").get().await?), ["Video3"]);
        assert_eq!(labels(&search("%").get().await?), Vec::<String>::new());

        Ok(())
    })
    .await
}

/// `it_can_search_twice_in_the_same_table`
#[tokio::test]
async fn searches_twice_in_the_same_table() -> laravel::Result<()> {
    run(async |_| {
        create!(Video { title: "foo" }).await?;
        create!(Video {
            title: "bar",
            subtitle: "foo"
        })
        .await?;

        let results = Hit::search("foo")
            .add(Video::title)
            .add(Video::subtitle)
            .get()
            .await?;

        assert_eq!(labels(&results), ["Video1", "Video2"]);

        Ok(())
    })
    .await
}

/// `it_lets_you_specify_a_custom_order_by_column_and_direction`
#[tokio::test]
async fn orders_by_a_custom_column_and_direction() -> laravel::Result<()> {
    run(async |_| {
        let post_a = create!(Post {
            title: "foo",
            published_at: at("2026-11-03T09:00:00Z")
        })
        .await?;
        create!(Post { title: "bar" }).await?;
        let video_a = create!(Video {
            title: "foo",
            published_at: at("2026-11-04T09:00:00Z")
        })
        .await?;
        create!(Video { title: "bar" }).await?;

        let results = Hit::search("foo")
            .add(Post::title)
            .order_by(Post::published_at)
            .add(Video::title)
            .order_by(Video::published_at)
            .order_by_desc()
            .get()
            .await?;

        assert_eq!(
            labels(&results),
            [format!("Video{}", video_a.id), format!("Post{}", post_a.id)]
        );

        let ordered_later = Hit::search("foo")
            .add(Post::title)
            .add(Video::title)
            .order_by(Video::published_at)
            .order_by(Post::published_at)
            .order_by_desc()
            .get()
            .await?;

        assert_eq!(labels(&ordered_later), labels(&results));

        let ordered_first = Hit::search("foo")
            .order_by(Post::published_at)
            .order_by(Video::published_at)
            .order_by_desc()
            .add(Post::title)
            .add(Video::title)
            .get()
            .await?;

        assert_eq!(labels(&ordered_first), labels(&results));

        Ok(())
    })
    .await
}

/// Not in the PHP tests: a model the search doesn't add ignores its order column, so a model added
/// under a condition may keep an unconditional `order_by`.
#[tokio::test]
async fn ignores_the_order_column_of_a_model_the_search_doesnt_add() -> laravel::Result<()> {
    run(async |_| {
        let post = create!(Post {
            title: "foo",
            published_at: at("2026-11-02T09:00:00Z")
        })
        .await?;
        create!(Video { title: "foo" }).await?;

        let include_videos = false;
        let results = Hit::search("foo")
            .add(Post::title)
            .when(include_videos, |search| search.add(Video::title))
            .order_by(Post::published_at)
            .order_by(Video::published_at)
            .get()
            .await?;

        assert_eq!(labels(&results), [format!("Post{}", post.id)]);

        Ok(())
    })
    .await
}

/// Not in the PHP tests: `order_by` orders every copy of a model that the search adds.
#[tokio::test]
async fn orders_every_copy_of_a_model() -> laravel::Result<()> {
    run(async |_| {
        let ordered = Hit::search("foo")
            .add(Post::title)
            .add(through(Post::comments, Comment::body))
            .order_by(Post::published_at)
            .to_sql()?
            .text()
            .replace(['`', '"'], "");

        assert_eq!(
            ordered.matches("posts.published_at").count(),
            2,
            "{ordered}"
        );
        assert!(!ordered.contains("posts.updated_at"), "{ordered}");

        Ok(())
    })
    .await
}

/// Not in the PHP tests: `add` searches every model of its columns, as `add_query` does with the
/// model's own query.
#[tokio::test]
async fn adds_the_model_of_the_columns() -> laravel::Result<()> {
    run(async |_| {
        let sql = |search: Search<Hit>| search.to_sql().map(|sql| format!("{sql:?}"));

        assert_eq!(
            sql(Hit::search("foo")
                .add(Post::title)
                .add((Video::title, Video::subtitle))
                .add(through(
                    Video::posts,
                    through(Post::comments, Comment::body)
                )))?,
            sql(Hit::search("foo")
                .add_query(Post::query(), Post::title)
                .add_query(Video::query(), (Video::title, Video::subtitle))
                .add_query(
                    Video::query(),
                    through(Video::posts, through(Post::comments, Comment::body))
                ))?,
        );
        assert_eq!(
            sql(Hit::search("foo").add_full_text(Post::title))?,
            sql(Hit::search("foo").add_full_text_query(Post::query(), Post::title))?,
        );

        Ok(())
    })
    .await
}

/// `it_accepts_a_query_builder`
#[tokio::test]
async fn constrains_each_model_with_its_query() -> laravel::Result<()> {
    run(async |_| {
        create!(Post { title: "foo" }).await?;
        create!(Post { title: "foo" }).await?;
        let video_a = create!(Video {
            title: "foo",
            published_at: at("2026-11-04T09:00:00Z")
        })
        .await?;
        create!(Video { title: "foo" }).await?;

        let results = Hit::search("foo")
            .add_query(
                Post::query().filter(Post::published_at.is_not_null()),
                Post::title,
            )
            .add_query(
                Video::query().filter(Video::published_at.is_not_null()),
                Video::title,
            )
            .get()
            .await?;

        assert_eq!(labels(&results), [format!("Video{}", video_a.id)]);

        Ok(())
    })
    .await
}

async fn four_published_models() -> laravel::Result<()> {
    create!(Post {
        title: "foo",
        published_at: at("2026-11-04T09:00:00Z")
    })
    .await?;
    create!(Post {
        title: "foo",
        published_at: at("2026-11-05T09:00:00Z")
    })
    .await?;
    create!(Video {
        title: "foo",
        published_at: at("2026-11-03T09:00:00Z")
    })
    .await?;
    create!(Video {
        title: "foo",
        published_at: at("2026-11-06T09:00:00Z")
    })
    .await?;

    Ok(())
}

fn by_publication_date_desc(terms: &str) -> Search<Hit> {
    Hit::search(terms)
        .add(Post::title)
        .order_by(Post::published_at)
        .add(Video::title)
        .order_by(Video::published_at)
        .order_by_desc()
        .when(true, |search| search)
}

/// `it_can_paginate_the_results` and `it_uses_length_aware_paginator_by_default`
#[tokio::test]
async fn paginates_the_results() -> laravel::Result<()> {
    run(async |_| {
        four_published_models().await?;
        let search = by_publication_date_desc;

        let page_1 = search("foo").paginate(2).page(1).await?;
        let page_2 = search("foo").paginate(2).page(2).await?;

        assert_eq!(page_1.total(), 4);
        assert_eq!(page_1.last_page(), 2);
        assert_eq!(labels(page_1.items()), ["Video2", "Post2"]);
        assert_eq!(labels(page_2.items()), ["Post1", "Video1"]);
        assert!(!page_2.has_more_pages());

        let named = search("foo")
            .paginate(3)
            .page_name("results")
            .page(2)
            .await?;
        assert_eq!(labels(named.items()), ["Video1"]);
        assert_eq!(named.page_name(), "results");
        assert!(named.previous_page_url().unwrap().contains("results=1"));

        Ok(())
    })
    .await
}

/// `it_can_simple_paginate_the_results` and `it_can_use_simple_paginator`
#[tokio::test]
async fn simple_paginates_the_results() -> laravel::Result<()> {
    run(async |_| {
        four_published_models().await?;
        let search = by_publication_date_desc;

        let page_1 = search("foo").simple_paginate(2).page(1).await?;
        let page_2 = search("foo").simple_paginate(2).page(2).await?;

        assert_eq!(labels(page_1.items()), ["Video2", "Post2"]);
        assert!(page_1.has_more_pages());
        assert_eq!(labels(page_2.items()), ["Post1", "Video1"]);
        assert!(!page_2.has_more_pages());

        Ok(())
    })
    .await
}

/// `it_can_eager_load_relations`
#[tokio::test]
async fn eager_loads_relations_of_each_model() -> laravel::Result<()> {
    run(async |_| {
        let post_a = create!(Post { title: "foo" }).await?;
        let post_b = create!(Post { title: "bar" }).await?;
        for _ in 0..10 {
            create!(post_a.comments() { body: "ok" }).await?;
            create!(post_b.comments() { body: "ok" }).await?;
        }

        let results = Hit::search("foo")
            .add_query(Post::query().with(Post::comments), Post::title)
            .get()
            .await?;

        let [Hit::Post(post)] = results.as_slice() else {
            panic!("expected one post, got {results:?}");
        };
        assert_eq!(post.id, post_a.id);
        assert!(post.comments.is_loaded());
        assert_eq!(post.comments.len(), 10);

        let counted = Hit::search("foo")
            .add_query(Post::query().with_count(Post::comments), Post::title)
            .get()
            .await?;
        let [Hit::Post(post)] = counted.as_slice() else {
            panic!("expected one post, got {counted:?}");
        };
        assert_eq!(post.comments.count(), 10);

        Ok(())
    })
    .await
}

/// `it_can_search_through_relations`
#[tokio::test]
async fn searches_through_nested_relations() -> laravel::Result<()> {
    run(async |_| {
        let video_a = create!(Video { title: "foo1" }).await?;
        let video_b = create!(Video { title: "bar" }).await?;
        let post_aa = create!(video_a.posts() { title: "foo2" }).await?;
        let post_ab = create!(video_a.posts() { title: "bar" }).await?;
        let post_ba = create!(video_b.posts() { title: "far" }).await?;
        let post_bb = create!(video_b.posts() { title: "boo" }).await?;
        create!(post_aa.comments() { body: "comment1" }).await?;
        create!(post_ab.comments() { body: "comment2" }).await?;
        create!(post_ba.comments() { body: "comment3" }).await?;
        create!(post_bb.comments() { body: "comment4" }).await?;

        let whole_terms = |terms: &str| Hit::search(terms).dont_end_with_wildcard();

        let results = whole_terms("comment4")
            .add(through(
                Video::posts,
                through(Post::comments, Comment::body),
            ))
            .get()
            .await?;
        assert_eq!(labels(&results), ["Video2"]);

        let results = whole_terms("foo1 comment4")
            .add((
                Video::title,
                through(Video::posts, through(Post::comments, Comment::body)),
            ))
            .get()
            .await?;
        assert_eq!(results.len(), 2);

        let mut results = labels(
            &whole_terms("foo1 foo2 comment4")
                .add((
                    Video::title,
                    through(Video::posts, through(Post::comments, Comment::body)),
                ))
                .add((Post::title, through(Post::comments, Comment::body)))
                .get()
                .await?,
        );
        results.sort();
        // Video1 because of foo1, Video2 because of comment4, Post1 because of foo2, and Post4
        // because of comment4.
        assert_eq!(results, ["Post1", "Post4", "Video1", "Video2"]);

        Ok(())
    })
    .await
}

/// `it_doesnt_add_term_constraints_when_the_search_query_is_empty`
#[tokio::test]
async fn an_empty_search_doesnt_filter_through_relations() -> laravel::Result<()> {
    run(async |_| {
        let video_a = create!(Video { title: "foo" }).await?;
        create!(Video { title: "bar" }).await?;
        create!(video_a.posts() { title: "far" }).await?;

        let results = Hit::search("")
            .add((Video::title, through(Video::posts, Post::title)))
            .get()
            .await?;

        assert_eq!(results.len(), 2);

        Ok(())
    })
    .await
}

/// `it_can_sort_by_model_order`
#[tokio::test]
async fn orders_by_model() -> laravel::Result<()> {
    run(async |_| {
        let post = create!(Post { title: "foo" }).await?;
        create!(post.comments() { body: "foo" }).await?;
        create!(Video { title: "foo" }).await?;

        let search = |terms: &str| {
            Hit::search(terms)
                .add(Post::title)
                .add(Video::title)
                .add(Comment::body)
        };

        let results = search("foo")
            .order_by_model::<(Comment, Post, Video)>()
            .get()
            .await?;
        assert_eq!(labels(&results), ["Comment1", "Post1", "Video1"]);

        let results = search("foo")
            .order_by_model::<(Post, Video, Comment)>()
            .order_by_desc()
            .get()
            .await?;
        assert_eq!(labels(&results), ["Comment1", "Video1", "Post1"]);

        // A model the order leaves out comes after the ones it names.
        let results = search("foo").order_by_model::<(Comment,)>().get().await?;
        assert_eq!(labels(&results)[0], "Comment1");

        Ok(())
    })
    .await
}

/// `it_respects_the_regular_order_when_ordering_by_model_type`
#[tokio::test]
async fn orders_within_each_model_when_ordering_by_model() -> laravel::Result<()> {
    run(async |_| {
        create!(Post {
            title: "foo",
            published_at: at("2026-11-07T09:00:00Z")
        })
        .await?;
        create!(Post {
            title: "foo",
            published_at: at("2026-11-06T09:00:00Z")
        })
        .await?;
        create!(Video {
            title: "foo",
            published_at: at("2026-11-05T09:00:00Z")
        })
        .await?;
        create!(Video {
            title: "foo",
            published_at: at("2026-11-04T09:00:00Z")
        })
        .await?;

        let results = Hit::search("foo")
            .add(Post::title)
            .order_by(Post::published_at)
            .add(Video::title)
            .order_by(Video::published_at)
            .order_by_model::<(Video, Post)>()
            .get()
            .await?;

        assert_eq!(labels(&results), ["Video2", "Video1", "Post2", "Post1"]);

        Ok(())
    })
    .await
}

async fn apple_news() -> laravel::Result<()> {
    create!(Video {
        title: "Apple introduces",
        subtitle: "iPhone 13 and iPhone 13 mini"
    })
    .await?;
    create!(Video {
        title: "Apple unveils",
        subtitle: "new iPad mini with breakthrough performance in stunning new design"
    })
    .await?;
    create!(Post {
        title: "Apple introduces iPhone 13 and iPhone 13 mini"
    })
    .await?;
    create!(Post {
        title: "Apple unveils new iPad mini with breakthrough performance in stunning new design"
    })
    .await?;

    Ok(())
}

/// `it_respects_the_relevance_order_when_ordering_by_model_type`
#[tokio::test]
async fn orders_by_relevance_within_each_model() -> laravel::Result<()> {
    run(async |_| {
        apple_news().await?;

        let results = Hit::search("Apple iPad")
            .add((Video::title, Video::subtitle))
            .add(Post::title)
            .begin_with_wildcard()
            .order_by_relevance()
            .order_by_model::<(Video, Post)>()
            .get()
            .await?;

        assert_eq!(labels(&results), ["Video2", "Video1", "Post2", "Post1"]);

        Ok(())
    })
    .await
}

/// Laravel PHP throws in `it_cant_order_by_relevance_when_searching_through_nested_relationships`.
#[tokio::test]
async fn orders_by_relevance_of_the_own_columns_through_relations() -> laravel::Result<()> {
    run(async |_| {
        let video = create!(Video { title: "foo" }).await?;
        create!(video.posts() { title: "bar bar bar" }).await?;
        create!(Video { title: "bar" }).await?;

        let results = Hit::search("bar")
            .add((Video::title, through(Video::posts, Post::title)))
            .order_by_relevance()
            .get()
            .await?;

        assert_eq!(labels(&results), ["Video2", "Video1"]);

        let results = Hit::search("bar")
            .add(through(Video::posts, Post::title))
            .order_by_relevance()
            .get()
            .await?;

        assert_eq!(labels(&results), ["Video1"]);

        Ok(())
    })
    .await
}

/// `it_can_sort_by_word_occurrence`
#[tokio::test]
async fn orders_by_how_often_the_terms_appear() -> laravel::Result<()> {
    run(async |_| {
        apple_news().await?;

        let results = Hit::search("Apple iPad")
            .add((Video::title, Video::subtitle))
            .begin_with_wildcard()
            .order_by_relevance()
            .get()
            .await?;
        assert_eq!(labels(&results), ["Video2", "Video1"]);

        // "iphone" appears twice in the first video and post, and "mini" once in each.
        let results = Hit::search("iphone mini")
            .add((Video::title, Video::subtitle))
            .add(Post::title)
            .begin_with_wildcard()
            .order_by_relevance()
            .get()
            .await?;
        assert_eq!(labels(&results), ["Video1", "Post1", "Video2", "Post2"]);

        Ok(())
    })
    .await
}

/// `it_doesnt_fail_when_the_terms_are_empty`
#[tokio::test]
async fn orders_an_empty_search_by_relevance() -> laravel::Result<()> {
    run(async |_| {
        create!(Video { title: "bar" }).await?;
        create!(Video { title: "foo" }).await?;

        let results = Hit::search("")
            .add_query(Video::query(), ())
            .order_by_relevance()
            .get()
            .await?;

        assert_eq!(results.len(), 2);

        Ok(())
    })
    .await
}

async fn three_foo_posts() -> laravel::Result<()> {
    for _ in 0..3 {
        create!(Post { title: "foo" }).await?;
    }

    Ok(())
}

/// `it_can_add_query_string_to_pagination_links`
///
/// `withQueryString` isn't ported; the framework's paginator has `appends` and
/// `with_query_string` for it.
#[tokio::test]
async fn appends_query_parameters_to_the_page_links() -> laravel::Result<()> {
    run(async |_| {
        three_foo_posts().await?;

        let results = Hit::search("foo")
            .add(Post::title)
            .paginate(2)
            .page(1)
            .await?
            .appends([("filter", "active"), ("sort", "date")]);

        assert_eq!(results.total(), 3);
        let next = results.next_page_url().unwrap();
        assert!(next.contains("filter=active"), "{next}");
        assert!(next.contains("sort=date"), "{next}");
        assert!(next.contains("page=2"), "{next}");

        Ok(())
    })
    .await
}

/// `it_uses_request_query_string_when_withQueryString_has_no_arguments` and
/// `it_can_use_withQueryString_with_null_to_use_request_query`: a search's page links keep the
/// request's query string, as the framework's model search does.
#[tokio::test]
async fn keeps_the_request_query_string_in_the_page_links() -> laravel::Result<()> {
    let _turn = support::TABLES.lock().await;
    let app = support::configured()
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/search", async || -> laravel::Result<String> {
                    let page = Hit::search("foo").add(Post::title).paginate(1).await?;
                    Ok(page.next_page_url().unwrap_or_default())
                });
            });
        })
        .create();

    app.scope(async || {
        support::create_tables().await?;
        three_foo_posts().await
    })
    .await?;

    let response = app.get("/search?search=laravel&category=php").await;
    response.assert_ok();
    let kept = response.text();

    assert!(kept.contains("search=laravel"), "{kept}");
    assert!(kept.contains("category=php"), "{kept}");
    assert!(kept.contains("page=2"), "{kept}");

    Ok(())
}

/// `it_includes_a_model_identifier_to_search_results`
#[tokio::test]
async fn serializes_the_model_type_with_each_result() -> laravel::Result<()> {
    run(async |_| {
        create!(Post { title: "bar" }).await?;
        create!(Video { title: "baz" }).await?;

        let page = Hit::search("ba")
            .add(Post::title)
            .order_by(Post::title)
            .add(Video::title)
            .order_by(Video::title)
            .paginate(15)
            .await?;
        let json = serde_json::to_value(&page)?;

        assert_eq!(json["data"][0]["type"], "Post");
        assert_eq!(json["data"][0]["title"], "bar");
        assert_eq!(json["data"][1]["type"], "Video");
        assert_eq!(json["data"][1]["title"], "baz");
        assert_eq!(json["total"], 2);

        Ok(())
    })
    .await
}

/// `it_includes_a_custom_model_identifier_to_search_results`
#[tokio::test]
async fn serializes_a_custom_model_type() -> laravel::Result<()> {
    #[derive(cross_model_search::SearchResult, serde::Serialize)]
    #[serde(tag = "kind")]
    enum Custom {
        #[serde(rename = "awesome_video")]
        Video(Video),
    }

    run(async |_| {
        create!(Post { title: "bar" }).await?;
        create!(Video { title: "baz" }).await?;

        let hits = Custom::search("ba")
            .add(Video::title)
            .order_by(Video::title)
            .get()
            .await?;

        assert_eq!(
            serde_json::to_value(&hits)?,
            json!([{
                "kind": "awesome_video",
                "id": 1,
                "title": "baz",
                "subtitle": null,
                "published_at": null,
                "created_at": "2026-11-03T09:00:00Z",
                "updated_at": "2026-11-03T09:00:00Z",
            }])
        );

        Ok(())
    })
    .await
}

async fn frameworks() -> laravel::Result<()> {
    create!(Post {
        title: "Laravel Framework"
    })
    .await?;
    create!(Post {
        title: "Tailwind Framework"
    })
    .await?;
    create!(Blog {
        title: "Laravel Framework",
        subtitle: "PHP",
        body: "Ad nostrud adipisicing deserunt labore reprehenderit "
    })
    .await?;
    create!(Blog {
        title: "Tailwind Framework",
        subtitle: "CSS",
        body: "aute do commodo ea magna dolor cupidatat ullamco commodo."
    })
    .await?;
    create!(Page {
        title: "Laravel Framework",
        subtitle: "PHP",
        body: "Ad nostrud adipisicing deserunt labore reprehenderit "
    })
    .await?;
    create!(Page {
        title: "Tailwind Framework",
        subtitle: "CSS",
        body: "aute do commodo ea magna dolor cupidatat ullamco commodo."
    })
    .await?;

    Ok(())
}

/// `it_supports_full_text_search`
///
/// SQLite has no full-text search, so the search matches each word with `like`, and leaves out
/// rows with a word that has a `-` in front, as the PHP package does on SQLite.
#[tokio::test]
async fn full_text_searches_beside_like_searches() -> laravel::Result<()> {
    run(async |_| {
        frameworks().await?;

        let mut results = labels(
            &Hit::search("framework -css")
                .begin_with_wildcard()
                .add(Post::title)
                .add_full_text_with((Blog::title, Blog::subtitle, Blog::body), excluding_words)
                .add_full_text_with((Page::title, Page::subtitle, Page::body), excluding_words)
                .get()
                .await?,
        );
        results.sort();

        assert_eq!(results, ["Blog1", "Page1", "Post1", "Post2"]);

        Ok(())
    })
    .await
}

/// `it_supports_full_text_search_on_relations`
///
/// On PostgreSQL, the PHP package reads `-css` as "without css" in any mode. Here each database
/// reads the terms itself, so the test picks the mode that excludes words.
#[tokio::test]
async fn full_text_searches_through_relations() -> laravel::Result<()> {
    run(async |_| {
        let video_a = create!(Video { title: "Page A" }).await?;
        let video_b = create!(Video { title: "Page B" }).await?;
        let video_c = create!(Video { title: "Page C" }).await?;
        let video_d = create!(Video { title: "Page D" }).await?;
        create!(video_a.blogs() {
            title: "Laravel Framework",
            subtitle: "PHP",
            body: "Ad nostrud adipisicing deserunt labore reprehenderit "
        })
        .await?;
        create!(video_b.blogs() {
            title: "Tailwind Framework",
            subtitle: "CSS",
            body: "aute do commodo ea magna dolor cupidatat ullamco commodo."
        })
        .await?;
        create!(video_c.pages() {
            title: "Laravel Framework",
            subtitle: "PHP",
            body: "Ad nostrud adipisicing deserunt labore reprehenderit "
        })
        .await?;
        create!(video_d.pages() {
            title: "Tailwind Framework",
            subtitle: "CSS",
            body: "aute do commodo ea magna dolor cupidatat ullamco commodo."
        })
        .await?;

        let results = Hit::search("framework -css")
            .begin_with_wildcard()
            .add_full_text_with(
                (
                    through(Video::blogs, (Blog::title, Blog::subtitle, Blog::body)),
                    through(Video::pages, (Page::title, Page::subtitle, Page::body)),
                ),
                excluding_words,
            )
            .get()
            .await?;

        assert_eq!(labels(&results), ["Video1", "Video3"]);

        Ok(())
    })
    .await
}

/// `it_returns_data_consistently`
#[tokio::test]
async fn returns_the_same_order_whatever_else_it_searches() -> laravel::Result<()> {
    run(async |app| {
        let post_a = create!(Post {
            title: "Laravel Framework"
        })
        .await?;
        app.travel_to(at("2026-11-03T09:00:01Z"));
        create!(Post {
            title: "Tailwind Framework"
        })
        .await?;

        assert_eq!(Post::query().count().await?, 2);
        assert_eq!(Blog::query().count().await?, 0);

        let posts = Hit::search("").add(Post::title).get().await?;
        let posts_and_blogs = Hit::search("")
            .add(Post::title)
            .add(Blog::title)
            .get()
            .await?;

        assert_eq!(posts.len(), 2);
        assert_eq!(posts_and_blogs.len(), 2);
        assert_eq!(posts[0].label(), format!("Post{}", post_a.id));
        assert_eq!(posts_and_blogs[0].label(), format!("Post{}", post_a.id));

        Ok(())
    })
    .await
}

/// `it_can_conditionally_apply_ordering` and `it_can_tap_into_the_searcher_instance`
#[tokio::test]
async fn applies_ordering_conditionally() -> laravel::Result<()> {
    run(async |app| {
        let post_a = create!(Post { title: "foo" }).await?;
        app.travel_to(at("2026-11-02T09:00:00Z"));
        let post_b = create!(Post { title: "foo2" }).await?;

        let results = Hit::search("foo")
            .add(Post::title)
            .when(true, Search::order_by_desc)
            .get()
            .await?;

        assert_eq!(
            labels(&results),
            [format!("Post{}", post_a.id), format!("Post{}", post_b.id)]
        );

        Ok(())
    })
    .await
}

/// `it_can_perform_exact_match_search`
#[tokio::test]
async fn matches_exactly() -> laravel::Result<()> {
    run(async |_| {
        create!(Video { title: "foo" }).await?;
        create!(Video { title: "foobar" }).await?;
        create!(Video { title: "barfoo" }).await?;

        let results = Hit::search("foo")
            .add(Video::title)
            .exact_match()
            .get()
            .await?;

        assert_eq!(labels(&results), ["Video1"]);

        Ok(())
    })
    .await
}

/// `it_supports_full_text_search_with_mixed_direct_and_relation_columns`
#[tokio::test]
async fn full_text_searches_own_and_related_columns() -> laravel::Result<()> {
    run(async |_| {
        let video_a = create!(Video {
            title: "Laravel Framework"
        })
        .await?;
        let video_b = create!(Video {
            title: "Tailwind CSS"
        })
        .await?;
        create!(video_a.blogs() {
            title: "Blog about PHP",
            subtitle: "Subtitle",
            body: "Body text"
        })
        .await?;
        create!(video_b.blogs() {
            title: "Blog about CSS",
            subtitle: "Subtitle",
            body: "Body text"
        })
        .await?;

        let search = |terms: &str| {
            Hit::search(terms).add_full_text((
                Video::title,
                through(Video::blogs, (Blog::title, Blog::subtitle, Blog::body)),
            ))
        };

        assert_eq!(labels(&search("Laravel").get().await?), ["Video1"]);
        assert_eq!(labels(&search("PHP").get().await?), ["Video1"]);
        assert_eq!(labels(&search("CSS").get().await?), ["Video2"]);

        Ok(())
    })
    .await
}

/// Not in the PHP tests: a model without `updated_at` orders by its key.
#[tokio::test]
async fn orders_a_model_without_timestamps_by_its_key() -> laravel::Result<()> {
    run(async |_| {
        create!(Tag { name: "rust b" }).await?;
        create!(Tag { name: "rust a" }).await?;

        let results = Hit::search("rust")
            .add(Tag::name)
            .order_by_desc()
            .get()
            .await?;

        assert_eq!(labels(&results), ["Tag2", "Tag1"]);

        Ok(())
    })
    .await
}

/// Not in the PHP tests: a search needs a model.
#[tokio::test]
async fn a_search_without_models_fails() -> laravel::Result<()> {
    run(async |_| {
        let error = Hit::search("foo").get().await.unwrap_err();

        assert!(error.is::<cross_model_search::NoModelsError>(), "{error}");

        Ok(())
    })
    .await
}

/// Not in the PHP tests: a full-text search's excluded word doesn't leave out a row whose nullable
/// column is `NULL`, which the PHP package's `not like` does on SQLite.
#[tokio::test]
async fn an_excluded_word_keeps_rows_with_empty_columns() -> laravel::Result<()> {
    run(async |_| {
        create!(Page {
            title: "Laravel Framework"
        })
        .await?;
        create!(Page {
            title: "Tailwind Framework",
            subtitle: "CSS"
        })
        .await?;

        let results = Hit::search("framework -css")
            .add_full_text_with((Page::title, Page::subtitle, Page::body), excluding_words)
            .get()
            .await?;

        assert_eq!(labels(&results), ["Page1"]);

        Ok(())
    })
    .await
}

/// Not in the PHP tests: `SearchResult` implemented by hand instead of derived.
mod by_hand {
    use cross_model_search::{FromModel, Key, SearchResult};
    use laravel::db::{Builder, Row};

    use super::support::{Post, Video};

    pub enum Found {
        Post(Post),
        Video(Video),
    }

    impl SearchResult for Found {
        fn decode_key(variant: usize, row: &Row, column: &str) -> laravel::Result<Key> {
            match variant {
                0 => Key::decode::<Post>(row, column),
                _ => Key::decode::<Video>(row, column),
            }
        }
    }

    impl FromModel<Post> for Found {
        const VARIANT: usize = 0;

        fn from_model(model: Post) -> Self {
            Self::Post(model)
        }

        fn query() -> Builder<Post> {
            Post::query()
        }
    }

    impl FromModel<Video> for Found {
        const VARIANT: usize = 1;

        fn from_model(model: Video) -> Self {
            Self::Video(model)
        }

        fn query() -> Builder<Video> {
            Video::query()
        }
    }
}

#[tokio::test]
async fn searchable_can_be_implemented_by_hand() -> laravel::Result<()> {
    use by_hand::Found;

    run(async |app| {
        create!(Post { title: "foo" }).await?;
        app.travel_to(at("2026-11-02T09:00:00Z"));
        create!(Video { title: "foo" }).await?;

        let found = Search::<Found>::new("foo")
            .add(Post::title)
            .add(Video::title)
            .get()
            .await?;
        let found: Vec<String> = found
            .iter()
            .map(|hit| match hit {
                Found::Post(post) => format!("Post{}", post.id),
                Found::Video(video) => format!("Video{}", video.id),
            })
            .collect();
        assert_eq!(found, ["Video1", "Post1"]);

        Ok(())
    })
    .await
}
