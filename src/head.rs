use topcoat::{Result, router::layout, tailwind, view::view};

#[layout("/")]
pub(crate) async fn root_layout(slot: Result) -> Result {
    view! {
        <!DOCTYPE html>
        <html>
            <head>
                <title>"Gloss"</title>
                <link rel="stylesheet" href=(tailwind::stylesheet!())>
                topcoat::dev::script()
                topcoat::runtime::script()
            </head>
            <body class="bg-gray-50 text-gray-900">
                <div class="max-w-2xl mx-auto px-4 py-8">(slot?)</div>
            </body>
        </html>
    }
}
