//! The images of a Definition set aside while a rebuild without the cache builds them anew
//! (API-workspace-rebuilt-from-its-definition §8).

use std::sync::Mutex;

use crate::{Backend, CoreError};

/// The repository of the names that images get while they stand aside.
pub const REPOSITORY: &str = "brood-replaced";

/// The tags a rebuild moved out of the way, each with the name its image has meanwhile.
#[derive(Default)]
pub(crate) struct Aside {
    moved: Mutex<Vec<(String, String)>>,
}

/// `name` as its repository and its tag.
fn parts(name: &str) -> (&str, &str) {
    name.rsplit_once(':').unwrap_or((name, "latest"))
}

impl Aside {
    /// Moves the tag `name` to a name of its own, so that the engine no longer holds it. Nothing
    /// is removed: the image keeps that name, and each container of it stays.
    pub async fn set<B: Backend>(&self, backend: &B, name: &str) -> Result<(), CoreError> {
        let (repository, tag) = parts(name);
        let kept = format!("{REPOSITORY}:{repository}-{tag}");
        backend.tag(name, REPOSITORY, parts(&kept).1).await?;
        self.moved.lock().unwrap().push((name.into(), kept));
        backend.untag(name).await
    }

    /// Ends the rebuild: moves each tag back where it `failed`, and takes every name of the
    /// rebuild's own away. An engine refuses to take the last name of an image a container uses,
    /// so each name goes to the image that took the tag first, and then from it.
    pub async fn end<B: Backend>(&self, backend: &B, failed: bool) -> Result<(), CoreError> {
        let moved = std::mem::take(&mut *self.moved.lock().unwrap());
        let mut first = Ok(());
        for (name, kept) in moved {
            let (from, to) = if failed {
                (&kept, &name)
            } else {
                (&name, &kept)
            };
            let (repository, tag) = parts(to);
            let ended = match backend.tag(from, repository, tag).await {
                Ok(()) => backend.untag(&kept).await,
                Err(e) => Err(e),
            };
            first = first.and(ended);
        }
        first
    }
}
