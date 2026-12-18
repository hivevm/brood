# API-security-opt-read-not-applied: Brood reads the run argument `--security-opt`, applies none of its values, and names each

- **Status:** 🟡 proposed
- **Date:** 2026-12-18
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-devcontainer/`, `crates/brood-core/`, every command that creates or starts a Workspace

## Context

Brood reads eight flags in `runArgs` and refuses every other one by name
([API-run-args-and-host-requirements §3](API-run-args-and-host-requirements.md)). That ADR leaves
further flags to a later decision. On 2026-12-18 `brood up` refused a project for this argument:

```text
"runArgs": ["--security-opt", "label=disable"]
```

Forces:

- **The purpose is met without it.** Where the engine reports SELinux, Brood already creates a
  container that mounts a host path with `label=disable`
  ([SEC-selinux-off-for-host-paths §1](SEC-selinux-off-for-host-paths.md)).
- **A Definition must not lower its own separation.** The threats trust a Git URL's Definition with
  nothing beyond its own Workspace. `seccomp=unconfined` and `label=disable` take a wall away.
- **The same wish of a Feature is settled.** Brood accepts `securityOpt` of a Feature, does not
  apply it, and names it
  ([API-subset-grown-by-accepted-adrs §11](API-subset-grown-by-accepted-adrs.md)).
- **Nothing may be lost unseen** (G-11).

On 2026-12-18 the maintainer chose to accept this one flag, and to keep refusing the others.

## Decision

We will accept `--security-opt` in `runArgs`, leave the container's security options as they are,
and name each value in the start.

1. **Flag.** Brood must read `--security-opt <value>` in both forms of
   [API-run-args-and-host-requirements §1](API-run-args-and-host-requirements.md), any number of
   times. Brood must refuse the flag without a value.
2. **Not applied.** Brood must not pass the value to the engine, whatever it is.
   [SEC-selinux-off-for-host-paths](SEC-selinux-off-for-host-paths.md) alone decides where a
   container gets `label=disable`.
3. **Report.** `brood up` and the API's start must name each value in the phase `not-applied`. A
   start must do so whether or not the engine reports SELinux.
4. **Refusal.** Every other run argument stays refused, as
   [API-run-args-and-host-requirements §3](API-run-args-and-host-requirements.md) says.

**Out of scope:**

- applying any security option a Definition asks for;
- other run arguments, such as `--cap-add`, `--privileged`, and `--userns`, which stay refused.

## Latitude

None.

## Alternatives considered

- **Refuse, as today** — the user edits a file that VS Code reads too, and the Workspace then starts
  as it would have with the argument.
- **Accept `label=disable` alone** — the narrowest form, and the one the project needs. A debugger's
  `seccomp=unconfined` would be refused here and accepted from a Feature.
- **Apply the value** — a Git URL's Definition would turn off seccomp or SELinux for itself.
- **Accept every unknown run argument** — a container that needs `--device` would start and fail
  later. A flag without a value could not be told from one with a value.
- **Accept without a word** — a user who asks for `no-new-privileges` would not learn that the
  container lacks it.

## Sources / Prior art

- The values of `--security-opt`, as known and not opened again for this record:
  <https://docs.docker.com/reference/cli/docker/container/run/#security-opt>.
- The precedents in this record:
  [API-relabel-options-read-not-applied](API-relabel-options-read-not-applied.md) and
  [API-subset-grown-by-accepted-adrs §11](API-subset-grown-by-accepted-adrs.md).

## Consequences

- Positive: a Definition written for VS Code under Podman or SELinux starts unchanged.
- Positive: no Definition changes the confinement of its container.
- Negative / trade-offs: a value that confines more, such as `no-new-privileges` or a seccomp
  profile, is not applied either. The container is then less confined than its Definition asks. The
  phase `not-applied` names it.
- Negative / trade-offs: a program that needs `seccomp=unconfined` fails in the Workspace.
- Follow-ups: applying the values that only confine more, where a project needs them.

## Enforcement

Each test cites this ADR with a `Verifies:` marker. Unit tests of `brood-devcontainer` in
`tests/definition.rs` read the flag in both forms and repeated. They refuse it without a value, and
still refuse another flag by name. A test of `brood-core` in `src/workspace.rs` finds each value in
the phase `not-applied`, and none in what reaches the engine.
