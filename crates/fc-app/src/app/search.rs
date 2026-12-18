use gloo_timers::callback::Timeout;
use leptos::{ev, prelude::*};
use leptos_router::{NavigateOptions, hooks::use_navigate};
use singlestage::{
    Badge, Button, Card, CardContent, CardDescription, CardHeader, CardTitle, Input, Link,
    Skeleton, Table, TableBody, TableCell, TableHead, TableHeader, TableRow,
};
use wasm_bindgen::prelude::*;
use web_sys::UrlSearchParams;

use fc_core::{
    Results, Search,
    protocol::{Page, Query},
};

use super::{Client, base, number};

pub fn parse(params: &UrlSearchParams) -> Search {
    let mut fields = vec!["COMPOUND".to_string(), "NAME".to_string()];
    for raw in params
        .get("columns")
        .as_deref()
        .unwrap_or("TYPE,CP,IOM_ID")
        .split(',')
    {
        let field = raw.trim().to_uppercase();
        if !field.is_empty() && !fields.contains(&field) {
            fields.push(field);
        }
    }
    let filters = fields
        .iter()
        .filter_map(|f| Some((f.clone(), params.get(f)?)))
        .collect();
    Search {
        fields,
        filters,
        lines: number(params, "lines", 18, Search::MAX_LINES),
        page: number(params, "page", 1, usize::MAX),
    }
}

fn url(search: &Search, page: usize) -> String {
    let params = UrlSearchParams::new().unwrap_throw();
    params.set("columns", &search.fields[2..].join(","));
    params.set("lines", &search.lines.to_string());
    for field in &search.fields {
        if let Some(value) = search.filters.get(field).filter(|v| !v.is_empty()) {
            params.set(field, value);
        }
    }
    if page > 1 {
        params.set("page", &page.to_string());
    }
    format!("/search?{}", params.to_string())
}

#[component]
pub fn SearchPage() -> impl IntoView {
    let client = expect_context::<Client>();
    let search = Memo::new(move |_| match client.query.get() {
        Some(Query::Search(q)) => q,
        _ => parse(&UrlSearchParams::new().unwrap_throw()),
    });
    let fields = Memo::new(move |_| search.get().fields);
    let draft = RwSignal::new(search.get_untracked());
    let navigate = StoredValue::new_local(use_navigate());
    let timer = StoredValue::new_local(None::<Timeout>);
    Effect::new(move |_| {
        draft.set(search.get());
        timer.set_value(None);
    });
    let submit = move |replace| {
        timer.set_value(None);
        navigate.with_value(|go| {
            go(
                &url(&draft.get_untracked(), 1),
                NavigateOptions {
                    replace,
                    scroll: false,
                    ..Default::default()
                },
            );
        });
    };
    // Rebuild headers only when the column set changes, preserving focus while typing.
    let inputs = move || {
        fields
            .get()
            .into_iter()
            .map(|field| {
                filter_input(field, search, move |name, value| {
                    draft.update(|q| {
                        q.filters.insert(name, value);
                    });
                    timer.set_value(Some(Timeout::new(100, move || submit(true))));
                })
            })
            .collect_view()
    };
    view! {
        <div class="mb-6 flex flex-wrap items-center justify-between gap-3">
            <div>
                <h1 class="text-3xl font-semibold tracking-tight">"Block search"</h1>
                <p class="mt-1 text-sm text-[var(--muted-foreground)]">
                    "Filter any column with a case-insensitive regular expression."
                </p>
            </div>
            <div class="flex gap-2">
                <Link as_button=true variant="ghost" href="/search">
                    "Reset"
                </Link>
                <Button variant="outline" popovertarget="settings" button_type="button">
                    "Search configuration"
                </Button>
            </div>
        </div>
        {move || view! { <Settings search=search.get() /> }}
        <form
            role="search"
            on:submit=move |e| {
                e.prevent_default();
                submit(false);
            }
        >
            <div class="overflow-x-auto rounded-xl border shadow-sm">
                <Table>
                    <TableHeader>
                        <TableRow>
                            {inputs}
                            <TableHead class="align-bottom pb-3">
                                <Button>"Search"</Button>
                            </TableHead>
                        </TableRow>
                    </TableHeader>
                    <TableBody>
                        {move || match client.page.get() {
                            Some(Page::Search(results)) => rows(results, &fields.get()).into_any(),
                            _ => {
                                view! {
                                    <TableRow>
                                        <TableCell colspan=fields.get().len() + 1>
                                            <Skeleton class="h-10 w-full" />
                                        </TableCell>
                                    </TableRow>
                                }
                                    .into_any()
                            }
                        }}
                    </TableBody>
                </Table>
            </div>
        </form>
        {move || client.page.with(|page| match page {
            Some(Page::Search(results)) => Some(pagination(&search.get(), results)),
            _ => None,
        })}
    }
}

fn filter_input(
    field: String,
    search: Memo<Search>,
    on_change: impl Fn(String, String) + Send + 'static,
) -> impl IntoView {
    let value = RwSignal::new(String::new());
    let key = field.clone();
    Effect::new(move |_| {
        let current = search.get().filters.get(&key).cloned().unwrap_or_default();
        if value.get_untracked() != current {
            value.set(current);
        }
    });
    view! {
        <TableHead class="min-w-32 py-3">
            <div class="grid gap-2">
                <span class="text-xs text-[var(--muted-foreground)]">{field.clone()}</span>
                <Input
                    name=field.clone()
                    value
                    aria_label=field.clone()
                    title="Case-insensitive regular expression"
                    placeholder="Filter…"
                    spellcheck="false"
                    on:input=move |e| on_change(field.clone(), event_target_value(&e))
                />
            </div>
        </TableHead>
    }
}

#[component]
fn Settings(search: Search) -> impl IntoView {
    let columns = RwSignal::new(search.fields[2..].join(","));
    let lines = RwSignal::new(search.lines.to_string());
    let original_columns = columns.get_untracked();
    let original_lines = lines.get_untracked();
    let reset = move |_: web_sys::Event| {
        columns.set(original_columns.clone());
        lines.set(original_lines.clone());
    };
    let navigate = use_navigate();
    let apply = move |e: ev::SubmitEvent| {
        e.prevent_default();
        let params = UrlSearchParams::new().unwrap_throw();
        params.set("columns", &columns.get_untracked());
        params.set("lines", &lines.get_untracked());
        let mut next = parse(&params);
        next.filters.clone_from(&search.filters);
        if let Some(el) = document().get_element_by_id("settings") {
            let _ = el.unchecked_into::<web_sys::HtmlElement>().hide_popover();
        }
        navigate(&url(&next, 1), NavigateOptions::default());
    };
    view! {
        <Card
            id="settings"
            on:beforetoggle=reset
            popover="auto"
            class="m-auto w-[min(92vw,27rem)] shadow-xl not-[:popover-open]:hidden"
        >
            <CardHeader>
                <CardTitle>"Search configuration"</CardTitle>
                <CardDescription>
                    "Compound and name are always shown. Separate additional columns with commas."
                </CardDescription>
            </CardHeader>
            <CardContent>
                <form class="grid gap-4" on:submit=apply>
                    <Input name="columns" value=columns>
                        "Additional columns"
                    </Input>
                    <Input
                        name="lines"
                        input_type="number"
                        required=true
                        min="1"
                        max=Search::MAX_LINES.to_string()
                        value=lines
                    >
                        "Rows per page"
                    </Input>
                    <div class="flex justify-end gap-2">
                        <Button
                            variant="outline"
                            button_type="button"
                            popovertarget="settings"
                            popovertargetaction="hide"
                        >
                            "Cancel"
                        </Button>
                        <Button>"Apply"</Button>
                    </div>
                </form>
            </CardContent>
        </Card>
    }
}

fn rows(results: Results, fields: &[String]) -> impl IntoView + use<> {
    let count = fields.len();
    let kind = fields.iter().position(|f| f == "TYPE");
    if let Some(message) = results.message {
        return view! {
            <TableRow>
                <TableCell colspan=count + 1>
                    <p class="p-6 text-center" role="alert">
                        {message}
                    </p>
                </TableCell>
            </TableRow>
        }
        .into_any();
    }
    results
        .rows
        .into_iter()
        .map(|values| {
            let path = base(&(values[0].clone(), values[1].clone()));
            let detail = format!("{path}/detail");
            let mut values = values.into_iter();
            let compound = values.next();
            let name = values.next();
            view! {
                <TableRow>
                    <TableCell>{compound}</TableCell>
                    <TableCell>
                        <Link href=detail class="font-medium">
                            {name}
                        </Link>
                    </TableCell>
                    {values
                        .enumerate()
                        .map(move |(i, v)| {
                            view! {
                                <TableCell>
                                    {if Some(i + 2) == kind && !v.is_empty() {
                                        view! { <Badge variant="secondary">{v}</Badge> }.into_any()
                                    } else {
                                        v.into_any()
                                    }}
                                </TableCell>
                            }
                        })
                        .collect_view()}
                    <TableCell>
                        <div class="flex gap-1">
                            <Link
                                href=format!("{path}/detail")
                                as_button=true
                                size="sm"
                                variant="ghost"
                            >
                                "Detail"
                            </Link>
                            <Link
                                href=format!("{path}/connection_diagram")
                                as_button=true
                                size="sm"
                                variant="outline"
                            >
                                "Diagram"
                            </Link>
                        </div>
                    </TableCell>
                </TableRow>
            }
        })
        .collect_view()
        .into_any()
}

fn pagination(search: &Search, r: &Results) -> impl IntoView + use<> {
    let (page, pages) = (r.page, r.pages);
    let links = std::iter::once(1)
        .chain(page.saturating_sub(2).max(2)..=(page + 2).min(pages - 1))
        .chain((pages > 1).then_some(pages))
        .map(|i| {
            let gap = (i > 2 && i == page.saturating_sub(2)) || (i == pages && i > page + 3);
            view! {
                {gap.then_some("…")}
                <Link
                    href=url(search, i)
                    variant=if i == page { "outline" } else { "ghost" }
                    size="sm"
                    as_button=true
                >
                    {i}
                </Link>
            }
        })
        .collect_view();
    view! {
        <footer class="mt-4 flex flex-wrap items-center justify-between gap-3 text-sm">
            <span role="status">
                {format!("{} result{}", r.total, if r.total == 1 { "" } else { "s" })}
            </span>
            <nav aria-label="Search results" class="flex flex-wrap items-center gap-1">
                {(page > 1)
                    .then(|| {
                        view! {
                            <Link
                                href=url(search, page - 1)
                                as_button=true
                                variant="ghost"
                                size="sm"
                            >
                                "← Previous"
                            </Link>
                        }
                    })}
                {links}
                {(page < pages)
                    .then(|| {
                        view! {
                            <Link
                                href=url(search, page + 1)
                                as_button=true
                                variant="ghost"
                                size="sm"
                            >
                                "Next →"
                            </Link>
                        }
                    })}
            </nav>
        </footer>
    }
}
