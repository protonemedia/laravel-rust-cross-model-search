//! Laravel for Rust has no global scopes, so a search finds soft-deleted models unless their query
//! or relationship leaves them out. Laravel PHP leaves them out through the `SoftDeletes` scope.

mod support;

use cross_model_search::{SearchResult, through};
use laravel::db;
use laravel::model::{HasMany, create, model};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

#[model]
pub struct Article {
    pub id: i64,
    pub title: String,
    pub deleted_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    #[has_many]
    pub remarks: HasMany<Remark>,
    #[has_many(filter = Remark::deleted_at.is_null())]
    pub visible_remarks: HasMany<Remark>,
}

#[model]
pub struct Remark {
    pub id: i64,
    pub article_id: i64,
    pub body: String,
    pub deleted_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[derive(Debug, SearchResult)]
pub enum Hit {
    Article(Article),
}

fn titles(hits: &[Hit]) -> Vec<&str> {
    hits.iter()
        .map(|Hit::Article(article)| article.title.as_str())
        .collect()
}

async fn create_tables() -> laravel::Result<()> {
    let connection = db::default_connection()?;
    for table in ["articles", "remarks"] {
        connection.schema().drop_if_exists(table).await?;
    }
    connection
        .schema()
        .create("articles", |table| {
            table.id();
            table.string("title");
            table.soft_deletes();
            table.timestamps();
        })
        .await?;
    connection
        .schema()
        .create("remarks", |table| {
            table.id();
            table.big_integer("article_id");
            table.string("body");
            table.soft_deletes();
            table.timestamps();
        })
        .await?;
    Ok(())
}

async fn run(test: impl AsyncFnOnce() -> laravel::Result<()>) -> laravel::Result<()> {
    let _turn = support::TABLES.lock().await;
    let app = Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_config(|config, _| {
            config.database.default = "app".into();
            config.database.add_connection("app", support::database());
        })
        .create();
    app.scope(async || {
        create_tables().await?;
        test().await
    })
    .await
}

#[tokio::test]
async fn finds_soft_deleted_models_unless_the_query_leaves_them_out() -> laravel::Result<()> {
    run(async || {
        create!(Article { title: "foo kept" }).await?;
        create!(Article {
            title: "foo trashed",
            deleted_at: Some(trashed_at()),
        })
        .await?;

        let mut results = titles(&Hit::search("foo").add(Article::title).get().await?)
            .into_iter()
            .map(str::to_owned)
            .collect::<Vec<_>>();
        results.sort();
        assert_eq!(results, ["foo kept", "foo trashed"]);

        let results = Hit::search("foo")
            .add_query(
                Article::query().filter(Article::deleted_at.is_null()),
                Article::title,
            )
            .get()
            .await?;
        assert_eq!(titles(&results), ["foo kept"]);

        Ok(())
    })
    .await
}

#[tokio::test]
async fn a_filtered_relationship_leaves_out_soft_deleted_related_models() -> laravel::Result<()> {
    run(async || {
        let article = create!(Article { title: "first" }).await?;
        create!(article.remarks() {
            body: "foo",
            deleted_at: Some(trashed_at()),
        })
        .await?;

        let results = Hit::search("foo")
            .add(through(Article::remarks, Remark::body))
            .get()
            .await?;
        assert_eq!(titles(&results), ["first"]);

        let results = Hit::search("foo")
            .add(through(Article::visible_remarks, Remark::body))
            .get()
            .await?;
        assert!(results.is_empty());

        Ok(())
    })
    .await
}

fn trashed_at() -> Timestamp {
    "2026-11-01T09:00:00Z".parse().unwrap()
}
