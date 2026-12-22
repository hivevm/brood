# OPS-one-collector-shown-per-signal: brood serve and its Workspaces send to one collector, which the settings move while serve runs, and the UI shows whether each signal arrives

- **Status:** 🟡 proposed
- **Date:** 2026-12-22
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-api/`, `crates/brood-core/`, `crates/brood-cli/`, the command `brood serve`, the brood daemon, the settings `telemetry.*` and `claude.*`, the telemetry endpoint of the API, the section *Telemetry* of the settings in the web UI, every command that creates a Workspace
- **Supersedes:** [OPS-telemetry-to-one-collector](OPS-telemetry-to-one-collector.md), [OPS-telemetry-export-status-shown](OPS-telemetry-export-status-shown.md)

## Context

A maintainer who runs `brood serve` as a service watches it with the tools of OpenTelemetry. A
collector receives metrics, logs, and traces over OTLP, and forwards them to the maintainer's
backends. Claude Code and other software in a Workspace send their own telemetry, once the
`OTEL_*` variables of their environment say where. G-30 asks that `brood serve` send to the
collector its flag, a variable, or the settings name, take up a change of the settings while it
runs, show whether each signal arrives, and serve on while the collector is out of reach. G-39 asks
that each new container send to the same collector, one on the host's loopback included. G-37 asks
that a change of the telemetry settings hold for a running `brood serve` within seconds.

Two accepted ADRs and a part of a third decided this.
[OPS-telemetry-to-one-collector](OPS-telemetry-to-one-collector.md) named one collector, one
protocol, one choice of signals, and one interval for `brood serve` and the Workspaces alike.
[OPS-telemetry-export-status-shown](OPS-telemetry-export-status-shown.md) showed whether the export
arrives. The ADR of the settings had `brood serve` take up a change of the collector while it runs.
The design revision of 2026-12-22 found that they had grown into one decision, and that they
disagreed:

- The ADR of the settings has `brood serve` take up a change of `telemetry.otlp` alone. The code
  takes up every key of telemetry.
- The ADR of the settings has a change of the file leave the export alone where `--otlp` names the
  collector. The code holds the collector fixed then, and still follows the protocol, the signals,
  and the interval of the file.

On 2026-12-22 the maintainer decided on two ADRs: this one for telemetry, and
[API-settings-file-of-named-keys](API-settings-file-of-named-keys.md) for the file and its keys.
This ADR states the decision on telemetry whole, by the code as it stands. It changes nothing the
code does. Clauses 1 to 12 keep their numbers, so that a citation of them moves by its identifier
alone.

Forces:

- **The address differs.** `brood serve` reaches a collector of the host at `localhost`. In a
  container, that is the container itself. The bridge's address, such as `172.17.0.1` of Docker,
  or `host.containers.internal` of Podman, depends on the engine. A collector that listens on the
  host's `127.0.0.1` alone is out of reach of them all.
- **The host's loopback is reached already.** A Workspace reaches a port of the host's loopback
  through the Brood Server, which listens on that port of the container's loopback
  ([SEC-host-ports-refuse-the-engine](SEC-host-ports-refuse-the-engine.md)). The brood daemon holds
  these ports ([API-forwards-held-by-one-daemon §9](API-forwards-held-by-one-daemon.md)).
- **gRPC costs little.** `tonic` is in the build for the protocol of the Brood Server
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
- **A dropped export looks like no data.** `brood serve` drops what does not reach the collector,
  and prints nothing. A wrong address, a collector that is down, and an export that is off look
  alike. The exporter of each signal returns the outcome of each batch.

## Decision

We will send the telemetry of `brood serve` and its new Workspaces to one collector, follow the
settings while `brood serve` runs, and show whether each signal arrives.

1. **The collector.** One base URL names the collector.
   - `brood serve --otlp <url>` names it first, then the variable `OTEL_EXPORTER_OTLP_ENDPOINT`,
     then the setting `telemetry.otlp`.
   - Without any of them, telemetry is off.
   - `OTEL_SDK_DISABLED=true` turns it off, whatever names the collector, `--otlp` included.
   - Brood must refuse a URL whose scheme is not `http` by name. `brood serve` refuses it as it
     starts, and the settings refuse it as a value not allowed.
   - Brood must not read the variables `OTEL_EXPORTER_OTLP_<SIGNAL>_ENDPOINT` and
     `OTEL_EXPORTER_OTLP_<SIGNAL>_PROTOCOL`.
   - `brood serve` reads `OTEL_SERVICE_NAME` and `OTEL_RESOURCE_ATTRIBUTES` as the SDK reads them.
     `OTEL_SERVICE_NAME` defaults to `brood`.
2. **The settings.** These keys choose what is sent, beside `telemetry.otlp`:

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

   - `telemetry.otlp` and the keys `telemetry.*` of this table hold for a running `brood serve`,
     by clause 3, and for the next container, by clause 11.
   - The keys `claude.*` hold for the next container alone. `brood serve` does not read them.
   - The column *Variable of a container* names what clause 8 sets in a container.
   - Brood must not read these variables from the host. No variable of the host sets a key of
     this table.
   - Only the flag and the variables of clause 1 name the collector.
   - A key `telemetry.workspaces.*` in the file is a key Brood does not know
     ([API-settings-file-of-named-keys §6](API-settings-file-of-named-keys.md)).
3. **`brood serve` sends by them, and follows them.**
   - It sends each signal whose setting is `true`, and no other.
   - Over `http/protobuf` and `http/json`, each signal goes to its path, such as `<url>/v1/traces`.
     Over `grpc`, every signal goes to the base URL.
   - It reads the metrics at the interval of `telemetry.metricInterval`.
   - It must take up a change of `telemetry.otlp` and of the keys of the table within 10 seconds.
     The API, the CLI, or an editor may have made it.
   - Where `--otlp` or `OTEL_EXPORTER_OTLP_ENDPOINT` names the collector, the collector stays
     fixed. The protocol, the signals, and the interval still follow the file.
   - Where the file has a fault, or no exporter can be built for the change, `brood serve` must
     keep the export it has.
   - At a change, it must send by the new choice from then on. It must end the export before as at
     its own end, by clause 4, without waiting for it. With no collector, it sends nothing from
     then on.
   - No request of the API may wait for a change, and no Session may end by it.
   - A follower of a Workspace's log stays through a pause of the logs. It ends once the
     Workspace no longer runs, or with `brood serve`. It reads the log with the engine's time of
     each line.
   - Each stream, standard output and standard error, has a place of its own: the engine's time
     of the last line of that stream it sent. A line not sent must not move it.
   - During a pause, the follower must hold no stream of the log. Once logs are sent again, it
     must read again from the earlier second of the two places. It must pass by each line at or
     before the place of its stream.
   - So it must neither lose nor send twice a line that carries the engine's time and that the
     engine still holds, also across two pauses.
   - Brood must cut the engine's time off each part the engine gives before it sends it. The body
     of the record is the line as the Workspace wrote it.
   - Where the engine gives a line without its time, the follower must go on from the start of the
     pause, in whole seconds. It may then send a line of the pause's first second twice.
4. **No error.** The export runs beside the API, in the SDK's own tasks.
   - A collector out of reach, a refusal, or a timeout drops what was not sent.
   - Nothing is printed, and no request of the API waits for the export.
   - A failed export must neither print a line nor fail a request.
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
    - Each signal's switch must stand with the status of clause 15 on its line.
    - While telemetry is off, the dialog must show the `claude.*` keys as without effect.
11. **When they hold for a Workspace.** A change holds for the next container. The dialog and the
    handbook must say that a Workspace takes it up with a rebuild.
12. **What is not set.** No setting may turn on the content of prompts, of answers, or of tools in
    Claude Code's telemetry, such as `OTEL_LOG_USER_PROMPTS`. A Definition can.
13. **The endpoint of the status.** `GET /api/v1/telemetry` must answer whether the export is on,
    and what named the collector: `--otlp`, a variable, or the file of the settings.
14. **Each signal.** For the metrics, the logs, and the traces, the answer must hold these:
    - the URL the signal goes to, without a user, a password, or a query, or `null` where it is
      not sent;
    - the time of the last export that arrived, or `null`;
    - the time and the reason of the last one that failed, or `null`.
15. **The status in the web UI.** The section *Telemetry* must show one line for each signal. It
    must tell apart *off*, *nothing sent yet*, *arrives*, and *fails*, the last with its reason.
    The last export of a signal decides between *arrives* and *fails*.
16. **In memory.** `brood serve` must keep the status in memory alone, and begin it anew at each
    change of the export. Brood must not send the status to the collector.

**Out of scope:**

- an export from `brood` commands other than `brood serve`, and from the brood daemon itself;
- `https`, and a collector's headers or any token for it;
- a signal sent to another collector than the others;
- a look for the address at which a container reaches a collector off the host's loopback;
- the logs and output from before `brood serve` started;
- whether the software in a Workspace reaches the collector;
- a probe sent only to test the address;
- a count of what was dropped.

## Latitude

The size of each queue and the timeout of an export follow the SDK's defaults and its `OTEL_*`
variables. They need no ADR.

## Alternatives considered

- **Keep the three records** — nothing to write. A reader holds three ADRs for one decision, and
  two of them disagree on what a change of the file moves.
- **One ADR for telemetry and the settings together** — one record to read. The maintainer chose
  two on 2026-12-22: the file and its keys concern every start, telemetry only the export and the
  containers' variables.
- **A change of the file leaves the export alone while `--otlp` names the collector** — the flag
  would pin everything. The code follows the protocol, the signals, and the interval, and a switch
  of the dialog would otherwise do nothing with no word why.
- **End the old export before the new one begins** — no overlap. The last export of the old one
  can take 2 seconds, and the new one would wait for it.
- **Two addresses** — the address of the containers was right where the collector listens on the
  bridge. It doubled the section, and a collector on the host's `127.0.0.1` stayed out of reach of
  the containers.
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
  containers before. One setting holds both, at the default of the OpenTelemetry specification.
- **Free text for any variable** — fewer keys. It could hold a token, which
  [API-settings-file-of-named-keys §5](API-settings-file-of-named-keys.md) forbids.
- **Git URLs left out** — the code of a stranger would not learn the address. The telemetry of
  exactly these Workspaces would miss, and the collector takes data without a token in any case.
- **The output of terminals** — a terminal echoes what is typed, passwords included. The
  maintainer declined it before.
- **Print the first failure of `brood serve`** — no endpoint. Whoever uses the web UI does not see
  the terminal, and the export is kept quiet.
- **A button that sends a test** — an answer at once. It tells of one moment, and the exports
  themselves tell the same within a minute.
- **The SDK's internal logs** — no code of our own. They print to the terminal and name no state.

## Sources / Prior art

The crate's features and traits were read in its sources on 2026-12-20 and 2026-12-21. The others
are as known; their links were not opened again for this record.

- The crate `opentelemetry-otlp` 0.33.1, its features `grpc-tonic` and `http-json`, and its note
  that the gRPC client needs a Tokio runtime —
  <https://github.com/open-telemetry/opentelemetry-rust>.
- The traits `SpanExporter`, `LogExporter`, and `PushMetricExporter` of `opentelemetry_sdk` 0.33.1.
  Each returns the outcome of an export, so a wrapper can keep it.
- OpenTelemetry, *OTLP Exporter Configuration*, the variables and their defaults, among them the
  ports 4317 and 4318 and the interval of 60 seconds —
  <https://opentelemetry.io/docs/specs/otel/protocol/exporter/>.
- Claude Code, *Monitoring*, the variables Claude Code reads —
  <https://code.claude.com/docs/en/monitoring-usage>.
- `crates/brood-api/src/telemetry.rs` and `crates/brood-core/src/settings.rs`, read on 2026-12-22
  for what the code does.

## Consequences

- Positive: one record holds what G-30 and G-39 ask of telemetry.
- Positive: the section *Telemetry* holds one address and one line per signal, with its status.
- Positive: a collector on the host's `127.0.0.1` reaches the Workspaces, with Podman as with
  Docker.
- Positive: a collector that takes gRPC alone can be named.
- Positive: a shell set up for Claude Code does not change what the dialog chose.
- Positive: a wrong address shows where the user enters it.
- Negative / trade-offs: the export can change while `brood serve` runs, so each part that sends
  asks for the current one.
- Negative / trade-offs: `OTEL_EXPORTER_OTLP_PROTOCOL` and its kin of the host do not reach
  `brood serve`, unlike other software of OpenTelemetry. The settings change them instead.
- Negative / trade-offs: the Workspaces' telemetry from a collector on the host's loopback arrives
  only while the brood daemon holds the port. Without the daemon, it is dropped.
- Negative / trade-offs: a Definition that names the collector's port in `hostPorts` meets the
  daemon holding it already, and that port is held once.
- Negative / trade-offs: the metrics go out once a minute by default, so their line can say
  *nothing sent yet* for that long. Traces go out only once there is a request.
- Negative / trade-offs: the reason of a failure is the exporter's own text, which a new version
  can change.
- Negative / trade-offs: `grpc-tonic` and `http-json` add crates to the build.
- Negative / trade-offs: Claude Code names the account of its login and the repository. Any process
  in a Workspace can send false data to the collector. A Workspace keeps the old values until a
  rebuild. The output of a process Session reaches the collector, with any secret it prints.
- Follow-ups: `https`, where a collector asks for it.
- Follow-ups: at the acceptance, the citations of the superseded ADRs move by a map. Clauses 1 to
  12 keep their numbers. The clauses 1, 2, 3, and 5 of the status move to clauses 13, 14, 15,
  and 16. Its clause 4 is split: that no failure prints a line or fails a request is clause 4,
  and that the status never goes to the collector is clause 16. A citation of it goes to clause 4.

## Enforcement

Each test cites this ADR with a `Verifies:` marker, once the citations of the ADRs it supersedes
move to it. Those of `brood serve` cite G-30 too, and those of a container's variables G-39.

- Unit tests of `brood-api` in `crates/brood-api/src/telemetry.rs` read the collector from the
  flag, the variable, and the setting. They refuse a URL of another scheme, and ignore the
  variables per signal. They find the protocol, the signals, and the interval unchanged by the
  variables of the host. They build an exporter for each protocol, and send only the signals
  switched on.
- A unit test there finds that no export begins once `brood serve` ends, and that each pause of
  the logs is known.
- A test of the API in `crates/brood-api/tests/api.rs` starts `brood serve` with the fake Backend
  against a collector of the test's own. That collector receives a span of a request, the metrics
  of a running Workspace, and a line of its container's log.
- Tests there name a collector, change it, and take it back while `brood serve` runs. Each
  collector receives what came in its time, and every request in between is answered. A switch
  turned off in the file stops its signal. With a faulty file, the old export stays. With
  `--otlp`, the collector stays.
- These tests wait up to 20 seconds for a change to arrive. They do not decide the bound of 10
  seconds of clause 3, only that a change holds within seconds.
- Tests there find each line of a Workspace's log once across pauses of the logs:
  - `a_line_written_in_each_of_two_pauses_within_seconds_arrives_once`;
  - `no_line_written_across_a_short_pause_arrives_twice`;
  - `a_line_held_back_by_a_pause_arrives_once_a_second_pause_begins_before_it_is_read_again`;
  - `a_line_of_one_stream_timed_before_one_of_the_other_kept_before_it_arrives`.
- A test with a collector out of reach finds every request of the API answered.
- A test of the API finds each signal as arrived at a collector of its own. It finds a failure with
  a reason at one that refuses and at one out of reach. It finds no user or password in the
  answer, and finds it empty without a collector.
- Unit tests of `brood-core` in `crates/brood-core/src/settings.rs` and
  `crates/brood-core/src/workspace.rs` create a container with telemetry on and off. They compare
  the whole of its variables with the settings. They find these and the list of the settings
  unchanged by the variables of the host. They check the address and the label for a collector on
  the loopback, on the host's network, and elsewhere, and that a Definition's variable wins.
- A test of the daemon holds the label's port for a running Workspace.
- Tests of the page in `crates/brood-api/tests/page/mod.rs` find each key in its section, and the
  four states of a signal on the line of its switch.

The unit test `the_time_of_a_followed_line_is_read_as_the_engines_write_it` in
`crates/brood-core/src/lib.rs` decides how the engine's time of a line is read.

**Not mechanically decidable:** two parts of clause 3 have no test that decides them.

- That Brood cuts the engine's time off each part the engine gives before it sends it. The tests
  of a pause match a part of the body, which holds with the time left on.
- That a follower goes on from the start of the pause, in whole seconds, where the engine gives no
  time. The tests of a pause give each line its time, and no test pauses a log without times.
