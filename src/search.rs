use topcoat::{
    Result,
    context::Cx,
    router::page,
    runtime::{Event, shard},
    view::{component, view},
};

const ARBEITNOW_API: &str = "https://www.arbeitnow.com/api/job-board-api";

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
