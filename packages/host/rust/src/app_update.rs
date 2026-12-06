//! The host calls of the application update (docs/spec/installation.md#application-update).

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use soksak_sok::appupdate::{self, AppUpdateState};

/// Reads the registry index and returns the candidate of an application that runs core version `running` for the
/// release `key`. A configuration directory without a registry, such as the directory of a new instance, offers no candidate: the
/// state has no available update, and the host stores the info record `application update: no registry is configured`, as the
/// update of the plugins at start does (docs/spec/installation.md#application-update).
pub fn read_state(config_dir: &Path, running: &str, key: &str) -> Result<AppUpdateState, String> {
    if !soksak_sok::plugins::registry_configured(config_dir)? {
        crate::application_log::log_info("application update", "no registry is configured");
        return Ok(AppUpdateState {
            version: running.to_string(),
            available: None,
        });
    }
    appupdate::read_app_update_state(config_dir, running, key)
}

/// Prepares the candidate of the running executable: it fails when `version` is not the candidate for `key`, so the host stages
/// only the version that the registry index offers now.
pub fn stage(
    config_dir: &Path,
    running: &str,
    key: &str,
    version: &str,
) -> Result<PathBuf, String> {
    let state = read_state(config_dir, running, key)?;
    match state.available {
        Some(update) if update.version == version => {
            appupdate::stage_app_update(config_dir, &update)
        }
        _ => Err(format!(
            "application update: {version} is not the candidate of core {running}"
        )),
    }
}

/// The key of the core release of this application: its platform and host.
fn key() -> Result<String, String> {
    Ok(format!(
        "{}-{}",
        soksak_sok::current_platform()?,
        crate::framework::application_name()
    ))
}

/// The argument of the appUpdateStage call.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageRequest {
    pub version: String,
}

/// The answer of appUpdateStage.
#[derive(Serialize)]
pub struct Staged {
    pub bundle: String,
}

/// One preparation at a time.
static STAGING: Mutex<()> = Mutex::new(());

/// The page's appUpdateState call.
pub fn state(config_dir: &Path) -> Result<AppUpdateState, String> {
    read_state(config_dir, soksak_sok::version::CORE_VERSION, &key()?)
}

/// The page's appUpdateStage call: it downloads, checks and extracts the release of the candidate.
pub fn stage_call(config_dir: &Path, request: StageRequest) -> Result<Staged, String> {
    let Ok(_staging) = STAGING.try_lock() else {
        return Err("application update: another update is being prepared".into());
    };
    let bundle = stage(
        config_dir,
        soksak_sok::version::CORE_VERSION,
        &key()?,
        &request.version,
    )?;
    Ok(Staged {
        bundle: bundle.display().to_string(),
    })
}

/// Checks the staged bundle and prepares the command that replaces the bundle that the person keeps: the original bundle when
/// macOS runs the application from a copy of App Translocation, and the running bundle otherwise. sok runs from a copy under
/// updates/ of the configuration directory, because the bundle that holds the running sok is replaced. The bundle must
/// be a staged bundle under that folder, and the executable must run from an application bundle; the arguments are those
/// of the application that starts again.
pub fn prepare_start(
    config_dir: &Path,
    executable: &Path,
    bundle: &Path,
    pid: u32,
    arguments: &[String],
) -> Result<Command, String> {
    let updates = config_dir.join("updates");
    if !bundle.starts_with(&updates)
        || bundle
            .extension()
            .is_none_or(|extension| extension != "app")
    {
        return Err(format!(
            "application update: {} is not a staged bundle under {}",
            bundle.display(),
            updates.display()
        ));
    }
    if !bundle.join("Contents/Info.plist").is_file() {
        return Err(format!(
            "application update: {} is not an application bundle",
            bundle.display()
        ));
    }
    let not_bundled = || {
        format!(
            "application update: {} does not run from an application bundle",
            executable.display()
        )
    };
    let macos = executable.parent().ok_or_else(not_bundled)?;
    let running = macos
        .parent()
        .and_then(Path::parent)
        .filter(|target| {
            target
                .extension()
                .is_some_and(|extension| extension == "app")
        })
        .filter(|_| macos.file_name().is_some_and(|name| name == "MacOS"))
        .ok_or_else(not_bundled)?;
    let target = crate::platform::current()
        .and_then(|platform| platform.bundle_original_path(running))
        .map_err(|error| {
            format!(
                "application update: {}: cannot read the original location of the bundle: {error}",
                running.display()
            )
        })?;
    let copied = updates.join("sok");
    std::fs::copy(macos.join("sok"), &copied)
        .map_err(|error| format!("application update: {error}"))?;
    soksak_sok::platform::current()
        .and_then(|platform| platform.set_executable(&copied, true))
        .map_err(|error| format!("application update: {error}"))?;
    let mut command = Command::new(&copied);
    command
        .args(["app", "update", "--wait"])
        .arg(pid.to_string())
        .arg("--bundle")
        .arg(bundle)
        .arg("--target")
        .arg(&target);
    if !arguments.is_empty() {
        command.arg("--").args(arguments);
    }
    // The command outlives this process, so its failure message has no other reader than the standard error file of this run
    // (docs/spec/logging.md#files); the command keeps the standard error of the host.
    command.stderr(Stdio::inherit());
    crate::platform::current()
        .and_then(|platform| platform.new_session(&mut command))
        .map_err(|error| format!("application update: {error}"))?;
    Ok(command)
}

/// Starts the detached command that replaces the bundle and stores the event `host.update.start` with the pid of the
/// command and its command line. The command waits for the end of this process, so the host starts it before the final
/// flush of the event log, which then holds the event and the error of a start that fails.
pub fn start_update(command: &mut Command) -> Result<Child, String> {
    start_detached(command, "application update", "host.update.start")
}

/// Starts a detached command of the exit and stores the event with the pid of the command and its command line;
/// subject begins the error of a start that fails.
fn start_detached(command: &mut Command, subject: &str, event: &str) -> Result<Child, String> {
    let child = command.spawn().map_err(|error| {
        format!(
            "{subject}: start {}: {error}",
            command.get_program().to_string_lossy()
        )
    })?;
    let line: Vec<String> = std::iter::once(command.get_program())
        .chain(command.get_args())
        .map(|part| part.to_string_lossy().into_owned())
        .collect();
    // events: host.update.start, host.relaunch.start
    crate::event_record::emit_host(
        crate::event_log::Level::Info,
        event,
        serde_json::json!({"pid": child.id(), "command": line.join(" ")}),
    );
    Ok(child)
}

/// Prepares the command that starts the application again after this process `pid` has ended
/// (docs/spec/endpoint.md#diagnostic-builds): `sok app relaunch` of the running bundle, which the relaunch does not
/// change, with the arguments of the application.
pub fn prepare_relaunch(
    executable: &Path,
    pid: u32,
    arguments: &[String],
) -> Result<Command, String> {
    let not_bundled = || {
        format!(
            "application relaunch: {} does not run from an application bundle",
            executable.display()
        )
    };
    let macos = executable.parent().ok_or_else(not_bundled)?;
    let target = macos
        .parent()
        .and_then(Path::parent)
        .filter(|target| {
            target
                .extension()
                .is_some_and(|extension| extension == "app")
        })
        .filter(|_| macos.file_name().is_some_and(|name| name == "MacOS"))
        .ok_or_else(not_bundled)?;
    let mut command = Command::new(macos.join("sok"));
    command
        .args(["app", "relaunch", "--wait"])
        .arg(pid.to_string())
        .arg("--target")
        .arg(target);
    if !arguments.is_empty() {
        command.arg("--").args(arguments);
    }
    // The command outlives this process, so its failure message has no other reader than the standard error file of this run
    // (docs/spec/logging.md#files); the command keeps the standard error of the host.
    command.stderr(Stdio::inherit());
    crate::platform::current()
        .and_then(|platform| platform.new_session(&mut command))
        .map_err(|error| format!("application relaunch: {error}"))?;
    Ok(command)
}

/// Starts the detached command of a relaunch and stores the event `host.relaunch.start` with the pid of the command and
/// its command line, before the final flush of the event log as start_update does.
pub fn start_relaunch(command: &mut Command) -> Result<Child, String> {
    start_detached(command, "application relaunch", "host.relaunch.start")
}

/// The detached command that the exit starts: an application update or a relaunch.
pub struct PendingStart {
    pub command: Command,
    pub relaunch: bool,
}

impl PendingStart {
    /// Starts the command of the pending update or relaunch and reports a start that fails.
    pub fn start(mut self) {
        let (result, place) = if self.relaunch {
            (start_relaunch(&mut self.command), "application relaunch")
        } else {
            (start_update(&mut self.command), "application update")
        };
        if let Err(error) = result {
            crate::application_log::log_error(place, error);
        }
    }
}

/// The argument of the appUpdateApply call.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApplyRequest {
    pub bundle: String,
}

/// The page's appUpdateApply call: it prepares the command that replaces the bundle. The caller stores it and quits the
/// application as host.quit does; the command starts when the quit is certain.
pub fn apply_call(config_dir: &Path, request: ApplyRequest) -> Result<Command, String> {
    let executable =
        std::env::current_exe().map_err(|error| format!("application update: {error}"))?;
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    prepare_start(
        config_dir,
        &executable,
        Path::new(&request.bundle),
        std::process::id(),
        &arguments,
    )
}
