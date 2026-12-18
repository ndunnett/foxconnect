use fc_core::{
    Catalog, Feed, ParseError,
    protocol::{Page, Query},
};

#[test]
fn feed_resolves_relative_and_cross_file_references_and_survives_bad_scans() {
    let dir = std::env::temp_dir().join(format!("fc-core-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let first = dir.join("CP1.d");
    let second = dir.join("CP2.d");
    std::fs::write(&first, "NAME=B:S\r\nIN=A:S.OUT\r\nBAD=:absent.OUT\r\nEND").unwrap();
    std::fs::write(&second, "NAME=A:S\nSELF=:S.OUT\nEND\n\n").unwrap();

    let feed = Feed::load(dir.join("*.d").to_str().unwrap()).unwrap();
    let mut catalog = Catalog::default();
    let update = feed.update_since(None).unwrap();
    catalog
        .apply(serde_json::from_slice(&update).unwrap())
        .unwrap();
    let detail = |compound: &str| {
        let Page::Detail(detail) = catalog.page(&Query::Detail((compound.into(), "S".into())))
        else {
            panic!("missing block")
        };
        detail
    };
    let a = detail("A");
    let b = detail("B");
    assert_eq!(a.outgoing.len(), 2);
    assert_eq!(a.incoming.len(), 1);
    assert_eq!(b.incoming.len(), 1);
    assert_eq!(b.incoming[0].src, a.block.key());
    assert_eq!(b.block.field("CP"), Some("CP1"));

    std::fs::write(&second, "NAME=B:S").unwrap();
    assert!(matches!(feed.refresh(), Err(ParseError::Duplicate { .. })));
    assert!(feed.update_since(catalog.version()).is_none());
    std::fs::remove_dir_all(dir).unwrap();
}
