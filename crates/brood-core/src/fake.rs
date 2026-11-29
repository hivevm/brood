//! A Backend for the unit tests, which keeps containers in memory and records each call.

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
        let id = format!("new{}", containers.len());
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
