# API-host-folder-reads-bounded: Brood gives up a host folder that does not answer within 10 seconds, and runs at most 16 reads of folders at once

- **Status:** 🟢 accepted
- **Date:** 2026-12-24
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-core/src/bounded.rs` and each read of a host folder through it in `crates/brood-core/` and `crates/brood-api/`, the folders, disks, and start preview endpoints of the API, and every command that starts or rebuilds a Workspace or clones a Git URL into a host folder

## Context

A folder of the host may stop answering, such as one on a network mount that hangs. Whoever reads
it then blocks until it answers, and a thread that reads it cannot be stopped. Brood reads the
host's folders in several places: the listing of the host's folders, the start preview, the
disks read, and the start, the rebuild, and the clone into a host folder (G-5, G-6, G-36). Q-6
asks that each of these but the disks read give up a folder that does not answer within 10
seconds, and that `brood serve` run at most 16 reads of folders at once.

[API-host-folders-listed-by-name §5](API-host-folders-listed-by-name.md) decides a bound of 10
seconds for the listing alone, and its `504`. In 0.10.1 the start, the rebuild, and the start
preview took the same bound over in code, which no ADR decided for them. Patch 0.10.2 widened it.
The maintainer decided for that patch, on 2026-12-24:

- a start's reads of its folder share one budget of 10 seconds;
- a fixed cap of 16 bounded reads per process;
- a read counts from the start of its thread until it answers;
- the listing of the host's folders counts toward the cap, and the disks read follows, since it
  reads through the same function.

Since then the listing also answers `504` where the cap refuses a read. The listing's ADR names
`504` only for a folder that does not answer within 10 seconds; this ADR adds the `504` of the cap.
A test holds a folder's read and decides both.

Forces:

- **A thread is left behind.** A read given up keeps its thread until the folder answers. The
  start preview reads on each key typed, so a folder that hangs would leave a thread per key.
- **A start reads its folder more than once.** A folder whose first read a cache answers may hang
  at a later one. A bound per read lets a start with many reads hang for many bounds.
- **The engine is slow at times.** A budget that counted the engine's calls would tell a slow
  engine as a folder that does not answer.
- **Tests run side by side in one process.** A count of the process that a test fills fails the
  other tests.
- **Simplicity.** One constant bound, one budget per start, and one count per process need no
  setting and no new dependency.

## Decision

We will read the host's folders through one bounded read. It gives a folder up after 10 seconds,
and a process runs at most 16 such reads at once.

1. **Bound.** Brood must give up a read of a host folder that has not answered within 10 seconds.
   This holds for the listing of the host's folders and for the start preview. The disks read
   keeps its own bound of 2 seconds
   ([API-engine-capacity-shown §8](API-engine-capacity-shown.md)).
2. **One budget per start.** The reads of its folder by one start, one rebuild, or one clone into
   a host folder share one budget of 10 seconds.
   - The budget begins at the first of these reads.
   - Each read runs bounded by what is left of the budget.
   - The engine's calls between the reads must not count against the budget.
3. **Cap.** Brood must run at most 16 bounded reads at once in one process.
   - A read counts from the moment it starts until it answers, also after it was given up.
   - A read must free its place before its caller gets the answer, also where the read panics.
   - Every bounded read counts. The listing, the start preview, and the disks read count.
   - The reads of a start, a rebuild, and a clone into a host folder count too.
   - Brood must refuse a read beyond the cap at once, before it starts the read.
4. **Answers.**
   - The listing of the host's folders and the start preview must answer `504` for a read given
     up and for a read the cap refuses.
   - A start, a rebuild, and a clone into a host folder must fail with an error.
   - That error must name the folder, and the bound or the cap.
   - The error of a refusal by the cap must say that 16 reads of folders have not answered yet.
   - The disks read must show a disk whose read the cap refuses by its path alone.
     API-engine-capacity-shown §8 shows a disk whose read does not end in time the same way.
5. **No wait at the end.** A read must run apart from the pool of the async runtime. A folder
   that hangs must not keep `brood serve` from stopping.
6. **Tests.** A test may hold the read of a folder it names, under a bound it gives. A held read
   must count in a count of the hold's own, never in the count of the process.

**Out of scope:**

- the reads of a start's checks, which resolve the folder outside the budget, and the read of a
  build context;
- a setting for the bound or the cap;
- the other failures of the listing, which API-host-folders-listed-by-name decides;
- the threads that follow the links of a listed folder
  ([API-host-folders-listed-by-name §2](API-host-folders-listed-by-name.md)).

## Latitude

None.

## Alternatives considered

- **A bound per read, without a budget** — what 0.10.1 did. A start whose later reads hang waits
  one bound per read.
- **A budget that counts the engine's calls** — it tells a slow engine as a folder that does not
  answer.
- **A cap that counts only the reads given up** — the first version in patch 0.10.2. Every read
  that starts while fewer than 16 are given up passes, so the reads typed within one bound overrun
  the cap. The review found it, and counting from the thread's start fixed it.
- **The listing and the disks read outside the cap** — each request of a listing of a folder that
  hangs would leave a thread with no cap. The maintainer counted the listing.
- **No cap** — a folder that hangs leaves a thread per key typed into the start form.
- **A status of its own for the cap, such as `503`** — it would tell a client two cases where the
  user meets one: a folder that does not answer. The cap fills only while folders do not answer.
- **A bound and a cap in the settings** — no present need asks for them.
- **The async runtime's blocking pool, such as `spawn_blocking`** — the runtime waits at its end
  for the threads of its pool, so a folder that hangs keeps `brood serve` from stopping.
- **A successor of API-host-folders-listed-by-name that restates it with the cap's `504`** — it
  would carry two decisions, the listing and the reads. This record adds the cap's `504` to that
  ADR's own, which it does not contradict.

## Sources / Prior art

- [API-host-folders-listed-by-name](API-host-folders-listed-by-name.md): the bound of 10 seconds
  and the `504` of the listing.
- [API-engine-capacity-shown §8](API-engine-capacity-shown.md): the disks read's own bound and
  its entry without numbers.
- The code of `crates/brood-core/src/bounded.rs` since patch 0.10.2: `PATIENCE`, `Budget`,
  `MOST_PENDING`, `Pending`, and the hold of a test.
- The reviews of patch 0.10.2, tickets 03 to 06: the overrun of the first cap, the place freed
  after the answer, and the listing outside the cap.
- RFC 9110, section 15.6.5, `504 Gateway Timeout`, and section 15.6.4, `503 Service
  Unavailable`. Recalled, not read again for this record.
- Tokio's documentation of `spawn_blocking` and of the shutdown of a runtime, which waits for
  its blocking threads. Recalled from the comment of `bounded::within`, not read again for this
  record.

## Consequences

- Positive: no bounded read of a host folder holds a start, a listing, or the start preview for
  more than 10 seconds (G-5, G-6, G-36).
- Positive: a folder that hangs leaves at most 16 bounded reads behind in a process, however often
  the start form asks. The threads that follow a listed folder's links are bounded in time by
  API-host-folders-listed-by-name §2, not by the cap.
- Positive: a test decides the bound, the budget, and the cap, by a folder it holds.
- Negative / trade-offs: while 16 reads of folders that do not answer are pending, every read of
  a folder fails at once, also of folders that answer, until one of them answers.
- Negative / trade-offs: a healthy read holds a place while it runs. Many reads side by side, such
  as tests in one process, may meet the cap.
- Negative / trade-offs: the bound is fixed. A slow mount that answers after 11 seconds fails
  every start of it.
- Negative / trade-offs: the checks of a start still read its folder outside the budget.
- Follow-ups: the reads of a start's checks within the budget.

## Enforcement

Tests cite this ADR with a `Verifies:` marker:

- The tests of `bounded` in `crates/brood-core/src/bounded.rs`:
  - a read that hangs is given up, and fails with the folder and the bound;
  - the reads of a budget share it, and a pause between them spends none of it;
  - a read beyond the cap is refused at once, and is not called;
  - reads that run count before they are given up;
  - a read that answers late frees its place, and so does one that panics;
  - a hold lets the reads it was told answer and holds the later ones;
  - a held folder is given up under its bound, and no other folder is.
- The tests in `crates/brood-core/src/workspace.rs` and `crates/brood-core/src/rebuild.rs`. A
  start, a clone into a host folder, and a rebuild give their folder up at any read after the
  first. A recorded clone that does not answer is not told to be started as a local folder. A
  folder named by its text keeps the name of its link and has no folder. The tests of
  `crates/brood-core/src/mount_rules.rs` cite this ADR too.
- The tests of `crates/brood-api/tests/api.rs` of a held folder. A start and a clone into it fail
  within the bound, and its start preview gets `504`. A preview names a relative folder by its
  text without a read.
- The tests of `crates/brood-api/src/host_folders.rs`. A held folder is listed with `504` under
  the bound of its hold, and a listing is refused at once while the bounded reads are all pending.

**Not mechanically decidable:** clause 5, the disks read's entry of clause 4, clause 6, and that
every read of a host folder goes through `bounded`. No test sees a read that bypasses it. The
review of a change that reads a host folder checks them.
