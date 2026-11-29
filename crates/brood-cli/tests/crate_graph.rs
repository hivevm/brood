//! The structural test of the crate graph: the dependencies between the workspace crates run only
//! along the allowed edges, the Brood Server links no container engine client, and the
//! Definition model links neither an engine client nor an async runtime.
//! Verifies: ARC-crates-with-devcontainer-model ARC-crates-with-local-api
//! Verifies: OPS-rust-workspace-with-cargo

use std::collections::{BTreeMap, BTreeSet};
use std::process::Command;

use serde_json::Value;

/// The allowed edges between workspace crates (ARC-crates-with-local-api §2).
const ALLOWED: &[(&str, &[&str])] = &[
    ("brood-proto", &[]),
    ("brood-server", &["brood-proto"]),
    ("brood-devcontainer", &[]),
    ("brood-client", &["brood-proto"]),
    ("brood-core", &["brood-devcontainer"]),
    ("brood-api", &["brood-core", "brood-client"]),
    ("brood-cli", &["brood-core", "brood-client", "brood-api"]),
];

/// Crates a workspace crate must not reach, directly or through others (§3, §4).
const FORBIDDEN: &[(&str, &[&str])] = &[
    ("brood-server", &["bollard", "kube"]),
    ("brood-devcontainer", &["bollard", "kube", "tokio"]),
];

/// Each crate's normal dependencies, by name, from the resolve graph of `cargo metadata`.
type Graph = BTreeMap<String, BTreeSet<String>>;

/// What breaks the rule in `graph` whose workspace crates are `members`, one line each.
fn violations(graph: &Graph, members: &BTreeSet<String>) -> Vec<String> {
    let allowed: BTreeMap<&str, &[&str]> = ALLOWED.iter().copied().collect();
    let mut found = Vec::new();
    for member in members {
        let Some(edges) = allowed.get(member.as_str()) else {
            found.push(format!(
                "{member} is a workspace crate the rule does not name"
            ));
            continue;
        };
        for dep in graph
            .get(member)
            .into_iter()
            .flatten()
            .filter(|d| members.contains(*d))
        {
            if !edges.contains(&dep.as_str()) {
                found.push(format!(
                    "{member} depends on {dep}, an edge the rule does not allow"
                ));
            }
        }
    }
    for (crate_name, forbidden) in FORBIDDEN {
        let mut seen = BTreeSet::new();
        let mut todo = vec![crate_name.to_string()];
        while let Some(name) = todo.pop() {
            if seen.insert(name.clone()) {
                todo.extend(graph.get(&name).into_iter().flatten().cloned());
            }
        }
        for dep in forbidden.iter().filter(|f| seen.contains(**f)) {
            found.push(format!("{crate_name} reaches {dep}"));
        }
    }
    found
}

/// The resolve graph of this workspace, normal dependencies only, and its members.
fn workspace_graph() -> (Graph, BTreeSet<String>) {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let output = Command::new(cargo)
        .args(["metadata", "--format-version", "1", "--locked"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("run cargo metadata");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let metadata: Value = serde_json::from_slice(&output.stdout).expect("metadata JSON");
    let name_of: BTreeMap<&str, &str> = metadata["packages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| (p["id"].as_str().unwrap(), p["name"].as_str().unwrap()))
        .collect();
    let members = metadata["workspace_members"]
        .as_array()
        .unwrap()
        .iter()
        .map(|id| name_of[id.as_str().unwrap()].to_string())
        .collect();
    let mut graph = Graph::new();
    for node in metadata["resolve"]["nodes"].as_array().unwrap() {
        let deps = node["deps"].as_array().unwrap().iter().filter(|d| {
            d["dep_kinds"]
                .as_array()
                .unwrap()
                .iter()
                .any(|k| k["kind"].is_null())
        });
        graph.insert(
            name_of[node["id"].as_str().unwrap()].to_string(),
            deps.map(|d| name_of[d["pkg"].as_str().unwrap()].to_string())
                .collect(),
        );
    }
    (graph, members)
}

#[test]
fn the_workspace_keeps_the_allowed_edges() {
    let (graph, members) = workspace_graph();
    assert_eq!(members.len(), ALLOWED.len(), "members: {members:?}");
    let found = violations(&graph, &members);
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn an_edge_outside_the_rule_and_a_docker_client_in_the_server_fail() {
    let members: BTreeSet<String> = ALLOWED.iter().map(|(m, _)| m.to_string()).collect();
    let mut graph: Graph = ALLOWED
        .iter()
        .map(|(m, e)| (m.to_string(), e.iter().map(|d| d.to_string()).collect()))
        .collect();
    assert!(violations(&graph, &members).is_empty());

    graph
        .get_mut("brood-server")
        .unwrap()
        .insert("brood-core".into());
    graph
        .get_mut("brood-core")
        .unwrap()
        .insert("bollard".into());
    graph
        .get_mut("brood-devcontainer")
        .unwrap()
        .insert("tokio".into());
    let found = violations(&graph, &members);
    assert!(
        found
            .iter()
            .any(|f| f.contains("brood-server depends on brood-core")),
        "{found:?}"
    );
    assert!(
        found
            .iter()
            .any(|f| f.contains("brood-server reaches bollard")),
        "{found:?}"
    );
    assert!(
        found
            .iter()
            .any(|f| f.contains("brood-devcontainer reaches tokio")),
        "{found:?}"
    );
}
