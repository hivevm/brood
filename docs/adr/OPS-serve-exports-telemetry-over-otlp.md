# OPS-serve-exports-telemetry-over-otlp: brood serve sends its own and its Workspaces' metrics, logs, and traces to a collector over OTLP/HTTP, and never fails for it

- **Status:** ⚪ superseded by OPS-telemetry-of-serve-and-workspaces
- **Date:** 2026-12-07
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-api/`, `crates/brood-core/`, the command `brood serve`

## Context

A maintainer who runs `brood serve` as a service watches it with the tools of OpenTelemetry. A
collector receives metrics, logs, and traces over OTLP, and forwards them to the maintainer's
backends (G-30). A Workspace's container sends nothing of its own: what it uses and what it prints
are known to the engine.

Brood counts what a Workspace uses
([API-workspace-usage](API-workspace-usage.md)). The engine streams each container's standard
output and error. A process Session keeps its output and takes watchers
([API-sessions-resume-where-stopped](API-sessions-resume-where-stopped.md)). The web UI and every
client reach Brood through the local API
([API-ui-through-local-http-api](API-ui-through-local-http-api.md)), which `brood serve` answers.

The OpenTelemetry SDK for Rust exports over OTLP/HTTP from threads of its own, with a bounded
queue. It reads the `OTEL_*` variables of the OpenTelemetry specification. Built without its
internal logs, it prints nothing when an export fails.

The maintainer chose:

- the collector named by a flag, with the `OTEL_*` variables beside it;
- OTLP/HTTP;
- the engine's counts and the containers' logs;
- the output of process Sessions, and not of terminals.

A collector out of reach causes no error. The collector is not passed into the Workspaces.

## Decision

We will have `brood serve` send its own and its Workspaces' metrics, logs, and traces to a
collector over OTLP/HTTP. What does not arrive is dropped without an error.

1. **The collector.** `brood serve --otlp <url>` names the collector's base URL. Each signal goes
   to its path, such as `<url>/v1/traces`. Without the flag, the variables
   `OTEL_EXPORTER_OTLP_ENDPOINT` and `OTEL_EXPORTER_OTLP_<SIGNAL>_ENDPOINT` name it. Without
   either, `brood serve` sends nothing. `OTEL_SDK_DISABLED=true` turns the export off. The other
   `OTEL_*` variables are read as the SDK reads them, such as `OTEL_SERVICE_NAME`, which defaults
   to `brood`.
2. **The transport.** The export uses OTLP/HTTP with protobuf, over `http` alone. A URL of another
   scheme, or `OTEL_EXPORTER_OTLP_PROTOCOL` other than `http/protobuf`, is refused by name as
   `brood serve` starts.
3. **No error.** The export runs beside the API, in threads of the SDK. A collector out of reach,
   a refusal, or a timeout drops what was not sent. Nothing is printed, and no request of the API
   waits for it. Each queue is bounded. At its end, `brood serve` waits at most 2 seconds for the
   last export, on a thread it does not wait for beyond that.
4. **Metrics.** At each interval of the export, the engine's count of each running Workspace is
   sent:
   - `container.cpu.usage`, in CPUs;
   - `container.memory.usage`, and `brood.container.memory.limit`;
   - `brood.container.pids`;
   - `container.network.io` and `container.disk.io`, by direction.

   Each carries `container.id` and `brood.workspace.name`. `brood serve` and the brood daemon
   send `process.memory.usage` and `process.cpu.time`, with `process.pid` and
   `brood.process`.
5. **Logs.** Three sources send logs:
   - The engine's log stream of each running Workspace, from the start of `brood serve`. A
     stream that ends while the container runs on, or starts again, resumes where it ended.
     Each line is a record with `log.iostream`.
   - The output of each process Session that `brood serve` finds running, looking every 2
     seconds, read as a watcher reads it. A Session that started before `brood serve`, or ended
     before it was found, is not sent. Claude Code with a prompt through the API is sent from
     its start, where the API reads it. Each line is a record with `brood.session.id`, and its
     exit is a record of its own. The output of a terminal Session is never sent.
   - The messages `brood serve` prints itself.
6. **Traces.** Each request of the API is a span, with its method, its route, and its status.
   Each start of a Workspace through the API is a span, with each phase as an event named by its
   key alone. Its source carries no user or password of a URL. No trace context is passed into a
   Workspace.
7. **The Workspaces.** No `OTEL_*` variable is passed into a Workspace. Software in it that sends
   telemetry of its own is set up by its Definition.

**Out of scope:**

- an export from `brood` commands other than `brood serve`, and from the brood daemon itself;
- OTLP over gRPC, and `https`;
- the traces of software in a Workspace;
- the logs and output from before `brood serve` started.

## Latitude

The interval of the metrics, the size of each queue, and the timeout of an export follow the SDK's
defaults and its `OTEL_*` variables.

## Alternatives considered

- **The `OTEL_*` variables alone** — a service manager sets variables, and a maintainer at a
  terminal types a flag. The maintainer chose both.
- **OTLP over gRPC** — a second protocol stack, where every collector takes OTLP/HTTP as well.
- **An exporter on the async runtime** — the SDK marks it experimental. The threaded export with a
  blocking client is its default.
- **OTLP encoded by Brood itself** — the protocol and its retries written again, where the SDK
  carries them.
- **The collector's own receivers of the engine** — they need the engine's socket. They know no
  Workspace, no Session, and nothing of Brood.
- **The collector passed into each Workspace** — the containers send nothing of their own. The
  maintainer declined it.
- **The output of terminals** — a terminal echoes what is typed, passwords included. The
  maintainer declined it.

## Sources / Prior art

These are the documents as known. The crates' sources were read in version 0.33.1; the links were
not opened again for this record.

- OpenTelemetry, *OTLP Exporter Configuration* —
  <https://opentelemetry.io/docs/specs/otel/protocol/exporter/>.
- OpenTelemetry, *Semantic conventions for container metrics* and *for process metrics* —
  <https://opentelemetry.io/docs/specs/semconv/system/>.
- The crates `opentelemetry`, `opentelemetry_sdk`, and `opentelemetry-otlp` 0.33.1 —
  <https://github.com/open-telemetry/opentelemetry-rust>.

## Consequences

- Positive: a maintainer sees Brood and its Workspaces in the backends that watch the rest of the
  maintainer's systems.
- Positive: a collector down or missing costs nothing but the data of that time.
- Negative / trade-offs: the output of a process Session reaches the collector, with any secret it
  prints.
- Negative / trade-offs: `brood serve` holds a tunnel to each running Workspace while it exports.
  It places and starts the Brood Server where none runs, and opens a failed tunnel again after a
  wait that doubles up to a minute. Each process Session it reads lists one watcher more. It
  reads each container's log stream as well.
- Negative / trade-offs: a process Session shorter than about 2 seconds is not sent, unless the
  API ran it. Sending each would need the Brood Server to announce new Sessions, a call of its
  own in the protocol.
- Negative / trade-offs: about 20 crates join the build, among them `reqwest` without TLS.
- Negative / trade-offs: a `brood serve` that restarts misses what was printed while it was down.
- Follow-ups: `https` and gRPC, where a collector asks for them; an announcement of new Sessions
  by the Brood Server, where short ones are to be sent.

## Enforcement

Unit tests of `brood-api` read the collector from the flag and from the variables, and refuse a URL
of another scheme. They take a protocol variable only where the variables name the collector, and
drop the user and password of a source. A test of the API starts `brood serve` with the fake Backend
against a collector of the test's own. That collector receives a span of a request and the metrics
of a running Workspace. It receives a line of its container's log, a line of a process Session
another client started, and none with the token. A test with a collector out of reach finds every
request of the API answered. The tests stand in `crates/brood-api/src/telemetry.rs` and
`crates/brood-api/tests/api.rs`. Each cites this ADR and G-30 with a `Verifies:` marker.
