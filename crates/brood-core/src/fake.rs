//! A Backend for the unit tests, which keeps containers in memory and records each call.

use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;

use crate::{
    Backend, BuildRequest, ContainerInfo, ContainerSpec, ContainerSummary, CoreError, ImageInfo,
    Tunnel,
};

/// An exec as the fake recorded it: the command, the user, and the environment.
pub(crate) type Exec = (Vec<String>, Option<String>, Vec<String>);

/// A change on the host that happens during a call of the engine.
pub(crate) type Change = Box<dyn FnOnce() + Send>;

#[derive(Default)]
pub(crate) struct FakeBackend {
    /// What `inspect` answers for any container.
    pub info: ContainerInfo,
    pub containers: Mutex<Vec<ContainerSummary>>,
    /// The calls that change the engine, in order: `pull <image>`, `create`, `start <id>`.
    pub calls: Mutex<Vec<String>>,
    pub created: Mutex<Vec<ContainerSpec>>,
    /// The containers made only to stat what their image holds, labelled `brood.helper=probe`,
    /// which never start. Apart from `calls` and `created`, whose order they would only shift.
    pub probes: Mutex<Vec<ContainerSpec>>,
    /// The probes removed, by id.
    pub probes_removed: Mutex<Vec<String>>,
    pub uploads: Mutex<Vec<Vec<u8>>>,
    /// The containers made to write a volume of git's configuration, labelled
    /// `brood.helper=git`, each with the archives uploaded into it; apart from `calls`, `created`,
    /// and `uploads`, whose order they would only shift. `calls` holds `write <volume>` for each
    /// archive.
    pub git_writes: Mutex<Vec<(ContainerSpec, Vec<Vec<u8>>)>>,
    /// The message the upload into such a container fails with, where it fails.
    pub git_write_fails: Option<String>,
    pub execs: Mutex<Vec<Exec>>,
    /// The detached execs, as `execs` records them.
    pub detached: Mutex<Vec<Exec>>,
    /// The first byte each exec's tunnel carries, in order: a relay's answer; 1, a server
    /// answered, once none is left.
    pub relay_answers: Mutex<VecDeque<u8>>,
    /// The archives `download` answers, by path; any other path holds nothing.
    pub files: Mutex<HashMap<String, Vec<u8>>>,
    /// The paths `download` was asked for, in order.
    pub downloads: Mutex<Vec<String>>,
    /// Whether `file_size` fails, as an engine without the stat of a path does.
    pub stat_fails: bool,
    /// The exit codes `wait` answers, in order; 0 once none is left.
    pub exits: Mutex<VecDeque<i64>>,
    /// What `logs` answers.
    pub log: String,
    /// The commands `run` ran: the container, the command, and the user.
    pub runs: Mutex<Vec<Exec>>,
    /// What `run` answers for `id -un`: the image's user.
    pub image_user: String,
    /// Whether the engine runs rootful; a fake runs rootless unless a test says so.
    pub rootful: bool,
    /// What `capacity` answers.
    pub capacity: crate::Capacity,
    /// What `usage` answers, for every container.
    pub usage: crate::Usage,
    /// Whether the engine maps the host user by `keep-id`, as rootless Podman does.
    pub keep_id: bool,
    /// Whether the engine confines its containers by SELinux.
    pub selinux: bool,
    /// The images the engine holds, by name; `pull` adds one with the id `id-<name>`.
    pub images: Mutex<HashMap<String, ImageInfo>>,
    /// The symbolic links `link_target` answers, by path.
    pub links: Mutex<HashMap<String, String>>,
    /// The builds, in order: the archive, and what it was built with.
    pub builds: Mutex<Vec<(Vec<u8>, BuildRequest)>>,
    /// The message a build fails with, where it fails.
    pub build_fails: Option<String>,
    /// The message a commit fails with, where it fails, and after how many lookups the image of
    /// its tag stands all the same, as where another start still commits it; none, never.
    pub commit_fails: Option<(String, Option<usize>)>,
    /// The image a failed commit leaves to stand after so many more lookups.
    pub committed_later: Mutex<Option<(String, ImageInfo, usize)>>,
    /// What `run` answers, by a text its command's last part contains, as exit code and output;
    /// `id -un` and any other command answer as before.
    pub run_answers: Mutex<Vec<(String, i64, String)>>,
    /// The message `list` fails with, where it fails, as an engine that cannot list does.
    pub list_fails: Option<String>,
    /// The message `pause` fails with, where it fails.
    pub pause_fails: Option<String>,
    /// The message `create` fails with, where it fails.
    pub create_fails: Option<String>,
    /// The message `remove_volume` fails with, where it fails.
    pub remove_volume_fails: Option<String>,
    /// The image whose pull fails, with the message, as an engine offline without it.
    pub pull_fails: Option<(String, String)>,
    /// What happens on the host while the engine removes the container of this id.
    pub on_remove: Mutex<Option<(String, Change)>>,
    /// The volumes `volumes` answers, by name and the folder that holds each.
    pub volumes: Vec<(String, String)>,
    /// The volumes made by `create_volume`, or given as made before, with their labels; `volumes`
    /// answers them too.
    pub made_volumes: Mutex<Vec<(String, HashMap<String, String>)>>,
}

impl FakeBackend {
    fn call(&self, call: String) {
        self.calls.lock().unwrap().push(call);
    }
}

impl Backend for FakeBackend {
    async fn list(&self, label: &str) -> Result<Vec<ContainerSummary>, CoreError> {
        if let Some(message) = &self.list_fails {
            return Err(CoreError::Engine(message.clone()));
        }
        let containers = self.containers.lock().unwrap();
        Ok(containers
            .iter()
            .filter(|c| c.labels.contains_key(label))
            .cloned()
            .collect())
    }

    async fn containers(&self) -> Result<Vec<crate::ContainerEntry>, CoreError> {
        if let Some(message) = &self.list_fails {
            return Err(CoreError::Engine(message.clone()));
        }
        let containers = self.containers.lock().unwrap();
        Ok(containers
            .iter()
            .map(|c| crate::ContainerEntry {
                id: c.id.clone(),
                name: c.id.clone(),
                state: c.state.clone(),
                labels: c.labels.clone(),
                ..Default::default()
            })
            .collect())
    }

    async fn build(
        &self,
        archive: Vec<u8>,
        request: &BuildRequest,
        output: &(dyn Fn(String) + Send + Sync),
    ) -> Result<(), CoreError> {
        let tag = &request.tag;
        self.call(format!("build {tag}"));
        output("Step 1/1 : FROM debian\n".into());
        if let Some(message) = &self.build_fails {
            return Err(CoreError::Engine(format!("building {tag}: {message}")));
        }
        self.builds.lock().unwrap().push((archive, request.clone()));
        self.images.lock().unwrap().insert(
            tag.to_string(),
            ImageInfo {
                id: format!("id-{tag}"),
                ..Default::default()
            },
        );
        Ok(())
    }

    async fn pull(&self, image: &str) -> Result<(), CoreError> {
        self.call(format!("pull {image}"));
        if let Some((failing, message)) = &self.pull_fails
            && failing == image
        {
            return Err(CoreError::Engine(message.clone()));
        }
        self.images
            .lock()
            .unwrap()
            .entry(image.to_string())
            .or_insert_with(|| ImageInfo {
                id: format!("id-{image}"),
                ..Default::default()
            });
        Ok(())
    }

    async fn pull_anew(&self, image: &str) -> Result<(), CoreError> {
        self.call(format!("pull anew {image}"));
        let held = ImageInfo {
            id: format!("newer-{image}"),
            ..Default::default()
        };
        self.images.lock().unwrap().insert(image.into(), held);
        Ok(())
    }

    async fn tag(&self, image: &str, repo: &str, tag: &str) -> Result<(), CoreError> {
        self.call(format!("tag {image} {repo}:{tag}"));
        let mut images = self.images.lock().unwrap();
        let held = images.get(image).cloned();
        let held = held.ok_or_else(|| CoreError::Engine(format!("no image {image}")))?;
        images.insert(format!("{repo}:{tag}"), held);
        Ok(())
    }

    async fn untag(&self, name: &str) -> Result<(), CoreError> {
        self.call(format!("untag {name}"));
        let gone = self.images.lock().unwrap().remove(name);
        gone.map(|_| ())
            .ok_or_else(|| CoreError::Engine(format!("no image {name}")))
    }

    async fn image(&self, image: &str) -> Result<Option<ImageInfo>, CoreError> {
        let mut later = self.committed_later.lock().unwrap();
        let due = match later.as_mut() {
            Some((name, _, looks)) if name == image => match *looks {
                0 => true,
                _ => {
                    *looks -= 1;
                    false
                }
            },
            _ => false,
        };
        if due && let Some((name, info, _)) = later.take() {
            self.images.lock().unwrap().insert(name, info);
        }
        drop(later);
        Ok(self.images.lock().unwrap().get(image).cloned())
    }

    async fn commit(
        &self,
        container: &str,
        repo: &str,
        tag: &str,
        config: ImageInfo,
    ) -> Result<(), CoreError> {
        let name = format!("{repo}:{tag}");
        self.call(format!("commit {container} {name}"));
        let image = ImageInfo {
            id: format!("id-{name}"),
            ..config
        };
        match &self.commit_fails {
            Some((message, standing)) => {
                if let Some(looks) = *standing {
                    *self.committed_later.lock().unwrap() = Some((name, image, looks));
                }
                Err(CoreError::Engine(message.clone()))
            }
            None => {
                self.images.lock().unwrap().insert(name, image);
                Ok(())
            }
        }
    }

    async fn create(&self, spec: ContainerSpec) -> Result<String, CoreError> {
        if spec
            .labels
            .get(crate::labels::HELPER_LABEL)
            .map(String::as_str)
            == Some("probe")
        {
            let mut probes = self.probes.lock().unwrap();
            probes.push(spec);
            return Ok(format!("probe{}", probes.len() - 1));
        }
        if spec
            .labels
            .get(crate::labels::HELPER_LABEL)
            .map(String::as_str)
            == Some(crate::git_config::WRITER)
        {
            let mut writes = self.git_writes.lock().unwrap();
            writes.push((spec, Vec::new()));
            return Ok(format!("git-writer{}", writes.len() - 1));
        }
        self.call("create".into());
        if let Some(message) = &self.create_fails {
            return Err(CoreError::Engine(message.clone()));
        }
        let mut containers = self.containers.lock().unwrap();
        // Numbered by creation, so that a removed container frees no id.
        let id = format!("new{}", self.created.lock().unwrap().len());
        containers.push(ContainerSummary {
            id: id.clone(),
            labels: spec.labels.clone(),
            state: "created".into(),
        });
        self.created.lock().unwrap().push(spec);
        Ok(id)
    }

    async fn start(&self, container: &str) -> Result<(), CoreError> {
        self.call(format!("start {container}"));
        for c in self.containers.lock().unwrap().iter_mut() {
            if c.id == container {
                c.state = "running".into();
            }
        }
        Ok(())
    }

    async fn inspect(&self, _container: &str) -> Result<ContainerInfo, CoreError> {
        Ok(self.info.clone())
    }

    async fn upload(&self, container: &str, path: &str, archive: Vec<u8>) -> Result<(), CoreError> {
        if let Some(n) = container.strip_prefix("git-writer") {
            let mut writes = self.git_writes.lock().unwrap();
            let (spec, archives) = &mut writes[n.parse::<usize>().unwrap()];
            let volume = spec.mounts[0].source.clone().unwrap_or_default();
            self.call(format!("write {volume}"));
            if let Some(message) = &self.git_write_fails {
                return Err(CoreError::Engine(message.clone()));
            }
            // An upload outside the volume's mount lands in the writer's own layer, as Podman puts
            // it where the container does not run, and so in no volume.
            assert_eq!(path, spec.mounts[0].target, "an upload outside the volume");
            archives.push(archive);
            return Ok(());
        }
        assert_eq!(path, "/", "an upload of a program at the root");
        self.uploads.lock().unwrap().push(archive);
        Ok(())
    }

    async fn rootless(&self) -> Result<bool, CoreError> {
        Ok(!self.rootful)
    }

    async fn capacity(&self) -> Result<crate::Capacity, CoreError> {
        Ok(self.capacity)
    }

    async fn data_folders(&self) -> Result<Vec<std::path::PathBuf>, CoreError> {
        Ok(Vec::new())
    }

    async fn usage(&self, container: &str) -> Result<crate::Usage, CoreError> {
        self.calls
            .lock()
            .unwrap()
            .push(format!("usage {container}"));
        Ok(self.usage.clone())
    }

    async fn storage(&self, container: &str) -> Result<Option<crate::Storage>, CoreError> {
        self.call(format!("storage {container}"));
        Ok(None)
    }

    async fn keep_id(&self) -> Result<bool, CoreError> {
        Ok(self.keep_id)
    }

    async fn selinux(&self) -> Result<bool, CoreError> {
        Ok(self.selinux)
    }

    async fn create_volume(
        &self,
        name: &str,
        labels: &HashMap<String, String>,
    ) -> Result<(), CoreError> {
        self.call(format!("volume {name}"));
        let mut made = self.made_volumes.lock().unwrap();
        if !made.iter().any(|(n, _)| n == name) {
            made.push((name.to_string(), labels.clone()));
        }
        Ok(())
    }

    async fn remove_volume(&self, name: &str) -> Result<(), CoreError> {
        self.call(format!("remove volume {name}"));
        if let Some(message) = &self.remove_volume_fails {
            return Err(CoreError::Engine(message.clone()));
        }
        self.made_volumes.lock().unwrap().retain(|(n, _)| n != name);
        Ok(())
    }

    async fn wait(&self, container: &str) -> Result<i64, CoreError> {
        self.call(format!("wait {container}"));
        Ok(self.exits.lock().unwrap().pop_front().unwrap_or(0))
    }

    async fn logs(&self, _container: &str) -> Result<String, CoreError> {
        Ok(self.log.clone())
    }

    async fn follow_logs(&self, _: &str, _: i64) -> Result<crate::LogStream, CoreError> {
        Ok(Box::pin(futures_util::stream::empty()))
    }

    async fn volumes(&self) -> Result<Vec<crate::VolumeEntry>, CoreError> {
        let entry = |(name, mountpoint): &(String, String)| crate::VolumeEntry {
            name: name.clone(),
            driver: "local".into(),
            scope: "local".into(),
            mountpoint: mountpoint.clone(),
            created: String::new(),
            labels: HashMap::new(),
        };
        let mut volumes: Vec<crate::VolumeEntry> = self.volumes.iter().map(entry).collect();
        let made = self.made_volumes.lock().unwrap();
        volumes.extend(made.iter().map(|(name, labels)| crate::VolumeEntry {
            labels: labels.clone(),
            ..entry(&(name.clone(), String::new()))
        }));
        Ok(volumes)
    }

    async fn networks(&self) -> Result<Vec<crate::NetworkEntry>, CoreError> {
        Ok(Vec::new())
    }

    async fn volume_sizes(&self) -> Result<HashMap<String, i64>, CoreError> {
        Ok(HashMap::new())
    }

    async fn tail_logs(&self, _: &str, _: usize) -> Result<crate::LogStream, CoreError> {
        Ok(Box::pin(futures_util::stream::empty()))
    }

    async fn remove(&self, container: &str) -> Result<(), CoreError> {
        if container.starts_with("probe") {
            self.probes_removed.lock().unwrap().push(container.into());
            return Ok(());
        }
        if container.starts_with("git-writer") {
            return Ok(());
        }
        self.call(format!("remove {container}"));
        let change = self
            .on_remove
            .lock()
            .unwrap()
            .take_if(|(id, _)| id == container);
        if let Some((_, change)) = change {
            change();
        }
        self.containers
            .lock()
            .unwrap()
            .retain(|c| c.id != container);
        Ok(())
    }

    async fn pause(&self, container: &str) -> Result<(), CoreError> {
        self.call(format!("pause {container}"));
        if let Some(message) = &self.pause_fails {
            return Err(CoreError::Engine(message.clone()));
        }
        Ok(())
    }

    async fn unpause(&self, container: &str) -> Result<(), CoreError> {
        self.call(format!("unpause {container}"));
        Ok(())
    }

    async fn stop(&self, container: &str) -> Result<(), CoreError> {
        self.call(format!("stop {container}"));
        Ok(())
    }

    async fn remove_stopped(&self, container: &str) -> Result<(), CoreError> {
        self.call(format!("remove stopped {container}"));
        Ok(())
    }

    async fn removed_once_stopped(&self, _: &str) -> Result<bool, CoreError> {
        Ok(false)
    }

    async fn file_size(&self, _container: &str, path: &str) -> Result<Option<u64>, CoreError> {
        if self.stat_fails {
            return Err(CoreError::Engine("no stat of a path".into()));
        }
        Ok(self
            .files
            .lock()
            .unwrap()
            .get(path)
            .and_then(|archive| crate::place::file_in_archive(archive))
            .map(|content| content.len() as u64))
    }

    async fn link_target(&self, _: &str, path: &str) -> Result<Option<String>, CoreError> {
        Ok(self.links.lock().unwrap().get(path).cloned())
    }

    async fn download_stream(
        &self,
        container: &str,
        path: &str,
    ) -> Result<Option<crate::Archive>, CoreError> {
        let held = self.download(container, path).await?;
        Ok(held.map(|bytes| Box::pin(std::io::Cursor::new(bytes)) as crate::Archive))
    }

    async fn download(&self, _container: &str, path: &str) -> Result<Option<Vec<u8>>, CoreError> {
        self.downloads.lock().unwrap().push(path.to_string());
        Ok(self.files.lock().unwrap().get(path).cloned())
    }

    async fn run(
        &self,
        container: &str,
        command: Vec<String>,
        user: Option<String>,
    ) -> Result<(i64, String), CoreError> {
        self.call(format!("run {container}"));
        let last = command.last().cloned().unwrap_or_default();
        let scripted = self
            .run_answers
            .lock()
            .unwrap()
            .iter()
            .find(|(text, _, _)| last.contains(text.as_str()))
            .map(|(_, code, output)| (*code, output.clone()));
        let (code, answer) = if command == ["id", "-un"] {
            (0, format!("{}\n", self.image_user))
        } else {
            scripted.unwrap_or_default()
        };
        self.runs
            .lock()
            .unwrap()
            .push((command, user, vec![container.to_string()]));
        Ok((code, answer))
    }

    async fn exec(
        &self,
        _container: &str,
        command: Vec<String>,
        user: Option<String>,
        env: Vec<String>,
    ) -> Result<Tunnel, CoreError> {
        self.execs.lock().unwrap().push((command, user, env));
        let first = self.relay_answers.lock().unwrap().pop_front().unwrap_or(1);
        let (ours, mut theirs) = tokio::io::duplex(16);
        tokio::io::AsyncWriteExt::write_all(&mut theirs, &[first])
            .await
            .map_err(CoreError::Io)?;
        Ok(Box::pin(ours))
    }

    async fn exec_detached(
        &self,
        _container: &str,
        command: Vec<String>,
        user: Option<String>,
        env: Vec<String>,
    ) -> Result<(), CoreError> {
        self.detached.lock().unwrap().push((command, user, env));
        Ok(())
    }
}
