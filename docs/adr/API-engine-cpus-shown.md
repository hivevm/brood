# API-engine-cpus-shown: The API and the web UI show how many CPUs the engine offers its containers

- **Status:** 🟢 accepted
- **Date:** 2026-12-15
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-api/`, the engine endpoint of the API, and the web UI

## Context

The web UI shows the CPU use of each container as a share that counts 100 for each CPU kept busy
([API-workspace-usage §1](API-workspace-usage.md)). On 2026-12-15 one container showed 2217 %. That
number says little to a reader who does not know how many CPUs there are. The maintainer asked
where the UI can show them, and chose the foot of the sidebar.

No goal of the specification names the CPUs of the engine. G-29 and G-31 name the use alone.

Forces:

- **The engine reports the number.** Its info carries `NCPU`. The Backend reads it already, to check
  `hostRequirements`
  ([API-run-args-and-host-requirements §9](API-run-args-and-host-requirements.md)).
- **The host's number may be another.** An engine on another machine or in a virtual machine has its
  own CPUs, and those bound its containers.
- **A CPU is not a core.** The engine counts logical CPUs, as the kernel does. The maintainer's
  processor has 16 cores and 24 logical CPUs, and `NCPU` is 24. The share of CPU counts the same
  ones, so it reaches 2400 % there.
- **The number stands still.** It changes when the engine starts again with other CPUs.

## Decision

We will show the number of CPUs the engine offers its containers, as the engine reports it.

1. **API.** `GET /api/v1/engine` answers an object with `cpus`, the number of logical CPUs the
   engine reports. It is `null` where the engine reports none. An engine that fails is answered with
   `502`.
2. **The web UI.** The foot of the sidebar shows the number above the disk space, as "24 CPUs". It
   must not call them cores. A note on it says that 100 % of CPU use is one of them.
3. **Reading.** The UI asks when the page opens. It asks again 5 seconds after an answer that
   failed, until one succeeds, and then no more. Without a number, the UI shows none.

**Out of scope:**

- the number in the list or the details of a container, and a scale of their bars by it;
- the use of all CPUs together;
- the memory of the engine, the model of its processor, and its count of cores;
- a command of the CLI.

## Latitude

None.

## Alternatives considered

- **The CPUs that `brood serve` sees** — they need no question to the engine. They are the wrong
  ones for an engine on another machine or in a virtual machine.
- **The number of cores** — it is what many people call the size of a processor. The engine does not
  report it, and a container at 2217 % would seem to use more than the 16 there are.
- **The number in each answer of the usage endpoints** — no endpoint of its own. A number that
  stands still would be sent for each container every 5 seconds.
- **The number in the answer of the disks** — the UI asks for it already. The answer is a list of
  file systems, which has no place for the CPUs.
- **The number beside each container, as "22.2 of 24 CPUs"** — it explains the share where it
  stands. The maintainer chose the foot of the sidebar alone.

## Sources / Prior art

- bollard-stubs 1.53.1: `SystemInfo` carries `NCPU`, "the number of logical CPUs usable by the
  daemon", read when the engine starts.
- Measured on 2026-12-15 on the maintainer's host with Docker 29.1.3: `NCPU` is 24, `lscpu` names 24
  CPUs and 16 cores, and the engine's info answered in 5 to 10 milliseconds.
- Docker's `docker info`, which prints the same number as `CPUs`.

## Consequences

- Positive: a maintainer can read a share of CPU above 100 % against what there is.
- Positive: it costs one short question to the engine for each time the page opens.
- Negative / trade-offs: a reader compares two places of the page, since the number does not stand
  beside the share.
- Negative / trade-offs: an open page keeps the old number when the engine starts again with other
  CPUs. Loading the page again corrects it.
- Follow-ups: a goal of the specification for what the engine offers; bars that fill at all CPUs,
  where a maintainer needs them.

## Enforcement

Tests cite this ADR with a `Verifies:` marker:

- A test of the API (`crates/brood-api/tests/api.rs`) answers the number of a fake Backend. It
  answers `null` where the engine reports none, and `502` for an engine that fails.

**Not mechanically decidable:** clauses 2 and 3. The repository runs no test in a browser. The
review of each change to the web UI checks what it shows and when it asks.
