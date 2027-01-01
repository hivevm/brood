//! The export of `brood serve`'s own and its Workspaces' metrics, logs, and traces to a collector
//! over OTLP (OPS-one-collector-shown-per-signal). Nothing here fails a request: an export that
//! does not arrive is dropped by the SDK's threads, and the SDK is built without its internal logs,
//! so nothing is printed.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use brood_core::settings::Kept;
use brood_core::{Backend as _, Usage};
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

/// The attribute of the span of a start with its source, without the user's part of a URL.
pub(crate) const SOURCE_ATTRIBUTE: &str = "brood.source";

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
/// `http` is refused by name (§1).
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

/// What became of the exports of one signal (OPS-one-collector-shown-per-signal §14).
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
/// (OPS-one-collector-shown-per-signal §3).
#[derive(Default)]
pub struct Telemetry {
    export: RwLock<Option<Export>>,
    counts: Arc<Mutex<Counts>>,
    /// The process Sessions whose output `brood serve` sends itself, by container and id.
    own: Mutex<std::collections::HashSet<(String, u64)>>,
    quiet: Mutex<Quiet>,
    /// Wakes the followers of the logs at each change of the export.
    turned: tokio::sync::Notify,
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
        self.turned.notify_waiters();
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

    /// Returns once logs are sent, at once where they are.
    async fn logs_sent(&self) {
        loop {
            let turned = self.turned.notified();
            tokio::pin!(turned);
            turned.as_mut().enable();
            if self.logs_wanted() {
                return;
            }
            turned.await;
        }
    }

    /// How often the metrics are sent, where they are.
    pub fn interval(&self) -> Option<Duration> {
        self.with(|export| export.collector.interval)
    }

    /// Each signal as the API shows it: its state, its URL, and its last exports
    /// (OPS-one-collector-shown-per-signal §14).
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

    /// Sends a record of `body` with `attributes`; `severity` where it is known. Returns whether
    /// logs are sent, or the record was dropped.
    pub fn log(
        &self,
        severity: Option<Severity>,
        body: &str,
        attributes: Vec<(&'static str, AnyValue)>,
    ) -> bool {
        self.with(|export| {
            let Some(logger) = &export.logger else {
                return false;
            };
            let mut record = logger.create_log_record();
            record.set_timestamp(SystemTime::now());
            if let Some(severity) = severity {
                record.set_severity_number(severity);
                record.set_severity_text(severity.name());
            }
            record.set_body(AnyValue::from(body.to_string()));
            record.add_attributes(attributes);
            logger.emit(record);
            true
        }) == Some(true)
    }

    /// A message `brood serve` prints itself, sent as a record as well (§6).
    pub fn message(&self, severity: Severity, text: &str) {
        let _ = self.log(Some(severity), text, Vec::new());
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
    fn claim(&self, container: &str, id: u64) -> bool {
        self.own.lock().unwrap().insert((container.to_string(), id))
    }

    /// Releases the Session `id` of `container` once its exit was sent, after which it is not
    /// watched again.
    fn release(&self, container: &str, id: u64) {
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

    /// Ends the export for good, waiting at most 2 seconds for the last of it (§4).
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

/// The metrics of §5, each read from the counts at each export.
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

/// What the export reads of `brood serve` beside its `Telemetry`: the engine, the Brood Servers it
/// places, and what names the collector. `lib.rs` gives it to `follow`.
pub(crate) trait Served: Send + Sync + 'static {
    /// The engine of the Workspaces.
    type Backend: brood_core::Backend + 'static;
    fn backend(&self) -> &Self::Backend;
    fn servers(&self) -> &brood_core::Servers;
    fn telemetry(&self) -> &Arc<Telemetry>;
    /// The host's variable `name`.
    fn env(&self, name: &str) -> Option<String>;
    /// The collector `brood serve --otlp` names.
    fn otlp(&self) -> Option<&str>;
    /// The process id of the brood daemon that runs, where one does.
    fn daemon_pid(&self) -> std::pin::Pin<Box<dyn Future<Output = Option<u32>> + Send>>;
}

/// The tasks of the export beside the SDK's: they read the counts, follow the settings, and follow
/// each Workspace. They end when this goes.
pub(crate) struct Following {
    _tasks: tokio::task::JoinSet<()>,
}

/// Starts the tasks of the export of `served`, from now on.
pub(crate) fn follow<S: Served>(served: Arc<S>) -> Following {
    let mut tasks = tokio::task::JoinSet::new();
    tasks.spawn(count_for_export(served.clone()));
    tasks.spawn(follow_for_export(served.clone(), now()));
    tasks.spawn(follow_the_setting(served));
    Following { _tasks: tasks }
}

/// Reads each running Workspace's count, and Brood's own processes, for the export of the metrics
/// (OPS-one-collector-shown-per-signal §5). It reads them at least every 10 seconds, so that an
/// export reads counts no older than that.
async fn count_for_export<S: Served>(shared: Arc<S>) {
    let telemetry = shared.telemetry();
    loop {
        if !telemetry.counts_wanted() {
            tokio::time::sleep(EXPORT_POLL).await;
            continue;
        }
        let mut counts = Counts::default();
        if let Ok(all) = crate::usage::of_all(shared.backend()).await {
            counts.workspaces = all
                .into_iter()
                .filter_map(|(w, counted)| Some((w.name, w.container, counted.ok()?)))
                .collect();
        }
        counts
            .processes
            .extend(crate::usage::process(std::process::id()).map(|p| ("serve", p)));
        if let Some(pid) = shared.daemon_pid().await {
            counts
                .processes
                .extend(crate::usage::process(pid).map(|p| ("daemon", p)));
        }
        telemetry.set_counts(counts);
        let every = telemetry.interval().unwrap_or(EXPORT_POLL);
        tokio::time::sleep(every.min(std::time::Duration::from_secs(10))).await;
    }
}

/// Exports as the settings `telemetry.*` say, from a few seconds after each change of them, by
/// whomever. `--otlp` and the variables of the collector win over them as at the start. A file
/// with a fault, or a collector no exporter can be built for, leaves the export as it is
/// (OPS-one-collector-shown-per-signal §3).
async fn follow_the_setting<S: Served>(shared: Arc<S>) {
    loop {
        tokio::time::sleep(EXPORT_POLL).await;
        let followed = shared.clone();
        // The client of gRPC is built within the runtime, whose connections it runs on.
        let runtime = tokio::runtime::Handle::current();
        let _ = tokio::task::spawn_blocking(move || {
            let _inside = runtime.enter();
            let env = |name: &str| followed.env(name);
            let Ok(kept) = brood_core::settings::Kept::read(&env) else {
                return;
            };
            let flag = followed.otlp();
            if let Ok(collector) = collector(&kept, flag, &env) {
                let _ = followed.telemetry().turn(collector);
            }
        })
        .await;
    }
}

/// How often `brood serve` looks for Workspaces and Sessions to follow for the export.
const EXPORT_POLL: std::time::Duration = std::time::Duration::from_secs(2);
/// The longest wait before a tunnel that failed is opened again for the export.
const EXPORT_BACKOFF: std::time::Duration = std::time::Duration::from_secs(60);

/// The seconds since the Unix epoch.
fn now() -> u64 {
    seconds(std::time::SystemTime::now())
}

/// Follows each running Workspace for the export, one task each, from when it is found running
/// (OPS-one-collector-shown-per-signal §6). `since` is the start of `brood serve`, in seconds since
/// the Unix epoch. It begins once logs are sent, and its followers go on where they were after each
/// pause of the logs (OPS-one-collector-shown-per-signal §3).
async fn follow_for_export<S: Served>(shared: Arc<S>, since: u64) {
    shared.telemetry().logs_sent().await;
    let followed: Arc<std::sync::Mutex<std::collections::HashSet<String>>> = Arc::default();
    // Dropped at the end, which ends each task.
    let mut following = tokio::task::JoinSet::new();
    loop {
        if let Ok(all) = brood_core::workspace::list(shared.backend()).await {
            for w in all.into_iter().filter(|w| w.state == "running") {
                if followed.lock().unwrap().insert(w.container.clone()) {
                    following.spawn(follow_workspace(
                        shared.clone(),
                        shared.telemetry().clone(),
                        followed.clone(),
                        w,
                        since,
                    ));
                }
            }
        }
        while following.try_join_next().is_some() {}
        tokio::time::sleep(EXPORT_POLL).await;
    }
}

/// Follows the Workspace `w` while it runs: its log, from `since` and then from where it stopped,
/// and its process Sessions that started at `since` or later. A pause of the logs stops the log
/// where it is, until logs are sent again. A stop that ends the log, or an engine that cut it,
/// resumes it once the container runs again; once it no longer runs, the task ends.
async fn follow_workspace<S: Served>(
    shared: Arc<S>,
    telemetry: Arc<Telemetry>,
    followed: Arc<std::sync::Mutex<std::collections::HashSet<String>>>,
    w: brood_core::workspace::Workspace,
    since: u64,
) {
    // Ends with this task, also where that is ended from outside.
    let mut sessions = tokio::task::JoinSet::new();
    sessions.spawn(follow_sessions(
        shared.clone(),
        telemetry.clone(),
        w.clone(),
        since,
    ));
    let mut at = Position {
        from: since,
        ..Position::default()
    };
    loop {
        if follow_log(shared.as_ref(), &telemetry, &w, &mut at).await == Stopped::Paused {
            telemetry.logs_sent().await;
            continue;
        }
        // A stream that gave no line goes on from where its read began, so that the engine gives a
        // line it kept after that read was opened. One that gave lines without a time goes on
        // from now, as nothing else tells which of them were sent.
        if !at.timed && at.given {
            at.from = now();
        }
        tokio::time::sleep(EXPORT_POLL).await;
        let running = brood_core::workspace::list(shared.backend())
            .await
            .map(|all| {
                all.iter()
                    .any(|x| x.container == w.container && x.state == "running")
            });
        if matches!(running, Ok(false)) {
            break;
        }
    }
    sessions.abort_all();
    telemetry.forget(&w.container);
    followed.lock().unwrap().remove(&w.container);
}

/// Where the follower of a Workspace's log stands.
#[derive(Default)]
struct Position {
    /// The engine's time of the last line sent of standard output, and of standard error, in
    /// nanoseconds since the Unix epoch. The engine times its two streams apart, so that a line
    /// of one can come after a later one of the other; each stream goes on past its own alone.
    out: Option<i128>,
    err: Option<i128>,
    /// The second, since the Unix epoch, from which the engine gives a stream that sent no line
    /// with a time.
    from: u64,
    /// Whether the engine gave a line with its time.
    timed: bool,
    /// Whether the last read the engine opened gave any part of a line.
    given: bool,
}

impl Position {
    /// The last line sent of the stream `error` names.
    fn stream(&mut self, error: bool) -> &mut Option<i128> {
        if error { &mut self.err } else { &mut self.out }
    }

    /// The second from which the engine gives the log next: the earlier of the two streams'.
    fn since(&self) -> u64 {
        let second = |sent: Option<i128>| {
            sent.map_or(self.from, |sent| {
                u64::try_from(sent.div_euclid(1_000_000_000)).unwrap_or(0)
            })
        };
        second(self.out).min(second(self.err))
    }
}

/// Why a follower of a log stopped.
#[derive(Debug, PartialEq, Eq)]
enum Stopped {
    /// The engine ended the stream.
    Ended,
    /// A line was not sent, as no logs are sent; it and those after it are read again.
    Paused,
}

/// Sends each line of the engine's log of the Workspace `w` from `at`, until its stream ends or a
/// line is not sent. Each part of the log the engine gives carries its time, which is cut off. A
/// part at or before the last one sent of its stream was sent before and is passed by. A part
/// whose lines were all sent, with none left open, moves `at` to its time; a line not sent leaves
/// `at` where it is, so that the engine gives it again (OPS-one-collector-shown-per-signal §3).
async fn follow_log<S: Served>(
    shared: &S,
    telemetry: &Telemetry,
    w: &brood_core::workspace::Workspace,
    at: &mut Position,
) -> Stopped {
    use futures_util::StreamExt;
    let since = i64::try_from(at.since()).unwrap_or(0);
    let Ok(mut parts) = shared.backend().follow_logs(&w.container, since).await else {
        return Stopped::Ended;
    };
    at.given = false;
    let mut lines = crate::lines::Lines::default();
    // The time of the last part of each stream given, by whether it is standard error.
    let mut last: [Option<i128>; 2] = [None, None];
    while let Some(Ok(part)) = parts.next().await {
        let (bytes, error) = match &part {
            brood_core::LogPart::Stdout(bytes) => (bytes.as_slice(), false),
            brood_core::LogPart::Stderr(bytes) => (bytes.as_slice(), true),
        };
        let (time, bytes) = match brood_core::stamped(bytes) {
            Some((time, bytes)) => (Some(time), bytes),
            None => (None, bytes),
        };
        at.timed |= time.is_some();
        at.given = true;
        if let (Some(time), Some(sent)) = (time, *at.stream(error))
            && time <= sent
        {
            continue;
        }
        for line in lines.push(bytes, error) {
            if !send_line(telemetry, w, &line, error) {
                return Stopped::Paused.after(telemetry, at);
            }
        }
        last[usize::from(error)] = time;
        if time.is_some() && !lines.open(error) {
            *at.stream(error) = time;
        }
    }
    for (line, error) in lines.rest() {
        if !send_line(telemetry, w, &line, error) {
            return Stopped::Paused.after(telemetry, at);
        }
        if let Some(time) = last[usize::from(error)] {
            *at.stream(error) = Some(time);
        }
    }
    Stopped::Ended
}

/// Sends `line` of the log of `w`; returns whether it was sent.
fn send_line(
    telemetry: &Telemetry,
    w: &brood_core::workspace::Workspace,
    line: &str,
    error: bool,
) -> bool {
    let stream = if error { "stderr" } else { "stdout" };
    let attributes = vec![
        ("brood.workspace.name", w.name.clone().into()),
        ("container.id", w.container.clone().into()),
        ("log.iostream", stream.into()),
    ];
    telemetry.log(None, line, attributes)
}

impl Stopped {
    /// Leaves `at` where it is. An engine that gives no time of a line goes on from the start of
    /// the pause of the logs, as near as whole seconds come.
    fn after(self, telemetry: &Telemetry, at: &mut Position) -> Self {
        if !at.timed {
            at.from = telemetry.quiet().since.unwrap_or(at.from);
        }
        self
    }
}

/// Watches each process Session of the Workspace `w` that started while `brood serve` runs and
/// is found running, every 2 seconds, and sends its output. A tunnel that fails is opened again
/// after a wait that doubles up to a minute. The Sessions of the server it reached are
/// forgotten, since a server started again numbers its Sessions anew. While no logs are sent, it
/// holds no tunnel and looks for none. It exports each Session by [`export_session`].
async fn follow_sessions<S: Served>(
    shared: Arc<S>,
    telemetry: Arc<Telemetry>,
    w: brood_core::workspace::Workspace,
    since: u64,
) {
    let mut connection = None;
    let mut wait = EXPORT_POLL;
    loop {
        if !telemetry.logs_wanted() {
            connection = None;
            telemetry.logs_sent().await;
        }
        if connection.is_none() {
            match connect(shared.as_ref(), &w.container).await {
                Ok(opened) => {
                    connection = Some(opened);
                    wait = EXPORT_POLL;
                }
                Err(_) => wait = (wait * 2).min(EXPORT_BACKOFF),
            }
        }
        if let Some(open) = connection.as_mut() {
            match open.sessions().await {
                Ok(sessions) => {
                    for info in sessions {
                        if info.kind != "process" || info.started < since || info.exit.is_some() {
                            continue;
                        }
                        export_session(&telemetry, open.clone_handle(), w.clone(), info.id).await;
                    }
                }
                Err(_) => {
                    connection = None;
                    telemetry.forget(&w.container);
                }
            }
        }
        tokio::time::sleep(wait).await;
    }
}

/// Claims the process Session `id` of `w` for the export, watches it over `connection` from the
/// start of its kept output, and sends its output and its exit from a task of its own
/// (OPS-one-collector-shown-per-signal §6). That task holds `connection` and the claim until the
/// Session ended or the watch broke, so that no claim outlives its watch. The watcher leaves the
/// exit to the clients of the Session, so that the export never decides when the Brood Server lets
/// a Session go (API-sessions-resume-where-stopped §6, API-chat-holds-one-restartable-claude §4).
///
/// It does nothing where no logs are sent or the Session is claimed already, and returns once the
/// watch attached or failed to.
pub(crate) async fn export_session(
    telemetry: &Arc<Telemetry>,
    mut connection: brood_client::Connection,
    w: brood_core::workspace::Workspace,
    id: u64,
) {
    if !telemetry.logs_wanted() {
        return;
    }
    let Some(claim) = Claim::of(telemetry, &w.container, id) else {
        return;
    };
    if let Ok(process) = connection.observe_process(id).await {
        tokio::spawn(async move {
            // The connection holds the tunnel to the Brood Server until the Session ended.
            let _connection = connection;
            send_process(claim, w, process).await;
        });
    }
}

/// A process Session claimed for the export, released when this goes, also where the task that
/// holds it is ended from outside.
struct Claim {
    telemetry: Arc<Telemetry>,
    container: String,
    id: u64,
}

impl Claim {
    /// `None` where it is claimed already.
    fn of(telemetry: &Arc<Telemetry>, container: &str, id: u64) -> Option<Self> {
        telemetry.claim(container, id).then(|| Self {
            telemetry: telemetry.clone(),
            container: container.to_string(),
            id,
        })
    }
}

impl Drop for Claim {
    fn drop(&mut self) {
        self.telemetry.release(&self.container, self.id);
    }
}

/// Sends each line `process` writes, and its exit, as records of the Session `claim` names in `w`.
async fn send_process(
    claim: Claim,
    w: brood_core::workspace::Workspace,
    mut process: brood_client::Process,
) {
    let mut lines = SessionLines::new(&claim.telemetry, &w, claim.id);
    while let Ok(Some(event)) = process.next().await {
        if !lines.event(event) {
            break;
        }
    }
    lines.end();
}

/// The lines of a process Session's output, sent as records
/// (OPS-one-collector-shown-per-signal §6).
struct SessionLines<'a> {
    telemetry: &'a Telemetry,
    workspace: String,
    container: String,
    id: u64,
    lines: crate::lines::Lines,
}

impl<'a> SessionLines<'a> {
    fn new(telemetry: &'a Telemetry, w: &brood_core::workspace::Workspace, id: u64) -> Self {
        Self {
            telemetry,
            workspace: w.name.clone(),
            container: w.container.clone(),
            id,
            lines: Default::default(),
        }
    }

    fn send(&self, line: &str, error: bool) {
        let stream = if error { "stderr" } else { "stdout" };
        self.telemetry
            .log(None, line, self.attributes(Some(stream)));
    }

    fn attributes(&self, stream: Option<&'static str>) -> Vec<(&'static str, AnyValue)> {
        let mut attributes = vec![
            ("brood.workspace.name", self.workspace.clone().into()),
            ("container.id", self.container.clone().into()),
            ("brood.session.id", (self.id as i64).into()),
        ];
        if let Some(stream) = stream {
            attributes.push(("log.iostream", stream.into()));
        }
        attributes
    }

    /// Sends the lines `event` completes; `false` once it was the last.
    fn event(&mut self, event: brood_client::ProcessEvent) -> bool {
        match event {
            brood_client::ProcessEvent::Stdout(data) => {
                self.output(&data, false);
                true
            }
            brood_client::ProcessEvent::Stderr(data) => {
                self.output(&data, true);
                true
            }
            brood_client::ProcessEvent::Exit(status) => {
                self.end();
                let mut attributes = self.attributes(None);
                attributes.push(("process.exit.code", i64::from(status.code).into()));
                if status.signal != 0 {
                    attributes.push(("brood.exit.signal", i64::from(status.signal).into()));
                }
                self.telemetry.log(
                    Some(Severity::Info),
                    &format!("Session {} ended with {}", self.id, status.code),
                    attributes,
                );
                self.telemetry.release(&self.container, self.id);
                false
            }
            brood_client::ProcessEvent::TakenOver => false,
        }
    }

    fn output(&mut self, data: &[u8], error: bool) {
        for line in self.lines.push(data, error) {
            self.send(&line, error);
        }
    }

    /// Sends what is left of a line.
    fn end(&mut self) {
        for (line, error) in self.lines.rest() {
            self.send(&line, error);
        }
    }
}

/// A connection to the Brood Server of `container`, over a tunnel of its own.
async fn connect<S: Served>(
    served: &S,
    container: &str,
) -> Result<brood_client::Connection, String> {
    let tunnel = brood_core::open_tunnel(served.backend(), container, served.servers())
        .await
        .map_err(|e| e.to_string())?;
    brood_client::Connection::connect(tunnel)
        .await
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    //! Verifies: OPS-one-collector-shown-per-signal G-41
    use super::*;

    // Verifies: OPS-one-collector-shown-per-signal API-settings-file-with-program-keys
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

    // Verifies: OPS-one-collector-shown-per-signal G-41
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

    // Verifies: OPS-one-collector-shown-per-signal G-41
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
        // The variables of the host change none of them, as a shell set up for Claude Code sets
        // them.
        let vars = env(&[
            ("OTEL_EXPORTER_OTLP_PROTOCOL", "http/json"),
            ("OTEL_TRACES_EXPORTER", "none"),
            ("OTEL_LOGS_EXPORTER", "otlp"),
            ("OTEL_METRIC_EXPORT_INTERVAL", "2000"),
        ]);
        assert_eq!(collector(&file, None, &vars).unwrap(), Some(c));
    }

    // Verifies: OPS-one-collector-shown-per-signal G-41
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

    // Verifies: OPS-one-collector-shown-per-signal G-41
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
        let chosen = format!(r#"{{ "telemetry.protocol": "{protocol}" }}"#);
        let file = kept(&protocol.replace('/', "-"), &chosen);
        let to = collector(&file, Some(&url), &env(&[])).unwrap();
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

    // Verifies: OPS-one-collector-shown-per-signal G-41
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

    // Verifies: OPS-one-collector-shown-per-signal G-41
    #[tokio::test]
    async fn only_the_signals_switched_on_are_sent() {
        let file = kept(
            "switched",
            r#"{ "telemetry.traces": false, "telemetry.logs": false }"#,
        );
        let to = collector(&file, Some("http://127.0.0.1:9"), &env(&[])).unwrap();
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

    // Verifies: OPS-one-collector-shown-per-signal
    #[test]
    fn grpc_is_refused_outside_a_runtime_rather_than_failing_later() {
        let file = kept("outside", r#"{ "telemetry.protocol": "grpc" }"#);
        let to = collector(&file, Some("http://127.0.0.1:9"), &env(&[])).unwrap();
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
