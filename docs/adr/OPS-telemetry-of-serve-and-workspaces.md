# OPS-telemetry-of-serve-and-workspaces: brood serve sends its own and its Workspaces' telemetry over OTLP/HTTP and never fails for it, and a new container gets the variables by which its own software sends

- **Status:** ⚪ superseded by OPS-telemetry-to-one-collector
- **Date:** 2026-12-21
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-api/`, `crates/brood-core/`, `crates/brood-cli/`, the command `brood serve`, the settings `telemetry.*` and `claude.*`, every command that creates a Workspace
- **Supersedes:** [OPS-serve-exports-telemetry-over-otlp](OPS-serve-exports-telemetry-over-otlp.md)

## Context

A maintainer who runs `brood serve` as a service watches it with the tools of OpenTelemetry. A
collector receives metrics, logs, and traces over OTLP, and forwards them to the maintainer's
backends (G-30). What a Workspace's container uses and prints is known to the engine.

Brood counts what a Workspace uses
([API-workspace-usage](API-workspace-usage.md)). The engine streams each container's standard
output and error. A process Session keeps its output and takes watchers
([API-sessions-resume-where-stopped](API-sessions-resume-where-stopped.md)). The web UI and every
client reach Brood through the local API
([API-ui-through-local-http-api](API-ui-through-local-http-api.md)), which `brood serve` answers.

The OpenTelemetry SDK for Rust exports over OTLP/HTTP from threads of its own, with a bounded
queue. It reads the `OTEL_*` variables of the OpenTelemetry specification. Built without its
internal logs, it prints nothing when an export fails.

On 2026-12-07 the maintainer chose:

- the collector named by a flag, with the `OTEL_*` variables beside it;
- OTLP/HTTP;
- the engine's counts and the containers' logs;
- the output of process Sessions, and not of terminals.

A collector out of reach causes no error.

At first, the collector was not passed into the Workspaces. So Brood sees that Claude Code runs, and
not what it costs, which tools it calls, or where it waits. Claude Code sends that itself once
variables of its environment say so. On 2026-12-20 the maintainer asked for these variables in the
settings, injected into the containers only while telemetry is on. What concerns OpenTelemetry must
stand with the settings of the telemetry, and what is specific to Claude Code with Claude Code's.

Forces:

- **The address differs.** `brood serve` reaches a collector of the host at `localhost`. In a
  container, that is the container itself. The bridge's address, such as `172.17.0.1` of Docker,
  depends on the engine and on where the collector listens.
- **Two families of names.** The specification of OpenTelemetry defines most of the `OTEL_*`
  variables. `OTEL_LOGS_EXPORT_INTERVAL` and `OTEL_METRICS_INCLUDE_REPOSITORY` are Claude Code's
  own, although they begin alike.
- **A container's environment is fixed when it is created.** A rebuild is one command
  ([API-workspace-rebuilt-from-its-definition](API-workspace-rebuilt-from-its-definition.md)).
- **A Definition may set the same variables**, for a collector of the project.

## Decision

We will have `brood serve` send its own and its Workspaces' metrics, logs, and traces to a
collector over OTLP/HTTP. What does not arrive is dropped without an error. We will also
give each new container the variables by which its own software sends, as the settings say.

1. **The collector.** `brood serve --otlp <url>` names the collector's base URL. Each signal goes
   to its path, such as `<url>/v1/traces`. Without the flag, the variables
   `OTEL_EXPORTER_OTLP_ENDPOINT` and `OTEL_EXPORTER_OTLP_<SIGNAL>_ENDPOINT` name it. Without
   either, `brood serve` sends nothing. `OTEL_SDK_DISABLED=true` turns the export off. The other
   `OTEL_*` variables are read as the SDK reads them, such as `OTEL_SERVICE_NAME`, which defaults
   to `brood`.
2. **The transport.** The export uses OTLP/HTTP with protobuf, over `http` alone. A URL of another
   scheme, or `OTEL_EXPORTER_OTLP_PROTOCOL` other than `http/protobuf`, is refused by name as
   `brood serve` starts.
3. **No error.** The export runs beside the API, in the SDK's own tasks. A collector out of reach,
   a refusal, or a timeout drops what was not sent. Nothing is printed, and no request of the API
   waits for it. Each queue is bounded. At its end, `brood serve` waits at most 2 seconds for the
   last export, and no longer than that.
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
7. **The Workspaces' own telemetry.** Brood must set the variables of clause 8 in each container it
   creates, where both hold:
   - Telemetry is on: the setting `telemetry.otlp` names a collector, or one of the variables that
     win over it ([API-settings-name-trusted-urls §3](API-settings-name-trusted-urls.md)).
     `OTEL_SDK_DISABLED=true` turns it off. `brood serve --otlp` counts for the starts by its API.
   - `telemetry.workspaces.endpoint` names the collector's address as a container reaches it.

   Else Brood must set none of them. A variable that the Definition sets itself wins over Brood's.
8. **The settings.** These join those of
   [API-settings-name-trusted-urls §2](API-settings-name-trusted-urls.md):

   | Key | Value | Built-in | Variable |
   |---|---|---|---|
   | `telemetry.workspaces.endpoint` | a base URL, or `null` | `null` | `OTEL_EXPORTER_OTLP_ENDPOINT` |
   | `telemetry.workspaces.protocol` | `http/protobuf`, `http/json`, `grpc` | `http/protobuf` | `OTEL_EXPORTER_OTLP_PROTOCOL` |
   | `telemetry.workspaces.metrics` | whether metrics are sent | `true` | `OTEL_METRICS_EXPORTER`: `otlp` or `none` |
   | `telemetry.workspaces.logs` | whether logs are sent | `true` | `OTEL_LOGS_EXPORTER`: `otlp` or `none` |
   | `telemetry.workspaces.traces` | whether traces are sent | `true` | `OTEL_TRACES_EXPORTER`: `otlp` or `none` |
   | `telemetry.workspaces.metricInterval` | milliseconds, at least 1000 | `10000` | `OTEL_METRIC_EXPORT_INTERVAL` |
   | `claude.telemetry` | whether Claude Code sends | `true` | `CLAUDE_CODE_ENABLE_TELEMETRY`: `1` |
   | `claude.telemetryTraces` | whether it sends traces too, a beta | `true` | `CLAUDE_CODE_ENHANCED_TELEMETRY_BETA`: `1` |
   | `claude.telemetryLogInterval` | milliseconds, at least 1000 | `5000` | `OTEL_LOGS_EXPORT_INTERVAL` |
   | `claude.telemetryRepository` | whether the repository is named | `true` | `OTEL_METRICS_INCLUDE_REPOSITORY`: `true` |

   Where `claude.telemetry` is `false`, Brood must set no variable of a `claude.*` key. Where
   another `claude.*` flag is `false`, it must leave that flag's variable out.
9. **Where they stand.** The dialog of the web UI must show the `telemetry.*` keys in its section
   *Telemetry* and the `claude.*` keys in a section *Claude Code*. While telemetry is off, it must
   show them as without effect.
10. **When they hold.** A change holds for the next container. The dialog and the handbook must say
    that a Workspace takes it up with a rebuild.
11. **What is not set.** No setting may turn on the content of prompts, of answers, or of tools in
    Claude Code's telemetry, such as `OTEL_LOG_USER_PROMPTS`. A Definition can.

**Out of scope:**

- an export from `brood` commands other than `brood serve`, and from the brood daemon itself;
- OTLP over gRPC, and `https`;
- a look for the address at which a container reaches the host;
- a collector's headers, and any token for it;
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
- **No collector passed into a Workspace** — an earlier decision. It did not stand: what Claude
  Code does is known to itself alone, and each Definition would have to name the collector.
- **The variables at each process Brood starts, not in the container** — a change holds without a
  rebuild. A process that another one starts by `docker exec`, or a Feature's service, misses them,
  and the maintainer asked for variables of the container.
- **The address taken from the engine's network** — one field less. It guesses where the collector
  listens, and Podman, Docker, and a network of one's own each differ.
- **Free text for any variable** — fewer keys. It could hold a token, which
  [API-settings-name-trusted-urls §5](API-settings-name-trusted-urls.md) forbids, and a typing
  error would pass unnoticed.
- **`OTEL_LOGS_EXPORT_INTERVAL` beside the interval of the metrics** — both intervals at one place.
  Only Claude Code reads it, so other software would ignore a setting that claims to hold for all.
- **Git URLs left out** — the code of a stranger would not learn the address. A container reaches
  the bridge's addresses with or without it, and the telemetry of exactly these Workspaces would
  miss.
- **The output of terminals** — a terminal echoes what is typed, passwords included. The
  maintainer declined it.

## Sources / Prior art

The page of Claude Code was read on 2026-12-20. The others are as known. The crates' sources were
read in version 0.33.1; their links were not opened again for this record.

- Claude Code, *Monitoring*, the variables, their defaults, and what is sent without further ones —
  <https://code.claude.com/docs/en/monitoring-usage>.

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
- Positive: the costs, the tools, and the waits of Claude Code reach the same backends, without a
  line in any Definition.
- Negative / trade-offs: Claude Code names the account of its login in what it sends, its e-mail
  address included, and the repository by default.
- Negative / trade-offs: any process in a Workspace knows the collector's address, and can send it
  false data. The collector takes it without a token.
- Negative / trade-offs: while telemetry is on, other software in the container that reads `OTEL_*`
  sends there too.
- Negative / trade-offs: a Workspace created before a change keeps the old values until a rebuild.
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
`crates/brood-api/tests/api.rs`.

Unit tests of `brood-core` create a container with telemetry on and off, and with and without an
address. They compare the whole of its variables with the settings. They check each flag, and that a
Definition's variable wins. A test of the API reads and changes the keys, and a page test finds each
in its section. Each test cites this ADR with a `Verifies:` marker, and those of `brood serve` cite
G-30 too.
