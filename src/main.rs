use serde::Deserialize;
use toasty::Db;
use topcoat::{
    Result,
    asset::{AssetBundle, RouterBuilderAssetExt},
    context::{Cx, app_context},
    cookie::RouterBuilderCookieExt,
    router::{
        Form, Router, RouterBuilderDiscoverExt, SeeOther, page, path_param, route, see_other,
    },
    runtime::{Event, shard},
    session::{self, RouterBuilderSessionExt},
    view::{component, view},
};

const ARBEITNOW_API: &str = "https://www.arbeitnow.com/api/job-board-api";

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
            .sessions(session::Config::default())
            .app_context(db)
            .discover()
            .build(),
    )
    .await
    .unwrap();
}

// Toasty statements borrow the handle mutably, so each handler clones the
// shared `Db` (a cheap handle to the underlying connection pool) out of app
// context.
fn db(cx: &Cx) -> Db {
    app_context::<Db>(cx).clone()
}

// Hex-encodes a session token hash so it can be stored in a text column.
fn encode_token(token_hash: &session::TokenHash) -> String {
    token_hash.iter().map(|b| format!("{b:02x}")).collect()
}

// Returns the current session's token, starting a new session if none exists yet.
async fn session_token(cx: &Cx) -> Result<String> {
    let token_hash = match session::token_hash(cx).await? {
        Some(token_hash) => token_hash,
        None => session::start(cx).await?.token_hash,
    };
    Ok(encode_token(&token_hash))
}

#[derive(Debug, toasty::Model)]
struct SavedJob {
    #[key]
    #[auto]
    id: u64,

    #[index]
    session_token: String,

    title: String,
    company_name: String,
    location: String,
    url: String,
    status: String,
}

#[page("/")]
async fn home() -> Result {
    view! {
        <!DOCTYPE html>
        <html>
            <head>
                <title>"Gloss"</title>
                topcoat::dev::script()
                topcoat::runtime::script()
            </head>
            <body>
                <h1>"Gloss"</h1>
                <nav><a href="/dashboard">"Dashboard"</a></nav>
                job_search()
            </body>
        </html>
    }
}

#[component]
async fn job_search() -> Result {
    view! {
        signal query = String::new();

        <div>
            <input
                type="text"
                placeholder="Search jobs..."
                :value=$(query.get())
                @input=$(|e: Event| query.set(e.target.value))
            >

            job_results(query: $(query.get()))
        </div>
    }
}

#[shard]
async fn job_results(cx: &Cx, query: String) -> Result {
    let jobs = search_jobs(cx, &query).await?;
    view! {
        <ul>
            for job in jobs {
                <li>
                    <a href=(&job.url)>(&job.title)</a>
                    " — " (&job.company_name)
                    " (" (&job.location) ")"

                    <form method="post" action="/saved-jobs">
                        <input type="hidden" name="title" value=(&job.title)>
                        <input type="hidden" name="company_name" value=(&job.company_name)>
                        <input type="hidden" name="location" value=(&job.location)>
                        <input type="hidden" name="url" value=(&job.url)>
                        <button type="submit">"save"</button>
                    </form>
                </li>
            }
        </ul>
    }
}

#[derive(serde::Deserialize)]
struct JobListing {
    title: String,
    company_name: String,
    location: String,
    url: String,
}

#[derive(serde::Deserialize)]
struct JobBoardResponse {
    data: Vec<JobListing>,
}

// The API's own `search` param doesn't filter results (confirmed: querying it
// directly returns the same unfiltered top-100 listings regardless of the
// term), so we fetch the recent listings and filter locally instead.
async fn search_jobs(_cx: &Cx, query: &str) -> anyhow::Result<Vec<JobListing>> {
    if query.trim().is_empty() {
        return Ok(Vec::new());
    }
    let response: JobBoardResponse = reqwest::Client::new()
        .get(ARBEITNOW_API)
        .send()
        .await?
        .json()
        .await?;

    let needle = query.to_lowercase();
    Ok(response
        .data
        .into_iter()
        .filter(|job| {
            job.title.to_lowercase().contains(&needle)
                || job.company_name.to_lowercase().contains(&needle)
                || job.location.to_lowercase().contains(&needle)
        })
        .collect())
}

// -----------------------
// Dashboard

#[page("/dashboard")]
async fn dashboard(cx: &Cx) -> Result {
    let jobs = match session::token_hash(cx).await? {
        Some(token_hash) => {
            let token = encode_token(&token_hash);
            SavedJob::filter_by_session_token(token)
                .exec(&mut db(cx))
                .await?
        }
        None => Vec::new(),
    };

    view! {
        <!DOCTYPE html>
        <html>
            <head>
                <title>"Gloss — Dashboard"</title>
                topcoat::dev::script()
                topcoat::runtime::script()
            </head>
            <body>
                <h1>"Dashboard"</h1>
                <nav><a href="/">"Back to search"</a></nav>

                if jobs.is_empty() {
                    <p>"No saved jobs yet."</p>
                } else {
                    <ul>
                        for job in jobs {
                            <li>
                                <a href=(&job.url)>(&job.title)</a>
                                " — " (&job.company_name)
                                " (" (&job.location) ")"

                                <form method="post" action=(("/saved-jobs/", job.id, "/status"))>
                                    <select name="status" onchange="this.form.submit()">
                                        <option value="saved" selected=(job.status == "saved")>"Saved"</option>
                                        <option value="applied" selected=(job.status == "applied")>"Applied"</option>
                                        <option value="interviewing" selected=(job.status == "interviewing")>"Interviewing"</option>
                                        <option value="rejected" selected=(job.status == "rejected")>"Rejected"</option>
                                        <option value="offer" selected=(job.status == "offer")>"Offer"</option>
                                    </select>
                                </form>

                                <form method="post" action=(("/saved-jobs/", job.id, "/delete"))>
                                    <button type="submit">"remove"</button>
                                </form>
                            </li>
                        }
                    </ul>
                }
            </body>
        </html>
    }
}

#[derive(Deserialize)]
struct NewSavedJob {
    title: String,
    company_name: String,
    location: String,
    url: String,
}

#[route(POST "/saved-jobs")]
async fn save_job(cx: &Cx, Form(new_job): Form<NewSavedJob>) -> Result<SeeOther> {
    let token = session_token(cx).await?;
    toasty::create!(SavedJob {
        session_token: token,
        title: new_job.title,
        company_name: new_job.company_name,
        location: new_job.location,
        url: new_job.url,
        status: "saved".to_string(),
    })
    .exec(&mut db(cx))
    .await?;

    Ok(see_other("/dashboard"))
}

#[path_param(error = bad_request)]
struct SavedJobId(u64);

#[derive(Deserialize)]
struct StatusUpdate {
    status: String,
}

#[route(POST "/saved-jobs/{saved_job_id}/status")]
async fn update_status(cx: &Cx, Form(update): Form<StatusUpdate>) -> Result<SeeOther> {
    let mut db = db(cx);
    let mut saved_job = SavedJob::get_by_id(&mut db, *path_param::<SavedJobId>(cx)?).await?;
    toasty::update!(saved_job {
        status: update.status,
    })
    .exec(&mut db)
    .await?;

    Ok(see_other("/dashboard"))
}

#[route(POST "/saved-jobs/{saved_job_id}/delete")]
async fn delete_saved_job(cx: &Cx) -> Result<SeeOther> {
    SavedJob::delete_by_id(&mut db(cx), *path_param::<SavedJobId>(cx)?).await?;
    Ok(see_other("/dashboard"))
}
