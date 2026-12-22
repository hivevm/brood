# OPS-telemetry-to-one-collector: brood serve and its Workspaces send to one collector, by one protocol, with one choice of signals

- **Status:** ⚪ superseded by [OPS-one-collector-shown-per-signal](OPS-one-collector-shown-per-signal.md)
- **Date:** 2026-12-21
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-api/`, `crates/brood-core/`, `crates/brood-cli/`, the command `brood serve`, the brood daemon, the settings `telemetry.*` and `claude.*`, the section *Telemetry* of the settings in the web UI, every command that creates a Workspace
- **Supersedes:** [OPS-telemetry-of-serve-and-workspaces](OPS-telemetry-of-serve-and-workspaces.md)

## Context

A maintainer who runs `brood serve` as a service watches it with the tools of OpenTelemetry. A
collector receives metrics, logs, and traces over OTLP, and forwards them to the maintainer's
backends (G-30). Claude Code and other software in a Workspace send their own telemetry, once the
`OTEL_*` variables of their environment say where.

OPS-telemetry-of-serve-and-workspaces decided this in two halves. `brood serve` sent to the address
`telemetry.otlp` over OTLP/HTTP with protobuf alone. The containers got a second address,
`telemetry.workspaces.endpoint`, and a protocol, switches for each signal, and an interval of their
own. On 2026-12-21 the maintainer found the section *Telemetry* of the settings doubled:

- two addresses of what is mostly the same collector;
- the signals named twice, once as the status of `brood serve` and once as switches of the
  Workspaces.

The maintainer asked that whether metrics, logs, and traces are sent hold alike for the host and
the Workspaces. The maintainer doubted that two addresses are needed, and asked why `brood serve`
does not speak gRPC as well.

Forces:

- **The address differs.** `brood serve` reaches a collector of the host at `localhost`. In a
  container, that is the container itself. The bridge's address, such as `172.17.0.1` of Docker,
  or `host.containers.internal` of Podman, depends on the engine. A collector that listens on the
  host's `127.0.0.1` alone is out of reach of them all.
- **The host's loopback is reached already.** A Workspace reaches a port of the host's loopback
  through the Brood Server, which listens on that port of the container's loopback
  ([SEC-host-ports-refuse-the-engine](SEC-host-ports-refuse-the-engine.md)). The brood daemon holds
  these ports ([API-forwards-held-by-one-daemon §9](API-forwards-held-by-one-daemon.md)).
- **gRPC costs little now.** `tonic` is in the build for the protocol of the Brood Server
  ([OPS-rust-workspace-without-protoc](OPS-rust-workspace-without-protoc.md)). The crate
  `opentelemetry-otlp` sends over gRPC with its feature `grpc-tonic`, and as JSON with `http-json`.
  `brood serve` runs a Tokio runtime, which the gRPC client needs.
- **A collector listens on one port per protocol**, by convention 4318 for OTLP/HTTP and 4317 for
  gRPC. One address therefore goes with one protocol.
- **A container's environment is fixed when it is created.** A rebuild is one command
  ([API-workspace-rebuilt-from-its-definition](API-workspace-rebuilt-from-its-definition.md)).
- **A Definition may set the same variables**, for a collector of the project.
- **A shell set up for Claude Code sets them too**, such as `CLAUDE_CODE_ENABLE_TELEMETRY` and
  `OTEL_EXPORTER_OTLP_PROTOCOL`. They are meant for that Claude Code, not for Brood. On
  2026-12-21 the maintainer decided that the settings alone choose the protocol and the signals.

## Decision

We will name one collector, one protocol, one choice of signals, and one interval for `brood serve`
and the software of each new Workspace alike.

1. **The collector.** One base URL names the collector.
   - `brood serve --otlp <url>` names it first, then the variable `OTEL_EXPORTER_OTLP_ENDPOINT`,
     then the setting `telemetry.otlp`.
   - Without any of them, telemetry is off. `OTEL_SDK_DISABLED=true` turns it off as well.
   - Brood must refuse a URL whose scheme is not `http` by name. `brood serve` refuses it as it
     starts, and the settings refuse it as a value not allowed.
   - Brood must not read the variables `OTEL_EXPORTER_OTLP_<SIGNAL>_ENDPOINT` and
     `OTEL_EXPORTER_OTLP_<SIGNAL>_PROTOCOL`.
   - `brood serve` reads `OTEL_SERVICE_NAME` and `OTEL_RESOURCE_ATTRIBUTES` as the SDK reads them.
     `OTEL_SERVICE_NAME` defaults to `brood`.
2. **The settings.** These replace the keys `telemetry.workspaces.*`, beside `telemetry.otlp` of
   [API-settings-name-trusted-urls §2](API-settings-name-trusted-urls.md):

   | Key | Value | Built-in | Variable of a container |
   |---|---|---|---|
   | `telemetry.protocol` | `http/protobuf`, `http/json`, `grpc` | `http/protobuf` | `OTEL_EXPORTER_OTLP_PROTOCOL` |
   | `telemetry.metrics` | whether metrics are sent | `true` | `OTEL_METRICS_EXPORTER`: `otlp` or `none` |
   | `telemetry.logs` | whether logs are sent | `true` | `OTEL_LOGS_EXPORTER`: `otlp` or `none` |
   | `telemetry.traces` | whether traces are sent | `true` | `OTEL_TRACES_EXPORTER`: `otlp` or `none` |
   | `telemetry.metricInterval` | milliseconds, at least 1000 | `60000` | `OTEL_METRIC_EXPORT_INTERVAL` |
   | `claude.telemetry` | whether Claude Code sends | `true` | `CLAUDE_CODE_ENABLE_TELEMETRY`: `1` |
   | `claude.telemetryTraces` | whether it sends traces too, a beta | `true` | `CLAUDE_CODE_ENHANCED_TELEMETRY_BETA`: `1` |
   | `claude.telemetryLogInterval` | milliseconds, at least 1000 | `5000` | `OTEL_LOGS_EXPORT_INTERVAL` |
   | `claude.telemetryRepository` | whether the repository is named | `true` | `OTEL_METRICS_INCLUDE_REPOSITORY`: `true` |

   - The column *Variable of a container* names what clause 8 sets in a container.
   - Brood must not read these variables from the host. No variable of the host sets a key of
     this table.
   - Only the flag and the variables of clause 1 name the collector.
   - A key `telemetry.workspaces.*` in the file is a key Brood does not know
     ([API-settings-name-trusted-urls §6](API-settings-name-trusted-urls.md)).
3. **`brood serve` sends by them.**
   - It sends each signal whose setting is `true`, and no other.
   - Over `http/protobuf` and `http/json`, each signal goes to its path, such as `<url>/v1/traces`.
     Over `grpc`, every signal goes to the base URL.
   - It reads the metrics at the interval of `telemetry.metricInterval`.
   - It takes up a change of these settings, by whomever, within seconds
     ([API-settings-hold-without-restart](API-settings-hold-without-restart.md)). `--otlp` holds the
     collector fixed while the other settings still follow the file.
4. **No error.** The export runs beside the API, in the SDK's own tasks.
   - A collector out of reach, a refusal, or a timeout drops what was not sent.
   - Nothing is printed, and no request of the API waits for the export.
   - Each queue is bounded.
   - At its end, `brood serve` waits at most 2 seconds for the last export.
5. **Metrics.** At each interval, the engine's count of each running Workspace is sent:
   - `container.cpu.usage`, in CPUs;
   - `container.memory.usage`, and `brood.container.memory.limit`;
   - `brood.container.pids`;
   - `container.network.io` and `container.disk.io`, by direction.

   Each carries `container.id` and `brood.workspace.name`. `brood serve` and the brood daemon send
   `process.memory.usage` and `process.cpu.time`, with `process.pid` and `brood.process`.
6. **Logs.** Three sources send logs:
   - The engine's log stream of each running Workspace, from the start of `brood serve`. A stream
     that ends while the container runs on, or starts again, resumes where it ended. Each line is a
     record with `log.iostream`.
   - The output of each process Session that `brood serve` finds running, looking every 2 seconds,
     read as a watcher reads it. A Session that started before `brood serve`, or ended before it
     was found, is not sent. Claude Code with a prompt through the API is sent from its start,
     where the API reads it. Each line is a record with `brood.session.id`, and its exit is a
     record of its own. The output of a terminal Session is never sent.
   - The messages `brood serve` prints itself.
7. **Traces.** Each request of the API is a span, with its method, its route, and its status. Each
   start of a Workspace through the API is a span, with each phase as an event named by its key
   alone. Its source carries no user or password of a URL. No trace context is passed into a
   Workspace.
8. **The Workspaces' own telemetry.** While telemetry is on, Brood must set these variables in each
   container it creates:
   - `OTEL_EXPORTER_OTLP_ENDPOINT`, by clause 9;
   - the variables of `telemetry.protocol`, `telemetry.metrics`, `telemetry.logs`,
     `telemetry.traces`, and `telemetry.metricInterval`, as the table of clause 2 gives them;
   - those of the `claude.*` keys. Where `claude.telemetry` is `false`, Brood must set none of
     them. Where another `claude.*` flag is `false`, Brood must leave that flag's variable out.

   While telemetry is off, Brood must set none of them. `brood serve --otlp` counts for the starts
   by its API. A variable that the Definition sets itself wins over Brood's.
9. **The address in the container.**
   - Where the collector's host is `localhost`, an address of `127.0.0.0/8`, or `::1`, the
     container gets `http://localhost:<port>`. The port is the URL's, else 4317 for `grpc` and
     4318 for the others.
   - Brood records that port in the container's label `brood.collector-port`.
   - The brood daemon must hold the port of that label while the Workspace runs. It holds it as
     [SEC-host-ports-refuse-the-engine](SEC-host-ports-refuse-the-engine.md) holds a port, by
     its clauses 1, 2, 5, and 6. Its clauses 3 and 4 do not apply. The port holds for every
     Workspace, a Git URL's included, and no start is refused for it.
   - A Workspace on the host's own network gets no label: its `localhost` is the host's.
   - A Workspace whose Definition or image sets `OTEL_EXPORTER_OTLP_ENDPOINT` itself gets no
     label. Its own collector may listen on that port in the container.
   - The brood daemon dials `127.0.0.1:<port>` of the host for each connection
     ([SEC-host-ports-refuse-the-engine §2](SEC-host-ports-refuse-the-engine.md)). A collector
     that listens on `::1` or on another address of `127.0.0.0/8` alone is out of reach of the
     containers.
   - Where the collector's host is any other, the container gets the URL as it stands.
10. **Where they stand.** The dialog of the web UI must show the `telemetry.*` keys in its section
    *Telemetry*, and the `claude.*` keys in a section *Claude Code*.
    - Each signal's switch must stand with the status of
      [OPS-telemetry-export-status-shown §3](OPS-telemetry-export-status-shown.md) on its line.
    - While telemetry is off, the dialog must show the `claude.*` keys as without effect.
11. **When they hold.** A change holds for the next container. The dialog and the handbook must say
    that a Workspace takes it up with a rebuild.
12. **What is not set.** No setting may turn on the content of prompts, of answers, or of tools in
    Claude Code's telemetry, such as `OTEL_LOG_USER_PROMPTS`. A Definition can.

**Out of scope:**

- an export from `brood` commands other than `brood serve`, and from the brood daemon itself;
- `https`, and a collector's headers or any token for it;
- a signal sent to another collector than the others;
- a look for the address at which a container reaches a collector off the host's loopback;
- the logs and output from before `brood serve` started.

## Latitude

The size of each queue and the timeout of an export follow the SDK's defaults and its `OTEL_*`
variables. They need no ADR.

## Alternatives considered

- **Two addresses, as before** — the address of the containers was right where the collector
  listens on the bridge. It doubled the section, and a collector on the host's `127.0.0.1` stayed
  out of reach of the containers.
- **`localhost` replaced by the engine's name of the host** — `host.containers.internal` of Podman,
  or `host.docker.internal` with a `host-gateway` entry of Docker. It needs no daemon. It differs
  by engine and by network, and reaches no collector that listens on `127.0.0.1` alone.
- **The address taken from the engine's network** — the same guess, and rejected before for it.
- **The port held as one of `hostPorts`** — the label `brood.host-ports` makes a start refuse an
  existing container whose ports changed, and a Git URL holds them only with `--allow-host-ports`.
  The collector is the host user's own choice, so its own label keeps it apart.
- **Signals switched per side** — the maintainer asked for one choice that holds for both.
- **`http/protobuf` alone** — no choice. A collector that takes gRPC alone could not be named, and
  the build already holds `tonic`.
- **Variables of the host win over the keys** — a variable such as `OTEL_EXPORTER_OTLP_PROTOCOL`
  of `brood serve` would win over its key, as OpenTelemetry has an SDK read it. A shell set up for
  Claude Code sets these variables. They would silently override the dialog's choice for
  `brood serve` and every container.
- **The variables per signal kept** — a signal could go elsewhere. The containers would still get
  one base URL, and the maintainer asked for less to set.
- **The interval of `brood serve` left to the SDK** — 60 seconds, against 10 seconds in the
  containers before. One setting now holds both, at the default of the OpenTelemetry specification.
- **Free text for any variable** — fewer keys. It could hold a token, which
  [API-settings-name-trusted-urls §5](API-settings-name-trusted-urls.md) forbids.
- **Git URLs left out** — the code of a stranger would not learn the address. The telemetry of
  exactly these Workspaces would miss, and the collector takes data without a token in any case.
- **The output of terminals** — a terminal echoes what is typed, passwords included. The
  maintainer declined it before.

## Sources / Prior art

The crate's features were read in its manifest on 2026-12-21. The others are as known; their links
were not opened again for this record.

- The crate `opentelemetry-otlp` 0.33.1, its features `grpc-tonic` and `http-json`, and its note
  that the gRPC client needs a Tokio runtime —
  <https://github.com/open-telemetry/opentelemetry-rust>.
- OpenTelemetry, *OTLP Exporter Configuration*, the variables and their defaults, among them the
  ports 4317 and 4318 and the interval of 60 seconds —
  <https://opentelemetry.io/docs/specs/otel/protocol/exporter/>.
- Claude Code, *Monitoring*, the variables Claude Code reads —
  <https://code.claude.com/docs/en/monitoring-usage>.

## Consequences

- Positive: the section *Telemetry* holds one address and one line per signal.
- Positive: a collector on the host's `127.0.0.1` reaches the Workspaces, with Podman as with
  Docker.
- Positive: a collector that takes gRPC alone can be named.
- Positive: a shell set up for Claude Code does not change what the dialog chose.
- Negative / trade-offs: `OTEL_EXPORTER_OTLP_PROTOCOL` and its kin of the host do not reach
  `brood serve`, unlike other software of OpenTelemetry. The settings change them instead.
- Negative / trade-offs: the Workspaces' telemetry from a collector on the host's loopback arrives
  only while the brood daemon holds the port. Without the daemon, it is dropped.
- Negative / trade-offs: a Definition that names the collector's port in `hostPorts` meets the
  daemon holding it already, and that port is held once.
- Negative / trade-offs: a setting `telemetry.workspaces.*` of the file no longer holds. The
  settings name it as unknown.
- Negative / trade-offs: the interval of the containers' metrics grows from 10 to 60 seconds,
  unless the setting says otherwise.
- Negative / trade-offs: `grpc-tonic` and `http-json` add crates to the build.
- Negative / trade-offs: the trade-offs of OPS-telemetry-of-serve-and-workspaces stay. Claude Code
  names the account of its login and the repository. Any process in a Workspace can send false
  data to the collector. A Workspace keeps the old values until a rebuild. The output of a process
  Session reaches the collector, with any secret it prints.
- Follow-ups: `https`, where a collector asks for it.

## Enforcement

Unit tests of `brood-api` read the collector from the flag, the variable, and the setting. They
refuse a URL of another scheme, and ignore the variables per signal. They find the protocol, the
signals, and the interval unchanged by the variables of the host. They build an exporter for each
protocol, and send only the signals switched on. A test of the API starts `brood serve` with the
fake Backend against a collector of the test's own. That collector receives a span of a request, the
metrics of a running Workspace, and a line of its container's log. A switch turned off in the file
stops its signal within seconds. A test with a collector out of reach finds every request of the API
answered. The tests stand in `crates/brood-api/src/telemetry.rs` and
`crates/brood-api/tests/api.rs`.

Unit tests of `brood-core` create a container with telemetry on and off. They compare the whole of
its variables with the settings. They find these and the list of the settings unchanged by the
variables of the host. They check the address and the label for a collector on the loopback, on
the host's network, and elsewhere, and that a Definition's variable wins. A test of the
daemon holds the label's port for a running Workspace. A page test finds each key in its section,
with the status on each signal's line. Each test cites this ADR with a `Verifies:` marker, and those
of `brood serve` cite G-30 too.
