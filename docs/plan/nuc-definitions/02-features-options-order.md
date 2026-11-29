# Ticket: Features take options, follow their order, and bring their environment

## What to build

`brood up` installs several Features in the order `dependsOn`, `installsAfter`, and
`overrideFeatureInstallOrder` give, each with its options as variables. A Feature's
`containerEnv`, `mounts`, and `remoteUser` reach the Workspace. A Feature property Brood does not
interpret refuses the definition by name.

## Acceptance criteria

- [ ] Given a definition with two Features where one installs after the other, when the user runs
  `brood up`, then they install in that order.
- [ ] Given a Feature with an option, when the user runs `brood up`, then its `install.sh` sees the
  option as its variable.
- [ ] Given a Feature that sets `containerEnv`, when the Workspace runs, then its processes see
  the variable.
- [ ] Given a Feature with a property Brood does not interpret, such as `privileged`, when the
  user runs `brood up`, then Brood refuses it by name.

Tested by: unit tests of the order and the options without an engine; an integration test on the
runner's Docker with the Rust Feature, which depends on others, and an option.

## Read first

- Touches: `crates/brood-devcontainer/`, `crates/brood-core/`
- The spec `docs/plan/nuc-definitions/spec.md` and the ADR of ticket 01.
- The Dev Container Features reference, `devcontainer-feature.json` —
  <https://containers.dev/implementors/features/>.

## Blocked by

- docs/plan/nuc-definitions/01-feature-tracer.md

## Mode

with the human: the Features of a definition run as root in an image a user trusts.
