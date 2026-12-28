# OPS-one-collector-shown-per-signal: brood serve and its Workspaces send to one collector, which the settings move while serve runs, and the UI shows whether each signal arrives

- **Status:** 🟢 accepted
- **Date:** 2026-12-22
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-api/`, `crates/brood-core/`, `crates/brood-cli/`, the command `brood serve`, the brood daemon, the settings `telemetry.*` and `claude.telemetry*`, the telemetry endpoint of the API, the section *Telemetry* of the settings in the web UI, every command that creates a Workspace

## Context

A maintainer who runs `brood serve` as a service watches it with the tools of OpenTelemetry. A
collector receives metrics, logs, and traces over OTLP, and forwards them to the maintainer's
backends. Claude Code and other software in a Workspace send their own telemetry, once the
`OTEL_*` variables of their environment say where. G-41 asks that `brood serve` send to the
collector its flag, a variable, or the settings name, and that `OTEL_SDK_DISABLED=true` turn the
export off. It asks that `brood serve` take up a change of the settings within 10 seconds while it
runs, show whether each signal arrives, and serve on while the collector is out of reach. G-42
asks that each new container send to the same collector, one on the host's loopback included.

Brood counts what a Workspace uses ([API-workspace-usage](API-workspace-usage.md)). The engine
streams each container's standard output and error. A process Session keeps its output and takes
watchers ([API-sessions-resume-where-stopped](API-sessions-resume-where-stopped.md)). The web UI
and every client reach Brood through the local API
([API-ui-through-local-http-api](API-ui-through-local-http-api.md)), which `brood serve` answers.
[API-settings-file-with-program-keys](API-settings-file-with-program-keys.md) decides the file of
the settings and its keys. This ADR decides what the keys of the telemetry do.

Forces:

- **The address differs.** `brood serve` reaches a collector of the host at `localhost`. In a
  container, that is the container itself. The bridge's address, such as `172.17.0.1` of Docker,
  or `host.containers.internal` of Podman, depends on the engine. A collector that listens on the
  host's `127.0.0.1` alone is out of reach of them all.
- **The host's loopback is reached already.** A Workspace reaches a port of the host's loopback
  through the Brood Server, which listens on that port of the container's loopback
  ([SEC-host-ports-allowed-per-start](SEC-host-ports-allowed-per-start.md)). The brood daemon
  holds these ports ([API-daemon-exposes-app-ports §9](API-daemon-exposes-app-ports.md)).
- **gRPC costs little.** `tonic` is in the build for the protocol of the Brood Server
  ([OPS-rust-workspace-checked-by-nuc](OPS-rust-workspace-checked-by-nuc.md)). The crate
  `opentelemetry-otlp` sends over gRPC with its feature `grpc-tonic`, and as JSON with `http-json`.
  `brood serve` runs a Tokio runtime, which the gRPC client needs.
- **A collector listens on one port per protocol**, by convention 4318 for OTLP/HTTP and 4317 for
  gRPC. One address therefore goes with one protocol.
- **Two families of names.** The specification of OpenTelemetry defines most of the `OTEL_*`
  variables. `OTEL_LOGS_EXPORT_INTERVAL` and `OTEL_METRICS_INCLUDE_REPOSITORY` are Claude Code's
  own, although they begin alike.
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
   - The keys `claude.telemetry*` hold for the next container alone. `brood serve` does not read
     them.
   - The column *Variable of a container* names what clause 8 sets in a container.
   - Brood must not read these variables from the host. No variable of the host sets a key of
     this table.
   - Only the flag and the variables of clause 1 name the collector.
   - A key `telemetry.workspaces.*` in the file is a key Brood does not know
     ([API-settings-file-with-program-keys §6](API-settings-file-with-program-keys.md)).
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
   - those of the `claude.telemetry*` keys. Where `claude.telemetry` is `false`, Brood must set none
     of them. Where another `claude.telemetry*` flag is `false`, Brood must leave that flag's
     variable out.

   While telemetry is off, Brood must set none of them. `brood serve --otlp` counts for the starts
   by its API. A variable that the Definition sets itself wins over Brood's.
9. **The address in the container.**
   - Where the collector's host is `localhost`, an address of `127.0.0.0/8`, or `::1`, the
     container gets `http://localhost:<port>`. The port is the URL's, else 4317 for `grpc` and
     4318 for the others.
   - Brood records that port in the container's label `brood.collector-port`.
   - The brood daemon must hold the port of that label while the Workspace runs. It holds it as
     [SEC-host-ports-allowed-per-start](SEC-host-ports-allowed-per-start.md) holds a port, by
     its clauses 1, 2, 6, and 7. Its clauses 3, 4, and 5 do not apply. The port holds for every
     Workspace, a Git URL's included, and no start is refused for it.
   - A Workspace on the host's own network gets no label: its `localhost` is the host's.
   - A Workspace whose Definition or image sets `OTEL_EXPORTER_OTLP_ENDPOINT` itself gets no
     label. Its own collector may listen on that port in the container.
   - The brood daemon dials `127.0.0.1:<port>` of the host for each connection
     ([SEC-host-ports-allowed-per-start §2](SEC-host-ports-allowed-per-start.md)). A collector
     that listens on `::1` or on another address of `127.0.0.0/8` alone is out of reach of the
     containers.
   - Where the collector's host is any other, the container gets the URL as it stands.
10. **Where they stand.** The dialog of the web UI must show the `telemetry.*` keys in its section
    *Telemetry*, and the `claude.telemetry*` keys in a section *Claude Code*.
    - Each signal's switch must stand with the status of clause 15 on its line.
    - While telemetry is off, the dialog must show the `claude.telemetry*` keys as without effect.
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

- **`brood serve` alone sends, over OTLP/HTTP with protobuf** — an earlier decision, of
  2026-12-07. `--otlp`, `OTEL_EXPORTER_OTLP_ENDPOINT`, or `OTEL_EXPORTER_OTLP_<SIGNAL>_ENDPOINT`
  named the collector. `brood serve` refused any `OTEL_EXPORTER_OTLP_PROTOCOL` other than
  `http/protobuf`. No `OTEL_*` variable was passed into a Workspace, whose software a Definition
  set up. The interval of the metrics followed the SDK. It did not stand: what Claude Code does is
  known to itself alone, and each Definition would have had to name the collector. On 2026-12-20
  the maintainer asked for the variables in the settings, set in the containers only while
  telemetry is on.
- **Two halves, one for `brood serve` and one for the containers** — an earlier decision, of
  2026-12-21. `brood serve` sent to `telemetry.otlp` over OTLP/HTTP with protobuf alone. The
  containers got a second address, `telemetry.workspaces.endpoint`, and a protocol, switches for
  each signal, and an interval of 10 seconds of their own. It did not stand: on 2026-12-21 the
  maintainer found the section *Telemetry* doubled, two addresses of what is mostly the same
  collector, and the signals named twice. The address of the containers was right where the
  collector listens on the bridge, and a collector on the host's `127.0.0.1` stayed out of reach of
  the containers.
- **One collector for both, with the status and the take-up of a change decided apart** — two
  earlier decisions, of 2026-12-20 and 2026-12-21. One named one collector, one protocol, one
  choice of signals, and one interval, as clauses 1 to 12 do. The other showed whether the export
  arrives, as clauses 13 to 16 do. The ADR of the settings had `brood serve` take up a change of
  `telemetry.otlp` alone, and left the export alone where `--otlp` named the collector. They did
  not stand apart: the design revision of 2026-12-22 found that they had grown into one decision,
  and that they disagreed with the code. The code took up every key of the telemetry, and under
  `--otlp` held the collector fixed and still followed the protocol, the signals, and the interval
  of the file. On 2026-12-22 the maintainer chose one ADR for telemetry, by the code as it stood.
- **One ADR for telemetry and the settings together** — one record to read. The maintainer chose
  two on 2026-12-22: the file and its keys concern every start, telemetry only the export and the
  containers' variables.
- **A change of the file leaves the export alone while `--otlp` names the collector** — the flag
  would pin everything. The code follows the protocol, the signals, and the interval, and a switch
  of the dialog would otherwise do nothing with no word why.
- **End the old export before the new one begins** — no overlap. The last export of the old one
  can take 2 seconds, and the new one would wait for it.
- **`localhost` replaced by the engine's name of the host** — `host.containers.internal` of Podman,
  or `host.docker.internal` with a `host-gateway` entry of Docker. It needs no daemon. It differs
  by engine and by network, and reaches no collector that listens on `127.0.0.1` alone.
- **The address taken from the engine's network** — one field less. It guesses where the collector
  listens, and Podman, Docker, and a network of one's own each differ.
- **The port held as one of `hostPorts`** — the label `brood.host-ports` makes a start refuse an
  existing container whose ports changed, and a Git URL holds them only where its start allows
  them. The collector is the host user's own choice, so its own label keeps it apart.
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
- **The `OTEL_*` variables alone** — a service manager sets variables, and a maintainer at a
  terminal types a flag. The maintainer chose both.
- **OTLP encoded by Brood itself** — the protocol and its retries written again, where the SDK
  carries them.
- **The collector's own receivers of the engine** — they need the engine's socket. They know no
  Workspace, no Session, and nothing of Brood.
- **The variables at each process Brood starts, not in the container** — a change holds without a
  rebuild. A process that another one starts by `docker exec`, or a Feature's service, misses them,
  and the maintainer asked for variables of the container.
- **`OTEL_LOGS_EXPORT_INTERVAL` beside the interval of the metrics** — both intervals at one place.
  Only Claude Code reads it, so other software would ignore a setting that claims to hold for all.
- **Free text for any variable** — fewer keys. It could hold a token, which
  [API-settings-file-with-program-keys §5](API-settings-file-with-program-keys.md) forbids.
- **Git URLs left out** — the code of a stranger would not learn the address. The telemetry of
  exactly these Workspaces would miss, and the collector takes data without a token in any case.
- **The output of terminals** — a terminal echoes what is typed, passwords included. The
  maintainer declined it.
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
- OpenTelemetry, *Semantic conventions for container metrics* and *for process metrics* —
  <https://opentelemetry.io/docs/specs/semconv/system/>.
- Claude Code, *Monitoring*, the variables Claude Code reads —
  <https://code.claude.com/docs/en/monitoring-usage>.
- `crates/brood-api/src/telemetry.rs` and `crates/brood-core/src/settings.rs`, read on 2026-12-22
  for what the code does.

## Consequences

- Positive: one record holds what G-41 and G-42 ask of telemetry.
- Positive: a maintainer sees Brood and its Workspaces in the backends that watch the rest of the
  maintainer's systems, Claude Code's costs, tools, and waits included.
- Positive: a collector down or missing costs nothing but the data of that time.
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
- Negative / trade-offs: while telemetry is on, other software in the container that reads
  `OTEL_*` sends there too.
- Negative / trade-offs: a process Session shorter than about 2 seconds is not sent, unless the
  API ran it. A `brood serve` that restarts misses what was printed while it was down.
- Follow-ups: `https`, where a collector asks for it.

## Enforcement

Each test below cites this ADR with a `Verifies:` marker. Those of `brood serve` cite G-41 too,
and those of a container's variables G-42.

- In `crates/brood-api/src/telemetry.rs`, the module `tests` cites it for each of its tests:
  - `the_flag_names_the_collector_before_the_variable_and_the_variable_before_the_file`,
    `nothing_named_or_disabled_sends_nothing`, and `another_scheme_is_refused_by_name`, for
    clause 1;
  - `the_settings_choose_the_protocol_the_signals_and_the_interval`, which finds them unchanged by
    the variables of the host;
  - `each_protocol_sends_as_it_names`, `only_the_signals_switched_on_are_sent`, and
    `grpc_is_refused_outside_a_runtime_rather_than_failing_later`, for clause 3;
  - `no_export_begins_once_it_is_shut_down_and_each_pause_of_the_logs_is_known`.
- In `crates/brood-api/src/lines.rs`, the module `tests` cuts the engine's stream into lines.
- In `crates/brood-api/tests/api.rs`, each test starts `brood serve` with the fake Backend against
  a collector of the test's own:
  - `serve_sends_its_spans_the_metrics_and_the_logs_of_its_workspaces_to_the_collector`,
    `a_session_watched_for_the_export_keeps_its_exit_for_its_client`, and
    `a_headless_prompt_whose_client_left_is_sent_on`, for clauses 5 to 7;
  - `a_collector_out_of_reach_leaves_every_request_answered`, for clause 4;
  - `a_change_of_the_collector_holds_while_serve_runs` and
    `a_signal_or_the_protocol_changed_in_the_file_holds_within_seconds`, for clause 3. Each
    collector receives what came in its time, and every request in between is answered. A switch
    turned off in the file stops its signal. With a faulty file, the old export stays. With
    `--otlp`, the collector stays.
  - `a_line_written_in_each_of_two_pauses_within_seconds_arrives_once`,
    `no_line_written_across_a_short_pause_arrives_twice`,
    `a_line_held_back_by_a_pause_arrives_once_a_second_pause_begins_before_it_is_read_again`,
    `a_line_of_one_stream_timed_before_one_of_the_other_kept_before_it_arrives`, and
    `a_line_the_engine_keeps_in_parts_across_a_pause_sends_each_part_once`, which find each line of
    a Workspace's log once across pauses of the logs;
  - `a_line_the_engine_keeps_in_parts_is_sent_in_parts_without_the_engines_times`, which finds no
    time of the engine in what is sent;
  - `a_line_kept_while_a_read_ended_before_its_first_line_arrives`, which resumes a stream that
    ended while the container runs on, for clause 6;
  - `the_api_tells_whether_each_signal_reaches_the_collector`, for clauses 13 and 14. It finds a
    failure with a reason at a collector that refuses and at one out of reach. It finds no user or
    password in the answer, and the answer empty without a collector;
  - `the_next_container_gets_the_telemetrys_variables_once_it_is_on`, for clause 8;
  - `the_holder_holds_the_collectors_port_as_a_host_port`, a test of the daemon, for clause 9.
- The tests of clause 3 wait up to 20 seconds for a change to arrive. They do not decide the bound
  of 10 seconds, only that a change holds within seconds.
- In `crates/brood-core/src/settings.rs`:
  - `a_workspace_gets_the_variables_of_the_telemetry_only_while_it_is_on`, which compares the whole
    of a container's variables with the settings;
  - `no_variable_of_the_host_sets_the_protocol_the_signals_or_claude_codes_keys`;
  - `the_collector_is_named_by_the_flag_the_variable_and_the_file_and_only_over_http`;
  - `a_container_reaches_a_collector_of_the_hosts_loopback_at_its_own_localhost`, for clause 9;
  - `the_telemetry_takes_no_secret_and_no_wrong_value`.
- In `crates/brood-core/src/workspace.rs`:
  - `a_new_container_gets_the_telemetrys_variables_but_those_its_definition_sets`;
  - `the_collectors_port_is_labelled_where_the_container_reaches_it_by_brood`.
- `the_time_of_a_followed_line_is_read_as_the_engines_write_it`, in `crates/brood-core/src/lib.rs`,
  decides how the engine's time of a line is read.
- In `crates/brood-api/tests/page/mod.rs`:
  - `the_telemetry_of_the_workspaces_is_set_apart_from_that_of_claude_code`, for clause 10;
  - `the_telemetry_section_tells_whether_each_signal_arrives`, for clause 15.
- In `crates/brood-cli/tests/settings.rs`, `settings_are_listed_set_and_taken_back` cites it for
  `claude.telemetryLogInterval`.

**Not mechanically decidable:** that a follower goes on from the start of the pause, in whole
seconds, where the engine gives no time. The tests of a pause give each line its time, and no test
pauses a log without times.
