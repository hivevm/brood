# Ticket: G-3 and G-4 name a start in the UI as well as `brood up`

## What to build

A drafted change of `docs/SPECIFICATION.md`, for the human
([NUC-documents-are-fixed §2](../../adr/NUC-documents-are-fixed.md)).

G-14, G-33, and G-38 name the CLI and the UI alike: "When a user runs `brood rm <name>` or removes
a Workspace in the UI". G-3 and G-4 name `brood up` alone. Since one-place-per-concept, a start in
the UI runs the same `start_steps::start` of `brood-core` as `brood up`, and
`crates/brood-cli/tests/steps_in_core.rs` checks that both parsers hand it the same input
(ARC-start-removal-steps-in-core §1, §3). The spec of one-place-per-concept said "G-3, G-4, and
G-41 hold for a start by either", which no criterion says. The work moved past G-3 and G-4.

The draft:

> 3. **G-3** — When a user runs `brood up <source>` with a local folder, or starts one in the UI,
>    the system shall start its Dev Container, as Brood interprets its `devcontainer.json`, as a
>    Workspace and report its name.
> 4. **G-4** — When a user runs `brood up <source>` with a Git URL, or starts one in the UI, the
>    system shall clone the repository into a subfolder of the volume `dc-projects`, or of a host
>    folder the user names at the start or in the settings, and start it as a Workspace.

The maintainer adopted this draft as it stands on 2026-12-26, in the design revision.

The accepted ADRs it moves: none changes its text. ARC-start-steps-in-one-place and
ARC-git-urls-cloned-by-helper cite G-3 and G-4 for `brood up`, which stays true. The tests that
cite G-3 and G-4 by `Verifies:` stay. A test of the API's start of a local folder and of a Git URL
gains the marker, such as the API tests of `crates/brood-api/tests/api.rs` that start through the
start stream.

## Acceptance criteria

- [ ] Given the adopted draft, when the change lands, then G-3 and G-4 read as the draft above.
- [ ] Given the new wording, when `nuc check` runs its rules `traceability/`, then a test of the
      API's start cites G-3, and one cites G-4.

## Read first

- Touches: `docs/SPECIFICATION.md`, `crates/brood-api/tests/api.rs`
- ARC-start-removal-steps-in-core §1, §3; NUC-documents-are-fixed §2

## Blocked by

- None (can start immediately)

## Mode

with the human: the specification is the human's, and only the human lands a change of it, the
adopted draft included.
