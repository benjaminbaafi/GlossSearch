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
        <h1 class="text-2xl font-bold">"Gloss"</h1>
        <nav class="mb-6">
            <a href="/dashboard" class="text-blue-600 hover:underline">"Dashboard"</a>
        </nav>
        job_search()
    }
}

#[component]
async fn job_search() -> Result {
    view! {
        signal query = String::new();
        // A checkbox's `:checked` binding turned out to break the client
        // reactive runtime entirely on interaction (confirmed: the search
        // box stopped responding afterward too) — a `:value`-bound select
        // uses the same binding mechanism proven to work for text input.
        // Unverified whether topcoat 0.5.0 still has this issue (no browser
        // tool available when re-testing against this version).
        signal remote_filter = "all".to_string();
        signal refresh_nonce = 0.0;
        signal pages = 1.0;

        <div>
            <div class="flex gap-2 mb-6">
                <input
                    type="text"
                    placeholder="Search jobs..."
                    class="flex-1 rounded border border-gray-300 px-3 py-2"
                    :value=$(query.get())
                    @input=$(|e: Event| query.set(e.target.value))
                >
                <select
                    class="rounded border border-gray-300 px-3 py-2"
                    :value=$(remote_filter.get())
                    @input=$(|e: Event| remote_filter.set(e.target.value))
                >
                    <option value="all">"All jobs"</option>
                    <option value="remote">"Remote only"</option>
                </select>
                <button
                    class="rounded bg-gray-200 px-3 py-2 hover:bg-gray-300"
                    @click=$(|_e| refresh_nonce.set(refresh_nonce.get() + 1.0))
                >
                    "Refresh"
                </button>
            </div>

            job_results(
                query: $(query.get()),
                remote_filter: $(remote_filter.get()),
                refresh_nonce: $(refresh_nonce.get()),
                pages: $(pages.get()),
            )

            <button
                class="mt-4 rounded bg-gray-200 px-3 py-2 hover:bg-gray-300"
                @click=$(|_e| pages.set(pages.get() + 1.0))
            >
                "Load more"
            </button>
        </div>
    }
}

#[shard]
async fn job_results(
    cx: &Cx,
    query: String,
    remote_filter: String,
    refresh_nonce: f64,
    pages: f64,
) -> Result {
    let _ = refresh_nonce; // included only to make the Refresh button re-trigger this shard
    let remote_only = remote_filter == "remote";

    let jobs = match search_jobs(cx, &query, remote_only, pages as u32).await {
        Ok(jobs) => jobs,
        Err(_) => {
            return view! {
                <p class="text-red-600">"Something went wrong loading results. Try again."</p>
            };
        }
    };

    if jobs.is_empty() {
        return view! {
            <p class="text-gray-500">"No jobs found for \"" (query) "\"."</p>
        };
    }

    view! {
        <ul class="flex flex-col gap-4">
            for job in jobs {
                <li class="rounded border border-gray-200 bg-white p-4 shadow-sm">
                    <a href=(&job.url) class="font-semibold text-blue-600 hover:underline">
                        (&job.title)
                    </a>
                    <span class="text-gray-600">
                        " — " (&job.company_name) " (" (&job.location) ")"
                        if job.remote {
                            " · Remote"
                        }
                        if !job.job_types.is_empty() {
                            " · " (job.job_types.join(", "))
                        }
                    </span>
                    if !job.tags.is_empty() {
                        <div class="mt-1 text-sm text-gray-500">
                            "Tags: " (job.tags.join(", "))
                        </div>
                    }
                    <p class="mt-2 text-sm text-gray-700">
                        (description_snippet(&job.description, 200))
                    </p>

                    <form method="post" action="/saved-jobs" class="mt-2">
                        <input type="hidden" name="title" value=(&job.title)>
                        <input type="hidden" name="company_name" value=(&job.company_name)>
                        <input type="hidden" name="location" value=(&job.location)>
                        <input type="hidden" name="url" value=(&job.url)>
                        <button
                            type="submit"
                            class="rounded bg-blue-600 px-3 py-1 text-sm text-white hover:bg-blue-700"
                        >
                            "save"
                        </button>
                    </form>
                </li>
            }
        </ul>
    }
}

// Strips HTML tags from the API's rich-text description and collapses
// whitespace, giving a plain-text preview safe to interpolate as text
// (never rendered as raw HTML).
fn description_snippet(html: &str, max_chars: usize) -> String {
    let mut text = String::new();
    let mut in_tag = false;
    for ch in html.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => text.push(ch),
            _ => {}
        }
    }

    let text = decode_common_entities(&text);
    let text: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() > max_chars {
        let truncated: String = text.chars().take(max_chars).collect();
        format!("{truncated}…")
    } else {
        text
    }
}

fn decode_common_entities(text: &str) -> String {
    text.replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&#x26;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
}

#[derive(Clone, serde::Deserialize)]
struct JobListing {
    title: String,
    company_name: String,
    location: String,
    url: String,
    remote: bool,
    description: String,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    job_types: Vec<String>,
}

#[derive(serde::Deserialize)]
struct JobBoardResponse {
    data: Vec<JobListing>,
}

// The API's own `search` param doesn't filter results (confirmed: querying it
// directly returns the same unfiltered top-100 listings regardless of the
// term), so we fetch the recent listings and filter locally instead. `pages`
// controls how many upstream pages (100 listings each) to pull in, driven by
// the "Load more" button — otherwise a search would only ever see the most
// recent 100 postings.
async fn search_jobs(
    _cx: &Cx,
    query: &str,
    remote_only: bool,
    pages: u32,
) -> anyhow::Result<Vec<JobListing>> {
    let client = reqwest::Client::new();
    let mut listings = Vec::new();
    for page in 1..=pages.max(1) {
        let response: JobBoardResponse = client
            .get(ARBEITNOW_API)
            .query(&[("page", page)])
            .send()
            .await?
            .json()
            .await?;
        listings.extend(response.data);
    }

    Ok(filter_jobs(listings, query, remote_only))
}

fn filter_jobs(listings: Vec<JobListing>, query: &str, remote_only: bool) -> Vec<JobListing> {
    let needle = query.to_lowercase();
    listings
        .into_iter()
        .filter(|job| !remote_only || job.remote)
        .filter(|job| {
            job.title.to_lowercase().contains(&needle)
                || job.company_name.to_lowercase().contains(&needle)
                || job.location.to_lowercase().contains(&needle)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(title: &str, company_name: &str, location: &str, remote: bool) -> JobListing {
        JobListing {
            title: title.to_string(),
            company_name: company_name.to_string(),
            location: location.to_string(),
            url: "https://example.com/job".to_string(),
            remote,
            description: String::new(),
            tags: Vec::new(),
            job_types: Vec::new(),
        }
    }

    #[test]
    fn filter_jobs_matches_title_case_insensitively() {
        let listings = vec![
            job("Senior Engineer", "Acme", "Berlin", false),
            job("Sales Rep", "Acme", "Berlin", false),
        ];

        let results = filter_jobs(listings, "engineer", false);

        assert_eq!(results.len(), 1);
        assert_eq!(results[0].title, "Senior Engineer");
    }

    #[test]
    fn filter_jobs_matches_company_and_location_too() {
        let listings = vec![
            job("Role A", "Flix", "Remote", false),
            job("Role B", "Other", "Berlin", false),
        ];

        assert_eq!(filter_jobs(listings.clone(), "flix", false).len(), 1);
        assert_eq!(filter_jobs(listings, "berlin", false).len(), 1);
    }

    #[test]
    fn filter_jobs_empty_query_matches_everything() {
        let listings = vec![
            job("Role A", "Acme", "Berlin", false),
            job("Role B", "Acme", "Munich", true),
        ];

        assert_eq!(filter_jobs(listings, "", false).len(), 2);
    }

    #[test]
    fn filter_jobs_remote_only_excludes_non_remote() {
        let listings = vec![
            job("Role A", "Acme", "Berlin", false),
            job("Role B", "Acme", "Munich", true),
        ];

        let results = filter_jobs(listings, "", true);

        assert_eq!(results.len(), 1);
        assert!(results[0].remote);
    }

    #[test]
    fn description_snippet_strips_tags_and_decodes_entities() {
        let html = "<p>Salary: <strong>&#x26;120,000</strong>&nbsp;OTE</p>";
        assert_eq!(description_snippet(html, 100), "Salary: &120,000 OTE");
    }

    #[test]
    fn description_snippet_truncates_long_text() {
        let html = "a".repeat(300);
        let snippet = description_snippet(&html, 200);

        assert_eq!(snippet.chars().count(), 201); // 200 chars + the ellipsis
        assert!(snippet.ends_with('…'));
    }

    #[test]
    fn description_snippet_collapses_whitespace() {
        let html = "line one\n\n   line   two";
        assert_eq!(description_snippet(html, 100), "line one line two");
    }
}
