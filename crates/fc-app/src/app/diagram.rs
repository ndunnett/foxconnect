use leptos::{ev, prelude::*};
use leptos_router::{NavigateOptions, hooks::use_navigate};
use singlestage::{Button, Input, Link};

use fc_core::{Diagram, Key, Node};

use super::{base, label};

fn center() {
    if let (Some(origin), Some(canvas)) = (
        document().get_element_by_id("origin"),
        document().get_element_by_id("graph"),
    ) {
        let node = origin.get_bounding_client_rect();
        let viewport = canvas.get_bounding_client_rect();
        canvas.scroll_by_with_x_and_y(
            node.x() - viewport.x() + (node.width() - viewport.width()) / 2.0,
            node.y() - viewport.y() + (node.height() - viewport.height()) / 2.0,
        );
    }
}

pub fn graph(root: &Key, depth: u8, data: Diagram) -> impl IntoView + use<> {
    let compound = RwSignal::new(root.0.clone());
    let name = RwSignal::new(root.1.clone());
    let navigate = StoredValue::new_local(use_navigate());
    let go = move |depth: u8| {
        let key = (
            compound.get_untracked().trim().into(),
            name.get_untracked().trim().into(),
        );
        navigate.with_value(|f| {
            f(
                &format!("{}/connection_diagram?depth={depth}", base(&key)),
                NavigateOptions::default(),
            );
        });
    };
    let zoom = RwSignal::new(100_i32);
    let resize = window_event_listener(ev::resize, move |_| center());
    on_cleanup(move || resize.remove());
    Effect::new(move |_| {
        zoom.track();
        request_animation_frame(center);
    });
    let empty = data.wires.is_empty();
    let graph = draw(data, root, zoom);
    view! {
        <div class="grid gap-5">
            <div class="flex flex-wrap items-center justify-between gap-3">
                <h1 class="text-2xl font-semibold tracking-tight">{label(root)}</h1>
                <Link as_button=true variant="outline" href=format!("{}/detail", base(root))>
                    "Block detail"
                </Link>
            </div>
            <div class="flex flex-wrap items-center justify-between gap-3">
                <form
                    class="flex flex-wrap items-center gap-2"
                    on:submit=move |e| {
                        e.prevent_default();
                        go(depth);
                    }
                >
                    <Input
                        value=compound
                        required=true
                        name="compound"
                        aria_label="Compound"
                        class="w-32"
                    />
                    ":"
                    <Input value=name required=true name="block" aria_label="Block" class="w-32" />
                    <Button>"Go"</Button>
                    <label class="flex items-center gap-2 text-sm">
                        "Depth"
                        <select
                            class="rounded-lg border bg-[var(--background)] p-2"
                            name="depth"
                            on:change=move |e| go(event_target_value(&e).parse().unwrap_or(1))
                        >
                            {(1..=Diagram::MAX_DEPTH)
                                .map(|n| view! { <option selected=n == depth>{n}</option> })
                                .collect_view()}
                        </select>
                    </label>
                </form>
                <div class="flex items-center gap-2 text-sm">
                    <Button
                        variant="outline"
                        on:click=move |_| zoom.update(|v| *v = (*v - 25).max(25))
                    >
                        "−"
                    </Button>
                    {move || format!("{}%", zoom.get())}
                    <Button
                        variant="outline"
                        on:click=move |_| zoom.update(|v| *v = (*v + 25).min(250))
                    >
                        "+"
                    </Button>
                    <Button variant="outline" on:click=move |_| center()>
                        "Center"
                    </Button>
                </div>
            </div>
            <div
                id="graph"
                class="flex h-[65vh] min-w-0 overflow-auto rounded-xl border bg-[var(--muted)]"
            >
                {graph}
            </div>
            {empty.then_some("No connections found for this block.")}
        </div>
    }
}

fn node_card(node: Node, root: &Key) -> impl IntoView + use<> {
    let (x, y, width, h) = (node.x, node.y, node.width, node.height);
    let origin = &node.key == root;
    let labels = node
        .ports
        .into_iter()
        .map(|port| {
            let (side, row) = (port.x, port.y);
            view! {
                <circle cx=side cy=row r="4" fill="var(--chart-3)" />
                <text
                    x=if port.output { side - 14 } else { side + 14 }
                    y=row + 4
                    text-anchor=if port.output { "end" } else { "start" }
                    class="font-mono"
                >
                    {port.name}
                </text>
            }
        })
        .collect_view();
    let href = format!("{}/detail", base(&node.key));
    let nav = use_navigate();
    view! {
        <g>
            <a
                id=origin.then_some("origin")
                href=href.clone()
                on:click=move |e: ev::MouseEvent| {
                    if e.button() == 0 && !e.meta_key() && !e.ctrl_key() && !e.shift_key()
                        && !e.alt_key()
                    {
                        e.prevent_default();
                        nav(&href, NavigateOptions::default());
                    }
                }
            >
                <title>{node.description.clone()}</title>
                <rect
                    x=x
                    y=y
                    rx="12"
                    width=width
                    height=h
                    fill="var(--card)"
                    stroke=if origin { "var(--chart-3)" } else { "var(--border)" }
                    stroke-width="2"
                />
                <text x=x + 16 y=y + 26 class="text-base font-semibold">
                    {label(&node.key)}
                </text>
                <text x=x + 16 y=y + 46 fill="var(--muted-foreground)">
                    {node.description.chars().take((width - 32) / 8).collect::<String>()}
                </text>
                <text x=x + 16 y=y + 66 class="font-mono">
                    {node.kind}
                </text>
                {labels}
            </a>
        </g>
    }
}

// In wasm32, both dimensions fit exactly in f64.
#[allow(clippy::cast_precision_loss)]
fn draw(data: Diagram, root: &Key, zoom: RwSignal<i32>) -> impl IntoView + use<> {
    let canvas = data.width;
    let height = data.height;
    let cards = data
        .nodes
        .into_iter()
        .map(|node| node_card(node, root))
        .collect_view();
    let paths = data
        .wires
        .into_iter()
        .map(|wire| {
            let (x, y) = wire.start;
            let (end, row) = wire.end;
            let path = wire.lane.map_or_else(
                || {
                    let mid = usize::midpoint(x, end);
                    format!("M{x} {y} C{mid} {y} {mid} {row} {end} {row}")
                },
                |lane| format!("M{x} {y} h18 V{lane} H{} V{row} H{end}", end - 18),
            );
            view! {
                <path d=path marker-end="url(#arrow)">
                    <title>{wire.label}</title>
                </path>
            }
        })
        .collect_view();
    view! {
        <svg
            role="group"
            aria-label="Block connections"
            class="m-auto shrink-0 text-xs"
            fill="currentColor"
            viewBox=format!("0 0 {canvas} {height}")
            width=move || canvas as f64 * f64::from(zoom.get()) / 100.0
            height=move || height as f64 * f64::from(zoom.get()) / 100.0
        >
            <defs>
                <marker
                    id="arrow"
                    viewBox="0 0 8 8"
                    refX="8"
                    refY="4"
                    markerWidth="6"
                    markerHeight="6"
                    orient="auto"
                >
                    <path d="M0 0L8 4L0 8Z" fill="var(--chart-3)" />
                </marker>
            </defs>
            <g stroke="var(--chart-3)" fill="none" stroke-width="2">
                {paths}
            </g>
            {cards}
        </svg>
    }
}
