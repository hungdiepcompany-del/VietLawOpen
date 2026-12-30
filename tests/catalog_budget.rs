//! The complete static catalog must stay usable before search JS or JSON is loaded.
#[test]
fn complete_catalog_fits_initial_html_budget() {
    let pages = vietlawopen::real_reader::pages().unwrap();
    let home = &pages["index.html"];
    let index: serde_json::Value = serde_json::from_str(&pages["search-index.json"]).unwrap();
    let rows = index["rows"].as_array().unwrap();
    assert!(home.len() <= 20 * 1024, "home HTML: {} bytes", home.len());
    assert_eq!(home, &pages["catalog/tat-ca/index.html"]);
    assert_eq!(
        home.matches(r#"<article class="card">"#).count(),
        rows.len()
    );
    for row in rows {
        let route = row["route"].as_str().unwrap();
        let source = row["source_url"].as_str().unwrap().replace('&', "&amp;");
        assert!(home.contains(&format!(r#"<h2><a href="{route}">"#)));
        assert!(home.contains(&format!(r#"href="{source}">Hồ sơ"#)));
    }
}
