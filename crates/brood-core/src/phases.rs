//! The phases of a start as it reports them, where it reports them, and what it reached: what
//! `workspace`, `start_steps`, `build`, `features`, `display`, and `rebuild` share, so that none
//! of them depends on another for them.

/// A step of `brood up` that can take a while, as it begins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Cloning a Git URL, or finding the clone made before.
    Cloning(String),
    /// Reading the Definition of a clone in the volume.
    ReadingDefinition,
    /// Pulling the image where the engine lacks it.
    Pulling(String),
    /// Building the image from the Dockerfile, by its path, where the engine lacks it.
    Building(String),
    /// Resolving a Feature's digest and fetching it where the volume lacks it.
    FetchingFeature(String),
    /// Installing the Features into the derived image, by their digest references.
    InstallingFeature(String),
    /// A Feature of the Definition was left out, since Brood brings its program itself, as a
    /// sentence (OPS-programs-current-from-host-copies §14).
    FeaturesReplaced(String),
    /// Loading the latest release of `gh` on the host, which had no copy of it.
    LoadingGh,
    /// Placing `gh`, which the Workspace lacked, with a sentence where the host's copy was not
    /// checked for a newer version (OPS-programs-current-from-host-copies §8, §11).
    InstallingGh(Option<String>),
    /// The Workspace has no `gh`, though it was asked for, for the reason given
    /// (OPS-programs-current-from-host-copies §10, §11).
    GhMissing(String),
    /// Something the Definition asks for that Brood accepts and does not apply, as a sentence.
    NotApplied(String),
    /// The Workspace shares the host's network, by `--network host`
    /// (API-run-args-named-or-refused §4).
    HostNetwork,
    /// The engine offers less than `hostRequirements` asks, as a sentence; the Workspace starts all
    /// the same (API-host-requirements-checked-not-enforced §3).
    HostRequirements(String),
    /// A new container gets no login (SEC-logins-host-or-none-chosen §4); why a trusted source
    /// gave none, as a sentence, where one matches.
    LoginsWithheld(Option<String>),
    /// A trusted source gives a new container its logins, as a sentence
    /// (SEC-logins-host-or-none-chosen §16).
    LoginsTrusted(String),
    /// `logins.gh` `auto` gave a local folder's new container `gh`'s login by the GitHub remote it
    /// names, or none, as a sentence (SEC-logins-host-or-none-chosen §18).
    LoginsByRemote(String),
    /// A mount of the Definition was left out, and what lies there now, as a sentence
    /// (SEC-logins-host-or-none-chosen §8).
    LoginsReplaced(String),
    /// The host lacks a login the Workspace gets, as a sentence
    /// (SEC-logins-host-or-none-chosen §9).
    LoginsMissing(String),
    /// Where Claude Code keeps the new container's data, and what comes from the host, as a
    /// sentence (OPS-claude-data-kept-per-workspace §13).
    ClaudeData(String),
    /// A folder of Claude Code's data of the same source was taken up, as a sentence
    /// (OPS-claude-data-kept-per-workspace §3).
    ClaudeDataKept(String),
    /// The entries of the host's Claude Code folder that Brood does not know, bound read-only, as
    /// a sentence (OPS-claude-data-kept-per-workspace §6).
    ClaudeDataShared(String),
    /// A new container whose remote user is root under a rootful engine gets no login of Claude
    /// Code, as a sentence with how to get one (OPS-claude-data-kept-per-workspace §4).
    ClaudeLoginWithheld(String),
    /// Running a lifecycle command, by its property and the entry of an object.
    RunningCommand(String),
    /// Output of a lifecycle command, as it comes.
    Output(String),
    /// The container binds a host path under an engine that confines by SELinux, and runs with
    /// `label=disable` (SEC-selinux-off-and-no-relabel §4).
    SelinuxOff,
    /// Creating the container.
    Creating,
    /// Starting the container.
    Starting,
    /// Giving a clone in the volume to the remote user.
    GivingClone,
}

impl Phase {
    /// A stable name of the phase, for the API.
    pub fn key(&self) -> &'static str {
        match self {
            Self::Cloning(_) => "cloning",
            Self::ReadingDefinition => "reading-definition",
            Self::Pulling(_) => "pulling",
            Self::Building(_) => "building",
            Self::FetchingFeature(_) => "fetching-feature",
            Self::InstallingFeature(_) => "installing-feature",
            Self::FeaturesReplaced(_) => "features-replaced",
            Self::LoadingGh => "loading-gh",
            Self::InstallingGh(_) => "installing-gh",
            Self::GhMissing(_) => "gh-missing",
            Self::NotApplied(_) => "not-applied",
            Self::HostNetwork => "host-network",
            Self::HostRequirements(_) => "host-requirements",
            Self::LoginsWithheld(_) => "logins-withheld",
            Self::LoginsTrusted(_) => "logins-trusted",
            Self::LoginsByRemote(_) => "logins-by-remote",
            Self::LoginsReplaced(_) => "logins-replaced",
            Self::LoginsMissing(_) => "logins-missing",
            Self::ClaudeData(_) => "claude-data",
            Self::ClaudeDataKept(_) => "claude-data-kept",
            Self::ClaudeDataShared(_) => "claude-data-shared",
            Self::ClaudeLoginWithheld(_) => "claude-login-withheld",
            Self::SelinuxOff => "selinux-off",
            Self::RunningCommand(_) => "running-command",
            Self::Output(_) => "output",
            Self::Creating => "creating",
            Self::Starting => "starting",
            Self::GivingClone => "giving-clone",
        }
    }

    /// What the phase works on, where it names one: the URL, the image, or the Feature.
    pub fn detail(&self) -> Option<&str> {
        match self {
            Self::Cloning(what)
            | Self::Pulling(what)
            | Self::Building(what)
            | Self::FetchingFeature(what)
            | Self::InstallingFeature(what)
            | Self::FeaturesReplaced(what)
            | Self::InstallingGh(Some(what))
            | Self::GhMissing(what)
            | Self::NotApplied(what)
            | Self::HostRequirements(what)
            | Self::LoginsWithheld(Some(what))
            | Self::LoginsTrusted(what)
            | Self::LoginsByRemote(what)
            | Self::LoginsReplaced(what)
            | Self::LoginsMissing(what)
            | Self::ClaudeData(what)
            | Self::ClaudeDataKept(what)
            | Self::ClaudeDataShared(what)
            | Self::ClaudeLoginWithheld(what)
            | Self::RunningCommand(what)
            | Self::Output(what) => Some(what),
            Self::HostNetwork => Some(
                "the Workspace shares the host's network, and reaches each port on its loopback",
            ),
            Self::LoginsWithheld(None) => Some(
                "the Workspace gets no login of Claude Code or gh; --logins host gives it the host's",
            ),
            Self::SelinuxOff => Some(
                "the Workspace binds a host path, and SELinux does not separate its container from \
                 the host: it runs with label=disable",
            ),
            _ => None,
        }
    }
}

/// Where `brood up` reports each phase as it begins; it may be called from any thread.
pub type Progress<'a> = &'a (dyn Fn(Phase) + Send + Sync);

/// What `brood up` did to reach a running Workspace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// It created and started a new container.
    Created,
    /// It started the stopped container of the Workspace.
    Started,
    /// The Workspace was running already.
    Running,
}
