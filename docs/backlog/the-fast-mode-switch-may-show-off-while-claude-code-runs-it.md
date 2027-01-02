# The fast-mode switch may show off while Claude Code runs fast mode

**Observed:** on 2027-01-02, round 2 of the review of the fast-mode switch (#192) left three
lesser findings open, on the human's decision. In each, the chat's model menu shows fast mode off
while the open Claude Code may still run it, at the higher rate:

- After a start or an attach, Claude Code may report fast mode off for a temporary reason
  (`pending`, `network_error`, `unknown`). The chat keeps fast mode chosen, and Claude Code keeps
  `fastMode: true`, but the switch and the mark on the model button show off. Once its check
  ends, a turn may run in fast mode while the menu says off.
- A state Claude Code reports in `system/init` or in a `result` is kept by the page, but reaches
  the menu only when the menu is drawn again, and no line in the chat follows it.
- Where Claude Code refuses `apply_flag_settings` with `fastMode: false`, the chat's choice is off,
  while the open Claude Code keeps fast mode on.

No real Claude Code was seen doing any of these; no session sends a prompt in fast mode, on the
human's decision.

**Where:** `crates/brood-api/web/app.js`, in `keptFast`, `fastRuns`, and the fast-mode branch of
the catch of `applyOption`, and `crates/brood-api/web/claude.js`, where a `result` or `system/init`
keeps the reported state. The cooldown case shows the switch on with a note, which the first
finding could copy. The page tests of the switch in `crates/brood-api/tests/page/mod.rs` and their
stand-in Claude Code reach each case by its files `fast-refused` and `refuses-fast`.

Drafted: 2027-01-02
