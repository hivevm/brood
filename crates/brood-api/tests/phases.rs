//! Each phase a start reports is named where a reader sees it: in the table of `docs/API.md`,
//! and in the names the UI shows.
//! Verifies: API-ui-through-local-http-api G-12

/// The keys of every phase the API's start sends: each arm of the `match` of `Phase::key`, which
/// names every kind of phase, since the compiler holds it whole; and the notices of the steps
/// after the start, as `after_start.rs` sends them.
fn keys() -> Vec<String> {
    let workspace = include_str!("../../brood-core/src/workspace.rs");
    let body = workspace
        .split("pub fn key(&self) -> &'static str {")
        .nth(1)
        .and_then(|rest| rest.split("\n    }\n").next())
        .expect("Phase::key in workspace.rs");
    let mut keys: Vec<String> = body
        .split("=> \"")
        .skip(1)
        .filter_map(|arm| arm.split('"').next().map(String::from))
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
fn each_kind_of_phase_is_read_once_from_the_source() {
    let keys = keys();
    let unique: std::collections::BTreeSet<&String> = keys.iter().collect();
    assert_eq!(unique.len(), keys.len(), "{keys:?}");
    // The keys read from the source are the keys the code sends.
    for phase in [
        brood_core::workspace::Phase::Building(String::new()),
        brood_core::workspace::Phase::HostNetwork,
        brood_core::workspace::Phase::GivingClone,
    ] {
        assert!(keys.iter().any(|k| k == phase.key()), "{keys:?}");
    }
    assert!(keys.iter().any(|k| k == "placing"), "{keys:?}");
    assert!(keys.len() >= 15, "{keys:?}");
}
