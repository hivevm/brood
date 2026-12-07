# API-run-args-from-named-list: Brood applies the run arguments of a named list, and the options of a tmpfs mount

- **Status:** 🟡 proposed
- **Date:** 2026-12-07
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-devcontainer/`, `crates/brood-core/`, every command that creates or starts a Workspace

## Context

`runArgs` in `devcontainer.json` is a list of arguments of `docker run`. Six projects of the
maintainer use it, with five flags:

- `--add-host=host.docker.internal:host-gateway`, so that the Workspace reaches the host;
- `--network=host`;
- `--pids-limit=8192`;
- `--hostname=HiveVM`;
- `--tmpfs /tmp:mode=1777`.

A seventh project mounts a tmpfs with the option `tmpfs-mode` in `mounts`. Brood refuses
`runArgs` today, as every property outside the subset of
[API-devcontainer-json-subset-with-features §3](API-devcontainer-json-subset-with-features.md),
and refuses a mount option it does not read (G-13).

`docker run` has more than a hundred flags. Some open the host to the Workspace:
`--privileged`, `--volume /var/run/docker.sock:…`, `--pid=host`. Brood keeps the engine's socket
out of each Workspace (Q-1). It cannot do so for a list it hands to the engine unread. Brood
creates containers through the engine's API, not the CLI
([ARC-backends-start-containers](ARC-backends-start-containers.md)). Each flag must be translated
to a field of that API in any case.

`--network=host` gives the Workspace the host's network. A process in it reaches each port on the
host's loopback, a container daemon's TCP port included, where one listens there. Brood already
forwards no found port of a Workspace on the host's network
([API-forwards-held-by-daemon §5](API-forwards-held-by-daemon.md)).

On 2026-12-07 the maintainer chose a named list of flags, and `--network=host` allowed and named.

## Decision

We will apply the run arguments of a named list, each translated to the engine's API, and refuse
every other run argument by name.

1. **Subset.** `runArgs` joins the subset of
   [API-devcontainer-json-subset-with-features §3](API-devcontainer-json-subset-with-features.md),
   as a list of strings. A flag takes its value after `=` or as the next element. Variables are
   substituted in each element, as clause 4 of the subset ADR says.
2. **The list.** Brood must interpret these flags:
   - `--add-host <name>:<address>`, where the address is an IP address or `host-gateway`. The
     container's hosts file gets the line.
   - `--network host`. Any other network must be refused by name.
   - `--pids-limit <n>`, a positive number, or `-1` for none.
   - `--hostname <name>`.
   - `--tmpfs <path>[:<options>]`. Of the options, separated by commas, Brood must interpret
     `mode` in octal and `size` in bytes, or with a suffix `k`, `m`, or `g`. Any other option
     must be refused by name.
3. **Refusal.** Every other run argument must be refused before any call to the engine. The
   message names each such argument, as a property outside the subset is named.
4. **Host network.** A Workspace with `--network host` starts, and `brood up` names it in a phase
   of its own: the Workspace shares the host's network. A tool that starts it, the API included,
   shows that phase.
5. **Tmpfs options.** In `mounts`, a mount of type `tmpfs` may name `tmpfs-mode` in octal and
   `tmpfs-size` as in clause 2. Brood must refuse either option on another type of mount.

**Out of scope:**

- every other flag of `docker run`, such as `--privileged`, `--cap-add`, `--device`, or `--gpus`;
- networks other than the host's, such as one a Compose file would name;
- other options of a tmpfs, such as `noexec`.

## Latitude

None.

## Alternatives considered

- **Hand `runArgs` to the engine as written** — Brood creates containers through the API, which
  takes no arguments of `docker run`. A list passed unread could also hold
  `--privileged` or the engine's socket (Q-1).
- **Keep refusing `runArgs`, and move the projects to properties** — no property of
  `devcontainer.json` names an extra host, a host network, a limit of processes, or a hostname.
- **Refuse `--network host`** — two projects need it, and forwards already treat it. Named in a
  phase, the user sees what the Workspace shares.
- **Apply `--network host` without a word** — the user would not see that the Workspace reaches
  the host's loopback.

## Sources / Prior art

These are the documents as known; the links were not opened again for this record.

- The Dev Container JSON reference, `runArgs` and `mounts`:
  <https://containers.dev/implementors/json_reference/>.
- The flags of `docker run`: <https://docs.docker.com/reference/cli/docker/container/run/>.
- The Docker Engine API, the fields of a container's creation, `ExtraHosts`, `NetworkMode`,
  `PidsLimit`, `Hostname`, and `Tmpfs`: <https://docs.docker.com/reference/api/engine/>.
- The tmpfs options of a mount: <https://docs.docker.com/engine/storage/tmpfs/>.

## Consequences

- Positive: the six projects with `runArgs`, and the one with `tmpfs-mode`, start in Brood.
- Positive: every run argument Brood applies is one it read and tests.
- Negative: a definition with a flag outside the list is refused, though VS Code would start it.
- Negative: `host-gateway` needs an engine that knows it; an older Podman fails the creation
  with its own message.
- Negative: a Workspace on the host's network reaches the host's loopback; Brood names it and
  does not prevent it.
- Follow-ups: more flags of the list, where a project needs them.

## Enforcement

The unit tests of `brood-devcontainer` read each flag of clause 2 in both forms, and substitute
variables in it. They refuse another flag, another network, and an unknown tmpfs option by name.
They read `tmpfs-mode` and `tmpfs-size` of a tmpfs mount, and refuse them on a bind mount. The
unit tests of `brood-core` check that the container the fake Backend creates carries each. They
check that `brood up` names the host network. An engine test in CI starts a Workspace with
`--add-host` to `host-gateway`, `--hostname`, and `--tmpfs` with a mode. It reads each in the
container. Each cites this ADR with a `Verifies:` marker.
