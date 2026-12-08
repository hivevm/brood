# Conventions — Brood

> How this project writes code and tests **where no check decides it**: the judgement calls. What
> a module may know, what a test asserts and never does, the shape of an error, how a thing is
> named when the glossary has no word for it. Whoever settles a convention updates this file
> inline, an agent included, in the same change as the review or code that settled it. The
> reviewer always has it ([NUC-documents-are-fixed §6](adr/NUC-documents-are-fixed.md)).

An entry says in a sentence or two what is done and why; the why tells a convention from a habit.
A convention a check can decide is the check, not an entry. One that constrains future choices is
an ADR. What the golden path already shows needs none. Few entries that hold beat many that are
skimmed. The design revision drops what prevented nothing
([`AGENTS.md` §5](../AGENTS.md#5-quality-bar--definition-of-done)).

- **A rule changes everywhere it is stated** — a change to a rule, a step, a name, or a behaviour
  searches the tree for its old wording and for every citation of its anchor, and corrects them in
  the same change: comments, `ARCHITECTURE.md`, `HANDBOOK.md`, and this file included. A link
  check sees the anchor, never a sentence that restates it. Comments and the overview that still
  told the old reason, or the old folder of a shell, cost a review round three times.
- **A self-test asserts what it builds** — it takes its fixtures from the tree it copies or writes
  them itself, never from the template's own ADRs, scripts, or numbers, so it holds in a derived
  project and after a normalization.
- **A check's cases are a table** — a new or changed check writes its cases into a table under
  `scripts/fixtures/` before its code, and its self-test reads the table, so a port of the
  checks is held to the same cases. A case expects a key, a rule identifier and a reason word that
  the message ends in, such as `[docs/adr-index:twice]`, and the data of the finding, never its
  wording, so that rewording a message breaks no port.
- **The Brood Server builds only the drivers its mode needs** — its `main` builds a
  current-thread runtime with the timer, which `WatchPorts` and the UDP peers need and which holds
  no thread or socket. `serve` enables the I/O driver for its socket and its SIGTERM, which brings
  the signal driver's socket pair, a pair that listens on nothing; the other modes enable no
  more. Blocking work, such as a terminal, runs on plain threads. Cargo unifies tokio's features
  across one build, so a driver enabled where no mode needs it opens sockets Q-5 would count.
  `#[tokio::test]` builds a runtime with every driver the features allow, so a test of the
  service never shows a driver the binary's runtime lacks; only a test of the binary does.
- **A loop of `select!` polls only what it may poll again** — a receiver that a loop polls is an
  mpsc behind a refutable pattern, such as `Some(()) = rx.recv()`, never a oneshot: a oneshot
  panics when it is polled after it completed. A dropped sender then disables the branch for the
  round instead of firing it.
- **A test that types into a Session reads the echo before it detaches** — dropping a call drops
  the input it has not sent yet, so keys typed just before the drop never reach the shell.
- **A change to what a stream sends first searches every reader of it** — the engine tests
  included, such as `crates/brood-api/tests/engine.rs`, which the Dev Container does not run.
- **A test of a binary keeps its features** — a test that starts the Brood Server binary uses
  std::process and `tokio::fs`, never `tokio::process`, and starts it as a session leader, as
  runc starts every exec.
- **An integration test reads a terminal as a terminal** — a test that drives `brood shell`
  compares a line without its end, since the pseudo-terminal ends each line with CR LF.
- **A slip only an engine shows costs a round of CI** — the Dev Container has no engine and skips
  the engine tests, so the entries above that name them are read before a push, not after.
- **A name unique per run comes from `mktemp`, never from `$$`** — a script run in a container is
  often its first process, whose id is 1 in every container, so two runs collide.
- **A start option or refusal has a test per source** — a local folder, a clone in the volume,
  and a clone in a host folder take different paths through a start, and an option tested on one
  was dropped on another.
- **A gRPC error is matched by its code, never its message** — tonic's `Unimplemented` of an older
  server carries no message, so a hint keyed to its text never showed.
