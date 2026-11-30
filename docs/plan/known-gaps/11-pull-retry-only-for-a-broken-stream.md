# Ticket: A pull is tried again only on a broken stream, and a test holds the Backend to it

## What to build

The Docker Backend tries a pull again on a transport error (#23). The errors it counts as transient
also cover a socket where no engine answers, so such a pull fails three seconds later than needed.
No test decides that `DockerBackend::pull` uses the retry at all: removing it keeps every test
green.

Found in the review of the ticket work of the design revision (#23).

## Acceptance criteria

- [ ] Given a socket where no engine answers, when a pull runs, then it fails at once, naming the
  engine.
- [ ] Given the Backend's pull, when a test replaces its engine call with one that breaks the stream
  once, then the pull succeeds on its second try.

## Read first

- Touches: `crates/brood-core/src/docker.rs`
- OPS-engine-tests-in-ci-alone §3.

## Blocked by

- None (can start immediately)

## Mode

unattended:

- the unit tests of `docker.rs` decide it;
- its scope is one function, and a wrong result costs one revert;
- it touches nothing OPS-agents-work-tickets-in-parallel §6 keeps with the maintainer;
- it fits under the cap of OPS-agents-work-tickets-in-parallel §5: the dispatching session claims it
  only while fewer than two tickets worked by an agent are open;
- the stop: where the pull cannot be tested without an engine, the session leaves its state here and
  hands off.
