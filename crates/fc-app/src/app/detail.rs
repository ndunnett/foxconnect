use std::collections::BTreeMap;

use leptos::prelude::*;
use singlestage::{
    Badge, Card, CardContent, Input, Link, Table, TableBody, TableCell, TableHead, TableHeader,
    TableRow, Tabs, TabsContent, TabsList, TabsTrigger,
};

use fc_core::{Connection, Key, protocol::Detail};

use super::{base, label};

fn connection(edge: Connection<Key>, incoming: bool) -> impl IntoView {
    let (param, direction, key, port) = if incoming {
        (edge.input, "Incoming", edge.src, edge.output)
    } else {
        (edge.output, "Outgoing", edge.dst, edge.input)
    };
    view! {
        <TableRow>
            <TableCell>{param}</TableCell>
            <TableCell>
                <Badge variant="secondary">{direction}</Badge>
            </TableCell>
            <TableCell>
                <Link href=format!(
                    "{}/detail",
                    base(&key),
                )>{format!("{}.{port}", label(&key))}</Link>
            </TableCell>
        </TableRow>
    }
}

#[component]
pub fn BlockDetail(data: Detail) -> impl IntoView {
    let block = data.block;
    let key = block.key();
    let metadata = [
        ("Compound", "COMPOUND"),
        ("Name", "NAME"),
        ("CP", "CP"),
        ("Station", "STATION"),
        ("Type", "TYPE"),
        ("FBM", "IOM_ID"),
    ]
    .into_iter()
    .filter_map(|(name, field)| {
        let value = block.field(field)?.to_owned();
        Some(view! {
            <div>
                <dt class="text-xs text-[var(--muted-foreground)]">{name}</dt>
                <dd class="mt-1 font-medium">{value}</dd>
            </div>
        })
    })
    .collect_view();
    let count = data.incoming.len() + data.outgoing.len();
    let connections = data
        .incoming
        .into_iter()
        .map(|e| connection(e, true))
        .chain(data.outgoing.into_iter().map(|e| connection(e, false)))
        .collect_view();
    let parameter_count = block.parameters.len();
    view! {
        <div class="grid min-w-0 gap-6">
            <div class="flex flex-wrap items-center justify-between gap-3">
                <h1 class="text-3xl font-semibold tracking-tight">{label(&key)}</h1>
                <Link
                    href=format!("{}/connection_diagram", base(&key))
                    as_button=true
                    variant="primary"
                >
                    "Connection diagram →"
                </Link>
            </div>
            <Card>
                <CardContent>
                    <dl class="grid grid-cols-2 gap-4 text-sm sm:grid-cols-3 lg:grid-cols-6">
                        {metadata}
                    </dl>
                </CardContent>
            </Card>
            <Tabs class="min-w-0 gap-4">
                <TabsList>
                    <TabsTrigger value="configuration">
                        {format!("Configuration ({parameter_count})")}
                    </TabsTrigger>
                    <TabsTrigger value="connections">
                        {format!("Connections ({count})")}
                    </TabsTrigger>
                </TabsList>
                <TabsContent value="configuration">
                    {parameters(block.parameters)}
                </TabsContent>
                <TabsContent value="connections">
                    <div class="overflow-x-auto rounded-xl border">
                        <Table>
                            <TableHeader>
                                <TableRow>
                                    <TableHead>"Parameter"</TableHead>
                                    <TableHead>"Direction"</TableHead>
                                    <TableHead>"Connection"</TableHead>
                                </TableRow>
                            </TableHeader>
                            <TableBody>
                                {connections}
                                {(count == 0)
                                    .then(|| {
                                        view! {
                                            <TableRow>
                                                <TableCell colspan=3>
                                                    "No connections found for this block."
                                                </TableCell>
                                            </TableRow>
                                        }
                                    })}
                            </TableBody>
                        </Table>
                    </div>
                </TabsContent>
            </Tabs>
        </div>
    }
}

fn parameters(params: BTreeMap<String, String>) -> impl IntoView {
    let filter = RwSignal::new(String::new());
    let rows = move || {
        let term = filter.get().to_lowercase();
        params
            .iter()
            .filter(|(k, v)| k.to_lowercase().contains(&term) || v.to_lowercase().contains(&term))
            .map(|(k, v)| (k.clone(), v.clone()))
            .map(|(k, v)| {
                view! {
                    <TableRow>
                        <TableCell class="font-mono">{k}</TableCell>
                        <TableCell>{v}</TableCell>
                    </TableRow>
                }
            })
            .collect_view()
    };
    view! {
        <div class="grid gap-4">
            <Input
                value=filter
                placeholder="Search parameters…"
                aria_label="Search parameters"
                class="max-w-xs"
            />
            <div class="overflow-x-auto rounded-xl border">
                <Table>
                    <TableHeader>
                        <TableRow>
                            <TableHead>"Parameter"</TableHead>
                            <TableHead>"Value"</TableHead>
                        </TableRow>
                    </TableHeader>
                    <TableBody>{rows}</TableBody>
                </Table>
            </div>
        </div>
    }
}
