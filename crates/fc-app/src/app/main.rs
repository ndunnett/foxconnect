// Leptos generates uninhabited types for required component props.
#![allow(clippy::empty_enums)]

use leptos::prelude::*;
use leptos_router::{
    components::{FlatRoutes, Route, Router},
    path,
};
use singlestage::{
    Button, Card, CardDescription, CardFooter, CardHeader, CardTitle, Link, Mode, ThemeProvider,
    ThemeProviderContext,
};
use web_sys::UrlSearchParams;

use fc_core::{
    Diagram, Key,
    protocol::{Page, Query},
};

mod client;
mod detail;
mod diagram;
mod search;
mod workers;

use client::Client;

fn main() {
    console_error_panic_hook::set_once();
    workers::register_offline();
    leptos::mount::mount_to_body(App);
}

fn base(key: &Key) -> String {
    format!(
        "/blocks/{}/{}",
        js_sys::encode_uri_component(&key.0),
        js_sys::encode_uri_component(&key.1)
    )
}

fn label(key: &Key) -> String {
    format!("{}:{}", key.0, key.1)
}

fn number(params: &UrlSearchParams, field: &str, default: usize, max: usize) -> usize {
    params
        .get(field)
        .filter(|s| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit()))
        .map_or(default, |s| s.parse().unwrap_or(usize::MAX).clamp(1, max))
}

fn query(path: &str, search: &str) -> Option<Query> {
    let params = UrlSearchParams::new_with_str(search).ok()?;
    if path == "/search" {
        return Some(Query::Search(search::parse(&params)));
    }
    let ["", "blocks", compound, name, view] = path.split('/').collect::<Vec<_>>()[..] else {
        return None;
    };
    let key = (
        js_sys::decode_uri_component(compound).ok()?.into(),
        js_sys::decode_uri_component(name).ok()?.into(),
    );
    Some(if view == "detail" {
        Query::Detail(key)
    } else {
        Query::Diagram(
            key,
            number(&params, "depth", 1, usize::from(Diagram::MAX_DEPTH))
                .try_into()
                .ok()?,
        )
    })
}

#[component]
fn App() -> impl IntoView {
    leptos_meta::provide_meta_context();
    let mode = window()
        .local_storage()
        .ok()
        .flatten()
        .and_then(|s| s.get_item("theme").ok().flatten())
        .unwrap_or_else(|| "auto".into());
    view! {
        <ThemeProvider mode>
            <Router>
                <Shell />
            </Router>
        </ThemeProvider>
    }
}

#[component]
fn Shell() -> impl IntoView {
    let client = client::connect();
    provide_context(client);
    let mode = expect_context::<ThemeProviderContext>().mode;
    let theme = move |_| {
        let next = match mode.get_untracked() {
            Mode::Light => "dark",
            Mode::Dark => "auto",
            _ => "light",
        };
        mode.set(next.into());
        if let Ok(Some(s)) = window().local_storage() {
            let _ = s.set_item("theme", next);
        }
    };
    Effect::new(move |_| {
        let title = match client.query.get() {
            None => "FoxConnect".into(),
            Some(Query::Search(_)) => "FoxConnect | Search".into(),
            Some(Query::Detail(k) | Query::Diagram(k, _)) => format!("FoxConnect | {}", label(&k)),
        };
        document().set_title(&title);
    });
    view! {
        <header class="border-b">
            <nav class="mx-auto flex max-w-7xl flex-wrap items-center gap-1 px-3 py-3 sm:gap-3 sm:px-8">
                <a href="/" class="flex items-center gap-2 font-semibold tracking-tight">
                    <img src="/favicon.png" alt="" width="24" height="24" />
                    "FoxConnect"
                </a>
                <Link href="/search" as_button=true variant="ghost" size="sm">
                    "Search"
                </Link>
                <span
                    class="ml-auto max-sm:order-last max-sm:basis-full text-xs text-[var(--muted-foreground)]"
                    role="status"
                >
                    {move || client.status.get()}
                </span>
                <Button
                    variant="outline"
                    size="sm"
                    class="max-sm:ml-auto"
                    title="Change color theme"
                    on:click=theme
                >
                    {move || match mode.get() {
                        Mode::Dark => "☾ Dark",
                        Mode::Light => "☀ Light",
                        _ => "◐ Auto",
                    }}
                </Button>
            </nav>
        </header>
        <main class="mx-auto max-w-7xl px-4 py-8 sm:px-8">
            <FlatRoutes fallback=Missing>
                <Route path=path!("/") view=Home />
                <Route path=path!("/search") view=search::SearchPage />
                <Route path=path!("/blocks/:compound/:name/detail") view=BlockPage />
                <Route path=path!("/blocks/:compound/:name/connection_diagram") view=BlockPage />
            </FlatRoutes>
        </main>
    }
}

#[component]
fn Home() -> impl IntoView {
    view! {
        <section class="mx-auto flex min-h-[65vh] max-w-lg flex-col items-start justify-center gap-6">
            <img src="/favicon.png" width="32" height="32" alt="" />
            <h1 class="text-5xl font-semibold tracking-tight">"FoxConnect"</h1>
            <p class="text-lg text-[var(--muted-foreground)]">
                "Search Foxboro blocks, inspect their configuration and trace connections between parameters."
            </p>
            <Link href="/search" as_button=true variant="primary">
                "Search blocks →"
            </Link>
        </section>
    }
}

#[component]
fn Missing() -> impl IntoView {
    view! {
        <Card>
            <CardHeader>
                <CardTitle>"Block not found"</CardTitle>
                <CardDescription>"The requested block could not be found."</CardDescription>
            </CardHeader>
            <CardFooter>
                <Link href="/search">"Search blocks"</Link>
            </CardFooter>
        </Card>
    }
}

#[component]
fn BlockPage() -> impl IntoView {
    let client = expect_context::<Client>();
    move || match (client.query.get(), client.page.get()) {
        (_, Some(Page::Missing)) | (None, _) => view! { <Missing /> }.into_any(),
        (Some(Query::Detail(_)), Some(Page::Detail(data))) => {
            view! { <detail::BlockDetail data /> }.into_any()
        }
        (Some(Query::Diagram(root, depth)), Some(Page::Diagram(data))) => {
            diagram::graph(&root, depth, data).into_any()
        }
        _ => view! { <p>"Loading configuration…"</p> }.into_any(),
    }
}
