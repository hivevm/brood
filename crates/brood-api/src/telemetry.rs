//! The export of `brood serve`'s own and its Workspaces' metrics, logs, and traces to a collector
//! over OTLP (OPS-telemetry-to-one-collector). Nothing here fails a request: an export that does
//! not arrive is dropped by the SDK's threads, and the SDK is built without its internal logs, so
//! nothing is printed.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use brood_core::Usage;
use brood_core::settings::Kept;
use opentelemetry::KeyValue;
pub use opentelemetry::logs::AnyValue;
pub use opentelemetry::logs::Severity;
use opentelemetry::logs::{LogRecord as _, Logger as _, LoggerProvider as _};
use opentelemetry::metrics::MeterProvider as _;
use opentelemetry::trace::{Span as _, Status, Tracer as _, TracerProvider as _};
use opentelemetry_otlp::{Protocol, WithExportConfig as _};
use opentelemetry_sdk::Resource;
use opentelemetry_sdk::error::OTelSdkResult;
use opentelemetry_sdk::logs::{LogBatch, LogExporter, SdkLogger, SdkLoggerProvider};
use opentelemetry_sdk::metrics::data::ResourceMetrics;
use opentelemetry_sdk::metrics::exporter::PushMetricExporter;
use opentelemetry_sdk::metrics::{SdkMeterProvider, Temporality};
use opentelemetry_sdk::trace::{SdkTracer, SdkTracerProvider, SpanData, SpanExporter};

use crate::usage::ProcessUsage;

/// How long `brood serve` waits for the last export at its end (§4).
const LAST_EXPORT: Duration = Duration::from_secs(2);

/// Where each signal goes, by which protocol, and how often the metrics are read (§3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Collector {
    /// The URL of the traces, such as `http://localhost:4318/v1/traces`; `None` sends none.
    pub traces: Option<String>,
    /// The URL of the metrics; `None` sends none.
    pub metrics: Option<String>,
    /// The URL of the logs; `None` sends none.
    pub logs: Option<String>,
    /// `http/protobuf`, `http/json`, or `grpc`.
    pub protocol: String,
    /// The interval of the metrics.
    pub interval: Duration,
}

/// The collector `--otlp <url>` names, else the variable `OTEL_EXPORTER_OTLP_ENDPOINT` of `env`,
/// else the setting `telemetry.otlp` of `kept`, with the protocol, the signals, and the interval of
/// the settings. `None` where none names one or `OTEL_SDK_DISABLED` is `true`. A URL that is not
/// `http` is refused by name (§1, §3).
pub fn collector(
    kept: &Kept,
    flag: Option<&str>,
    env: &dyn Fn(&str) -> Option<String>,
) -> Result<Option<Collector>, String> {
    let Some(chosen) = kept.telemetry(flag, env)? else {
        return Ok(None);
    };
    let base = chosen.collector.trim_end_matches('/');
    // Over gRPC, each signal goes to the base URL; over HTTP, to its own path.
    let url = |on: bool, signal: &str| {
        on.then(|| match chosen.protocol.as_str() {
            "grpc" => base.to_string(),
            _ => format!("{base}/v1/{signal}"),
        })
    };
    Ok(Some(Collector {
        traces: url(chosen.traces, "traces"),
        metrics: url(chosen.metrics, "metrics"),
        logs: url(chosen.logs, "logs"),
        interval: Duration::from_millis(chosen.metric_interval),
        protocol: chosen.protocol,
    }))
}

/// An exporter of the SDK by the protocol of `collector`, to `url`.
macro_rules! exporter {
    ($builder:expr, $collector:expr, $url:expr) => {
        match $collector.protocol.as_str() {
            "grpc" => $builder.with_tonic().with_endpoint($url).build(),
            "http/json" => $builder
                .with_http()
                .with_protocol(Protocol::HttpJson)
                .with_endpoint($url)
                .build(),
            _ => $builder
                .with_http()
                .with_protocol(Protocol::HttpBinary)
                .with_endpoint($url)
                .build(),
        }
    };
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
        // The client of gRPC runs its connections on the Tokio runtime it is built in.
        if collector.protocol == "grpc" && tokio::runtime::Handle::try_current().is_err() {
            return Err("an export over gRPC is built within a Tokio runtime alone".into());
        }
        let resource = resource();
        let failed = |e: opentelemetry_otlp::ExporterBuildError| e.to_string();
        let (of_traces, of_metrics, of_logs) = Default::default();
        let traces = match &collector.traces {
            Some(url) => {
                let builder = opentelemetry_otlp::SpanExporter::builder();
                let inner = exporter!(builder, collector, url).map_err(failed)?;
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
                let builder = opentelemetry_otlp::LogExporter::builder();
                let inner = exporter!(builder, collector, url).map_err(failed)?;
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
                let builder = opentelemetry_otlp::MetricExporter::builder();
                let inner = exporter!(builder, collector, url).map_err(failed)?;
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
        let to = |url| collector(&Kept::default(), Some(url), &env(&[])).unwrap();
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

    /// The settings of a home of the test's own, whose file holds `json`.
    fn kept(case: &str, json: &str) -> Kept {
        let home =
            std::env::temp_dir().join(format!("brood-telemetry-{case}-{}", std::process::id()));
        let folder = home.join(".config/brood");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("settings.json"), json).unwrap();
        let home = home.display().to_string();
        let kept = Kept::read(&|name| (name == "HOME").then(|| home.clone())).unwrap();
        let _ = std::fs::remove_dir_all(&home);
        kept
    }

    // Verifies: OPS-telemetry-to-one-collector G-30
    #[test]
    fn the_flag_names_the_collector_before_the_variable_and_the_variable_before_the_file() {
        let file = kept("named", r#"{ "telemetry.otlp": "http://file:4318" }"#);
        let vars = env(&[
            ("OTEL_EXPORTER_OTLP_ENDPOINT", "http://var:4318/"),
            // Neither is read: every signal goes to the one collector.
            ("OTEL_EXPORTER_OTLP_LOGS_ENDPOINT", "http://logs:9000/in"),
            ("OTEL_EXPORTER_OTLP_TRACES_PROTOCOL", "grpc"),
        ]);
        let c = collector(&file, Some("http://flag:4318/"), &vars)
            .unwrap()
            .unwrap();
        assert_eq!(c.traces.as_deref(), Some("http://flag:4318/v1/traces"));
        assert_eq!(c.metrics.as_deref(), Some("http://flag:4318/v1/metrics"));
        assert_eq!(c.logs.as_deref(), Some("http://flag:4318/v1/logs"));
        assert_eq!(
            (c.protocol.as_str(), c.interval),
            ("http/protobuf", Duration::from_secs(60))
        );
        let c = collector(&file, None, &vars).unwrap().unwrap();
        assert_eq!(c.logs.as_deref(), Some("http://var:4318/v1/logs"));
        assert_eq!(c.traces.as_deref(), Some("http://var:4318/v1/traces"));
        let c = collector(&file, None, &env(&[])).unwrap().unwrap();
        assert_eq!(c.metrics.as_deref(), Some("http://file:4318/v1/metrics"));
    }

    // Verifies: OPS-telemetry-to-one-collector G-30
    #[test]
    fn the_settings_choose_the_protocol_the_signals_and_the_interval() {
        let file = kept(
            "chosen",
            r#"{ "telemetry.otlp": "http://file:4317", "telemetry.protocol": "grpc",
                 "telemetry.logs": false, "telemetry.metricInterval": 5000 }"#,
        );
        let c = collector(&file, None, &env(&[])).unwrap().unwrap();
        // Over gRPC, each signal goes to the base URL.
        assert_eq!(c.traces.as_deref(), Some("http://file:4317"));
        assert_eq!(c.metrics.as_deref(), Some("http://file:4317"));
        assert_eq!(c.logs, None);
        assert_eq!(
            (c.protocol.as_str(), c.interval),
            ("grpc", Duration::from_secs(5))
        );
        // The variables win over the file.
        let vars = env(&[
            ("OTEL_EXPORTER_OTLP_PROTOCOL", "http/json"),
            ("OTEL_TRACES_EXPORTER", "none"),
            ("OTEL_METRIC_EXPORT_INTERVAL", "2000"),
        ]);
        let c = collector(&file, None, &vars).unwrap().unwrap();
        assert_eq!(c.metrics.as_deref(), Some("http://file:4317/v1/metrics"));
        assert_eq!((c.traces, c.logs), (None, None));
        assert_eq!(
            (c.protocol.as_str(), c.interval),
            ("http/json", Duration::from_secs(2))
        );
    }

    #[test]
    fn nothing_named_or_disabled_sends_nothing() {
        let none = Kept::default();
        assert_eq!(collector(&none, None, &env(&[])).unwrap(), None);
        let vars = env(&[
            ("OTEL_SDK_DISABLED", "true"),
            ("OTEL_EXPORTER_OTLP_ENDPOINT", "http://collector:4318"),
        ]);
        assert_eq!(
            collector(&none, Some("http://x:4318"), &vars).unwrap(),
            None
        );
    }

    // Verifies: OPS-telemetry-to-one-collector G-30
    #[test]
    fn another_scheme_is_refused_by_name() {
        let none = Kept::default();
        let error = collector(&none, Some("https://collector:4318"), &env(&[])).unwrap_err();
        assert!(
            error.contains("--otlp") && error.contains("http://"),
            "{error}"
        );
        let vars = env(&[("OTEL_EXPORTER_OTLP_ENDPOINT", "https://collector:4318")]);
        let error = collector(&none, None, &vars).unwrap_err();
        assert!(error.contains("OTEL_EXPORTER_OTLP_ENDPOINT"), "{error}");
        // A protocol alone names no collector, as Claude Code's own export often sets one.
        let vars = env(&[("OTEL_EXPORTER_OTLP_PROTOCOL", "grpc")]);
        assert_eq!(collector(&none, None, &vars).unwrap(), None);
    }

    /// The first bytes the export of a span by `protocol` sends to a collector of the test's own.
    async fn first_bytes_of(protocol: &'static str) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let vars =
            move |name: &str| (name == "OTEL_EXPORTER_OTLP_PROTOCOL").then(|| protocol.into());
        let to = collector(&Kept::default(), Some(&url), &vars).unwrap();
        let telemetry = Arc::new(Telemetry::default());
        telemetry.turn(to).unwrap();
        let span = telemetry.span(
            "sent".into(),
            opentelemetry::trace::SpanKind::Internal,
            Vec::new(),
        );
        assert!(span.is_some(), "the traces are on");
        drop(span);
        // The flush waits for an answer this collector never gives.
        let flushed = telemetry.clone();
        std::thread::spawn(move || flushed.flush());
        let accepted = tokio::time::timeout(Duration::from_secs(10), listener.accept());
        let (mut stream, _) = accepted.await.expect("an export arrives").unwrap();
        let mut bytes = vec![0; 512];
        let read = tokio::io::AsyncReadExt::read(&mut stream, &mut bytes);
        let read = tokio::time::timeout(Duration::from_secs(10), read).await;
        let read = read.expect("the export sends").unwrap();
        String::from_utf8_lossy(&bytes[..read]).to_ascii_lowercase()
    }

    // Verifies: OPS-telemetry-to-one-collector G-30
    #[tokio::test(flavor = "multi_thread")]
    async fn each_protocol_sends_as_it_names() {
        let sent = first_bytes_of("http/protobuf").await;
        assert!(sent.starts_with("post /v1/traces "), "{sent}");
        assert!(
            sent.contains("content-type: application/x-protobuf"),
            "{sent}"
        );
        let sent = first_bytes_of("http/json").await;
        assert!(sent.starts_with("post /v1/traces "), "{sent}");
        assert!(sent.contains("content-type: application/json"), "{sent}");
        // gRPC speaks HTTP/2 from its first bytes, to the base URL.
        let sent = first_bytes_of("grpc").await;
        assert!(sent.starts_with("pri * http/2.0"), "{sent}");
    }

    // Verifies: OPS-telemetry-to-one-collector G-30
    #[tokio::test]
    async fn only_the_signals_switched_on_are_sent() {
        let vars = env(&[
            ("OTEL_TRACES_EXPORTER", "none"),
            ("OTEL_LOGS_EXPORTER", "none"),
        ]);
        let to = collector(&Kept::default(), Some("http://127.0.0.1:9"), &vars).unwrap();
        let telemetry = Telemetry::default();
        telemetry.turn(to).unwrap();
        let span = telemetry.span(
            "kept".into(),
            opentelemetry::trace::SpanKind::Internal,
            Vec::new(),
        );
        assert!(span.is_none());
        assert!(!telemetry.logs_wanted() && telemetry.counts_wanted());
        let status = telemetry.status();
        assert_eq!(status["traces"]["state"], "off");
        assert_eq!(status["logs"]["state"], "off");
        assert_eq!(status["metrics"]["state"], "waiting");
        telemetry.shutdown().await;
    }

    // Verifies: OPS-telemetry-to-one-collector
    #[test]
    fn grpc_is_refused_outside_a_runtime_rather_than_failing_later() {
        let vars = env(&[("OTEL_EXPORTER_OTLP_PROTOCOL", "grpc")]);
        let to = collector(&Kept::default(), Some("http://127.0.0.1:9"), &vars).unwrap();
        let error = Telemetry::default().turn(to).unwrap_err();
        assert!(error.contains("gRPC"), "{error}");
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
