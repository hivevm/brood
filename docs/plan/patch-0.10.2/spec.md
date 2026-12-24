# Spec: Patch 0.10.2, what 0.10.1 and the model menu left open

## Problem

After 0.10.1 and the fix of the chat's model menu, the maintainer found these:

- A Workspace started with Remote Control tries to go on with the chat's earlier conversation.
  Where that conversation has no transcript, Claude Code ends at once, and the chat cannot start it
  again, neither by Remote Control nor by a prompt.
- A folder that does not answer, such as one on a network mount that hangs, still hangs a start
  where only its later reads hang. Each read Brood gives up leaves a thread behind, without a cap,
  and the start preview reads per keystroke.
- No test decides that a start, a clone into a host folder, and the start preview give up such a
  folder after 10 seconds.
- A new clone folder written with `..` after a link, such as `~/x/../new` where `~/x` links to
  `/data/x`, lands where the path is written, not where the link leads, as it did in 0.10.0.
- In a window of 64rem or less, the sidebar is 210 pixels wide, narrower than Claude's.
- The model menu's reset of the effort and its kept list of models have parts no test sees, and a
  refused change of the model leaves the effort it dropped.
- The start preview asks five times whether its source is a Git URL.

## Solution

- A chat whose conversation has no transcript forgets it and begins a new one, and says so above
  the prompt. A start with Remote Control resumes a conversation that is still there.
- A start gives up a folder that stops answering at any of its reads of it, within one budget of 10
  seconds, not only at the first read. Brood keeps at most 16 given-up reads at once; one more
  fails at once and says why, without a thread of its own.
- Tests decide the 10 second bound at the start, the clone into a host folder, and the start
  preview, and the preview's `504`.
- A new clone folder with `..` after a link lands where the link leads, as in 0.10.0, and the
  start preview names that folder.
- The sidebar is 288 pixels wide in every window.
- Tests see the reset of the effort reach the open Claude Code, and a reload and a new
  conversation take the kept list of models. A refused change of the model gives the effort back
  too.
- The start preview has one arm per kind of source.

## Existing behaviour

- The chat keeps its conversation per Workspace in the browser, and resumes it by its id
  (API-chat-on-one-open-claude). Where the transcript is missing, the page counts the conversation
  as ended and resumes it anyway. The page tests of the chat pin the rest, with the chat's
  stand-in for Claude Code.
- The bound of 10 seconds covers the listing of the host's folders
  (API-host-folders-listed-by-name §5). Since 0.10.1 a start bounds its first read of its folder,
  a clone into a host folder bounds the making of its folder, and the start preview bounds its
  read. Only the tests of the bounded read itself pin it.
- The folder a clone into a host folder lies in resolves the part of `into` that exists physically,
  and names the part that does not exist yet as written, without its `..`. The tests of that folder
  and of the start preview pin it; the change keeps every case they hold.
- The sidebar is 288 pixels above 64rem and 210 pixels at or below; a page test pins the wide
  width.
- The page test of the model menu pins the menu and the reset of the effort.

## Goals served

- G-3, G-4: a start of a local folder and of a Git URL, which no hung folder holds for good.
- G-10: the UI, its sidebar.
- G-35: the chat, which starts its Claude Code again where a conversation is gone.

## User stories

1. As a user, I want a chat whose earlier conversation is gone to begin a new one, so that Remote
   Control and the next prompt start Claude Code instead of failing for good.
2. As a user, I want to be told when the chat began a new conversation, so that I do not expect the
   earlier one to go on.
3. As a user with a network mount that hangs, I want a start to fail after 10 seconds wherever its
   folder stops answering, so that it never hangs.
4. As a user who types a path into the start form, I want Brood to stop starting threads for a
   folder that hangs, so that `brood serve` stays responsive.
5. As a user, I want `--into ~/x/../new` to land where the system follows `~/x`, as in 0.10.0, so
   that a clone made then is found again.
6. As a user in a narrow window, I want the sidebar as wide as Claude's, so that it is not too
   compact.
7. As the maintainer, I want tests to decide the 10 second bound where it is used, so that removing
   it fails the suite.

## Implementation decisions

- The page decides a missing conversation before it starts Claude Code, where the list of
  conversations answered and names no transcript for the id. It also takes Claude Code's answer
  that it found no such conversation, for a list that could not be read. It forgets the id, keeps
  the chat's model, effort, and mode, and shows one line above the prompt.
- The bounded read gets a seam that is public but hidden from the documentation: a test names a
  folder whose read it holds, and the bound that holds for it. Every other folder is read as
  before, under the bound of 10 seconds, so that tests running side by side do not meet it.
- A start's reads of its folder share one budget of 10 seconds that begins at its first read. Each
  read runs bounded with what is left of it. The engine's calls between the reads do not count
  against it, so that a slow engine is never told as a folder that does not answer.
- The count of given-up reads is a value of its own, with a cap of 16. The process has one such
  count for all its reads; a test makes one of its own, so that filling it touches no other test.
  A read beyond the cap fails at once, with an error that names the folder and says that 16 reads
  of folders that do not answer are pending. A read that answers late frees its place. The start
  preview answers it with `504`.
- The folder a clone into a host folder lies in resolves `into` from its first component on: each
  component that exists is resolved physically, a `..` after it included. The rest, which does not
  exist yet, is kept as written, a `..` in it taken away with the name before it. The comparison of
  paths against the home keeps its own rule (SEC-home-reached-by-named-folders §2).
- The sidebar takes one width; the narrow layout no longer sets its own.
- The start preview reads a Git URL and a local folder in two arms of its own, with its answer
  unchanged.
- A refused change of the model gives back the effort the choice dropped, in the page and in the
  open Claude Code.

## Testing decisions

- The chat: the page tests, with the chat's stand-in for Claude Code. The tickets teach the
  stand-in what it does not do yet: refuse a resume of an id it has no transcript for, as Claude
  Code does; record the control requests it gets; and refuse a change of the model.
- The bound: the API's tests and brood-core's own, through the seam above; the cap in brood-core's
  tests of the bounded read, each with a count of its own.
- The folder of a clone: its test in brood-core and the start preview's tests in the API's tests,
  with links made under the test's scratch folder.
- The sidebar: its page test, at a window of 64rem or less as well.

## Out of scope

- An ADR for the 10 second bound of a start: the maintainer's call, left in the backlog.
- A test of the `504` of the listing of the host's folders, and a change of the *Enforcement* of
  API-host-folders-listed-by-name.
- A host's `curl` under a relative `HOME`, left for the next normalization.
- The hand check of Claude Code's login renewals.
- The cause of the test of a line written across a short pause.
- A sidebar that collapses, and a width the user sets.

## ADR impact

Bind this work: API-chat-on-one-open-claude, API-conversations-listed-by-transcript,
API-host-folders-listed-by-name, ARC-workspace-paths-and-clone-targets,
SEC-home-reached-by-named-folders, and the `NUC-` ones of the record. None needs a new ADR: each
fix keeps or restores a decision in force, and the bound of a start stays as 0.10.1 left it.
ARC-workspace-paths-and-clone-targets §5 names the folder a clone lies in and says nothing of
links; the `..` fix restores the behaviour of 0.10.0 and needs no ADR.
