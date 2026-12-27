# ARC-record-labels-in-one-module: The engine's labels are the only record of the Workspaces, one module of brood-core writes and reads them, and one file names the current one

- **Status:** 🟢 accepted
- **Date:** 2026-12-26
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `crates/brood-cli/`, `crates/brood-api/`, every command that finds or lists a Workspace, every change that writes or reads a label Brood writes

## Context

`brood ls` lists the Workspaces with their name, source, and state. `brood use` makes one current
for the commands that follow (G-8). The UI shows every Workspace (G-36). Brood therefore needs to
know which containers are Workspaces, and which one the user chose.

Brood creates each Workspace's container itself
([API-definition-subset-grown-by-adrs](API-definition-subset-grown-by-adrs.md)). So it sets the
container's labels. The engine keeps a container's labels as long as the container exists, and
reports its state. A record of Brood's own beside the engine would drift from it. A user may
remove a container with `docker rm`, or start it from VS Code, without Brood seeing either.

Besides the labels that make a container a Workspace, each ADR that needs one adds a label of its
own: the logins, the display, git's configuration, the app ports, the collector's port, a helper's
container, a volume, an image Brood derives. Before this decision each label's key and reader
landed in the module that needed it, and the tree showed the cost:

- 15 label constants stood in 8 modules of `brood-core`.
- The list of Workspaces read three labels again beside `Kept::listed`.
- `brood-api` read four labels outside `Kept`: the app ports, the exposed pairs, the host ports,
  and the collector's port. It named two more keys, `brood.workspace` and `brood.helper`, by their
  text.
- The rule that decides whether an old container's display is the user's choice was written
  twice: in the list without the folder, and in the rebuild with it.
- `brood.logins` was read by three rules until a3e502bf made them one. 815c673a gathered the
  choices into `Kept`, and the list and the API still read past it.

A change of a label then had to find every copy, and a missed copy read the record differently
from the others. Then `brood ls` and the UI could show one Workspace with different choices
(G-8, G-36). Today `crates/brood-core/src/labels.rs` holds every key and reader.

Every existing container carries the labels of an older release. Brood cannot change a
container's labels once it is created. So a change of a key or a value would orphan the
choices of every existing container.

Other strings start with `brood.` too and label nothing:

- the attribute names of the telemetry in `crates/brood-api/src/telemetry.rs`, such as
  `brood.workspace.name` and the attribute `brood.source` of the span of a start;
- the gRPC package `brood.v1` of `brood-proto`;
- the key `brood.clone` of a clone's git configuration, which `crates/brood-core/src/clones.rs`
  holds as `MARK`;
- the page's keys of the browser's storage in `crates/brood-api/web/`.

## Decision

We will record each Workspace only as labels that one module of `brood-core` writes and reads.
One file per user names the current Workspace.

1. **Labels.** `brood up` must create the container with the labels `brood.workspace=<name>` and
   `brood.source=<source>`. `<source>` is the canonical absolute path of the local folder. So each
   folder has one spelling.
2. **Listing.** `brood ls` must list the containers that carry the label `brood.workspace`. It
   must list them with the name, the source, and the state the engine reports. It must list
   them through the Backend
   ([ARC-backends-open-to-new-operations](ARC-backends-open-to-new-operations.md)).
3. **No record of its own.** Brood must not keep a list of Workspaces outside the engine.
4. **Again.** `brood up` on a source whose Workspace exists must not create a second container.
   It must start that container where it is stopped.
5. **Current Workspace.** `brood use <name>` must write the name into
   `$XDG_STATE_HOME/brood/current`. Where the variable is unset, it must write the name into
   `~/.local/state/brood/current`.
6. **Resolution.** A command given no container must act on the current Workspace's container,
   found by its label. Without a current Workspace, or when its container is gone, the command
   must fail. Its message must say so and name `brood use`.
7. **One module.** The module `crates/brood-core/src/labels.rs` must hold the key of every label
   Brood writes. This covers each label of these:
   - a Workspace's container;
   - a helper's container, its `brood.helper` included;
   - a volume;
   - an image that Brood derives.

   The module must hold the prefix `brood.` too, by which a start finds the labels of Brood.
8. **No key elsewhere.** No other `.rs` file under `crates/*/src/` may name a label's key. Such a
   file must name a key only through a constant or a function of `labels.rs`.
9. **Kept.** The type `labels::Kept` must hold every choice that a container keeps from its
   creation. These include its app ports and its collector's port. The list of Workspaces, a start
   of an existing container, a rebuild, and `brood-api` must read a container's choices through
   `Kept` alone. The list may show the text of a choice's label beside `Kept`, so that a label
   Brood cannot read still shows.
10. **One rule of an old display.** `labels.rs` must hold the one rule that decides whether an old
    container's `brood.display` is the user's choice. The rule takes the labels and, where the
    caller read it, the origin of the source. The list reads no folder, so it must pass no
    origin, and the rule must then name the display to no start. A rebuild must pass the origin
    its folder shows.
11. **Byte-identical.** Each key and each value that Brood writes must stay byte-identical with
    the last release. Brood must not migrate the labels of an existing container.

**Out of scope:**

- the meaning of each label but `brood.workspace` and `brood.source`, which the ADR that added the
  label decides;
- the label `brood.source` of a source from a Git URL, which
  [ARC-git-urls-cloned-by-helper §8](ARC-git-urls-cloned-by-helper.md) decides;
- the keys of others, such as `devcontainer.metadata`;
- the attribute names of the telemetry, the gRPC package, and the page's keys of storage;
- Workspaces on several hosts.

## Latitude

None.

## Alternatives considered

- **A file of Brood's own listing the Workspaces** — it drifts from the engine whenever a
  container is removed or started without Brood. It needs repairs the labels never need.
- **The container's name as the record, such as `brood-<name>`** — names are unique per engine,
  but a name holds no source. A user renames a container more easily than a label changes.
- **The current Workspace as an environment variable** — it holds only in one shell.
  `brood use` cannot set it in the shell that called it.
- **The current Workspace as a label on its container** — changing it would touch two
  containers. The engine cannot change a container's labels once it is created.
- **The record's two labels alone, each other label's key in the module of its concept** — an
  earlier decision took clauses 1 to 6 as they stand and decided only the labels that make a
  container a Workspace. Each later label's key and reader then landed in the module that needed
  it, and only `Kept` gathered the choices in one place. It did not stand: the list and the API
  read past `Kept`, nothing told them they did, and the copies of the Context followed. A revision
  of that decision in place was no way out, since its text was fixed
  ([NUC-decisions-are-proposed-then-accepted §6](NUC-decisions-are-proposed-then-accepted.md)).
- **The record's labels of a Workspace's container in one module, and the labels of helpers,
  volumes, and images where they stand** — the test would need a list of allowed keys and files.
  A new label of a volume would escape it unseen.
- **`kept.rs` as the module** — it holds the choices a container keeps. The helper's label, a
  volume's label, and an image's labels are no such choice, and the name would mislead.
- **A test that reads the keys `labels.rs` holds and searches each of them elsewhere** — it would
  miss a new key written outside `labels.rs`. The search for the prefix catches that key too.
- **A migration of old containers to new keys** — the engine cannot change a container's labels.
  Each existing container would need a rebuild.

## Sources / Prior art

- Docker Engine API, labels of a container, a volume, and an image, and the `label` filter of the
  container list: <https://docs.docker.com/reference/api/engine/>.
- Docker's guidance on object labels, which asks a tool for the reverse-DNS prefix of a domain it
  owns; `brood.` is none, and clause 11 keeps it:
  <https://docs.docker.com/engine/manage-resources/labels/>.
- The XDG Base Directory Specification, `XDG_STATE_HOME`:
  <https://specifications.freedesktop.org/basedir-spec/latest/>.
- `docker context use`, which records the current context in a file of the user's.
- The history of this tree: a3e502bf, which made the three rules of `brood.logins` one, and
  815c673a, which gathered the choices into `Kept`.

## Consequences

- Positive: removing a container removes its Workspace from `brood ls` at once, with nothing to
  repair.
- Positive: a new label is added in one module, and a test fails where another module names it.
- Positive: the list, a start, a rebuild, and the API read each label by the same rule.
- Negative / trade-offs: VS Code's *Reopen in Container* finds containers by its own labels, not
  by Brood's. It starts a container of its own for the same folder.
- Negative / trade-offs: a container that someone labels `brood.workspace` by hand appears as a
  Workspace.
- Negative / trade-offs: nothing locks between the check of a name and the start. Two `brood up`
  at once on two folders of one name can both start a Workspace. `brood use` then picks one of
  them.
- Negative / trade-offs: `labels.rs` depends on the types of several concepts, such as the logins
  and git. Those modules no longer read their own labels.
- Negative / trade-offs: the search reads text, so a key built from pieces would escape it. The
  review catches that case.

## Enforcement

Each of these tests cites this ADR with a `Verifies:` marker:

- The unit tests of `brood-core` in `crates/brood-core/src/workspace.rs` run through a fake
  Backend. They label a new container, list Workspaces, and start one again without a second
  container. They resolve the current one too.
- The engine tests in `crates/brood-cli/tests/workspaces.rs` list two Workspaces through a real
  engine. They resolve the current one too.
- `no_other_module_names_a_labels_key`, in `crates/brood-core/src/labels.rs`, searches the text
  `"brood.` in each `.rs` file under `crates/*/src/`. It fails on each hit outside these files:
  - `crates/brood-core/src/labels.rs`;
  - `crates/brood-api/src/telemetry.rs`, whose names are attributes of the telemetry;
  - `crates/brood-proto/src/lib.rs`, which names the gRPC package.

  The test modules inside `src/` fall under the search too. The tests under `crates/*/tests/`
  stand outside it, since they write labels as an older release did.
- `each_key_is_the_text_of_the_last_release` and
  `a_label_set_of_the_last_release_reads_through_kept_and_a_new_container_gets_it_again`, in
  `crates/brood-core/src/labels.rs`, read a label set of the last release through `Kept`. They
  check every choice, and that a new container gets the same keys and values.
- `the_display_of_an_old_local_folders_container_is_read_by_one_rule`, in
  `crates/brood-core/src/labels.rs`, reads the display of an old local folder's container without
  `brood.from-url` by that rule. Without an origin the rule names the display to no start. With a
  local folder's origin it gives the display.
- `a_rebuild_without_options_keeps_each_choice_of_the_old_container`, in
  `crates/brood-core/src/rebuild.rs`, reads a rebuild's choices through `Kept`.
