//! The debug view lists, records and saves the diagnostic files of the application, which are all under
//! `<config-dir>/logs/` (docs/spec/debug.md).

use std::fs::File;
use std::io::Write;
use std::path::{Component, Path};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::framework::{AppHandle, Manager, Window};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// A file under `<config-dir>/logs/`: its path relative to the configuration folder, its size in bytes and its
/// modification time in milliseconds since the epoch.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DebugFile {
    pub path: String,
    pub size: u64,
    pub modified: u64,
}

/// Every file under `<config-dir>/logs/`, sorted by path.
pub fn list(config: &Path) -> Result<Vec<DebugFile>, String> {
    let mut files = Vec::new();
    let root = config.join("logs");
    let mut folders = vec![root];
    while let Some(folder) = folders.pop() {
        let entries = std::fs::read_dir(&folder)
            .map_err(|error| format!("debug: list {}: {error}", folder.display()))?;
        for entry in entries {
            let entry =
                entry.map_err(|error| format!("debug: list {}: {error}", folder.display()))?;
            let full = entry.path();
            let metadata = entry
                .metadata()
                .map_err(|error| format!("debug: {}: {error}", full.display()))?;
            if metadata.is_dir() {
                folders.push(full);
                continue;
            }
            let relative = full
                .strip_prefix(config)
                .map_err(|error| format!("debug: {}: {error}", full.display()))?;
            let modified = metadata
                .modified()
                .and_then(|time| {
                    time.duration_since(UNIX_EPOCH)
                        .map_err(std::io::Error::other)
                })
                .map_err(|error| format!("debug: {}: {error}", full.display()))?;
            files.push(DebugFile {
                path: relative.to_string_lossy().replace('\\', "/"),
                size: metadata.len(),
                modified: modified.as_millis() as u64,
            });
        }
    }
    files.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(files)
}

/// The full path of the file `relative` under `<config-dir>/logs/`, or an error that names it.
fn log_file(config: &Path, relative: &str) -> Result<std::path::PathBuf, String> {
    let refused = || format!("debug: {relative} is not a file under logs/");
    let path = Path::new(relative);
    let mut components = path.components();
    if components.next() != Some(Component::Normal("logs".as_ref()))
        || !components.all(|component| matches!(component, Component::Normal(_)))
    {
        return Err(refused());
    }
    let full = config.join(path);
    match std::fs::metadata(&full) {
        Ok(metadata) if metadata.is_file() => Ok(full),
        _ => Err(refused()),
    }
}

/// Copies the file `relative` under `<config-dir>/logs/` to destination.
pub fn copy(config: &Path, relative: &str, destination: &Path) -> Result<(), String> {
    let source = log_file(config, relative)?;
    std::fs::copy(&source, destination).map_err(|error| {
        format!(
            "debug: copy {relative} to {}: {error}",
            destination.display()
        )
    })?;
    Ok(())
}

/// The number of bytes of the end of a file that [`read`] returns.
const READ_LIMIT: u64 = 262_144;

/// The answer of debugRead: the content of a text file, or its last [`READ_LIMIT`] bytes from a character boundary
/// with `truncated` true.
#[derive(Debug, Serialize)]
pub struct ReadResult {
    pub path: String,
    pub size: u64,
    pub truncated: bool,
    pub kind: &'static str,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
}

/// The largest PNG file that [`read`] returns, in bytes.
const IMAGE_LIMIT: u64 = 16 * 1024 * 1024;

/// Starts every PNG file.
const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

/// Returns the PNG file as a data address.
fn read_image(file: File, relative: &str, size: u64) -> Result<ReadResult, String> {
    use base64::Engine;
    use std::io::Read;
    if size > IMAGE_LIMIT {
        return Err(format!("debug: {relative} is larger than 16 MB"));
    }
    let mut data = Vec::new();
    file.take(size)
        .read_to_end(&mut data)
        .map_err(|error| format!("debug: {relative}: {error}"))?;
    if !data.starts_with(PNG_SIGNATURE) {
        return Err(format!("debug: {relative} is not a PNG file"));
    }
    Ok(ReadResult {
        path: relative.to_string(),
        size,
        truncated: false,
        kind: "image",
        text: String::new(),
        image: Some(format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(&data)
        )),
    })
}

/// Returns the end of the text file `relative` under `<config-dir>/logs/`. A file whose content is not UTF-8 text is
/// refused with an error that names it.
pub fn read(config: &Path, relative: &str) -> Result<ReadResult, String> {
    use std::io::{Read, Seek, SeekFrom};
    let full = log_file(config, relative)?;
    let failed = |error: std::io::Error| format!("debug: {relative}: {error}");
    let mut file = File::open(&full).map_err(failed)?;
    let size = file.metadata().map_err(failed)?.len();
    if Path::new(relative)
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("png"))
    {
        return read_image(file, relative, size);
    }
    let start = size.saturating_sub(READ_LIMIT);
    file.seek(SeekFrom::Start(start)).map_err(failed)?;
    let mut data = Vec::new();
    file.take(size - start)
        .read_to_end(&mut data)
        .map_err(failed)?;
    let mut begin = 0;
    if start > 0 {
        // The cut may divide a character; the text starts at the next character boundary.
        while begin < data.len() && (data[begin] & 0xC0) == 0x80 {
            begin += 1;
        }
    }
    let text = std::str::from_utf8(&data[begin..])
        // default: bytes that are not UTF-8 text become the error "is not text" below, which names the file.
        .ok()
        .filter(|text| !text.contains('\0'))
        .ok_or_else(|| format!("debug: {relative} is not text"))?;
    Ok(ReadResult {
        path: relative.to_string(),
        size,
        truncated: start > 0,
        kind: "text",
        text: text.to_string(),
        image: None,
    })
}

/// Writes every file under `<config-dir>/logs/` into a gzip-compressed tar file at destination, with the paths of
/// [`list`].
/// The number of listed bytes between two reports of the progress of a save (docs/spec/debug.md).
const PROGRESS_STEP: u64 = 1 << 20;

/// A reader that counts the listed bytes that pass into the tar and reports each step.
struct Counted<'a, R> {
    inner: R,
    written: &'a mut u64,
    reported: &'a mut u64,
    total: u64,
    report: &'a mut dyn FnMut(u64, u64),
}

impl<R: std::io::Read> std::io::Read for Counted<'_, R> {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(buffer)?;
        *self.written += n as u64;
        if *self.written - *self.reported >= PROGRESS_STEP {
            *self.reported = *self.written;
            (self.report)(*self.written, self.total);
        }
        Ok(n)
    }
}

/// Writes every file under `<config>/logs/` into a gzip-compressed tar file at `destination` and reports the listed bytes
/// written each MiB and after the last file.
pub fn write_logs_tar(
    config: &Path,
    destination: &Path,
    report: &mut dyn FnMut(u64, u64),
) -> Result<(), String> {
    let listed = list(config)?;
    let total: u64 = listed.iter().map(|file| file.size).sum();
    let (mut written, mut reported) = (0u64, 0u64);
    let out = File::create(destination)
        .map_err(|error| format!("debug: {}: {error}", destination.display()))?;
    let mut writer = tar::Builder::new(flate2::write::GzEncoder::new(
        out,
        flate2::Compression::default(),
    ));
    for file in &listed {
        let mut source = File::open(config.join(&file.path))
            .map_err(|error| format!("debug: {}: {error}", file.path))?;
        let mut header = tar::Header::new_gnu();
        header.set_size(file.size);
        header.set_mode(0o644);
        header.set_mtime(file.modified / 1000);
        header.set_entry_type(tar::EntryType::Regular);
        // A log that grows while the tar is written keeps the size of its header.
        writer
            .append_data(
                &mut header,
                &file.path,
                Counted {
                    inner: std::io::Read::take(&mut source, file.size),
                    written: &mut written,
                    reported: &mut reported,
                    total,
                    report: &mut *report,
                },
            )
            .map_err(|error| format!("debug: {}: {error}", file.path))?;
    }
    let mut compressed = writer
        .into_inner()
        .map_err(|error| format!("debug: {}: {error}", destination.display()))?;
    compressed
        .flush()
        .map_err(|error| format!("debug: {}: {error}", destination.display()))?;
    compressed
        .finish()
        .map_err(|error| format!("debug: {}: {error}", destination.display()))?;
    report(written, total);
    Ok(())
}

/// The UTC time at in the form `YYYYMMDDTHHMMSSZ`.
fn debug_time(at: SystemTime) -> Result<String, String> {
    let iso = crate::performance::timestamp(at)?;
    // 2026-10-09T01:02:03.000Z
    Ok(format!(
        "{}{}{}T{}{}{}Z",
        &iso[0..4],
        &iso[5..7],
        &iso[8..10],
        &iso[11..13],
        &iso[14..16],
        &iso[17..19]
    ))
}

/// Writes state with its time into `<config-dir>/logs/state-<time>.json` and returns its path relative to the
/// configuration folder.
pub fn write_state(config: &Path, at: SystemTime, state: Value) -> Result<String, String> {
    let stamp = debug_time(at)?;
    let mut record = match state {
        Value::Object(map) => map,
        other => return Err(format!("debug: state must be an object, not {other}")),
    };
    record.insert("time".to_string(), json!(stamp));
    let relative = format!("logs/state-{stamp}.json");
    let full = config.join(&relative);
    std::fs::create_dir_all(full.parent().expect("logs/ is the parent"))
        .map_err(|error| format!("debug: {relative}: {error}"))?;
    let text = crate::json_write::write_json_pretty(&Value::Object(record))
        .map_err(|error| format!("debug: state: {error}"))?;
    std::fs::write(&full, text).map_err(|error| format!("debug: {relative}: {error}"))?;
    prune_states(full.parent().expect("logs/ is the parent"))?;
    Ok(relative)
}

/// The number of state files that the logs folder keeps.
const STATES_KEPT: usize = 20;

/// Removes the oldest state files of the folder beyond the newest [`STATES_KEPT`]. The time in the name orders them.
fn prune_states(folder: &Path) -> Result<(), String> {
    let mut states = Vec::new();
    for entry in std::fs::read_dir(folder)
        .map_err(|error| format!("debug: list {}: {error}", folder.display()))?
    {
        let entry = entry.map_err(|error| format!("debug: list {}: {error}", folder.display()))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with("state-") && name.ends_with(".json") {
            states.push(name);
        }
    }
    states.sort();
    let excess = states.len().saturating_sub(STATES_KEPT);
    for name in &states[..excess] {
        std::fs::remove_file(folder.join(name))
            .map_err(|error| format!("debug: remove {name}: {error}"))?;
    }
    Ok(())
}

/// The argument of the debugRecord call: the status values that the workbench collected.
#[derive(Debug, Deserialize)]
pub struct RecordRequest {
    pub workbench: Value,
}

/// The state file of a debugRecord call without its time: the host, the versions, the window records and the value of the
/// workbench (docs/spec/debug.md#state).
pub fn state_document(
    host: &str,
    versions: Value,
    windows: Vec<Value>,
    request: RecordRequest,
) -> Value {
    json!({"host": host, "versions": versions, "windows": windows, "workbench": request.workbench})
}

/// The versions object of a state file (docs/spec/debug.md#opening): the core version, the version of the operating system
/// or its error, and the content of `plugins/installed.json` of `config`.
pub fn state_versions(config: &Path, os_version: Result<String, String>) -> Value {
    let os = os_version
        .map(Value::String)
        // default: a value that cannot be read is recorded with its error, because the state file keeps every other value.
        .unwrap_or_else(|error| json!({"error": error}));
    let installed = std::fs::read(config.join("plugins").join("installed.json"))
        .map_err(|error| error.to_string())
        .and_then(|data| serde_json::from_slice::<Value>(&data).map_err(|error| error.to_string()))
        // default: a value that cannot be read is recorded with its error, because the state file keeps every other value.
        .unwrap_or_else(|error| json!({"error": error}));
    json!({"core": soksak_sok::version::CORE_VERSION, "os": os, "installed": installed})
}

/// The argument of the debugSave call.
#[derive(Debug, Deserialize)]
pub struct SaveRequest {
    pub path: String,
}

/// The largest text that debugSaveText writes, in bytes.
const TEXT_LIMIT: usize = 16 << 20;

/// The argument of the debugSaveText call: the text that the page built and the file name that the save panel offers.
#[derive(Debug, Deserialize)]
pub struct TextRequest {
    pub name: String,
    pub text: String,
}

impl TextRequest {
    /// Refuses a name that is not a file name (empty, `.`, `..`, or holding a separator) and text that is empty or over
    /// `TEXT_LIMIT` bytes.
    pub fn validate(&self) -> Result<(), String> {
        if self.name.is_empty()
            || self.name == "."
            || self.name == ".."
            || self.name.contains(['/', '\\'])
        {
            return Err(format!("debug: name {:?} is not a file name", self.name));
        }
        if self.text.is_empty() {
            return Err("debug: text is empty".into());
        }
        if self.text.len() > TEXT_LIMIT {
            return Err(format!(
                "debug: text is {} bytes, over the limit of {TEXT_LIMIT}",
                self.text.len()
            ));
        }
        Ok(())
    }
}

/// Validates the request and writes its text to `destination`.
pub fn write_text(destination: &Path, request: &TextRequest) -> Result<(), String> {
    request.validate()?;
    std::fs::write(destination, request.text.as_bytes())
        .map_err(|error| format!("debug: {}: {error}", destination.display()))
}

/// The answer of debugSave and debugSaveAll: the chosen path, or `None` when the person cancelled.
#[derive(Debug, Serialize)]
pub struct Saved {
    pub saved: Option<String>,
}

/// The configuration folder of the application.
fn config(app: &AppHandle) -> std::path::PathBuf {
    app.state::<crate::workspace::Workspace>()
        .directory()
        .to_path_buf()
}

/// The page's debugRecord call: writes the state file of every window and, in a diagnostic build, a still capture of
/// each window.
pub fn record(app: &AppHandle, request: RecordRequest) -> Result<Value, String> {
    let mut windows = Vec::new();
    let entries = crate::windows::list(app)?;
    let entries = entries
        .as_array()
        .ok_or_else(|| format!("debug: windows.list answered {entries}, not a list"))?;
    for entry in entries.iter().cloned() {
        let label = entry["window"]
            .as_str()
            .ok_or_else(|| format!("debug: windows.list entry {entry} has no window"))?
            .to_string();
        let mut record = serde_json::Map::new();
        record.insert("entry".to_string(), entry);
        for name in ["host.window", "host.sidecars", "host.screens"] {
            let value = match app.get_window(&label) {
                Some(window) => crate::exposure::host_status(&window, name)
                    // default: a value that cannot be read is recorded with its error, because the state file keeps every other value.
                    .unwrap_or_else(|error| json!({"error": error})),
                None => json!({"error": format!("window {label} does not exist")}),
            };
            record.insert(name.to_string(), value);
        }
        windows.push(Value::Object(record));
    }
    let directory = config(app);
    let versions = state_versions(
        &directory,
        crate::platform::current().and_then(|platform| platform.os_version()),
    );
    let path = write_state(
        &directory,
        SystemTime::now(),
        state_document(
            crate::framework::application_name(),
            versions,
            windows,
            request,
        ),
    )?;
    #[cfg(feature = "diagnostics")]
    {
        let captures = crate::diagnostics::capture_windows(app)
            .map_err(|error| format!("debug: captures: {error}"))?;
        Ok(json!({"path": path, "captures": captures}))
    }
    #[cfg(not(feature = "diagnostics"))]
    Ok(json!({"path": path}))
}

/// Shows the save panel with name attached to window and returns the chosen path, or `None` when the person
/// cancelled.
fn save_to(window: &Window, name: &str) -> Result<Option<std::path::PathBuf>, String> {
    crate::dialog::save_path(window, name, None)
        .map_err(|error| format!("debug: save panel: {error}"))
}

/// The page's debugSave call: saves one file of the logs folder where the person chooses.
pub fn save(window: &Window, request: SaveRequest) -> Result<Saved, String> {
    let directory = config(window.app_handle());
    log_file(&directory, &request.path)?;
    let name = Path::new(&request.path)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .ok_or_else(|| format!("debug: {} is not a file under logs/", request.path))?;
    let Some(chosen) = save_to(window, &name)? else {
        return Ok(Saved { saved: None });
    };
    copy(&directory, &request.path, &chosen)?;
    Ok(Saved {
        saved: Some(chosen.to_string_lossy().into_owned()),
    })
}

/// The page's debugSaveText call: saves text that the page built where the person chooses.
pub fn save_text(window: &Window, request: TextRequest) -> Result<Saved, String> {
    request.validate()?;
    let Some(chosen) = save_to(window, &request.name)? else {
        return Ok(Saved { saved: None });
    };
    write_text(&chosen, &request)?;
    Ok(Saved {
        saved: Some(chosen.to_string_lossy().into_owned()),
    })
}

/// The page's logQuery call: the query of the endpoint method `log.query` (docs/spec/debug.md#timeline).
pub fn log_query(
    app: &AppHandle,
    request: serde_json::Map<String, Value>,
) -> Result<soksak_sok::log_query::LogPage, String> {
    crate::log_query::query_event_logs(&config(app), &Value::Object(request).to_string())
        .map_err(|error| error.to_string())
}

/// The page's debugRead call: the end of one text file of the logs folder.
pub fn read_file(window: &Window, request: SaveRequest) -> Result<ReadResult, String> {
    read(&config(window.app_handle()), &request.path)
}

/// The answer of debugSaveAll: the chosen path, or `None` when the person cancelled, and the bytes of the listed files.
#[derive(Debug, Serialize)]
pub struct SaveAllStarted {
    pub saved: Option<String>,
    pub total: u64,
}

/// The body of the window event `debug-save-progress`.
#[derive(Clone, Serialize)]
struct SaveProgress {
    saved: String,
    written: u64,
    total: u64,
}

/// The body of the window event `debug-save-done`; `error` is `None` or the text of the failure.
#[derive(Clone, Serialize)]
struct SaveDone {
    saved: String,
    error: Option<String>,
}

/// The destination of the save of the logs folder that is being written, or `None`.
static SAVING: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

fn saving() -> std::sync::MutexGuard<'static, Option<String>> {
    SAVING
        .lock()
        // default: a panic while the lock was held leaves the destination that it held, which is still the state to read.
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The page's debugSaveAll call: after the save panel it answers at once and writes the logs folder as one gzip-compressed
/// tar file on a thread of its own, so the page and a reload of it never wait for the write (docs/spec/debug.md).
pub fn save_all(window: &Window) -> Result<SaveAllStarted, String> {
    if let Some(running) = saving().as_ref() {
        return Err(format!(
            "debug: a save of the logs folder is running: {running}"
        ));
    }
    let name = format!(
        "soksak-{}-debug-{}.tar.gz",
        crate::framework::application_name(),
        debug_time(SystemTime::now())?
    );
    let Some(chosen) = save_to(window, &name)? else {
        return Ok(SaveAllStarted {
            saved: None,
            total: 0,
        });
    };
    let directory = config(window.app_handle());
    let total = list(&directory)?.iter().map(|file| file.size).sum();
    let saved = chosen.to_string_lossy().into_owned();
    {
        let mut running = saving();
        if let Some(other) = running.as_ref() {
            return Err(format!(
                "debug: a save of the logs folder is running: {other}"
            ));
        }
        *running = Some(saved.clone());
    }
    let target = window.clone();
    let name = saved.clone();
    std::thread::Builder::new()
        .name("debug-save-all".into())
        .spawn(move || {
            let result = write_logs_tar(&directory, &chosen, &mut |written, total| {
                let progress = SaveProgress {
                    saved: name.clone(),
                    written,
                    total,
                };
                if let Err(error) =
                    crate::windows::emit_window(&target, "debug-save-progress", progress)
                {
                    crate::application_log::log_error(
                        "debug save",
                        format!("debug-save-progress: {error}"),
                    );
                }
            });
            *saving() = None;
            let done = SaveDone {
                saved: name,
                error: result.err(),
            };
            if let Err(error) = crate::windows::emit_window(&target, "debug-save-done", done) {
                crate::application_log::log_error(
                    "debug save",
                    format!("debug-save-done: {error}"),
                );
            }
        })
        .map_err(|error| {
            *saving() = None;
            format!("debug: the thread of the save: {error}")
        })?;
    Ok(SaveAllStarted {
        saved: Some(saved),
        total,
    })
}
