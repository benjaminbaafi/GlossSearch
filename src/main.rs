mod dashboard;
mod head;
mod search;

use toasty::Db;
use topcoat::{
    asset::{AssetBundle, RouterBuilderAssetExt},
    cookie::RouterBuilderCookieExt,
    router::{Router, RouterBuilderDiscoverExt},
    session::{RouterBuilderSessionExt, SessionConfig},
};

#[tokio::main]
async fn main() {
    // A file-backed database persists saved jobs across restarts.
    // push_schema() isn't idempotent (it always issues CREATE TABLE), so on
    // every restart but the first it will fail with "already exists" — treat
    // that specific error as "schema already set up" rather than fatal.
    let db = Db::builder()
        .models(toasty::models!(crate::*))
        .connect("sqlite:gloss.db")
        .await
        .unwrap();
    if let Err(err) = db.push_schema().await {
        let message = err.to_string();
        if !message.contains("already exists") {
            panic!("failed to set up database schema: {message}");
        }
    }

    topcoat::start(
        Router::builder()
            .assets(AssetBundle::load().unwrap())
            .cookies()
            .sessions(SessionConfig::default())
            .app_context(db)
            .discover()
            .build(),
    )
    .await
    .unwrap();
}
