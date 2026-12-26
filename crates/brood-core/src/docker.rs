//! The Backend of the Docker Engine API through bollard, which serves Podman's and Kiri's
//! compatible APIs too (ARC-backends-open-to-new-operations §3).

use std::path::PathBuf;

use bollard::Docker;
use bollard::container::LogOutput;
use bollard::exec::{StartExecOptions, StartExecResults};
use bollard::models::{
    ContainerConfig, ContainerCreateBody, ExecConfig, HostConfig, Mount as EngineMount, MountType,
};
use bollard::models::{MountTmpfsOptions, MountVolumeOptions, VolumeCreateRequest};
use bollard::query_parameters::{
    BuildImageOptionsBuilder, BuilderVersion, CommitContainerOptionsBuilder,
    ContainerArchiveInfoOptionsBuilder, CreateImageOptionsBuilder, DataUsageOptionsBuilder,
    DownloadFromContainerOptionsBuilder, InspectContainerOptionsBuilder,
    ListContainersOptionsBuilder, ListNetworksOptions, ListVolumesOptions, LogsOptionsBuilder,
    RemoveContainerOptionsBuilder, RemoveImageOptionsBuilder, RemoveVolumeOptions,
    TagImageOptionsBuilder, UploadToContainerOptionsBuilder,
};
use futures_util::StreamExt;
use tokio_util::io::StreamReader;

use crate::{
    Archive, Backend, BuildRequest, ContainerEntry, ContainerInfo, ContainerSpec, ContainerSummary,
    CoreError, ImageInfo, Mount, MountKind, NetworkEntry, PublishedPort, Storage, Subnet, Tunnel,
    VolumeEntry,
};

/// The Docker Backend, connected to the socket `DOCKER_HOST` or the platform's default names.
pub struct DockerBackend {
    docker: Docker,
    /// The engine is reached through a Unix socket, so its folders may be this host's.
    local: bool,
}

impl DockerBackend {
    /// Connects to the engine `DOCKER_HOST` names, or to the platform's default socket.
    pub fn connect() -> Result<Self, CoreError> {
        let host = std::env::var("DOCKER_HOST").ok();
        Docker::connect_with_defaults()
            .map(|docker| Self::reached_at(docker, host.as_deref()))
            .map_err(engine)
    }

    /// The Backend of `docker`, which `host` names as `DOCKER_HOST` does, or none by default.
    fn reached_at(docker: Docker, host: Option<&str>) -> Self {
        let local = host.is_none_or(|host| host.starts_with("unix://"));
        Self { docker, local }
    }
}

fn engine(error: bollard::errors::Error) -> CoreError {
    CoreError::Engine(error.to_string())
}

impl Backend for DockerBackend {
    async fn list(&self, label: &str) -> Result<Vec<ContainerSummary>, CoreError> {
        let filters = std::collections::HashMap::from([("label", vec![label])]);
        let options = ListContainersOptionsBuilder::new()
            .all(true)
            .filters(&filters)
            .build();
        let containers = with_retries(LIST_ATTEMPTS, LIST_PAUSE, passing_state, || {
            self.docker.list_containers(Some(options.clone()))
        })
        .await
        .map_err(engine)?;
        Ok(containers
            .into_iter()
            .map(|c| ContainerSummary {
                id: c.id.unwrap_or_default(),
                labels: c.labels.unwrap_or_default(),
                state: c.state.map(|s| s.to_string()).unwrap_or_default(),
            })
            .collect())
    }

    async fn containers(&self) -> Result<Vec<ContainerEntry>, CoreError> {
        let options = ListContainersOptionsBuilder::new().all(true).build();
        let containers = with_retries(LIST_ATTEMPTS, LIST_PAUSE, passing_state, || {
            self.docker.list_containers(Some(options.clone()))
        })
        .await
        .map_err(engine)?;
        Ok(containers.into_iter().map(entry_of).collect())
    }

    async fn volumes(&self) -> Result<Vec<VolumeEntry>, CoreError> {
        let answer = with_retries(LIST_ATTEMPTS, LIST_PAUSE, passing_state, || {
            self.docker.list_volumes(None::<ListVolumesOptions>)
        })
        .await
        .map_err(engine)?;
        Ok(answer
            .volumes
            .unwrap_or_default()
            .into_iter()
            .map(volume_of)
            .collect())
    }

    async fn networks(&self) -> Result<Vec<NetworkEntry>, CoreError> {
        let networks = with_retries(LIST_ATTEMPTS, LIST_PAUSE, passing_state, || {
            self.docker.list_networks(None::<ListNetworksOptions>)
        })
        .await
        .map_err(engine)?;
        Ok(networks.into_iter().map(network_of).collect())
    }

    async fn volume_sizes(&self) -> Result<std::collections::HashMap<String, i64>, CoreError> {
        // bollard cannot write the filter `type` into a query, so the engine counts every type.
        let options = DataUsageOptionsBuilder::new().verbose(true).build();
        let answer = with_retries(LIST_ATTEMPTS, LIST_PAUSE, passing_state, || {
            self.docker.df(Some(options.clone()))
        })
        .await
        .map_err(engine)?;
        Ok(sizes_of(answer.volume_usage.and_then(|u| u.items)))
    }

    async fn pull(&self, image: &str) -> Result<(), CoreError> {
        if self.docker.inspect_image(image).await.is_ok() {
            return Ok(());
        }
        self.pull_anew(image).await
    }

    async fn pull_anew(&self, image: &str) -> Result<(), CoreError> {
        let (name, tag) = pull_reference(image);
        // A pull whose stream the engine breaks off is tried again, as CI met it once.
        with_retries(PULL_ATTEMPTS, PULL_PAUSE, transient, || async {
            let mut options = CreateImageOptionsBuilder::new().from_image(name);
            if let Some(tag) = tag {
                options = options.tag(tag);
            }
            let mut progress = self.docker.create_image(Some(options.build()), None, None);
            while let Some(step) = progress.next().await {
                step?;
            }
            Ok(())
        })
        .await
        .map_err(|e| CoreError::Engine(format!("pulling {image}: {e}")))
    }

    async fn tag(&self, image: &str, repo: &str, tag: &str) -> Result<(), CoreError> {
        let options = TagImageOptionsBuilder::new().repo(repo).tag(tag).build();
        let tagged = self.docker.tag_image(image, Some(options)).await;
        tagged.map_err(|e| CoreError::Engine(format!("naming {image} {repo}:{tag}: {e}")))
    }

    async fn untag(&self, name: &str) -> Result<(), CoreError> {
        let options = RemoveImageOptionsBuilder::new().force(false).build();
        let removed = self.docker.remove_image(name, Some(options), None).await;
        removed
            .map(|_| ())
            .map_err(|e| CoreError::Engine(format!("taking the name {name} away: {e}")))
    }

    async fn build(
        &self,
        archive: Vec<u8>,
        request: &BuildRequest,
        output: &(dyn Fn(String) + Send + Sync),
    ) -> Result<(), CoreError> {
        let tag = &request.tag;
        // The classic builder, which Docker and Podman's compatible API both run
        // (ARC-images-built-from-dockerfile §5).
        let args: std::collections::HashMap<&str, &str> = request
            .args
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        let mut options = BuildImageOptionsBuilder::new()
            .dockerfile(&request.dockerfile)
            .t(tag)
            .rm(true)
            .forcerm(true)
            .buildargs(&args)
            .version(BuilderVersion::BuilderV1);
        if let Some(target) = &request.target {
            options = options.target(target);
        }
        if request.anew {
            options = options.nocache(true).pull("true");
        }
        let options = options.build();
        let failed = |message: String| CoreError::Engine(format!("building {tag}: {message}"));
        let mut steps =
            self.docker
                .build_image(options, None, Some(bollard::body_full(archive.into())));
        while let Some(step) = steps.next().await {
            let step = step.map_err(|e| failed(e.to_string()))?;
            if let Some(detail) = step.error_detail {
                return Err(failed(detail.message.unwrap_or_default()));
            }
            if let Some(text) = step.stream {
                output(text);
            }
        }
        Ok(())
    }

    async fn image(&self, image: &str) -> Result<Option<ImageInfo>, CoreError> {
        let inspect = match self.docker.inspect_image(image).await {
            Ok(inspect) => inspect,
            Err(bollard::errors::Error::DockerResponseServerError {
                status_code: 404, ..
            }) => return Ok(None),
            Err(e) => return Err(engine(e)),
        };
        let config = inspect.config.unwrap_or_default();
        Ok(Some(ImageInfo {
            id: inspect.id.unwrap_or_default(),
            architecture: inspect.architecture.unwrap_or_default(),
            user: config.user.unwrap_or_default(),
            env: config.env.unwrap_or_default(),
            entrypoint: config.entrypoint.unwrap_or_default(),
            cmd: config.cmd.unwrap_or_default(),
            working_dir: config.working_dir.unwrap_or_default(),
            labels: config.labels.unwrap_or_default(),
        }))
    }

    async fn commit(
        &self,
        container: &str,
        repo: &str,
        tag: &str,
        config: ImageInfo,
    ) -> Result<(), CoreError> {
        let options = CommitContainerOptionsBuilder::new()
            .container(container)
            .repo(repo)
            .tag(tag)
            .pause(false)
            .build();
        // The engine fills what the body leaves out from the container's own configuration,
        // which ran a command of Brood's; the body therefore names each part of the image's.
        let body = ContainerConfig {
            user: Some(config.user),
            env: Some(config.env),
            entrypoint: Some(config.entrypoint),
            cmd: Some(config.cmd),
            working_dir: Some(config.working_dir),
            labels: Some(config.labels),
            ..Default::default()
        };
        self.docker
            .commit_container(options, body)
            .await
            .map(|_| ())
            .map_err(engine)
    }

    async fn create(&self, spec: ContainerSpec) -> Result<String, CoreError> {
        let body = ContainerCreateBody {
            image: Some(spec.image),
            labels: Some(spec.labels),
            env: Some(spec.env),
            user: spec.user,
            working_dir: Some(spec.working_dir),
            entrypoint: Some(spec.entrypoint),
            cmd: Some(Vec::new()),
            hostname: spec.run_args.hostname,
            host_config: Some(HostConfig {
                mounts: Some(spec.mounts.iter().map(engine_mount).collect()),
                userns_mode: spec.userns,
                extra_hosts: Some(spec.run_args.add_hosts).filter(|h| !h.is_empty()),
                network_mode: spec.run_args.host_network.then(|| "host".to_string()),
                pids_limit: spec.run_args.pids_limit,
                memory: spec.run_args.memory,
                memory_swap: spec.run_args.memory_swap,
                nano_cpus: spec.run_args.nano_cpus,
                tmpfs: Some(spec.run_args.tmpfs.into_iter().collect())
                    .filter(|t: &std::collections::HashMap<String, String>| !t.is_empty()),
                devices: Some(
                    spec.devices
                        .iter()
                        .map(|path| bollard::models::DeviceMapping {
                            path_on_host: Some(path.clone()),
                            path_in_container: Some(path.clone()),
                            cgroup_permissions: Some("rwm".into()),
                        })
                        .collect::<Vec<_>>(),
                )
                .filter(|d| !d.is_empty()),
                group_add: Some(spec.group_add).filter(|g| !g.is_empty()),
                security_opt: Some(spec.security_opt).filter(|o| !o.is_empty()),
                ..Default::default()
            }),
            ..Default::default()
        };
        Ok(self
            .docker
            .create_container(None, body)
            .await
            .map_err(engine)?
            .id)
    }

    async fn start(&self, container: &str) -> Result<(), CoreError> {
        self.docker
            .start_container(container, None)
            .await
            .map_err(engine)
    }

    async fn inspect(&self, container: &str) -> Result<ContainerInfo, CoreError> {
        let inspect = with_retries(LIST_ATTEMPTS, LIST_PAUSE, passing_state, || {
            self.docker.inspect_container(container, None)
        })
        .await
        .map_err(engine)?;
        let id = inspect.id.unwrap_or_else(|| container.to_string());
        let binds = inspect
            .mounts
            .unwrap_or_default()
            .into_iter()
            .filter(|m| m.typ.as_deref() == Some("bind"))
            .filter_map(|m| Some((m.source?, m.destination?)))
            .collect();
        let host_network = inspect
            .host_config
            .as_ref()
            .and_then(|h| h.network_mode.as_deref())
            == Some("host");
        let image = inspect.image.unwrap_or_default();
        let architecture = self
            .docker
            .inspect_image(&image)
            .await
            .map_err(engine)?
            .architecture
            .unwrap_or_default();
        let config = inspect.config.unwrap_or_default();
        let working_dir = config.working_dir.unwrap_or_default();
        let labels = config.labels.unwrap_or_default();
        let (remote_user, remote_env) = remote_settings(&labels);
        let container_env = config.env.map(container_env);
        let metadata = labels.get(crate::workspace::METADATA_LABEL);
        let forward_ports = metadata
            .map(|label| forward_ports(label))
            .unwrap_or_default();
        let ports_attributes = metadata
            .map(|label| ports_attributes(label))
            .unwrap_or_default();
        Ok(ContainerInfo {
            id,
            architecture,
            remote_user,
            remote_env,
            container_env,
            working_dir,
            forward_ports,
            ports_attributes,
            host_network,
            labels: labels.into_iter().collect(),
            binds,
        })
    }

    async fn upload(&self, container: &str, path: &str, archive: Vec<u8>) -> Result<(), CoreError> {
        let options = UploadToContainerOptionsBuilder::new().path(path).build();
        self.docker
            .upload_to_container(container, Some(options), bollard::body_full(archive.into()))
            .await
            .map_err(engine)
    }

    async fn keep_id(&self) -> Result<bool, CoreError> {
        // Podman names itself among the components of its version; Docker knows no `keep-id`.
        let version = self.docker.version().await.map_err(engine)?;
        let podman = version
            .components
            .unwrap_or_default()
            .iter()
            .any(|c| c.name.to_lowercase().contains("podman"));
        Ok(podman && self.rootless().await?)
    }

    async fn rootless(&self) -> Result<bool, CoreError> {
        let info = self.docker.info().await.map_err(engine)?;
        Ok(info
            .security_options
            .unwrap_or_default()
            .iter()
            .any(|o| o.contains("rootless")))
    }

    async fn selinux(&self) -> Result<bool, CoreError> {
        let info = self.docker.info().await.map_err(engine)?;
        Ok(selinux_of(&info.security_options.unwrap_or_default()))
    }

    async fn capacity(&self) -> Result<crate::Capacity, CoreError> {
        let info = self.docker.info().await.map_err(engine)?;
        Ok(crate::Capacity {
            cpus: info.ncpu.unwrap_or_default().max(0) as u64,
            memory: info.mem_total.unwrap_or_default().max(0) as u64,
        })
    }

    async fn data_folders(&self) -> Result<Vec<PathBuf>, CoreError> {
        if !self.local {
            return Ok(Vec::new());
        }
        let info = self.docker.info().await.map_err(engine)?;
        Ok(data_folders_of(&info))
    }

    async fn usage(&self, container: &str) -> Result<crate::Usage, CoreError> {
        use futures_util::StreamExt;
        // One report, after the engine sampled twice, so that the CPU's share is known.
        let options = bollard::query_parameters::StatsOptionsBuilder::new()
            .stream(false)
            .one_shot(false)
            .build();
        let mut reports = self.docker.stats(container, Some(options));
        match reports.next().await {
            Some(report) => Ok(usage_of(&report.map_err(engine)?)),
            None => Err(CoreError::Engine(format!(
                "the engine reported no statistics of {container}"
            ))),
        }
    }

    async fn storage(&self, container: &str) -> Result<Option<Storage>, CoreError> {
        let options = InspectContainerOptionsBuilder::new().size(true).build();
        let answer = with_retries(LIST_ATTEMPTS, LIST_PAUSE, passing_state, || {
            self.docker
                .inspect_container(container, Some(options.clone()))
        })
        .await;
        match answer {
            Ok(inspect) => Ok(Some(storage_of(&inspect))),
            Err(bollard::errors::Error::DockerResponseServerError {
                status_code: 404, ..
            }) => Ok(None),
            Err(e) => Err(engine(e)),
        }
    }

    async fn create_volume(
        &self,
        name: &str,
        labels: &std::collections::HashMap<String, String>,
    ) -> Result<(), CoreError> {
        if self.docker.inspect_volume(name).await.is_ok() {
            return Ok(());
        }
        let request = VolumeCreateRequest {
            name: Some(name.to_string()),
            labels: Some(labels.clone()),
            ..Default::default()
        };
        self.docker
            .create_volume(request)
            .await
            .map(|_| ())
            .map_err(engine)
    }

    async fn remove_volume(&self, name: &str) -> Result<(), CoreError> {
        match self
            .docker
            .remove_volume(name, None::<RemoveVolumeOptions>)
            .await
        {
            Err(bollard::errors::Error::DockerResponseServerError {
                status_code: 404, ..
            }) => Ok(()),
            other => other.map_err(engine),
        }
    }

    async fn wait(&self, container: &str) -> Result<i64, CoreError> {
        let mut waits = self.docker.wait_container(container, None);
        match waits.next().await {
            Some(Ok(response)) => Ok(response.status_code),
            // bollard reports a non-zero exit as an error of its own.
            Some(Err(bollard::errors::Error::DockerContainerWaitError { code, .. })) => Ok(code),
            Some(Err(e)) => Err(engine(e)),
            None => Err(CoreError::Engine(format!(
                "the engine said nothing of how {container} ended"
            ))),
        }
    }

    async fn logs(&self, container: &str) -> Result<String, CoreError> {
        let options = LogsOptionsBuilder::new().stdout(true).stderr(true).build();
        let mut frames = self.docker.logs(container, Some(options));
        let mut text = String::new();
        while let Some(frame) = frames.next().await {
            text.push_str(&String::from_utf8_lossy(
                &frame.map_err(engine)?.into_bytes(),
            ));
        }
        Ok(text)
    }

    async fn follow_logs(
        &self,
        container: &str,
        since: i64,
    ) -> Result<crate::LogStream, CoreError> {
        let options = LogsOptionsBuilder::new()
            .stdout(true)
            .stderr(true)
            .follow(true)
            .since(i32::try_from(since).unwrap_or(0))
            // The time of each line, by which a follower goes on after the last it sent. The
            // follower assumes a container without a TTY, as `create` makes: only then does bollard
            // give one frame per message of the engine.
            .timestamps(true)
            .build();
        Ok(log_stream(self.docker.logs(container, Some(options))))
    }

    async fn tail_logs(
        &self,
        container: &str,
        lines: usize,
    ) -> Result<crate::LogStream, CoreError> {
        let options = LogsOptionsBuilder::new()
            .stdout(true)
            .stderr(true)
            .follow(true)
            .tail(&lines.to_string())
            .build();
        Ok(log_stream(self.docker.logs(container, Some(options))))
    }

    async fn remove(&self, container: &str) -> Result<(), CoreError> {
        let options = RemoveContainerOptionsBuilder::new().force(true).build();
        self.docker
            .remove_container(container, Some(options))
            .await
            .map_err(engine)
    }

    async fn pause(&self, container: &str) -> Result<(), CoreError> {
        self.docker.pause_container(container).await.map_err(engine)
    }

    async fn unpause(&self, container: &str) -> Result<(), CoreError> {
        self.docker
            .unpause_container(container)
            .await
            .map_err(engine)
    }

    async fn stop(&self, container: &str) -> Result<(), CoreError> {
        self.docker
            .stop_container(
                container,
                None::<bollard::query_parameters::StopContainerOptions>,
            )
            .await
            .map_err(engine)
    }

    async fn remove_stopped(&self, container: &str) -> Result<(), CoreError> {
        let options = RemoveContainerOptionsBuilder::new()
            .force(false)
            .v(false)
            .build();
        self.docker
            .remove_container(container, Some(options))
            .await
            .map_err(engine)
    }

    async fn removed_once_stopped(&self, container: &str) -> Result<bool, CoreError> {
        let inspect = self
            .docker
            .inspect_container(container, None)
            .await
            .map_err(engine)?;
        Ok(inspect.host_config.and_then(|h| h.auto_remove) == Some(true))
    }

    async fn file_size(&self, container: &str, path: &str) -> Result<Option<u64>, CoreError> {
        let options = ContainerArchiveInfoOptionsBuilder::new().path(path).build();
        match self
            .docker
            .get_container_archive_info(container, Some(options))
            .await
        {
            Ok(stat) => Ok(u64::try_from(stat.size).ok()),
            Err(bollard::errors::Error::DockerResponseServerError {
                status_code: 404, ..
            }) => Ok(None),
            Err(e) => Err(engine(e)),
        }
    }

    async fn link_target(&self, container: &str, path: &str) -> Result<Option<String>, CoreError> {
        let options = ContainerArchiveInfoOptionsBuilder::new().path(path).build();
        match self
            .docker
            .get_container_archive_info(container, Some(options))
            .await
        {
            // Docker names a target only for a link, from its lstat; Podman names one for every
            // path, the path itself where it is none. So a link is one by its mode's bit, or by
            // a target that is not the path asked.
            Ok(stat) => {
                Ok(is_link(stat.file_mode, &stat.link_target, path).then_some(stat.link_target))
            }
            Err(bollard::errors::Error::DockerResponseServerError {
                status_code: 404, ..
            }) => Ok(None),
            Err(e) => Err(engine(e)),
        }
    }

    async fn download(&self, container: &str, path: &str) -> Result<Option<Vec<u8>>, CoreError> {
        let options = DownloadFromContainerOptionsBuilder::new()
            .path(path)
            .build();
        let mut chunks = self
            .docker
            .download_from_container(container, Some(options));
        let mut archive = Vec::new();
        while let Some(chunk) = chunks.next().await {
            match chunk {
                Ok(bytes) => archive.extend_from_slice(&bytes),
                Err(bollard::errors::Error::DockerResponseServerError {
                    status_code: 404, ..
                }) => return Ok(None),
                Err(e) => return Err(engine(e)),
            }
        }
        Ok(Some(archive))
    }

    async fn download_stream(
        &self,
        container: &str,
        path: &str,
    ) -> Result<Option<Archive>, CoreError> {
        let options = DownloadFromContainerOptionsBuilder::new()
            .path(path)
            .build();
        let mut chunks = self
            .docker
            .download_from_container(container, Some(options));
        // The first chunk tells a missing path from an archive.
        let first = match chunks.next().await {
            None => return Ok(Some(Box::pin(std::io::Cursor::new(Vec::new())))),
            Some(Ok(bytes)) => bytes,
            Some(Err(bollard::errors::Error::DockerResponseServerError {
                status_code: 404,
                ..
            })) => return Ok(None),
            Some(Err(e)) => return Err(engine(e)),
        };
        let rest = futures_util::stream::once(async move { Ok(first) })
            .chain(chunks)
            .map(|chunk| chunk.map_err(std::io::Error::other));
        Ok(Some(Box::pin(StreamReader::new(rest))))
    }

    async fn run(
        &self,
        container: &str,
        command: Vec<String>,
        user: Option<String>,
    ) -> Result<(i64, String), CoreError> {
        let config = ExecConfig {
            attach_stdout: Some(true),
            attach_stderr: Some(true),
            cmd: Some(command),
            user,
            ..Default::default()
        };
        let exec = self
            .docker
            .create_exec(container, config)
            .await
            .map_err(engine)?;
        let mut text = String::new();
        if let StartExecResults::Attached { mut output, .. } = self
            .docker
            .start_exec(&exec.id, None)
            .await
            .map_err(engine)?
        {
            while let Some(frame) = output.next().await {
                text.push_str(&String::from_utf8_lossy(
                    &frame.map_err(engine)?.into_bytes(),
                ));
            }
        }
        let code = self
            .docker
            .inspect_exec(&exec.id)
            .await
            .map_err(engine)?
            .exit_code
            .unwrap_or(-1);
        Ok((code, text))
    }

    async fn exec(
        &self,
        container: &str,
        command: Vec<String>,
        user: Option<String>,
        env: Vec<String>,
    ) -> Result<Tunnel, CoreError> {
        let config = ExecConfig {
            attach_stdin: Some(true),
            attach_stdout: Some(true),
            attach_stderr: Some(true),
            tty: Some(false),
            cmd: Some(command),
            user,
            env: Some(env),
            ..Default::default()
        };
        let exec = self
            .docker
            .create_exec(container, config)
            .await
            .map_err(engine)?;
        match self
            .docker
            .start_exec(&exec.id, None)
            .await
            .map_err(engine)?
        {
            StartExecResults::Attached { output, input } => {
                // The engine multiplexes both output streams; only standard output carries the
                // tunnel, and the server's log goes to brood's standard error.
                let stdout = output.filter_map(|frame| async move {
                    match frame {
                        Ok(LogOutput::StdOut { message } | LogOutput::Console { message }) => {
                            Some(Ok(message))
                        }
                        Ok(LogOutput::StdErr { message }) => {
                            eprint!("brood-server: {}", String::from_utf8_lossy(&message));
                            None
                        }
                        Ok(LogOutput::StdIn { .. }) => None,
                        Err(e) => Some(Err(std::io::Error::other(e))),
                    }
                });
                Ok(Box::pin(tokio::io::join(
                    StreamReader::new(Box::pin(stdout)),
                    input,
                )))
            }
            StartExecResults::Detached => {
                Err(CoreError::Engine("the exec started detached".into()))
            }
        }
    }

    async fn exec_detached(
        &self,
        container: &str,
        command: Vec<String>,
        user: Option<String>,
        env: Vec<String>,
    ) -> Result<(), CoreError> {
        let config = ExecConfig {
            attach_stdin: Some(false),
            attach_stdout: Some(false),
            attach_stderr: Some(false),
            tty: Some(false),
            cmd: Some(command),
            user,
            env: Some(env),
            ..Default::default()
        };
        let exec = self
            .docker
            .create_exec(container, config)
            .await
            .map_err(engine)?;
        let options = StartExecOptions {
            detach: true,
            ..Default::default()
        };
        self.docker
            .start_exec(&exec.id, Some(options))
            .await
            .map_err(engine)?;
        Ok(())
    }
}

/// The engine's frames of a container's logs as parts of its standard output and error.
fn log_stream(
    frames: impl futures_util::Stream<Item = Result<LogOutput, bollard::errors::Error>> + Send + 'static,
) -> crate::LogStream {
    Box::pin(frames.filter_map(|frame| async move {
        match frame {
            Ok(LogOutput::StdErr { message }) => Some(Ok(crate::LogPart::Stderr(message.to_vec()))),
            // A container with a terminal writes one stream, its console.
            Ok(LogOutput::StdOut { message } | LogOutput::Console { message }) => {
                Some(Ok(crate::LogPart::Stdout(message.to_vec())))
            }
            Ok(LogOutput::StdIn { .. }) => None,
            Err(e) => Some(Err(engine(e))),
        }
    }))
}

/// A container of the engine's list as `docker ps -a` shows it
/// (API-foreign-containers-started-stopped-removed §2).
fn entry_of(c: bollard::models::ContainerSummary) -> ContainerEntry {
    let name = c
        .names
        .unwrap_or_default()
        .into_iter()
        .next()
        .map(|n| n.trim_start_matches('/').to_string())
        .unwrap_or_default();
    ContainerEntry {
        id: c.id.unwrap_or_default(),
        name,
        image: c.image.unwrap_or_default(),
        state: c.state.map(|s| s.to_string()).unwrap_or_default(),
        status: c.status.unwrap_or_default(),
        ports: c
            .ports
            .unwrap_or_default()
            .into_iter()
            .map(|p| PublishedPort {
                container_port: p.private_port,
                protocol: p
                    .typ
                    .map(|t| t.to_string())
                    .filter(|t| !t.is_empty())
                    .unwrap_or_else(|| "tcp".into()),
                host_ip: p.ip.filter(|ip| !ip.is_empty()),
                host_port: p.public_port,
            })
            .collect(),
        created: c.created.unwrap_or_default(),
        labels: c.labels.unwrap_or_default(),
        volumes: c
            .mounts
            .unwrap_or_default()
            .into_iter()
            .filter(|m| m.typ.as_deref() == Some("volume"))
            .filter_map(|m| m.name)
            .collect(),
        networks: c
            .network_settings
            .and_then(|n| n.networks)
            .map(|n| {
                let mut names: Vec<String> = n.into_keys().collect();
                names.sort();
                names
            })
            .unwrap_or_default(),
    }
}

fn volume_of(v: bollard::models::Volume) -> VolumeEntry {
    VolumeEntry {
        name: v.name,
        driver: v.driver,
        scope: v.scope.map(|s| s.to_string()).unwrap_or_default(),
        mountpoint: v.mountpoint,
        created: v.created_at.unwrap_or_default(),
        labels: v.labels,
    }
}

fn network_of(n: bollard::models::Network) -> NetworkEntry {
    NetworkEntry {
        id: n.id.unwrap_or_default(),
        name: n.name.unwrap_or_default(),
        driver: n.driver.unwrap_or_default(),
        scope: n.scope.unwrap_or_default(),
        subnets: n
            .ipam
            .and_then(|i| i.config)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|c| {
                Some(Subnet {
                    subnet: c.subnet.filter(|s| !s.is_empty())?,
                    gateway: c.gateway.filter(|g| !g.is_empty()),
                })
            })
            .collect(),
        internal: n.internal.unwrap_or_default(),
        created: n.created.unwrap_or_default(),
        labels: n.labels.unwrap_or_default(),
    }
}

/// The size of each volume from the items of `/system/df`, which bollard leaves as JSON. An item
/// without a size, such as one the engine has not measured, is left out.
fn sizes_of(items: Option<Vec<serde_json::Value>>) -> std::collections::HashMap<String, i64> {
    items
        .unwrap_or_default()
        .iter()
        .filter_map(|item| {
            let name = item.get("Name")?.as_str()?;
            let size = item.get("UsageData")?.get("Size")?.as_i64()?;
            Some((name.to_string(), size))
        })
        .filter(|(_, size)| *size >= 0)
        .collect()
}

/// The image and tag to pull for `image`. A reference without a tag or digest pulls `latest`, as
/// `docker pull` does; the engine would otherwise pull every tag.
fn pull_reference(image: &str) -> (&str, Option<&str>) {
    if image.contains('@') {
        return (image, None);
    }
    let last = image.rsplit('/').next().unwrap_or(image);
    match last.rfind(':') {
        Some(colon) => {
            let split = image.len() - last.len() + colon;
            (&image[..split], Some(&image[split + 1..]))
        }
        None => (image, Some("latest")),
    }
}

/// The bit of a symbolic link in a mode as Go's `os.FileMode` writes it, which the engine's stat
/// of a path answers.
const MODE_SYMLINK: u32 = 1 << 27;

/// Whether the engine's stat of `path`, its `mode` and `target`, names a symbolic link.
fn is_link(mode: u32, target: &str, path: &str) -> bool {
    mode & MODE_SYMLINK != 0
        || (!target.is_empty() && target.trim_end_matches('/') != path.trim_end_matches('/'))
}

/// Whether the engine's security options name SELinux, as `name=selinux` with or without options
/// after a comma; Docker and Podman report it so (SEC-selinux-off-and-no-relabel §1).
fn selinux_of(options: &[String]) -> bool {
    options
        .iter()
        .any(|o| o.split(',').next() == Some("name=selinux"))
}

fn engine_mount(mount: &Mount) -> EngineMount {
    EngineMount {
        typ: Some(match mount.kind {
            MountKind::Bind => MountType::BIND,
            MountKind::Volume => MountType::VOLUME,
            MountKind::Tmpfs => MountType::TMPFS,
        }),
        source: mount.source.clone(),
        target: Some(mount.target.clone()),
        read_only: Some(mount.read_only),
        volume_options: mount.subpath.as_ref().map(|subpath| MountVolumeOptions {
            subpath: Some(subpath.clone()),
            ..Default::default()
        }),
        tmpfs_options: (mount.tmpfs != Default::default()).then(|| MountTmpfsOptions {
            size_bytes: mount.tmpfs.size.map(|s| s as i64),
            mode: mount.tmpfs.mode.map(|m| m as i64),
            ..Default::default()
        }),
        ..Default::default()
    }
}

/// Where containerd keeps its data unless its own configuration says otherwise. The engine does
/// not report it.
const CONTAINERD_ROOT: &str = "/var/lib/containerd";

/// The folders that hold the engine's data: the one its info reports and, where the images and
/// containers lie in containerd's store, containerd's (API-engine-capacity-shown §4).
fn data_folders_of(info: &bollard::models::SystemInfo) -> Vec<PathBuf> {
    let own = info.docker_root_dir.iter().filter(|dir| !dir.is_empty());
    let containerd = info
        .driver_status
        .iter()
        .flatten()
        .flatten()
        .any(|value| value.starts_with("io.containerd.snapshotter."));
    own.map(PathBuf::from)
        .chain(containerd.then(|| PathBuf::from(CONTAINERD_ROOT)))
        .collect()
}

/// The storage in the engine's answer to an inspect with `size`.
fn storage_of(inspect: &bollard::models::ContainerInspectResponse) -> Storage {
    let bytes = |n: Option<i64>| n.and_then(|n| u64::try_from(n).ok());
    Storage {
        writable: bytes(inspect.size_rw),
        total: bytes(inspect.size_root_fs),
    }
}

/// What a container uses, from one report of the engine's statistics, read as `docker stats` reads
/// it (API-workspace-usage §1).
fn usage_of(report: &bollard::models::ContainerStatsResponse) -> crate::Usage {
    let cpu = report.cpu_stats.as_ref();
    let pre = report.precpu_stats.as_ref();
    let total = |s: Option<&bollard::models::ContainerCpuStats>| {
        s.and_then(|s| s.cpu_usage.as_ref())
            .and_then(|u| u.total_usage)
    };
    let cpu_percent = (|| {
        let used = total(cpu)?.checked_sub(total(pre)?)?;
        let system = cpu?.system_cpu_usage?.checked_sub(pre?.system_cpu_usage?)?;
        // As `docker stats`, the CPUs online, else the number of CPUs the usage is counted for.
        let per_cpu = cpu?
            .cpu_usage
            .as_ref()
            .and_then(|u| u.percpu_usage.as_ref())
            .map(|p| p.len() as u32);
        let cpus = cpu?
            .online_cpus
            .filter(|n| *n > 0)
            .or(per_cpu)
            .filter(|n| *n > 0)? as f64;
        (system > 0).then(|| used as f64 / system as f64 * cpus * 100.0)
    })();
    let memory_stats = report.memory_stats.as_ref();
    let memory = memory_stats.and_then(|m| {
        let usage = m.usage?;
        // The page cache the kernel may drop counts as free: under cgroup v1 the hierarchical
        // count first, as `docker stats` takes it, then cgroup v2's.
        let cache = m.stats.as_ref().and_then(|s| {
            s.get("total_inactive_file")
                .or_else(|| s.get("inactive_file"))
                .copied()
        });
        Some(usage.saturating_sub(cache.unwrap_or(0)))
    });
    let networks = report.networks.as_ref();
    let net = |pick: fn(&bollard::models::ContainerNetworkStats) -> Option<u64>| {
        networks.map(|n| n.values().filter_map(pick).sum())
    };
    let block = |op: &str| {
        report
            .blkio_stats
            .as_ref()
            .and_then(|b| b.io_service_bytes_recursive.as_ref())
            .map(|entries| {
                entries
                    .iter()
                    .filter(|e| e.op.as_deref().is_some_and(|o| o.eq_ignore_ascii_case(op)))
                    .filter_map(|e| e.value)
                    .sum()
            })
    };
    crate::Usage {
        cpu_percent,
        memory,
        memory_limit: memory_stats.and_then(|m| m.limit),
        pids: report.pids_stats.as_ref().and_then(|p| p.current),
        net_rx: net(|n| n.rx_bytes),
        net_tx: net(|n| n.tx_bytes),
        block_read: block("read"),
        block_write: block("write"),
    }
}

/// The remote user and environment of a container, from the labels of its metadata. The
/// environment counts only on a container Brood created: another tool may leave variables in it
/// that Brood does not resolve, such as `${devcontainerId}`, or expect its `userEnvProbe`.
fn remote_settings(
    labels: &std::collections::HashMap<String, String>,
) -> (Option<String>, Vec<(String, Option<String>)>) {
    let Some(label) = labels.get(crate::workspace::METADATA_LABEL) else {
        return Default::default();
    };
    let (user, env) = metadata(label);
    if labels.contains_key(crate::labels::NAME_LABEL) {
        (user, env)
    } else {
        (user, Vec::new())
    }
}

/// A container's environment from the `NAME=value` entries of its inspect, the value running from
/// the first `=`. An entry without one is dropped; of a name given twice, the last counts, as an
/// exec reads it (API-container-env-in-remote-env §3).
fn container_env(entries: Vec<String>) -> Vec<(String, String)> {
    let mut env: Vec<(String, String)> = Vec::new();
    for entry in entries {
        let Some((name, value)) = entry.split_once('=') else {
            continue;
        };
        env.retain(|(k, _)| k != name);
        env.push((name.to_string(), value.to_string()));
    }
    env
}

/// The `remoteUser` and `remoteEnv` of a `devcontainer.metadata` label, a JSON array of objects
/// in which a later entry overrides an earlier one.
fn metadata(label: &str) -> (Option<String>, Vec<(String, Option<String>)>) {
    let Ok(entries) = serde_json::from_str::<serde_json::Value>(label) else {
        return Default::default();
    };
    let entries = match entries {
        serde_json::Value::Array(a) => a,
        single => vec![single],
    };
    let user = entries.iter().rev().find_map(|e| {
        e.get("remoteUser")
            .and_then(|u| u.as_str())
            .map(String::from)
    });
    let mut env = std::collections::BTreeMap::new();
    for entry in &entries {
        if let Some(serde_json::Value::Object(vars)) = entry.get("remoteEnv") {
            for (name, value) in vars {
                env.insert(name.clone(), value.as_str().map(String::from));
            }
        }
    }
    (user, env.into_iter().collect())
}

/// The `forwardPorts` of a `devcontainer.metadata` label, each port once, in order.
fn forward_ports(label: &str) -> Vec<u16> {
    let Ok(entries) = serde_json::from_str::<serde_json::Value>(label) else {
        return Vec::new();
    };
    let entries = match entries {
        serde_json::Value::Array(a) => a,
        single => vec![single],
    };
    let mut ports = Vec::new();
    for entry in &entries {
        for port in entry
            .get("forwardPorts")
            .and_then(|p| p.as_array())
            .into_iter()
            .flatten()
            .filter_map(|p| p.as_u64().and_then(|p| u16::try_from(p).ok()))
        {
            if !ports.contains(&port) {
                ports.push(port);
            }
        }
    }
    ports
}

/// The `portsAttributes` and `otherPortsAttributes` of a `devcontainer.metadata` label. Of its
/// entries, a later one's attributes of a port win, as the specification merges them; an entry
/// that cannot be read adds none.
fn ports_attributes(label: &str) -> brood_devcontainer::PortsAttributes {
    let mut merged = brood_devcontainer::PortsAttributes::default();
    let Ok(entries) = serde_json::from_str::<serde_json::Value>(label) else {
        return merged;
    };
    let entries = match entries {
        serde_json::Value::Array(a) => a,
        single => vec![single],
    };
    for entry in entries.iter().rev() {
        let Some(object) = entry.as_object() else {
            continue;
        };
        let Ok(attributes) = brood_devcontainer::PortsAttributes::parse(object) else {
            continue;
        };
        merged.entries.extend(attributes.entries);
        if merged.other.is_none() {
            merged.other = attributes.other;
        }
    }
    merged
}

/// How often a pull is tried, and the pause before the second try, doubled before each further one.
const PULL_ATTEMPTS: u32 = 3;
const PULL_PAUSE: std::time::Duration = std::time::Duration::from_secs(1);

/// Whether `error` is one of the transport, which a second try may not meet: a stream the engine
/// broke off, such as "bytes remaining on stream", a request that timed out, or a connection the
/// registry broke off, which the engine reports as text within its stream. An answer of the engine
/// or the registry, such as an unknown image, is none.
fn transient(error: &bollard::errors::Error) -> bool {
    use bollard::errors::Error;
    match error {
        Error::IOError { .. } | Error::HyperResponseError { .. } | Error::RequestTimeoutError => {
            true
        }
        Error::DockerStreamError { error } => {
            ["connection reset by peer", "unexpected EOF", "timeout"]
                .iter()
                .any(|broken| error.contains(broken))
        }
        _ => false,
    }
}

const LIST_ATTEMPTS: u32 = 5;
const LIST_PAUSE: std::time::Duration = std::time::Duration::from_millis(200);

/// Whether `error` is an answer, to a list, an inspect, or a `df`, that a container passing between
/// two states gives for a moment:
/// - Podman 4's while a container has stopped and is not yet cleaned up: its state `stopped` is
///   none the Docker API knows, and it turns `exited` soon. Later Podman answers `exited` itself.
/// - Docker's while a container is being removed: its layer is gone before the container, so a
///   request that counts the containers' sizes, as `df` does, fails with `500` and "rw layer
///   snapshot not found for container".
fn passing_state(error: &bollard::errors::Error) -> bool {
    use bollard::errors::Error;
    match error {
        Error::JsonDataError { message, .. } => message.contains("unknown variant `stopped`"),
        Error::DockerResponseServerError {
            status_code: 500,
            message,
        } => message.contains("snapshot not found for container"),
        _ => false,
    }
}

/// Runs `attempt` up to `attempts` times while it fails with an error `retry` accepts, pausing
/// `pause` before the second try and twice as long before each further one.
async fn with_retries<T, F, Fut>(
    attempts: u32,
    pause: std::time::Duration,
    retry: fn(&bollard::errors::Error) -> bool,
    mut attempt: F,
) -> Result<T, bollard::errors::Error>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<T, bollard::errors::Error>>,
{
    let mut wait = pause;
    let mut tried = 1;
    loop {
        match attempt().await {
            Err(e) if tried < attempts && retry(&e) => {
                tokio::time::sleep(wait).await;
                wait *= 2;
                tried += 1;
            }
            done => return done,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Mount, MountKind, Storage, Subnet, data_folders_of, engine_mount, entry_of, forward_ports,
        is_link, metadata, network_of, passing_state, ports_attributes, pull_reference,
        remote_settings, selinux_of, sizes_of, storage_of, transient, volume_of, with_retries,
    };
    use bollard::errors::Error;
    use std::collections::HashMap;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::Duration;

    // Verifies: API-foreign-containers-started-stopped-removed G-31
    #[test]
    fn a_container_of_the_engines_list_reads_as_docker_ps_shows_it() {
        let answer = r#"{
            "Id": "c0ffee", "Names": ["/db"], "Image": "postgres:16", "State": "exited",
            "Status": "Exited (0) 3 days ago", "Created": 1700000000,
            "Labels": {"com.docker.compose.project": "shop"},
            "Ports": [
                {"IP": "0.0.0.0", "PrivatePort": 5432, "PublicPort": 15432, "Type": "tcp"},
                {"PrivatePort": 53, "Type": "udp"}
            ]
        }"#;
        let entry = entry_of(serde_json::from_str(answer).unwrap());
        assert_eq!(entry.id, "c0ffee");
        assert_eq!(
            entry.name, "db",
            "the engine's leading slash is not part of the name"
        );
        assert_eq!(entry.image, "postgres:16");
        assert_eq!(entry.state, "exited");
        assert_eq!(entry.status, "Exited (0) 3 days ago");
        assert_eq!(entry.created, 1700000000);
        assert_eq!(entry.labels["com.docker.compose.project"], "shop");
        assert_eq!(
            entry.ports,
            [
                crate::PublishedPort {
                    container_port: 5432,
                    protocol: "tcp".into(),
                    host_ip: Some("0.0.0.0".into()),
                    host_port: Some(15432),
                },
                crate::PublishedPort {
                    container_port: 53,
                    protocol: "udp".into(),
                    host_ip: None,
                    host_port: None,
                },
            ]
        );
    }

    // Verifies: API-engine-capacity-shown
    #[tokio::test]
    async fn an_engine_not_reached_through_a_unix_socket_names_no_data_folder() {
        // Nothing listens there, so an engine that is asked fails.
        let nowhere = "tcp://127.0.0.1:1";
        let folders = async |host| {
            let docker =
                bollard::Docker::connect_with_http(nowhere, 5, bollard::API_DEFAULT_VERSION);
            let backend = super::DockerBackend::reached_at(docker.unwrap(), host);
            crate::Backend::data_folders(&backend).await
        };
        assert!(folders(Some(nowhere)).await.unwrap().is_empty());
        assert!(folders(Some("unix:///run/docker.sock")).await.is_err());
        assert!(folders(None).await.is_err());
    }

    // Verifies: API-engine-capacity-shown
    #[test]
    fn the_engines_data_folders_are_its_own_and_containerds_where_it_keeps_the_images() {
        let read = |answer: &str| data_folders_of(&serde_json::from_str(answer).unwrap());
        assert_eq!(
            read(
                r#"{"DockerRootDir": "/data/docker",
                    "DriverStatus": [["Backing Filesystem", "extfs"]]}"#
            ),
            [PathBuf::from("/data/docker")]
        );
        assert_eq!(
            read(
                r#"{"DockerRootDir": "/var/lib/docker",
                    "DriverStatus": [["driver-type", "io.containerd.snapshotter.v1"]]}"#
            ),
            [
                PathBuf::from("/var/lib/docker"),
                PathBuf::from("/var/lib/containerd")
            ]
        );
        assert!(read(r#"{"DockerRootDir": ""}"#).is_empty());
    }

    // Verifies: API-container-storage-measured-on-demand
    #[test]
    fn the_storage_reads_both_numbers_and_leaves_a_missing_one_empty() {
        let read = |answer: &str| storage_of(&serde_json::from_str(answer).unwrap());
        assert_eq!(
            read(r#"{"Id": "c0ffee", "SizeRw": 4096, "SizeRootFs": 127127551}"#),
            Storage {
                writable: Some(4096),
                total: Some(127_127_551),
            }
        );
        assert_eq!(
            read(r#"{"Id": "c0ffee", "SizeRootFs": 127127551}"#),
            Storage {
                writable: None,
                total: Some(127_127_551),
            }
        );
        assert_eq!(read(r#"{"Id": "c0ffee"}"#), Storage::default());
    }

    // Verifies: API-volumes-networks-watched-read-only G-32
    #[test]
    fn volumes_networks_and_their_users_read_as_the_engine_answers_them() {
        let container = r#"{
            "Id": "c0ffee", "Names": ["/db"],
            "Mounts": [
                {"Type": "volume", "Name": "shop_data", "Destination": "/var/lib/postgresql"},
                {"Type": "bind", "Source": "/home/me", "Destination": "/src"}
            ],
            "NetworkSettings": {"Networks": {"shop_default": {}, "bridge": {}}}
        }"#;
        let entry = entry_of(serde_json::from_str(container).unwrap());
        assert_eq!(entry.volumes, ["shop_data"], "a bind mount is no volume");
        assert_eq!(entry.networks, ["bridge", "shop_default"]);

        let volume = r#"{
            "Name": "shop_data", "Driver": "local", "Scope": "local",
            "Mountpoint": "/var/lib/containers/storage/volumes/shop_data/_data",
            "CreatedAt": "2026-11-21T19:33:41+01:00",
            "Labels": {"com.docker.compose.project": "shop"}, "Options": {}
        }"#;
        let volume = volume_of(serde_json::from_str(volume).unwrap());
        assert_eq!(volume.name, "shop_data");
        assert_eq!(volume.driver, "local");
        assert_eq!(volume.scope, "local");
        assert_eq!(
            volume.mountpoint,
            "/var/lib/containers/storage/volumes/shop_data/_data"
        );
        assert_eq!(volume.created, "2026-11-21T19:33:41+01:00");
        assert_eq!(volume.labels["com.docker.compose.project"], "shop");

        let network = r#"{
            "Name": "shop_default", "Id": "2077fc", "Created": "2026-10-06T12:14:20+02:00",
            "Scope": "local", "Driver": "bridge", "Internal": false,
            "IPAM": {"Config": [
                {"Subnet": "10.89.2.0/24", "Gateway": "10.89.2.1"},
                {"Subnet": "fd00::/64", "Gateway": ""}
            ]},
            "Labels": {"com.docker.compose.project": "shop"}
        }"#;
        let network = network_of(serde_json::from_str(network).unwrap());
        assert_eq!(network.id, "2077fc");
        assert_eq!(network.name, "shop_default");
        assert_eq!(network.driver, "bridge");
        assert!(!network.internal);
        assert_eq!(network.created, "2026-10-06T12:14:20+02:00");
        assert_eq!(
            network.subnets,
            [
                Subnet {
                    subnet: "10.89.2.0/24".into(),
                    gateway: Some("10.89.2.1".into()),
                },
                Subnet {
                    subnet: "fd00::/64".into(),
                    gateway: None,
                },
            ]
        );

        // The items of `/system/df` as Podman 6.2 answers them.
        let items = serde_json::json!([
            {"Name": "shop_data", "UsageData": {"RefCount": 1, "Size": 127127551}},
            {"Name": "unmeasured", "UsageData": {"RefCount": 0, "Size": -1}},
            {"Name": "bare"}
        ]);
        let sizes = sizes_of(serde_json::from_value(items).unwrap());
        assert_eq!(
            sizes.len(),
            1,
            "a volume without a size has none: {sizes:?}"
        );
        assert_eq!(sizes["shop_data"], 127127551);
    }

    #[test]
    fn a_link_is_told_by_its_mode_or_by_a_target_that_is_not_its_path() {
        // Docker: a target and the bit for a link alone.
        assert!(is_link(1 << 27 | 0o777, "/target/other", "/target/a/ctx"));
        assert!(!is_link(1 << 31 | 0o755, "", "/target/a"));
        // Podman: a target for every path, the path itself where it is no link.
        assert!(!is_link(1 << 31 | 0o755, "/target/a", "/target/a"));
        assert!(!is_link(1 << 31 | 0o755, "/target/a/", "/target/a"));
        assert!(is_link(1 << 31 | 0o755, "/target/other", "/target/a/ctx"));
    }

    #[test]
    fn a_tmpfs_takes_its_mode_and_size_to_the_engine_and_another_mount_none() {
        // Verifies: API-run-args-named-or-refused
        let tmpfs = Mount {
            kind: MountKind::Tmpfs,
            source: None,
            target: "/tmp".into(),
            read_only: false,
            subpath: None,
            tmpfs: brood_devcontainer::Tmpfs {
                mode: Some(0o1777),
                size: Some(64 << 20),
            },
        };
        let options = engine_mount(&tmpfs).tmpfs_options.expect("options");
        assert_eq!(options.mode, Some(0o1777));
        assert_eq!(options.size_bytes, Some(64 << 20));
        let plain = Mount {
            tmpfs: Default::default(),
            ..tmpfs
        };
        assert!(engine_mount(&plain).tmpfs_options.is_none());
    }

    /// The error CI met once, when the engine broke off the stream of a pull.
    fn broken_stream() -> Error {
        Error::IOError {
            err: std::io::Error::other("bytes remaining on stream"),
        }
    }

    fn unknown_image() -> Error {
        Error::DockerResponseServerError {
            status_code: 404,
            message: "manifest unknown".into(),
        }
    }

    #[test]
    fn a_broken_stream_is_transient_and_an_answer_of_the_engine_is_not() {
        assert!(transient(&broken_stream()));
        assert!(transient(&Error::RequestTimeoutError));
        assert!(!transient(&unknown_image()));
        let within_the_stream = |text: &str| Error::DockerStreamError { error: text.into() };
        // As CI met it twice, when the registry broke off the download of a layer.
        assert!(transient(&within_the_stream(
            "failed to copy: read tcp 10.1.0.227:49674->150.171.69.10:443: read: connection reset by peer"
        )));
        assert!(transient(&within_the_stream("unexpected EOF")));
        assert!(transient(&within_the_stream(
            "net/http: TLS handshake timeout"
        )));
        assert!(!transient(&within_the_stream("manifest unknown")));
    }

    #[tokio::test]
    async fn a_pull_whose_stream_breaks_off_is_tried_again_until_it_succeeds() {
        let tries = AtomicU32::new(0);
        let done = with_retries(3, Duration::ZERO, transient, || async {
            match tries.fetch_add(1, Ordering::SeqCst) {
                0 => Err(broken_stream()),
                _ => Ok(()),
            }
        })
        .await;
        assert!(done.is_ok());
        assert_eq!(tries.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn the_tries_are_bounded_and_an_answer_of_the_engine_is_not_tried_again() {
        let tries = AtomicU32::new(0);
        let broken: Result<(), _> = with_retries(3, Duration::ZERO, transient, || async {
            tries.fetch_add(1, Ordering::SeqCst);
            Err(broken_stream())
        })
        .await;
        assert!(broken.is_err());
        assert_eq!(tries.load(Ordering::SeqCst), 3);

        let tries = AtomicU32::new(0);
        let unknown: Result<(), _> = with_retries(3, Duration::ZERO, transient, || async {
            tries.fetch_add(1, Ordering::SeqCst);
            Err(unknown_image())
        })
        .await;
        assert!(unknown.is_err());
        assert_eq!(tries.load(Ordering::SeqCst), 1);
    }

    /// The error bollard makes of an answer it cannot read, as its `decode_response` does.
    fn undecodable(e: serde_json::Error) -> Error {
        Error::JsonDataError {
            message: e.to_string(),
            column: e.column(),
        }
    }

    /// The error CI met on rootful Podman, listing while a container had just stopped.
    fn stopped_state() -> Error {
        let answer = r#"[{"Id":"a","State":"stopped"}]"#;
        undecodable(
            serde_json::from_str::<Vec<bollard::models::ContainerSummary>>(answer).unwrap_err(),
        )
    }

    #[tokio::test]
    async fn a_list_meeting_podmans_state_stopped_is_tried_again_and_another_answer_is_not() {
        assert!(passing_state(&stopped_state()));
        let inspected = r#"{"Id":"a","State":{"Status":"stopped"}}"#;
        assert!(passing_state(&undecodable(
            serde_json::from_str::<bollard::models::ContainerInspectResponse>(inspected)
                .unwrap_err()
        )));
        assert!(!passing_state(&broken_stream()));
        assert!(!passing_state(&Error::JsonDataError {
            message: "unknown variant `frozen`".into(),
            column: 1,
        }));

        let tries = AtomicU32::new(0);
        let listed = with_retries(5, Duration::ZERO, passing_state, || async {
            match tries.fetch_add(1, Ordering::SeqCst) {
                0 | 1 => Err(stopped_state()),
                _ => Ok(vec!["exited"]),
            }
        })
        .await;
        assert_eq!(listed.unwrap(), vec!["exited"]);
        assert_eq!(tries.load(Ordering::SeqCst), 3);
    }

    #[tokio::test]
    async fn an_answer_meeting_a_container_docker_removes_is_tried_again_and_another_500_is_not() {
        // The answer CI met on rootful Docker, measuring the engine's usage (`df`) while another
        // container was removed.
        let removed = || Error::DockerResponseServerError {
            status_code: 500,
            message: "failed to retrieve container list: rw layer snapshot not found for \
                      container 181ae9a4b9bc"
                .into(),
        };
        assert!(passing_state(&removed()));
        assert!(!passing_state(&Error::DockerResponseServerError {
            status_code: 500,
            message: "failed to retrieve container list: something else".into(),
        }));
        assert!(!passing_state(&Error::DockerResponseServerError {
            status_code: 404,
            message: "snapshot not found for container".into(),
        }));

        let tries = AtomicU32::new(0);
        let listed = with_retries(5, Duration::ZERO, passing_state, || async {
            match tries.fetch_add(1, Ordering::SeqCst) {
                0 => Err(removed()),
                _ => Ok(vec!["running"]),
            }
        })
        .await;
        assert_eq!(listed.unwrap(), vec!["running"]);
        assert_eq!(tries.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn the_forwarded_ports_are_read_from_the_metadata_label() {
        //! Verifies: API-daemon-exposes-app-ports
        let label = r#"[{"forwardPorts":[8000,3000]},{"forwardPorts":[3000,"db:5432"]}]"#;
        assert_eq!(forward_ports(label), [8000, 3000]);
        assert!(forward_ports("not json").is_empty());
        // A later entry's attributes of a port win; the other ports' come from the last that
        // sets them (API-daemon-exposes-app-ports §2).
        let label = r#"[{"portsAttributes":{"3000":{"label":"base"}},"otherPortsAttributes":{"onAutoForward":"silent"}},{"portsAttributes":{"3000":{"label":"app"}}}]"#;
        let attributes = ports_attributes(label);
        assert_eq!(attributes.of(3000).label.as_deref(), Some("app"));
        assert_eq!(
            attributes.of(8080).on_auto_forward,
            brood_devcontainer::OnAutoForward::Silent
        );
        assert!(ports_attributes("not json").is_empty());
    }

    // Verifies: API-container-env-in-remote-env G-24
    #[test]
    fn the_containers_environment_runs_from_the_first_equals_and_the_last_entry_counts() {
        let env = super::container_env(
            ["PATH=/usr/bin", "OPTS=a=b=c", "BARE", "EMPTY=", "PATH=/bin"]
                .map(String::from)
                .to_vec(),
        );
        let pairs: Vec<(&str, &str)> = env.iter().map(|(k, v)| (&k[..], &v[..])).collect();
        assert_eq!(pairs, [("OPTS", "a=b=c"), ("EMPTY", ""), ("PATH", "/bin")]);
    }

    // Verifies: API-workspace-usage G-29
    #[test]
    fn a_report_of_the_engine_reads_as_docker_stats_reads_it() {
        let report: bollard::models::ContainerStatsResponse =
            serde_json::from_value(serde_json::json!({
                "cpu_stats": { "cpu_usage": { "total_usage": 3_000_000_000u64 },
                               "system_cpu_usage": 20_000_000_000u64, "online_cpus": 4 },
                "precpu_stats": { "cpu_usage": { "total_usage": 2_000_000_000u64 },
                                  "system_cpu_usage": 10_000_000_000u64 },
                "memory_stats": { "usage": 600, "limit": 1000,
                                  "stats": { "inactive_file": 100 } },
                "pids_stats": { "current": 7 },
                "networks": { "eth0": { "rx_bytes": 10, "tx_bytes": 20 },
                              "eth1": { "rx_bytes": 1, "tx_bytes": 2 } },
                "blkio_stats": { "io_service_bytes_recursive": [
                    { "op": "read", "value": 5 }, { "op": "Write", "value": 6 },
                    { "op": "read", "value": 1 } ] }
            }))
            .unwrap();
        let usage = super::usage_of(&report);
        // 1 s of CPU in 10 s of the whole host's 4 CPUs: 40 % of one CPU.
        assert_eq!(usage.cpu_percent, Some(40.0));
        assert_eq!(usage.memory, Some(500));
        assert_eq!(usage.memory_limit, Some(1000));
        assert_eq!(usage.pids, Some(7));
        assert_eq!((usage.net_rx, usage.net_tx), (Some(11), Some(22)));
        assert_eq!((usage.block_read, usage.block_write), (Some(6), Some(6)));
        // Without the CPUs online, those the usage is counted for; cgroup v1's cache first.
        let older: bollard::models::ContainerStatsResponse =
            serde_json::from_value(serde_json::json!({
                "cpu_stats": { "cpu_usage": { "total_usage": 3_000_000_000u64,
                                              "percpu_usage": [1, 2] },
                               "system_cpu_usage": 20_000_000_000u64, "online_cpus": 0 },
                "precpu_stats": { "cpu_usage": { "total_usage": 2_000_000_000u64 },
                                  "system_cpu_usage": 10_000_000_000u64 },
                "memory_stats": { "usage": 600,
                                  "stats": { "inactive_file": 50, "total_inactive_file": 100 } }
            }))
            .unwrap();
        let usage = super::usage_of(&older);
        assert_eq!(usage.cpu_percent, Some(20.0));
        assert_eq!(usage.memory, Some(500));
        // A first report without an earlier sample has no share of CPU.
        let first: bollard::models::ContainerStatsResponse =
            serde_json::from_value(serde_json::json!({ "memory_stats": {} })).unwrap();
        assert_eq!(super::usage_of(&first), crate::Usage::default());
    }

    #[test]
    fn remote_env_is_read_only_from_a_container_brood_created() {
        let label = r#"[{"remoteUser":"dev","remoteEnv":{"PATH":"${containerEnv:PATH}:/x"}}]"#;
        let foreign = HashMap::from([("devcontainer.metadata".to_string(), label.to_string())]);
        assert_eq!(remote_settings(&foreign), (Some("dev".into()), Vec::new()));
        let mut ours = foreign.clone();
        ours.insert(crate::labels::NAME_LABEL.into(), "alpha".into());
        assert_eq!(remote_settings(&ours).1.len(), 1);
    }

    fn remote_user(label: &str) -> Option<String> {
        metadata(label).0
    }

    #[test]
    fn remote_user_takes_the_last_entry_that_names_one() {
        let metadata = r#"[{"remoteUser":"root"},{"id":"feature"},{"remoteUser":"vscode"},{}]"#;
        assert_eq!(remote_user(metadata).as_deref(), Some("vscode"));
    }

    #[test]
    fn remote_user_is_none_without_an_entry_or_with_bad_json() {
        assert_eq!(remote_user(r#"[{"id":"x"}]"#), None);
        assert_eq!(remote_user("not json"), None);
    }

    #[test]
    fn remote_env_merges_the_entries_and_keeps_an_unset() {
        let label = r#"[{"remoteEnv":{"A":"1","B":"x"}},{"remoteEnv":{"B":"2","C":null}}]"#;
        assert_eq!(
            metadata(label).1,
            [
                ("A".to_string(), Some("1".to_string())),
                ("B".into(), Some("2".into())),
                ("C".into(), None)
            ]
        );
    }

    #[test]
    fn an_image_without_a_tag_pulls_latest() {
        assert_eq!(pull_reference("debian"), ("debian", Some("latest")));
        assert_eq!(
            pull_reference("debian:bookworm-slim"),
            ("debian", Some("bookworm-slim"))
        );
        assert_eq!(
            pull_reference("localhost:5000/team/app"),
            ("localhost:5000/team/app", Some("latest"))
        );
        assert_eq!(
            pull_reference("localhost:5000/app:1"),
            ("localhost:5000/app", Some("1"))
        );
        assert_eq!(
            pull_reference("debian@sha256:ab"),
            ("debian@sha256:ab", None)
        );
    }

    #[test]
    fn selinux_is_found_by_its_name_among_the_security_options() {
        // Verifies: SEC-selinux-off-and-no-relabel
        let options = |list: &[&str]| list.iter().map(|o| o.to_string()).collect::<Vec<_>>();
        assert!(selinux_of(&options(&[
            "name=seccomp,profile=default",
            "name=rootless",
            "name=selinux",
        ])));
        assert!(selinux_of(&options(&["name=selinux,level=s0"])));
        assert!(!selinux_of(&options(&[
            "name=seccomp,profile=default",
            "name=rootless",
        ])));
        assert!(!selinux_of(&options(&["name=apparmor", "name=selinuxish"])));
        assert!(!selinux_of(&[]));
    }
}
