//! The models and tables of the PHP package's tests (`tests/*.php` and `create_tables.php`), on an
//! in-memory SQLite database. The `pgsql` and `mysql` connections never connect: tests only compile
//! queries for them.

#![allow(dead_code)]

use cross_model_search::SearchResult;
use laravel::config::database::ConnectionConfig;
use laravel::db;
use laravel::model::{HasMany, model};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;

#[model]
pub struct Post {
    pub id: i64,
    pub video_id: Option<i64>,
    pub title: String,
    pub published_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    #[has_many]
    pub comments: HasMany<Comment>,
}

#[model]
pub struct Comment {
    pub id: i64,
    pub post_id: i64,
    pub body: String,
    pub published_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct Video {
    pub id: i64,
    pub title: String,
    pub subtitle: Option<String>,
    pub published_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    #[has_many]
    pub posts: HasMany<Post>,
    #[has_many]
    pub blogs: HasMany<Blog>,
    #[has_many]
    pub pages: HasMany<Page>,
}

#[model]
pub struct Blog {
    pub id: i64,
    pub title: String,
    pub subtitle: String,
    pub body: String,
    pub video_id: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct Page {
    pub id: i64,
    pub title: String,
    pub subtitle: Option<String>,
    pub body: Option<String>,
    pub video_id: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// A model without timestamps, which a search orders by its key.
#[model(table = "tags")]
pub struct Tag {
    pub id: i64,
    pub name: String,
}

/// A search result. `#[serde(tag = "type")]` adds the model type to the JSON, as PHP's
/// `includeModelType()` does.
#[derive(Debug, SearchResult, Serialize)]
#[serde(tag = "type")]
pub enum Hit {
    Post(Post),
    Video(Video),
    Comment(Comment),
    Blog(Blog),
    Page(Page),
    Tag(Tag),
}

impl Hit {
    /// The model's type and key, such as `Post1`, as the PHP test's `class_basename($model).$model->getKey()`.
    pub fn label(&self) -> String {
        match self {
            Self::Post(post) => format!("Post{}", post.id),
            Self::Video(video) => format!("Video{}", video.id),
            Self::Comment(comment) => format!("Comment{}", comment.id),
            Self::Blog(blog) => format!("Blog{}", blog.id),
            Self::Page(page) => format!("Page{}", page.id),
            Self::Tag(tag) => format!("Tag{}", tag.id),
        }
    }
}

/// The labels of `hits`, in order.
pub fn labels<'a>(hits: impl IntoIterator<Item = &'a Hit>) -> Vec<String> {
    hits.into_iter().map(Hit::label).collect()
}

pub fn at(time: &str) -> Timestamp {
    time.parse().unwrap()
}

fn sqlite() -> ConnectionConfig {
    let mut connection = ConnectionConfig::new("sqlite::memory:");
    connection.max_connections = 1;
    connection
}

pub fn app() -> Application {
    configured().create()
}

pub fn configured() -> laravel::foundation::ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_config(|config, _| {
            config.database.default = "app".into();
            config.database.add_connection("app", sqlite());
            config.database.add_connection(
                "pgsql",
                ConnectionConfig::new("postgres://localhost/search_test"),
            );
            config.database.add_connection(
                "mysql",
                ConnectionConfig::new("mysql://localhost/search_test"),
            );
        })
}

/// The tables of the PHP package's `create_tables.php`, plus `tags`.
pub async fn create_tables() -> laravel::Result<()> {
    let connection = db::default_connection()?;
    connection
        .schema()
        .create("posts", |table| {
            table.id();
            table.big_integer("video_id").nullable();
            table.string("title");
            table.timestamp("published_at").nullable();
            table.timestamps();
        })
        .await?;
    connection
        .schema()
        .create("comments", |table| {
            table.id();
            table.big_integer("post_id");
            table.string("body");
            table.timestamp("published_at").nullable();
            table.timestamps();
        })
        .await?;
    connection
        .schema()
        .create("videos", |table| {
            table.id();
            table.string("title");
            table.string("subtitle").nullable();
            table.timestamp("published_at").nullable();
            table.timestamps();
        })
        .await?;
    connection
        .schema()
        .create("blogs", |table| {
            table.id();
            table.string("title");
            table.string("subtitle");
            table.string("body");
            table.big_integer("video_id").nullable();
            table.timestamps();
        })
        .await?;
    connection
        .schema()
        .create("pages", |table| {
            table.id();
            table.string("title");
            table.string("subtitle").nullable();
            table.string("body").nullable();
            table.big_integer("video_id").nullable();
            table.timestamps();
        })
        .await?;
    connection
        .schema()
        .create("tags", |table| {
            table.id();
            table.string("name");
        })
        .await?;

    Ok(())
}

/// Run `test` in a fresh application with the tables created, at a fixed time.
pub async fn run(
    test: impl AsyncFnOnce(&Application) -> laravel::Result<()>,
) -> laravel::Result<()> {
    let app = app();
    app.travel_to(at("2026-11-03T09:00:00Z"));
    app.scope(async || {
        create_tables().await?;
        test(&app).await
    })
    .await
}
