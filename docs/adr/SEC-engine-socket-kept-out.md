# SEC-engine-socket-kept-out: No Workspace gets the container engine's socket, whose mount Brood leaves out and names

- **Status:** 🟢 accepted
- **Date:** 2026-12-19
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/`, `crates/brood-cli/`, `crates/brood-api/`, `crates/brood-devcontainer/`, every command that creates a Workspace

## Context

Brood gives no Workspace a way to the host's container daemon (Q-1), which is root-equivalent on the
host (*Threats & Forbidden Actions*). A mount of the engine's socket reaches every login, and the
host with it: through the engine, a Workspace starts a container that binds a login, and reads it
there.

A Definition written for VS Code may mount the socket. Refused, its user edits a file that other
tools read too, and the Workspace then starts as it would have without the mount. G-11 asks that
such a Workspace start and that Brood name the mount it leaves out.

A `DOCKER_HOST` in the Definition's `containerEnv` names a path in the container. Without the mount,
no socket is there.

## Decision

We will leave a mount of the engine's socket out of each Workspace and name it. We will refuse a
mount of a folder that holds the socket.

1. **The socket.** No Workspace gets the container engine's socket (Q-1), whatever its source. The
   socket is the one `DOCKER_HOST` names, and each of Docker's and Podman's usual places that
   exists, rootful and rootless. Paths compare with symbolic links resolved.
2. **Left out.** Where the source of a mount in the Definition's `mounts` is the socket itself,
   Brood must leave that mount out of the container. `brood up` and the API's start must name it in
   the phase `not-applied`, by its source and its target.
3. **Refused.** Where the source is a folder that holds the socket, `brood up` must refuse the
   Definition before any call to the engine. The same holds for a `workspaceMount` that reaches the
   socket.
4. **Variables.** Brood must keep the Definition's variables as written, a `DOCKER_HOST` in
   `containerEnv` included.

**Out of scope:**

- an engine reached by TCP, which no mount reaches;
- a switch that gives a Workspace the engine's socket, which Q-1 forbids.

## Latitude

None.

## Alternatives considered

- **Refuse a mount of the socket** — an earlier decision. It did not stand: the user edits a file
  that VS Code reads too, and the Workspace then starts as it does without the mount.
- **Leave out a folder that holds the socket too** — the folder may be the whole home or `/run`. The
  Workspace would lose far more than the socket.
- **Give the socket on request** — the user could run the engine tests in a Workspace. Every process
  in it, an agent included, would control the host's containers (Q-1).

## Sources / Prior art

- [NUC-container-hides-host-daemon §2](NUC-container-hides-host-daemon.md), which keeps the socket
  out of a NUC project's own Definition.
- The usual places of the sockets of Docker and Podman, as known and not opened again for this
  record.

## Consequences

- Positive: a Definition that mounts the engine's socket for VS Code starts in Brood, without it.
- Negative / trade-offs: a program in such a Workspace that needs the engine fails. The phase
  `not-applied` says why.
- Negative / trade-offs: a Definition that mounts a folder such as `/run` is refused, though it may
  not want the socket.
- Follow-ups: none.

## Enforcement

Tests in `crates/brood-core/src/socket.rs` and `crates/brood-core/src/workspace.rs` cite this ADR
with a `Verifies:` marker. They find the socket's mount left out and named for a local folder and
for a Git URL, in the volume and with `--into`. A symbolic link to the socket is left out the same
way. They find a folder that holds the socket refused for every source, and a `workspaceMount` that
reaches it. They find the Definition's `DOCKER_HOST` as written.
