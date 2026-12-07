# API-container-env-in-remote-env: Brood resolves `${containerEnv:...}` in `remoteEnv` from the container's own environment when its server starts

- **Status:** 🟢 accepted
- **Date:** 2026-12-07
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-devcontainer/`, `crates/brood-core/`, every command that starts a process in a Workspace

## Context

[API-devcontainer-json-subset-with-features §4](API-devcontainer-json-subset-with-features.md)
substitutes four variables and refuses every other one by name. A Definition of the maintainer
extends the `PATH` of the image with a variable outside these four:

```jsonc
"remoteEnv": { "PATH": "${containerEnv:PATH}:/home/vscode/.bun/bin" }
```

The specification allows `${containerEnv:<name>}` only in `remoteEnv`, with an optional default
after a second colon. Its value is the variable inside the container once it runs. The host
cannot know it while it reads the Definition, since the image and its Features set it.

The reference implementation reads the variable from the engine's inspect of the container, its
`Config.Env`. That is the image's environment, `containerEnv`, and the Features' `containerEnv`,
not what a login shell adds. It resolves the variable each time it sets up a process, after the
container exists. A variable not set takes the default, else the empty string. A name left out is
an error. A value that `${localEnv:...}` gave is read for the variable as well, since both
passes run over the whole value. It writes `remoteEnv` into the label `devcontainer.metadata` as
the Definition gives it.

Brood starts each process of a Workspace through its Brood Server. The server starts with the
remote environment, read from that label
([API-server-relay-and-stop-byte §1](API-server-relay-and-stop-byte.md)). Brood reads the label's
`remoteEnv` only from a container Brood created. Another tool may leave variables in it that
Brood does not resolve, such as `${devcontainerId}`.

The processes the Brood Server starts see the variable's value in the container's environment,
or its default (G-24).

## Decision

We will resolve `${containerEnv:<name>}` in `remoteEnv` from the container's own environment each
time Brood starts its Brood Server.

1. **Where.** `${containerEnv:<name>}` and `${containerEnv:<name>:<default>}` may stand in a value
   of `remoteEnv`. This use is in the subset of
   [API-devcontainer-json-subset-with-features §3](API-devcontainer-json-subset-with-features.md),
   and narrows the refusal of its clause 4. Brood must refuse the variable in any other property,
   by name. Brood must refuse a `${containerEnv}` without a name by name too. The default runs to
   the closing brace, colons included, as with `${localEnv:...}`.
2. **Record.** Resolving the Definition leaves each such variable as written. The other variables
   of the value are substituted then. The label `devcontainer.metadata` carries the value so.
3. **Value.** Before Brood starts a Brood Server, it replaces each such variable from the
   container's environment as the engine's inspect names it.
   - Of a name given twice there, the last counts.
   - A variable set there, even empty, gives its value.
   - Otherwise the default stands, else the empty string.

   The processes the server starts inherit the result.
4. **No environment.** Where the inspect names no environment at all, Brood must refuse to start
   the server, naming the variable of `remoteEnv`. Read as unset, `PATH` would lose the image's.
5. **Host values.** Brood resolves a `${containerEnv:...}` that a `${localEnv:...}` gave too, as
   the reference implementation resolves it. The host's environment is the user's own.

**Out of scope:**

- the environment of a login shell, the reference implementation's `userEnvProbe`;
- `${containerEnv:...}` in a lifecycle command or any property but `remoteEnv`;
- the label of a container Brood did not create, whose `remoteEnv` stays unread.

## Latitude

None.

## Alternatives considered

- **Resolve once at `brood up`, from the built image's environment and `containerEnv`** — the
  label would hold the result, but an engine may add to the environment as it creates the
  container, and the label would differ from the reference implementation's.
- **Refuse a variable the container does not set** — stricter, but a Definition VS Code starts
  would fail in Brood, and a shell gives the empty string too.
- **Read the environment of a login shell** — closer to what a terminal shows, but it costs a
  shell in the container for each start, and the reference implementation resolves this variable
  from the inspect as well.
- **Keep refusing the variable** — the project would have to set its `PATH` in its image.

## Sources / Prior art

- The Dev Container specification, its table of variables:
  <https://containers.dev/implementors/json_reference/#variables-in-devcontainerjson>, read
  in `docs/specs/devcontainerjson-reference.md` of `devcontainers/spec` on 2026-12-07.
- The reference implementation, `devcontainers/cli`, read on 2026-12-07:
  `containerSubstitute` and `lookupValue` in `src/spec-common/variableSubstitution.ts`, and
  `createContainerProperties` in `src/spec-node/utils.ts`, which takes `Config.Env`.

## Consequences

- Positive: a Definition that extends the image's `PATH` starts in Brood as in VS Code.
- Positive: the label holds `remoteEnv` as the reference implementation writes it.
- Negative: a variable a login shell sets, as `/etc/profile` does, is not seen; VS Code's
  terminal would show it in `remoteEnv` through its probe.
- Follow-ups: the variable in lifecycle commands, where a project needs it.

## Enforcement

The unit tests of `brood-devcontainer` in `src/vars.rs` keep the variable in `remoteEnv`, and
refuse it elsewhere and without a name. They resolve it with its default and without, a host's
value included. Tests of `brood-core` in `src/docker.rs` and `src/place.rs` read the inspect's
environment and start a server with the resolved one. They refuse to start one where the engine
names none. The engine test of two Workspaces in `crates/brood-cli/tests/workspaces.rs` reads a
resolved variable in a shell. Each cites this ADR with a `Verifies:` marker.
