use fc_core::{
    Block, Catalog, Diagram, Key, Search, Update,
    protocol::{Page, Query},
};

fn key(name: &str) -> Key {
    ("DEMO".into(), name.into())
}

fn block(name: &str, params: &[(&str, &str)]) -> Block {
    Block {
        compound: "DEMO".into(),
        name: name.into(),
        cp: "CP01".into(),
        station: "DEMO".into(),
        parameters: params.iter().map(|&(k, v)| (k.into(), v.into())).collect(),
    }
}

fn demo() -> Catalog {
    let mut b = Catalog::default();
    b.apply(Update {
        version: "1".into(),
        base: None,
        removed: vec![],
        upserts: vec![
            block("INPUT", &[("DESCRP", "Example input")]),
            block("CONTROL", &[("RI01", ":INPUT.MEAS")]),
            block("OUTPUT", &[("IN", "DEMO:CONTROL.RO01")]),
        ],
    })
    .unwrap();
    b
}

fn graph(b: &Catalog, depth: u8) -> Diagram {
    let Page::Diagram(graph) = b.page(&Query::Diagram(key("INPUT"), depth)) else {
        panic!("missing diagram")
    };
    graph
}

#[test]
fn local_search_filters_before_paging_and_reports_invalid_fields() {
    let b = demo();
    let search = |filters: &[(&str, &str)], page| {
        let Page::Search(results) = b.page(&Query::Search(Search {
            fields: ["COMPOUND", "NAME", "DESCRP", "CP"]
                .map(str::to_owned)
                .into(),
            filters: filters.iter().map(|&(k, v)| (k.into(), v.into())).collect(),
            lines: 1,
            page,
        })) else {
            panic!("missing results")
        };
        results
    };
    assert_eq!(search(&[], 2).rows[0][1], "INPUT");
    assert_eq!(search(&[("NAME", "^control$")], 3).rows[0][1], "CONTROL");
    let result = search(&[("DESCRP", "example"), ("CP", "cp01")], 1);
    assert_eq!(result.total, 1);
    assert_eq!(result.rows[0][2], "Example input");
    assert!(
        search(&[("NAME", "[")], 1)
            .message
            .unwrap()
            .contains("Invalid expression for NAME")
    );
}

#[test]
fn unchanged_references_follow_names_when_blocks_move_or_disappear() {
    let mut catalog = demo();
    catalog
        .apply(Update {
            base: Some("1".into()),
            version: "2".into(),
            removed: vec![key("INPUT")],
            upserts: vec![block("ALARM", &[("IN", ":CONTROL.RO02")])],
        })
        .unwrap();

    let control = catalog.find("DEMO", "CONTROL").unwrap();
    assert_eq!(catalog.incoming(control).count(), 0);
    let targets: Vec<_> = catalog
        .outgoing(control)
        .map(|edge| catalog.block(edge.dst).name.as_str())
        .collect();
    assert_eq!(targets, ["ALARM", "OUTPUT"]);

    catalog
        .apply(Update {
            base: Some("2".into()),
            version: "3".into(),
            removed: vec![key("ALARM")],
            upserts: vec![block("INPUT", &[])],
        })
        .unwrap();
    let control = catalog.find("DEMO", "CONTROL").unwrap();
    let input = catalog.find("DEMO", "INPUT").unwrap();
    let edge = catalog.incoming(control).next().unwrap();
    assert_eq!(edge.src, input);
    assert_eq!(catalog.outgoing(input).next(), Some(edge));
    assert_eq!(catalog.diagram(input, 2).nodes.len(), 3);
}

#[test]
fn deltas_reindex_both_directions_and_survive_offline_reload() {
    let mut b = demo();
    let Page::Detail(detail) = b.page(&Query::Detail(key("CONTROL"))) else {
        panic!("missing block")
    };
    assert_eq!(detail.incoming[0].output, "MEAS");
    assert_eq!(detail.outgoing[0].input, "IN");
    assert_eq!(graph(&b, 1).nodes.len(), 2);
    assert_eq!(graph(&b, 2).nodes.len(), 3);
    let delta = || Update {
        version: "2".into(),
        base: Some("1".into()),
        removed: vec![key("OUTPUT")],
        upserts: vec![block(
            "CONTROL",
            &[
                ("RI01", ":INPUT.X"),
                ("RI02", ":INPUT.X"),
                ("RI03", ":CONTROL.X"),
                ("DESCRP", "<script>"),
            ],
        )],
    };
    b.apply(delta()).unwrap();
    assert!(b.apply(delta()).is_err());
    let mut restored = Catalog::default();
    restored
        .apply(serde_json::from_value(serde_json::to_value(b.full_update()).unwrap()).unwrap())
        .unwrap();
    assert_eq!(restored.version(), Some("2"));
    assert!(matches!(
        restored.page(&Query::Detail(key("OUTPUT"))),
        Page::Missing
    ));
    let g = graph(&restored, 5);
    assert_eq!(g.wires.len(), 3);
    assert!(g.wires.iter().all(|w| w.label.contains(".X → ")));
    let direct: Vec<_> = g.wires.iter().filter(|w| w.lane.is_none()).collect();
    assert_eq!(direct.len(), 2);
    assert_eq!(direct[0].start, direct[1].start); // One output feeds two inputs.
    assert_ne!(direct[0].end, direct[1].end);
    let loopback = g
        .wires
        .iter()
        .find(|w| w.label == "DEMO:CONTROL.X → DEMO:CONTROL.RI03")
        .unwrap();
    assert!(loopback.lane.unwrap() < g.height);
    assert!(g.nodes.iter().any(|n| n.description == "<script>"));
    restored
        .apply(Update {
            version: "3".into(),
            base: None,
            upserts: vec![],
            removed: vec![],
        })
        .unwrap();
    assert!(matches!(
        restored.page(&Query::Detail(key("CONTROL"))),
        Page::Missing
    ));
}
