//! The export of `brood serve`'s own and its Workspaces' metrics, logs, and traces to a collector
//! over OTLP/HTTP (OPS-telemetry-of-serve-and-workspaces). Nothing here fails a request: an
//! export that does not arrive is dropped by the SDK's threads, and the SDK is built without its
//! internal logs, so nothing is printed.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use brood_core::Usage;
use opentelemetry::KeyValue;
pub use opentelemetry::logs::AnyValue;
pub use opentelemetry::logs::Severity;
use opentelemetry::logs::{LogRecord as _, Logger as _, LoggerProvider as _};
use opentelemetry::metrics::MeterProvider as _;
use opentelemetry::trace::{Span as _, Status, Tracer as _, TracerProvider as _};
use opentelemetry_otlp::WithExportConfig as _;
use opentelemetry_sdk::Resource;
use opentelemetry_sdk::error::OTelSdkResult;
use opentelemetry_sdk::logs::{LogBatch, LogExporter, SdkLogger, SdkLoggerProvider};
use opentelemetry_sdk::metrics::data::ResourceMetrics;
use opentelemetry_sdk::metrics::exporter::PushMetricExporter;
use opentelemetry_sdk::metrics::{SdkMeterProvider, Temporality};
use opentelemetry_sdk::trace::{SdkTracer, SdkTracerProvider, SpanData, SpanExporter};

use crate::usage::ProcessUsage;

/// How long `brood serve` waits for the last export at its end (§3).
const LAST_EXPORT: Duration = Duration::from_secs(2);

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

/// What became of the exports of one signal (OPS-telemetry-export-status-shown §2).
#[derive(Clone, Debug, Default)]
pub struct Outcome {
    /// When the last one arrived.
    pub arrived: Option<SystemTime>,
    /// When the last one that failed did, and why.
    pub failed: Option<(SystemTime, String)>,
    /// Whether the last one of all failed.
    pub fails: bool,
}

/// An exporter of the SDK whose outcomes are kept.
#[derive(Debug)]
struct Watched<E> {
    inner: E,
    outcome: Arc<Mutex<Outcome>>,
}

impl<E> Watched<E> {
    fn keep(&self, result: OTelSdkResult) -> OTelSdkResult {
        let mut outcome = self.outcome.lock().unwrap();
        outcome.fails = result.is_err();
        match &result {
            Ok(()) => outcome.arrived = Some(SystemTime::now()),
            Err(e) => outcome.failed = Some((SystemTime::now(), e.to_string())),
        }
        result
    }
}

impl<E: SpanExporter> SpanExporter for Watched<E> {
    async fn export(&self, batch: Vec<SpanData>) -> OTelSdkResult {
        self.keep(self.inner.export(batch).await)
    }
    fn shutdown_with_timeout(&self, timeout: Duration) -> OTelSdkResult {
        self.inner.shutdown_with_timeout(timeout)
    }
    fn force_flush(&self) -> OTelSdkResult {
        self.inner.force_flush()
    }
    fn set_resource(&mut self, resource: &Resource) {
        self.inner.set_resource(resource);
    }
}

impl<E: LogExporter> LogExporter for Watched<E> {
    async fn export(&self, batch: LogBatch<'_>) -> OTelSdkResult {
        self.keep(self.inner.export(batch).await)
    }
    fn shutdown_with_timeout(&self, timeout: Duration) -> OTelSdkResult {
        self.inner.shutdown_with_timeout(timeout)
    }
    fn event_enabled(&self, level: Severity, target: &str, name: Option<&str>) -> bool {
        self.inner.event_enabled(level, target, name)
    }
    fn set_resource(&mut self, resource: &Resource) {
        self.inner.set_resource(resource);
    }
}

impl<E: PushMetricExporter> PushMetricExporter for Watched<E> {
    async fn export(&self, metrics: &ResourceMetrics) -> OTelSdkResult {
        self.keep(self.inner.export(metrics).await)
    }
    fn force_flush(&self) -> OTelSdkResult {
        self.inner.force_flush()
    }
    fn shutdown_with_timeout(&self, timeout: Duration) -> OTelSdkResult {
        self.inner.shutdown_with_timeout(timeout)
    }
    fn temporality(&self) -> Temporality {
        self.inner.temporality()
    }
}

/// The export to one collector, and what became of each signal.
struct Export {
    collector: Collector,
    traces: Option<SdkTracerProvider>,
    metrics: Option<SdkMeterProvider>,
    logs: Option<SdkLoggerProvider>,
    tracer: Option<SdkTracer>,
    logger: Option<SdkLogger>,
    of_traces: Arc<Mutex<Outcome>>,
    of_metrics: Arc<Mutex<Outcome>>,
    of_logs: Arc<Mutex<Outcome>>,
}

impl Export {
    /// It fails only where an exporter cannot be built, never for a collector out of reach.
    fn start(collector: Collector, counts: &Arc<Mutex<Counts>>) -> Result<Self, String> {
        let resource = resource();
        let failed = |e: opentelemetry_otlp::ExporterBuildError| e.to_string();
        let (of_traces, of_metrics, of_logs) = Default::default();
        let traces = match &collector.traces {
            Some(url) => {
                let inner = opentelemetry_otlp::SpanExporter::builder()
                    .with_http()
                    .with_endpoint(url)
                    .build()
                    .map_err(failed)?;
                let outcome = Arc::clone(&of_traces);
                Some(
                    SdkTracerProvider::builder()
                        .with_resource(resource.clone())
                        .with_batch_exporter(Watched { inner, outcome })
                        .build(),
                )
            }
            None => None,
        };
        let logs = match &collector.logs {
            Some(url) => {
                let inner = opentelemetry_otlp::LogExporter::builder()
                    .with_http()
                    .with_endpoint(url)
                    .build()
                    .map_err(failed)?;
                let outcome = Arc::clone(&of_logs);
                Some(
                    SdkLoggerProvider::builder()
                        .with_resource(resource.clone())
                        .with_batch_exporter(Watched { inner, outcome })
                        .build(),
                )
            }
            None => None,
        };
        let metrics = match &collector.metrics {
            Some(url) => {
                let inner = opentelemetry_otlp::MetricExporter::builder()
                    .with_http()
                    .with_endpoint(url)
                    .build()
                    .map_err(failed)?;
                let outcome = Arc::clone(&of_metrics);
                let exporter = Watched { inner, outcome };
                let reader = opentelemetry_sdk::metrics::PeriodicReader::builder(exporter)
                    .with_interval(collector.interval)
                    .build();
                let provider = SdkMeterProvider::builder()
                    .with_resource(resource)
                    .with_reader(reader)
                    .build();
                instruments(&provider, counts);
                Some(provider)
            }
            None => None,
        };
        Ok(Self {
            collector,
            tracer: traces.as_ref().map(|p| p.tracer("brood")),
            logger: logs.as_ref().map(|p| p.logger("brood")),
            traces,
            metrics,
            logs,
            of_traces,
            of_metrics,
            of_logs,
        })
    }

    /// Ends it, waiting at most 2 seconds for the last of it. It takes a thread of its own.
    fn end(self) {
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
    }
}

/// The telemetry of one `brood serve`: the export it has now, or none. What sends asks it each
/// time, so that the export can change while `brood serve` runs
/// (API-settings-hold-without-restart §9).
#[derive(Default)]
pub struct Telemetry {
    export: RwLock<Option<Export>>,
    counts: Arc<Mutex<Counts>>,
    /// The process Sessions whose output `brood serve` sends itself, by container and id.
    own: Mutex<std::collections::HashSet<(String, u64)>>,
    quiet: Mutex<Quiet>,
    /// Whether `brood serve` ends, after which no export begins.
    over: AtomicBool,
}

/// How often the logs went from sent to not sent, and when they last did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Quiet {
    times: u64,
    /// In seconds since the Unix epoch.
    pub since: Option<u64>,
}

/// The seconds since the Unix epoch at `at`.
pub(crate) fn seconds(at: SystemTime) -> u64 {
    at.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl Telemetry {
    /// Exports to `collector` from now on, or nowhere, and ends the export before, which sends
    /// what it has queued beside the new one. Where `collector` is the one it has, or no exporter
    /// can be built for it, everything stays. So it does once `shutdown` was called.
    pub fn turn(&self, collector: Option<Collector>) -> Result<(), String> {
        if self.with(|export| Some(&export.collector) == collector.as_ref()) == Some(true) {
            return Ok(());
        }
        if self.over.load(Ordering::SeqCst) {
            return Ok(());
        }
        let next = collector.map(|c| Export::start(c, &self.counts));
        let next = next.transpose()?;
        let before = {
            let mut export = self.export.write().unwrap();
            // Read under the lock, which `shutdown` takes after it is over.
            if self.over.load(Ordering::SeqCst) {
                next
            } else {
                let sends = |export: &Option<Export>| {
                    let logger = export.as_ref().map(|e| e.logger.is_some());
                    logger == Some(true)
                };
                if sends(&export) && !sends(&next) {
                    let mut quiet = self.quiet.lock().unwrap();
                    quiet.times += 1;
                    quiet.since = Some(seconds(SystemTime::now()));
                }
                std::mem::replace(&mut *export, next)
            }
        };
        if let Some(before) = before {
            let _ = std::thread::Builder::new()
                .name("brood-telemetry-end".into())
                .spawn(move || before.end());
        }
        Ok(())
    }

    /// What `read` makes of the export there is.
    fn with<T>(&self, read: impl FnOnce(&Export) -> T) -> Option<T> {
        self.export.read().unwrap().as_ref().map(read)
    }

    /// Whether the counts are read, as metrics are sent.
    pub fn counts_wanted(&self) -> bool {
        self.with(|export| export.metrics.is_some()) == Some(true)
    }

    /// Whether logs are sent.
    pub fn logs_wanted(&self) -> bool {
        self.with(|export| export.logger.is_some()) == Some(true)
    }

    /// When the logs were last not sent any more.
    pub(crate) fn quiet(&self) -> Quiet {
        *self.quiet.lock().unwrap()
    }

    /// How often the metrics are sent, where they are.
    pub fn interval(&self) -> Option<Duration> {
        self.with(|export| export.collector.interval)
    }

    /// Each signal as the API shows it: its state, its URL, and its last exports
    /// (OPS-telemetry-export-status-shown §2).
    pub fn status(&self) -> serde_json::Value {
        let off = || signal(None, &Mutex::default());
        self.with(|export| {
            let Export { collector: c, .. } = export;
            serde_json::json!({
                "metrics": signal(c.metrics.as_deref(), &export.of_metrics),
                "logs": signal(c.logs.as_deref(), &export.of_logs),
                "traces": signal(c.traces.as_deref(), &export.of_traces),
            })
        })
        .unwrap_or_else(|| serde_json::json!({ "metrics": off(), "logs": off(), "traces": off() }))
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
        self.with(|export| {
            let Some(logger) = &export.logger else { return };
            let mut record = logger.create_log_record();
            record.set_timestamp(SystemTime::now());
            if let Some(severity) = severity {
                record.set_severity_number(severity);
                record.set_severity_text(severity.name());
            }
            record.set_body(AnyValue::from(body.to_string()));
            record.add_attributes(attributes);
            logger.emit(record);
        });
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
        self.with(|export| {
            let tracer = export.tracer.as_ref()?;
            let span = tracer
                .span_builder(name)
                .with_kind(kind)
                .with_attributes(attributes)
                .start(tracer);
            Some(Trace(Mutex::new(span)))
        })?
    }

    /// Marks the process Session `id` of `container` as one whose output `brood serve` sends
    /// itself, so that the watcher of Sessions passes it by. Returns whether it was new.
    pub fn claim(&self, container: &str, id: u64) -> bool {
        self.own.lock().unwrap().insert((container.to_string(), id))
    }

    /// Releases the Session `id` of `container` once its exit was sent, after which it is not
    /// watched again.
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
        self.with(|export| {
            if let Some(p) = &export.traces {
                let _ = p.force_flush();
            }
            if let Some(p) = &export.logs {
                let _ = p.force_flush();
            }
            if let Some(p) = &export.metrics {
                let _ = p.force_flush();
            }
        });
    }

    /// Ends the export for good, waiting at most 2 seconds for the last of it (§3).
    ///
    /// The shutdowns run on a thread of their own, which the process does not wait for once the
    /// 2 seconds are over: the SDK's reader of metrics waits longer than the timeout it is given.
    pub async fn shutdown(&self) {
        self.over.store(true, Ordering::SeqCst);
        let Some(export) = self.export.write().unwrap().take() else {
            return;
        };
        let (done, ended) = tokio::sync::oneshot::channel();
        let spawned = std::thread::Builder::new()
            .name("brood-telemetry-end".into())
            .spawn(move || {
                export.end();
                let _ = done.send(());
            });
        if spawned.is_ok() {
            let _ = tokio::time::timeout(LAST_EXPORT, ended).await;
        }
    }
}

/// One signal as the API shows it, sent to `url`, or not at all.
fn signal(url: Option<&str>, outcome: &Mutex<Outcome>) -> serde_json::Value {
    let Outcome {
        arrived,
        failed,
        fails,
    } = outcome.lock().unwrap().clone();
    let state = match (url, &arrived, &failed) {
        (None, ..) => "off",
        (_, None, None) => "waiting",
        _ if fails => "fails",
        _ => "arrives",
    };
    // Neither a user nor a password of the URL is told, nor a query, which can hold a key.
    let shown = url.map(|url| {
        let bare = without_userinfo(url);
        bare.split(['?', '#'])
            .next()
            .unwrap_or_default()
            .to_string()
    });
    let failed = failed.map(|(at, reason)| {
        let reason = match (url, &shown) {
            (Some(url), Some(shown)) => reason
                .replace(url, shown)
                .replace(&without_userinfo(url), shown),
            _ => reason,
        };
        serde_json::json!({ "at": seconds(at), "reason": reason })
    });
    serde_json::json!({
        "state": state, "url": shown, "arrived": arrived.map(seconds), "failed": failed,
    })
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

#[cfg(test)]
mod tests {
    //! Verifies: OPS-telemetry-of-serve-and-workspaces G-30
    use super::*;

    // Verifies: OPS-telemetry-of-serve-and-workspaces API-settings-hold-without-restart
    #[tokio::test]
    async fn no_export_begins_once_it_is_shut_down_and_each_pause_of_the_logs_is_known() {
        let to = |url| collector(Some(url), &env(&[])).unwrap();
        let telemetry = Telemetry::default();
        telemetry.turn(to("http://127.0.0.1:9")).unwrap();
        let before = telemetry.quiet();
        telemetry.turn(to("http://127.0.0.1:10")).unwrap();
        // One collector after another leaves no time without one.
        assert_eq!(telemetry.quiet(), before);
        telemetry.turn(None).unwrap();
        telemetry.turn(to("http://127.0.0.1:9")).unwrap();
        assert_ne!(telemetry.quiet(), before);
        assert!(telemetry.quiet().since.is_some() && telemetry.logs_wanted());

        telemetry.shutdown().await;
        telemetry.turn(to("http://127.0.0.1:10")).unwrap();
        assert!(telemetry.interval().is_none());
    }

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
}
