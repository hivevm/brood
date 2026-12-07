//! Each phase a start reports is named where a reader sees it: in the table of `docs/API.md`,
//! and in the names the UI shows.
//! Verifies: API-ui-through-local-http-api G-12

/// The keys of every phase the API's start sends: those of `brood-core`, and the notices of the
/// steps after the start, as `after_start.rs` sends them.
fn keys() -> Vec<String> {
    let mut keys: Vec<String> = brood_core::workspace::Phase::every()
        .iter()
        .map(|p| p.key().to_string())
        .collect();
    let after_start = include_str!("../src/after_start.rs");
    for call in after_start.split("notice(\"").skip(1) {
        keys.extend(call.split('"').next().map(String::from));
    }
    keys
}

#[test]
fn each_phase_is_in_the_table_of_the_api() {
    let table = include_str!("../../../docs/API.md");
    let missing: Vec<String> = keys()
        .into_iter()
        .filter(|k| !table.contains(&format!(r#"{{"phase":"{k}""#)))
        .collect();
    assert!(missing.is_empty(), "docs/API.md names no phase {missing:?}");
}

#[test]
fn each_phase_has_a_name_in_the_ui() {
    let app = include_str!("../web/app.js");
    let names = app
        .split("const phaseNames = {")
        .nth(1)
        .and_then(|rest| rest.split("};").next())
        .expect("phaseNames in app.js");
    let missing: Vec<String> = keys()
        .into_iter()
        // The UI shows output as it comes, in a block of its own, and names it nowhere.
        .filter(|k| k != "output")
        .filter(|k| !names.contains(&format!("\"{k}\":")) && !names.contains(&format!(" {k}:")))
        .collect();
    assert!(
        missing.is_empty(),
        "phaseNames of app.js names no phase {missing:?}"
    );
}

#[test]
fn every_phase_holds_each_kind_once() {
    let keys = keys();
    let unique: std::collections::BTreeSet<&String> = keys.iter().collect();
    assert_eq!(unique.len(), keys.len(), "{keys:?}");
    assert!(keys.iter().any(|k| k == "placing"), "{keys:?}");
}
