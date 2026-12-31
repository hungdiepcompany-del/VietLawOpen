//! Compact reference catalog: source evidence stays in the individual reader.
#[test]
fn complete_catalog_fits_initial_html_budget() {
    let pages = vietlawopen::real_reader::pages().unwrap();
    let home = &pages["index.html"];
    let index: serde_json::Value = serde_json::from_str(&pages["search-index.json"]).unwrap();
    let rows = index["rows"].as_array().unwrap();
    assert!(home.len() <= 20 * 1024, "home HTML: {} bytes", home.len());
    assert_eq!(home, &pages["catalog/tat-ca/index.html"]);
    assert_eq!(home.matches(r#"<th scope="row">"#).count(), rows.len());
    assert_eq!(
        home.matches(r#"data-label="Hiệu lực hiện tại">Chưa xác minh"#)
            .count(),
        rows.len()
    );
    assert_eq!(
        home.matches(r#"data-label="Hiệu lực ghi nhận""#).count(),
        rows.len()
    );
    assert!(!home.contains("<blockquote>") && !home.contains(r#"class="source-page""#));
    for row in rows {
        let route = row["route"].as_str().unwrap();
        let source = row["source_url"].as_str().unwrap().replace('&', "&amp;");
        assert!(home.contains(&format!(r#"<a class="record" href="{route}">"#)));
        let reader = &pages[&format!("{}index.html", route.trim_start_matches('/'))];
        assert!(reader.contains(&format!(r#"href="{source}""#)));
    }
}
