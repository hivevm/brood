//! The export of `brood serve`'s own and its Workspaces' metrics, logs, and traces to a collector
//! over OTLP/HTTP (OPS-serve-exports-telemetry-over-otlp). Nothing here fails a request: an
//! export that does not arrive is dropped by the SDK's threads, and the SDK is built without its
//! internal logs, so nothing is printed.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use brood_core::Usage;
use opentelemetry::KeyValue;
pub use opentelemetry::logs::AnyValue;
pub use opentelemetry::logs::Severity;
use opentelemetry::logs::{LogRecord as _, Logger as _, LoggerProvider as _};
use opentelemetry::metrics::MeterProvider as _;
use opentelemetry::trace::{Span as _, Status, Tracer as _, TracerProvider as _};
use opentelemetry_otlp::WithExportConfig as _;
use opentelemetry_sdk::Resource;
use opentelemetry_sdk::logs::{SdkLogger, SdkLoggerProvider};
use opentelemetry_sdk::metrics::SdkMeterProvider;
use opentelemetry_sdk::trace::{SdkTracer, SdkTracerProvider};

use crate::usage::ProcessUsage;

/// How long `brood serve` waits for the last export at its end (§3).
const LAST_EXPORT: Duration = Duration::from_secs(2);
/// The longest line sent as one record; a longer one is cut into parts.
const MAX_LINE: usize = 16 * 1024;

/// Where each signal goes, and how often the metrics are read (§1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Collector {
    /// The URL of the traces, such as `http://localhost:4318/v1/traces`; `None` sends none.
    pub traces: Option<String>,
    /// The URL of the metrics; `None` sends none.
    pub metrics: Option<String>,
    /// The URL of the logs; `None` sends none.
    pub logs: Option<String>,
    /// The interval of the metrics: `OTEL_METRIC_EXPORT_INTERVAL`, 60 seconds by default.
    pub interval: Duration,
}

/// The collector `--otlp <url>` names, or the `OTEL_*` variables of `env` name; `None` where
/// neither names one or `OTEL_SDK_DISABLED` is `true`. A URL that is not `http`, or a protocol
/// other than `http/protobuf`, is refused by name (§1, §2).
pub fn collector(
    flag: Option<&str>,
    env: &dyn Fn(&str) -> Option<String>,
) -> Result<Option<Collector>, String> {
    let set = |name: &str| env(name).filter(|v| !v.trim().is_empty());
    if set("OTEL_SDK_DISABLED").is_some_and(|v| v.trim().eq_ignore_ascii_case("true")) {
        return Ok(None);
    }
    let base = |url: &str, signal: &str| format!("{}/v1/{signal}", url.trim_end_matches('/'));
    let endpoint = |signal: &str| -> Result<Option<String>, String> {
        let upper = signal.to_ascii_uppercase();
        let (named, from, path) = if let Some(flag) = flag {
            (flag.to_string(), "--otlp".to_string(), true)
        } else if let Some(url) = set(&format!("OTEL_EXPORTER_OTLP_{upper}_ENDPOINT")) {
            (url, format!("OTEL_EXPORTER_OTLP_{upper}_ENDPOINT"), false)
        } else if let Some(url) = set("OTEL_EXPORTER_OTLP_ENDPOINT") {
            (url, "OTEL_EXPORTER_OTLP_ENDPOINT".to_string(), true)
        } else {
            return Ok(None);
        };
        // The protocol counts only where the variables name the collector; `--otlp` names the
        // transport itself.
        if flag.is_none() {
            for name in [
                format!("OTEL_EXPORTER_OTLP_{upper}_PROTOCOL"),
                "OTEL_EXPORTER_OTLP_PROTOCOL".to_string(),
            ] {
                if let Some(protocol) = set(&name) {
                    if protocol.trim() != "http/protobuf" {
                        return Err(format!(
                            "{name} is '{protocol}'; brood serve sends over http/protobuf alone"
                        ));
                    }
                    break;
                }
            }
        }
        let named = named.trim();
        if !named
            .get(..7)
            .is_some_and(|s| s.eq_ignore_ascii_case("http://"))
        {
            return Err(format!(
                "{from} names '{named}'; brood serve sends to an http:// URL alone"
            ));
        }
        let url = if path {
            base(named, signal)
        } else {
            named.to_string()
        };
        Ok(Some(url))
    };
    let traces = endpoint("traces")?;
    let metrics = endpoint("metrics")?;
    let logs = endpoint("logs")?;
    if traces.is_none() && metrics.is_none() && logs.is_none() {
        return Ok(None);
    }
    let interval = set("OTEL_METRIC_EXPORT_INTERVAL")
        .and_then(|ms| ms.trim().parse::<u64>().ok())
        .filter(|ms| *ms > 0)
        .map_or(Duration::from_secs(60), Duration::from_millis);
    Ok(Some(Collector {
        traces,
        metrics,
        logs,
        interval,
    }))
}

/// What the metrics read at each interval: each running Workspace's count, and Brood's own
/// processes.
#[derive(Clone, Debug, Default)]
pub struct Counts {
    /// Each running Workspace's name, container, and count.
    pub workspaces: Vec<(String, String, Usage)>,
    /// `brood serve` and the brood daemon, by the name `brood.process` carries.
    pub processes: Vec<(&'static str, ProcessUsage)>,
}

/// The export of one `brood serve`.
pub struct Telemetry {
    traces: Option<SdkTracerProvider>,
    metrics: Option<SdkMeterProvider>,
    logs: Option<SdkLoggerProvider>,
    tracer: Option<SdkTracer>,
    logger: Option<SdkLogger>,
    counts: Arc<Mutex<Counts>>,
    /// How often the counts are read.
    pub interval: Duration,
    /// The process Sessions whose output `brood serve` sends itself, by container and id.
    own: Mutex<std::collections::HashSet<(String, u64)>>,
}

impl Telemetry {
    /// Starts the export to `collector`. It fails only where an exporter cannot be built, never
    /// for a collector out of reach.
    pub fn start(collector: &Collector) -> Result<Arc<Self>, String> {
        let resource = resource();
        let failed = |e: opentelemetry_otlp::ExporterBuildError| e.to_string();
        let traces = match &collector.traces {
            Some(url) => {
                let exporter = opentelemetry_otlp::SpanExporter::builder()
                    .with_http()
                    .with_endpoint(url)
                    .build()
                    .map_err(failed)?;
                Some(
                    SdkTracerProvider::builder()
                        .with_resource(resource.clone())
                        .with_batch_exporter(exporter)
                        .build(),
                )
            }
            None => None,
        };
        let logs = match &collector.logs {
            Some(url) => {
                let exporter = opentelemetry_otlp::LogExporter::builder()
                    .with_http()
                    .with_endpoint(url)
                    .build()
                    .map_err(failed)?;
                Some(
                    SdkLoggerProvider::builder()
                        .with_resource(resource.clone())
                        .with_batch_exporter(exporter)
                        .build(),
                )
            }
            None => None,
        };
        let counts = Arc::new(Mutex::new(Counts::default()));
        let metrics = match &collector.metrics {
            Some(url) => {
                let exporter = opentelemetry_otlp::MetricExporter::builder()
                    .with_http()
                    .with_endpoint(url)
                    .build()
                    .map_err(failed)?;
                let reader = opentelemetry_sdk::metrics::PeriodicReader::builder(exporter)
                    .with_interval(collector.interval)
                    .build();
                let provider = SdkMeterProvider::builder()
                    .with_resource(resource)
                    .with_reader(reader)
                    .build();
                instruments(&provider, &counts);
                Some(provider)
            }
            None => None,
        };
        Ok(Arc::new(Self {
            tracer: traces.as_ref().map(|p| p.tracer("brood")),
            logger: logs.as_ref().map(|p| p.logger("brood")),
            traces,
            metrics,
            logs,
            counts,
            interval: collector.interval,
            own: Mutex::default(),
        }))
    }

    /// Whether the counts are read, as metrics are sent.
    pub fn counts_wanted(&self) -> bool {
        self.metrics.is_some()
    }

    /// Whether logs are sent.
    pub fn logs_wanted(&self) -> bool {
        self.logger.is_some()
    }

    /// Sets the counts the next export of the metrics reads.
    pub fn set_counts(&self, counts: Counts) {
        *self.counts.lock().unwrap() = counts;
    }

    /// Sends a record of `body` with `attributes`; `severity` where it is known.
    pub fn log(
        &self,
        severity: Option<Severity>,
        body: &str,
        attributes: Vec<(&'static str, AnyValue)>,
    ) {
        let Some(logger) = &self.logger else { return };
        let mut record = logger.create_log_record();
        record.set_timestamp(std::time::SystemTime::now());
        if let Some(severity) = severity {
            record.set_severity_number(severity);
            record.set_severity_text(severity.name());
        }
        record.set_body(AnyValue::from(body.to_string()));
        record.add_attributes(attributes);
        logger.emit(record);
    }

    /// A message `brood serve` prints itself, sent as a record as well (§5).
    pub fn message(&self, severity: Severity, text: &str) {
        self.log(Some(severity), text, Vec::new());
    }

    /// A span named `name` that ends when the returned value goes; `None` where no traces are
    /// sent.
    pub fn span(
        &self,
        name: String,
        kind: opentelemetry::trace::SpanKind,
        attributes: Vec<KeyValue>,
    ) -> Option<Trace> {
        let tracer = self.tracer.as_ref()?;
        let span = tracer
            .span_builder(name)
            .with_kind(kind)
            .with_attributes(attributes)
            .start(tracer);
        Some(Trace(Mutex::new(span)))
    }

    /// Marks the process Session `id` of `container` as one whose output `brood serve` sends
    /// itself, so that the watcher of Sessions passes it by. Returns whether it was new.
    pub fn claim(&self, container: &str, id: u64) -> bool {
        self.own.lock().unwrap().insert((container.to_string(), id))
    }

    /// Releases the Session `id` of `container` once its exit was sent; the server drops it then.
    pub fn release(&self, container: &str, id: u64) {
        self.own
            .lock()
            .unwrap()
            .remove(&(container.to_string(), id));
    }

    /// Forgets the Sessions of `container` claimed so far: its Brood Server is gone, and one
    /// started again numbers its Sessions anew.
    pub fn forget(&self, container: &str) {
        self.own.lock().unwrap().retain(|(c, _)| c != container);
    }

    /// Sends what is queued, waiting for it in this thread.
    pub fn flush(&self) {
        if let Some(p) = &self.traces {
            let _ = p.force_flush();
        }
        if let Some(p) = &self.logs {
            let _ = p.force_flush();
        }
        if let Some(p) = &self.metrics {
            let _ = p.force_flush();
        }
    }

    /// Ends the export, waiting at most 2 seconds for the last of it (§3).
    ///
    /// The shutdowns run on a thread of their own, which the process does not wait for once the
    /// 2 seconds are over: the SDK's reader of metrics waits longer than the timeout it is given.
    pub async fn shutdown(self: Arc<Self>) {
        let (done, ended) = tokio::sync::oneshot::channel();
        let spawned = std::thread::Builder::new()
            .name("brood-telemetry-end".into())
            .spawn(move || {
                // The three at once, so that each has the whole bound.
                std::thread::scope(|scope| {
                    if let Some(p) = &self.traces {
                        scope.spawn(|| p.shutdown_with_timeout(LAST_EXPORT));
                    }
                    if let Some(p) = &self.logs {
                        scope.spawn(|| p.shutdown_with_timeout(LAST_EXPORT));
                    }
                    if let Some(p) = &self.metrics {
                        scope.spawn(|| p.shutdown_with_timeout(LAST_EXPORT));
                    }
                });
                let _ = done.send(());
            });
        if spawned.is_ok() {
            let _ = tokio::time::timeout(LAST_EXPORT, ended).await;
        }
    }
}

/// A span that has begun; it ends when it goes.
pub struct Trace(Mutex<opentelemetry_sdk::trace::Span>);

impl Trace {
    /// Adds the event `name`.
    pub fn event(&self, name: &'static str) {
        self.0.lock().unwrap().add_event(name, Vec::new());
    }

    /// Sets an attribute of the span.
    pub fn set(&self, attribute: KeyValue) {
        self.0.lock().unwrap().set_attribute(attribute);
    }

    /// Marks the span as failed with `message`.
    pub fn fail(&self, message: String) {
        self.0.lock().unwrap().set_status(Status::error(message));
    }
}

impl Drop for Trace {
    fn drop(&mut self) {
        self.0.lock().unwrap().end();
    }
}

/// The resource of `brood serve`: `service.name` from `OTEL_SERVICE_NAME`, or `brood`; the
/// version; and what `OTEL_RESOURCE_ATTRIBUTES` adds.
fn resource() -> Resource {
    let named = std::env::var("OTEL_SERVICE_NAME").is_ok_and(|n| !n.trim().is_empty())
        || std::env::var("OTEL_RESOURCE_ATTRIBUTES").is_ok_and(|a| {
            a.split(',')
                .any(|pair| pair.trim_start().starts_with("service.name="))
        });
    let builder = Resource::builder()
        .with_attribute(KeyValue::new("service.version", env!("CARGO_PKG_VERSION")));
    if named {
        builder.build()
    } else {
        builder.with_service_name("brood").build()
    }
}

/// The metrics of §4, each read from the counts at each export.
fn instruments(provider: &SdkMeterProvider, counts: &Arc<Mutex<Counts>>) {
    let meter = provider.meter("brood");
    let of = |w: &(String, String, Usage)| {
        vec![
            KeyValue::new("container.id", w.1.clone()),
            KeyValue::new("brood.workspace.name", w.0.clone()),
        ]
    };
    let read = counts.clone();
    meter
        .f64_observable_gauge("container.cpu.usage")
        .with_unit("{cpu}")
        .with_description("The CPUs a Workspace keeps busy, as the engine counts them")
        .with_callback(move |observe| {
            for w in &read.lock().unwrap().workspaces {
                if let Some(percent) = w.2.cpu_percent {
                    observe.observe(percent / 100.0, &of(w));
                }
            }
        })
        .build();
    type Pick = fn(&Usage) -> Option<u64>;
    let gauges: [(&'static str, Pick); 3] = [
        ("container.memory.usage", |u| u.memory),
        ("brood.container.memory.limit", |u| u.memory_limit),
        ("brood.container.pids", |u| u.pids),
    ];
    for (name, pick) in gauges {
        let read = counts.clone();
        meter
            .u64_observable_gauge(name)
            .with_unit(if name.ends_with("pids") {
                "{process}"
            } else {
                "By"
            })
            .with_callback(move |observe| {
                for w in &read.lock().unwrap().workspaces {
                    if let Some(value) = pick(&w.2) {
                        observe.observe(value, &of(w));
                    }
                }
            })
            .build();
    }
    type Pair = fn(&Usage) -> [(&'static str, Option<u64>); 2];
    let counters: [(&'static str, &'static str, Pair); 2] = [
        ("container.network.io", "network.io.direction", |u| {
            [("receive", u.net_rx), ("transmit", u.net_tx)]
        }),
        ("container.disk.io", "disk.io.direction", |u| {
            [("read", u.block_read), ("write", u.block_write)]
        }),
    ];
    for (name, key, pair) in counters {
        let read = counts.clone();
        meter
            .u64_observable_counter(name)
            .with_unit("By")
            .with_callback(move |observe| {
                for w in &read.lock().unwrap().workspaces {
                    for (direction, value) in pair(&w.2) {
                        if let Some(value) = value {
                            let mut attributes = of(w);
                            attributes.push(KeyValue::new(key, direction));
                            observe.observe(value, &attributes);
                        }
                    }
                }
            })
            .build();
    }
    let process = |p: &(&'static str, ProcessUsage)| {
        vec![
            KeyValue::new("process.pid", i64::from(p.1.pid)),
            KeyValue::new("brood.process", p.0),
        ]
    };
    let read = counts.clone();
    meter
        .u64_observable_gauge("process.memory.usage")
        .with_unit("By")
        .with_callback(move |observe| {
            for p in &read.lock().unwrap().processes {
                if let Some(memory) = p.1.memory {
                    observe.observe(memory, &process(p));
                }
            }
        })
        .build();
    let read = counts.clone();
    meter
        .f64_observable_counter("process.cpu.time")
        .with_unit("s")
        .with_callback(move |observe| {
            for p in &read.lock().unwrap().processes {
                if let Some(seconds) = p.1.cpu_seconds {
                    observe.observe(seconds, &process(p));
                }
            }
        })
        .build();
}

/// Cuts what a stream writes into lines, each without its end; a line longer than 16 KiB is
/// cut into parts.
#[derive(Default)]
pub struct Lines(Vec<u8>);

impl Lines {
    /// The lines `bytes` completes.
    pub fn push(&mut self, bytes: &[u8]) -> Vec<String> {
        self.0.extend_from_slice(bytes);
        let mut lines = Vec::new();
        while let Some(end) = self.0.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = self.0.drain(..=end).collect();
            lines.push(text(&line[..line.len() - 1]));
        }
        while self.0.len() >= MAX_LINE {
            let part: Vec<u8> = self.0.drain(..MAX_LINE).collect();
            lines.push(text(&part));
        }
        lines
    }

    /// The rest, where the stream ended within a line.
    pub fn rest(&mut self) -> Option<String> {
        (!self.0.is_empty()).then(|| text(&std::mem::take(&mut self.0)))
    }
}

/// `source` without the user and password a URL can carry, as `https://user:token@host/…` does.
pub fn without_userinfo(source: &str) -> String {
    let Some((scheme, rest)) = source.split_once("://") else {
        return source.to_string();
    };
    let authority_end = rest.find('/').unwrap_or(rest.len());
    match rest[..authority_end].rfind('@') {
        Some(at) => format!("{scheme}://{}", &rest[at + 1..]),
        None => source.to_string(),
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes.strip_suffix(b"\r").unwrap_or(bytes)).into_owned()
}

#[cfg(test)]
mod tests {
    //! Verifies: OPS-serve-exports-telemetry-over-otlp G-30
    use super::*;

    fn env(pairs: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
        move |name| {
            pairs
                .iter()
                .find(|(k, _)| *k == name)
                .map(|(_, v)| v.to_string())
        }
    }

    #[test]
    fn the_flag_names_the_collector_before_the_variables() {
        let vars = env(&[("OTEL_EXPORTER_OTLP_ENDPOINT", "http://other:4318")]);
        let c = collector(Some("http://localhost:4318/"), &vars)
            .unwrap()
            .unwrap();
        assert_eq!(c.traces.as_deref(), Some("http://localhost:4318/v1/traces"));
        assert_eq!(
            c.metrics.as_deref(),
            Some("http://localhost:4318/v1/metrics")
        );
        assert_eq!(c.logs.as_deref(), Some("http://localhost:4318/v1/logs"));
        assert_eq!(c.interval, Duration::from_secs(60));
    }

    #[test]
    fn the_variables_name_the_collector_and_each_signal_on_its_own() {
        let vars = env(&[
            ("OTEL_EXPORTER_OTLP_ENDPOINT", "http://collector:4318"),
            ("OTEL_EXPORTER_OTLP_LOGS_ENDPOINT", "http://logs:9000/in"),
            ("OTEL_METRIC_EXPORT_INTERVAL", "5000"),
        ]);
        let c = collector(None, &vars).unwrap().unwrap();
        assert_eq!(c.traces.as_deref(), Some("http://collector:4318/v1/traces"));
        assert_eq!(c.logs.as_deref(), Some("http://logs:9000/in"));
        assert_eq!(c.interval, Duration::from_secs(5));
        // Only the logs.
        let vars = env(&[("OTEL_EXPORTER_OTLP_LOGS_ENDPOINT", "http://logs:9000/in")]);
        let c = collector(None, &vars).unwrap().unwrap();
        assert_eq!((c.traces, c.metrics), (None, None));
    }

    #[test]
    fn nothing_named_or_disabled_sends_nothing() {
        assert_eq!(collector(None, &env(&[])).unwrap(), None);
        let vars = env(&[
            ("OTEL_SDK_DISABLED", "true"),
            ("OTEL_EXPORTER_OTLP_ENDPOINT", "http://collector:4318"),
        ]);
        assert_eq!(collector(Some("http://x:4318"), &vars).unwrap(), None);
    }

    #[test]
    fn another_scheme_or_protocol_is_refused_by_name() {
        let error = collector(Some("https://collector:4318"), &env(&[])).unwrap_err();
        assert!(
            error.contains("--otlp") && error.contains("http://"),
            "{error}"
        );
        let vars = env(&[
            ("OTEL_EXPORTER_OTLP_ENDPOINT", "http://collector:4317"),
            ("OTEL_EXPORTER_OTLP_PROTOCOL", "grpc"),
        ]);
        let error = collector(None, &vars).unwrap_err();
        assert!(error.contains("OTEL_EXPORTER_OTLP_PROTOCOL"), "{error}");
    }

    #[test]
    fn a_protocol_variable_counts_only_where_the_variables_name_the_collector() {
        // Claude Code's own export often sets a protocol without a collector for brood.
        let vars = env(&[("OTEL_EXPORTER_OTLP_PROTOCOL", "grpc")]);
        assert_eq!(collector(None, &vars).unwrap(), None);
        assert!(
            collector(Some("HTTP://localhost:4318"), &vars)
                .unwrap()
                .is_some()
        );
        // The signal's own protocol comes first.
        let vars = env(&[
            ("OTEL_EXPORTER_OTLP_ENDPOINT", "http://collector:4318"),
            ("OTEL_EXPORTER_OTLP_PROTOCOL", "grpc"),
            ("OTEL_EXPORTER_OTLP_TRACES_PROTOCOL", "http/protobuf"),
            ("OTEL_EXPORTER_OTLP_METRICS_PROTOCOL", "http/protobuf"),
            ("OTEL_EXPORTER_OTLP_LOGS_PROTOCOL", "http/protobuf"),
        ]);
        assert!(collector(None, &vars).unwrap().is_some());
    }

    #[test]
    fn a_source_is_sent_without_its_user_and_password() {
        assert_eq!(
            without_userinfo("https://me:ghp_secret@github.com/a/b.git"),
            "https://github.com/a/b.git"
        );
        assert_eq!(without_userinfo("/home/me/src/app"), "/home/me/src/app");
        assert_eq!(
            without_userinfo("https://github.com/a/b@c.git"),
            "https://github.com/a/b@c.git"
        );
    }

    #[test]
    fn a_stream_is_cut_into_lines_without_their_ends() {
        let mut lines = Lines::default();
        assert_eq!(lines.push(b"one\r\ntw"), ["one"]);
        assert_eq!(lines.push(b"o\nthree"), ["two"]);
        assert_eq!(lines.rest().as_deref(), Some("three"));
        assert_eq!(lines.rest(), None);
        let long = vec![b'x'; MAX_LINE + 1];
        assert_eq!(lines.push(&long).len(), 1);
        assert_eq!(lines.rest().map(|r| r.len()), Some(1));
    }
}
