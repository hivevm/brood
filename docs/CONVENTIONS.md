# Conventions — Brood

> How this project writes code and tests **where no check decides it**: the judgement calls. What
> a module may know, what a test asserts and never does, the shape of an error, how a thing is
> named when the glossary has no word for it. What an entry holds, who adds it when, and where a
> convention belongs instead is [NUC-documents-are-fixed §6](adr/NUC-documents-are-fixed.md).

The why of an entry tells a convention from a habit. What the golden path already shows needs
none. Few entries that hold beat many that are skimmed; which go is
[`AGENTS.md` §5](../AGENTS.md#5-quality-bar--definition-of-done).

- **A rule changes everywhere it is stated** — a change to a rule, a step, a name, or a behaviour
  searches the tree for its old wording and for every citation of its anchor, and corrects them in
  the same change: comments, `ARCHITECTURE.md`, `HANDBOOK.md`, and this file included. A link
  check sees the anchor, never a sentence that restates it. Comments and the overview that still
  told the old reason, or the old folder of a shell, cost a review round three times.
- **A self-test asserts what it builds** — it takes its fixtures from the tree it copies or writes
  them itself, never from the template's own ADRs, scripts, or numbers, so it holds in a derived
  project and after a normalization.
- **A check's cases are a table** — a new or changed case goes into the table before the code
  that meets it. A case expects a key, a rule identifier and a reason word that the message ends
  in, such as `[docs/adr-index:twice]`, and the data of the finding, never its wording, so that
  rewording a message breaks no port. That a check has a table and its self-test reads it is the
  rule `docs/check-tables` of `scripts/check-docs.sh`.
- **A self-test decides by what it sees, never by the clock** — a case asserts an output, a file,
  or a process, since a case timed in seconds breaks on a loaded runner, as one of the runner's did
  (hivevm/nuc#78). A time bound only fails a run that hangs.
- **A skill points at the runner's sensor line** — a skill reads a sensor from its line in
  `scripts/check-all.sh --verbose`. It names the script only for one of these: to pass another
  option, to run it on instruction, to read its report apart from the runner's, as the plain-rules
  sensor is (hivevm/nuc#104), or to read it in a loop where a run of the runner costs many times
  the sensor's, as the dispatcher reads the frontier once per wave.
- **A loop of `select!` polls only what it may poll again** — a receiver that a loop polls is an
  mpsc behind a refutable pattern, such as `Some(()) = rx.recv()`, never a oneshot: a oneshot
  panics when it is polled after it completed. A dropped sender then disables the branch for the
  round instead of firing it.
- **A change to what a stream sends first searches every reader of it** — the engine tests
  included, such as `crates/brood-api/tests/engine.rs`, which the Dev Container does not run.
- **An integration test reads a terminal as a terminal** — a test that drives `brood shell`
  compares a line without its end, since the pseudo-terminal ends each line with CR LF.
- **Engine tests share one engine** — CI runs them in parallel against one engine. So a step that
  makes, tags, lists, or measures what another start may make or remove at the same moment, such
  as the Features' image of one tag or a container being removed, expects the other start. The
  same race of the Features' image cost CI two red runs and three fixes in one branch, and
  Docker's answer for a container being removed cost one more red run.
- **A name unique per run comes from `mktemp`, never from `$$`** — a script run in a container is
  often its first process, whose id is 1 in every container, so two runs collide.
- **A start option or refusal has a test per source** — a local folder, a clone in the volume,
  and a clone in a host folder take different paths through a start, and an option tested on one
  was dropped on another.
- **A cap holds a place from its take to its release** — a count of what runs at once takes the
  place before the work starts and frees it by a guard that also drops on a panic, before the
  answer goes back. A cap of the given-up reads alone let the reads started within one bound
  overrun it. A place leaked on a panic, and one was freed after the answer, and the cap cost
  two rounds of review.
- **A test of a failure reaches the branch it names** — its setup makes the call fail the way
  the criterion says, and it is seen to fail with only that branch undone. A test of a list that
  could not be read removed a file the list did not need, passed through another branch, and cost
  a round of review.
- **A test waits for the state it reads next, never for a time** — where a poll, a spawned task,
  or the page has to act first, the test waits until it sees that act: a watcher attached, a line
  read, a control enabled, a record gone. A fixed sleep and a bound tighter than the product's
  stand in for "the poll found it" and fail under load. Such waits cost a fix whose cause was
  deduced and not seen (#121), two red runs of CI on `main`, a backlog entry, a ticket and its fix
  (#135 to #137), and a second round of review for a new test's `sleep 3`.
- **A gRPC error is matched by its code, never its message** — tonic's `Unimplemented` of an older
  server carries no message, so a hint keyed to its text never showed.
- **A choice in the web UI has the page's own look** — what is on or off is a switch
  (`role="switch"`), a choice of few short options stands side by side (`data-segments`), and any
  other is a `<select>` that `pick.js` shows as a menu; a box to check is for what is picked out of
  a list or asked for once. A question of Claude Code shows its options as rows with a letter
  (`role="radio"` or `role="checkbox"`), as Claude's own UI does. A control of the browser's own
  looks different in each browser.
