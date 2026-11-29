//! A Backend for the unit tests, which keeps containers in memory and records each call.

use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;

use crate::{Backend, ContainerInfo, ContainerSpec, ContainerSummary, CoreError, Tunnel};

/// An exec as the fake recorded it: the command, the user, and the environment.
pub(crate) type Exec = (Vec<String>, Option<String>, Vec<String>);

#[derive(Default)]
pub(crate) struct FakeBackend {
    /// What `inspect` answers for any container.
    pub info: ContainerInfo,
    pub containers: Mutex<Vec<ContainerSummary>>,
    /// The calls that change the engine, in order: `pull <image>`, `create`, `start <id>`.
    pub calls: Mutex<Vec<String>>,
    pub created: Mutex<Vec<ContainerSpec>>,
    pub uploads: Mutex<Vec<Vec<u8>>>,
    pub execs: Mutex<Vec<Exec>>,
    /// The archives `download` answers, by path; any other path holds nothing.
    pub files: Mutex<HashMap<String, Vec<u8>>>,
    /// The exit codes `wait` answers, in order; 0 once none is left.
    pub exits: Mutex<VecDeque<i64>>,
    /// What `logs` answers.
    pub log: String,
    /// The commands `run` ran: the container, the command, and the user.
    pub runs: Mutex<Vec<Exec>>,
    /// What `run` answers for `id -un`: the image's user.
    pub image_user: String,
    /// Whether the engine runs rootless.
    pub rootless: bool,
}

impl FakeBackend {
    fn call(&self, call: String) {
        self.calls.lock().unwrap().push(call);
    }
}

impl Backend for FakeBackend {
    async fn list(&self, label: &str) -> Result<Vec<ContainerSummary>, CoreError> {
        let containers = self.containers.lock().unwrap();
        Ok(containers
            .iter()
            .filter(|c| c.labels.contains_key(label))
            .cloned()
            .collect())
    }

    async fn pull(&self, image: &str) -> Result<(), CoreError> {
        self.call(format!("pull {image}"));
        Ok(())
    }

    async fn create(&self, spec: ContainerSpec) -> Result<String, CoreError> {
        self.call("create".into());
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

    async fn upload(&self, _container: &str, archive: Vec<u8>) -> Result<(), CoreError> {
        self.uploads.lock().unwrap().push(archive);
        Ok(())
    }

    async fn rootless(&self) -> Result<bool, CoreError> {
        Ok(self.rootless)
    }

    async fn create_volume(&self, name: &str) -> Result<(), CoreError> {
        self.call(format!("volume {name}"));
        Ok(())
    }

    async fn wait(&self, container: &str) -> Result<i64, CoreError> {
        self.call(format!("wait {container}"));
        Ok(self.exits.lock().unwrap().pop_front().unwrap_or(0))
    }

    async fn logs(&self, _container: &str) -> Result<String, CoreError> {
        Ok(self.log.clone())
    }

    async fn remove(&self, container: &str) -> Result<(), CoreError> {
        self.call(format!("remove {container}"));
        self.containers
            .lock()
            .unwrap()
            .retain(|c| c.id != container);
        Ok(())
    }

    async fn download(&self, _container: &str, path: &str) -> Result<Option<Vec<u8>>, CoreError> {
        Ok(self.files.lock().unwrap().get(path).cloned())
    }

    async fn run(
        &self,
        container: &str,
        command: Vec<String>,
        user: Option<String>,
    ) -> Result<(i64, String), CoreError> {
        self.call(format!("run {container}"));
        let answer = if command == ["id", "-un"] {
            format!("{}\n", self.image_user)
        } else {
            String::new()
        };
        self.runs
            .lock()
            .unwrap()
            .push((command, user, vec![container.to_string()]));
        Ok((0, answer))
    }

    async fn exec(
        &self,
        _container: &str,
        command: Vec<String>,
        user: Option<String>,
        env: Vec<String>,
    ) -> Result<Tunnel, CoreError> {
        self.execs.lock().unwrap().push((command, user, env));
        Ok(Box::pin(tokio::io::duplex(16).0))
    }
}
