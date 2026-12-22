# OPS-telemetry-export-status-shown: The API and the web UI show whether brood serve's telemetry reaches the collector

- **Status:** ⚪ superseded by [OPS-one-collector-shown-per-signal](OPS-one-collector-shown-per-signal.md)
- **Date:** 2026-12-20
- **Deciders:** Brood maintainers
- **Applies to:** `crates/brood-api/`, the telemetry endpoint of the API, and the section *Telemetry* of the settings in the web UI

## Context

`brood serve` drops what does not reach the collector, and prints nothing
([OPS-telemetry-of-serve-and-workspaces §3](OPS-telemetry-of-serve-and-workspaces.md)). So a wrong
address, a collector that is down, and an export that is off all look alike: no data (G-30). On
2026-12-20 the maintainer asked to see whether the export runs.

The exporter of each signal returns an error for each batch that fails. Until now, Brood ignores it.

## Decision

We will keep the outcome of the last exports in `brood serve`, and show it by the API and in the web
UI.

1. **Endpoint.** `GET /api/v1/telemetry` must answer whether the export is on and what named the
   collector: `--otlp`, a variable, or the file of the settings.
2. **Each signal.** For the metrics, the logs, and the traces, the answer must hold these:
   - the URL the signal goes to, without a user or a password, or `null` where it is not sent;
   - the time of the last export that arrived, or `null`;
   - the time and the reason of the last one that failed, or `null`.
3. **Web UI.** The section *Telemetry* must show one line for each signal. It must tell apart *off*,
   *nothing sent yet*, *arrives*, and *fails*, the last with its reason. The last export of a signal
   decides between *arrives* and *fails*.
4. **Still no error.** A failed export must neither print a line nor fail a request. Brood must not
   send the status to the collector.
5. **In memory.** `brood serve` must keep the status in memory alone, and begin anew with each
   collector.

**Out of scope:**

- whether the software in a Workspace reaches the collector;
- a probe sent only to test the address;
- a count of what was dropped.

## Latitude

None.

## Alternatives considered

- **Print the first failure of `brood serve`** — no endpoint. Whoever uses the web UI does not see
  the terminal, and an earlier decision keeps it quiet.
- **A button that sends a test** — an answer at once. It tells of one moment, and the exports
  themselves tell the same within a minute.
- **The SDK's internal logs** — no code of our own. They print to the terminal and name no state.

## Sources / Prior art

- The traits `SpanExporter`, `LogExporter`, and `PushMetricExporter` of `opentelemetry_sdk` 0.33.1.
  Each returns the outcome of an export, so a wrapper can keep it. Read in the crate's sources on
  2026-12-20.

## Consequences

- Positive: a wrong address shows where the user enters it.
- Negative / trade-offs: the metrics go out once a minute by default, so their line can say *nothing
  sent yet* for that long. Traces go out only once there is a request.
- Negative / trade-offs: the reason is the exporter's own text, which a new version can change.
- Follow-ups: none.

## Enforcement

Each test cites this ADR with a `Verifies:` marker.

- A test of the API in `crates/brood-api/tests/api.rs` finds each signal as arrived at a collector
  of its own. It finds a failure with a reason at one that refuses and at one out of reach.
- The same test finds no user or password in the answer, and finds it empty without a collector.
- A test of the page in `crates/brood-api/tests/page/mod.rs` finds the four states in the section.
