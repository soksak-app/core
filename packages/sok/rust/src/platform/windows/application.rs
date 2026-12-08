//! The application folder of Windows and its release (docs/spec/installation.md#application-forms). The folder holds the
//! executable `sok-<host>.exe`, `sok.exe`, the pages of an application that reads them at run time, and the file `version`
//! of the Linux form; the release is the zip of the folder.

use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{
    CloseHandle, DUPLICATE_SAME_ACCESS, DuplicateHandle, ERROR_INSUFFICIENT_BUFFER, HANDLE,
};
use windows::Win32::System::Console::{GetStdHandle, STD_ERROR_HANDLE};
use windows::Win32::System::Threading::{
    CREATE_NEW_PROCESS_GROUP, CREATE_UNICODE_ENVIRONMENT, CreateProcessW, DETACHED_PROCESS,
    DeleteProcThreadAttributeList, EXTENDED_STARTUPINFO_PRESENT, GetCurrentProcess,
    InitializeProcThreadAttributeList, LPPROC_THREAD_ATTRIBUTE_LIST,
    PROC_THREAD_ATTRIBUTE_HANDLE_LIST, PROCESS_INFORMATION, STARTF_USESHOWWINDOW,
    STARTF_USESTDHANDLES, STARTUPINFOEXW, STARTUPINFOW, UpdateProcThreadAttribute,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNOACTIVATE;
use windows::core::{PCWSTR, PWSTR};

/// The file of the application folder that declares its core version and marks the folder as an application.
const VERSION_FILE: &str = "version";

/// The flag of an encrypted entry and the flag of a UTF-8 name (APPNOTE.TXT 4.4.4), and FILE_ATTRIBUTE_REPARSE_POINT in the
/// external attributes of an entry that a Windows creator wrote.
const FLAG_ENCRYPTED: u16 = 0x1;
const FLAG_UTF8: u16 = 0x800;
const ATTRIBUTE_REPARSE_POINT: u32 = 0x400;

/// The type bits of a Unix mode, and the types of a regular file and of a folder.
const UNIX_TYPE: u32 = 0o170000;
const UNIX_REGULAR: u32 = 0o100000;
const UNIX_FOLDER: u32 = 0o040000;

/// Whether the folder holds the regular file `version`. A path that does not exist, or that is a file, is no application
/// folder.
pub fn is_bundle(path: &Path) -> Result<bool, String> {
    let file = path.join(VERSION_FILE);
    match std::fs::metadata(&file) {
        Ok(metadata) => Ok(metadata.is_file()),
        // A missing file and a path under a file both answer ERROR_PATH_NOT_FOUND or ERROR_FILE_NOT_FOUND.
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(crate::files::file_error(file.display(), &error)),
    }
}

/// The folder of the executable when that folder is an application folder.
pub fn executable_bundle(executable: &Path) -> Result<Option<PathBuf>, String> {
    let Some(folder) = executable.parent() else {
        return Ok(None);
    };
    Ok(is_bundle(folder)?.then(|| folder.to_path_buf()))
}

/// Reads the version of the file `version`, which holds the version and one newline.
pub fn bundle_version(bundle: &Path) -> Result<String, String> {
    let file = bundle.join(VERSION_FILE);
    let data =
        std::fs::read(&file).map_err(|error| crate::files::file_error(file.display(), &error))?;
    let text = String::from_utf8_lossy(&data);
    match std::str::from_utf8(&data)
        .ok()
        .and_then(|text| text.strip_suffix('\n'))
    {
        Some(version)
            if !version.is_empty()
                && !version
                    .chars()
                    .any(|character| character.is_whitespace() || character.is_control()) =>
        {
            Ok(version.to_string())
        }
        _ => Err(format!(
            "{}: the version file must hold the version and one newline, found {text:?}",
            file.display()
        )),
    }
}

/// Extracts the zip `release` into `folder`. It accepts only regular files and folders: it refuses a name that leaves the
/// folder or that Windows reads as a volume or a stream, an entry that is a symbolic link or another kind of file, an
/// encrypted entry, and a name outside ASCII whose code page the zip does not record. Windows keeps no file modes, so each
/// file takes the access of its folder.
pub fn extract_bundle(release: &Path, folder: &Path) -> Result<(), String> {
    let file = std::fs::File::open(release)
        .map_err(|error| crate::files::file_error(release.display(), &error))?;
    let mut archive = zip::ZipArchive::new(std::io::BufReader::new(file))
        .map_err(|error| format!("{}: {error}", release.display()))?;
    for index in 0..archive.len() {
        let name = {
            let entry = archive
                .by_index_data(index)
                .map_err(|error| format!("{}: {error}", release.display()))?;
            let name = String::from_utf8_lossy(entry.name_raw()).into_owned();
            check_entry(
                &name,
                entry.system(),
                entry.external_attributes(),
                entry.flags().as_u16(),
            )?;
            name
        };
        let relative = name.trim_end_matches('/');
        let path = folder.join(relative.replace('/', "\\"));
        let mut entry = archive
            .by_index(index)
            .map_err(|error| format!("release entry {name}: {error}"))?;
        if name.ends_with('/') || entry.is_dir() {
            std::fs::create_dir_all(&path)
                .map_err(|error| crate::files::file_error(path.display(), &error))?;
            continue;
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| crate::files::file_error(parent.display(), &error))?;
        }
        let mut target = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|error| crate::files::file_error(path.display(), &error))?;
        std::io::copy(&mut entry, &mut target)
            .map_err(|error| crate::files::file_error(path.display(), &error))?;
    }
    Ok(())
}

/// Refuses an entry that the extraction does not accept, with the text of the Go host.
fn check_entry(name: &str, system: zip::System, attributes: u32, flags: u16) -> Result<(), String> {
    let relative = name.trim_end_matches('/');
    if relative.is_empty()
        || relative.starts_with('/')
        || relative.contains(['\\', ':'])
        || format!("/{relative}/").contains("/../")
    {
        return Err(format!("release entry {name} leaves the folder"));
    }
    let unix_mode = matches!(system, zip::System::Unix | zip::System::OsDarwin);
    let kind = (attributes >> 16) & UNIX_TYPE;
    let other_kind = if unix_mode {
        kind != 0 && kind != UNIX_REGULAR && kind != UNIX_FOLDER
    } else {
        attributes & ATTRIBUTE_REPARSE_POINT != 0
    };
    if other_kind {
        return Err(format!(
            "release entry {name} is neither a regular file nor a folder"
        ));
    }
    if flags & FLAG_ENCRYPTED != 0 {
        return Err(format!("release entry {name} is encrypted"));
    }
    if flags & FLAG_UTF8 == 0 && !name.is_ascii() {
        return Err(format!(
            "release entry {name} is named outside ASCII without the UTF-8 flag"
        ));
    }
    Ok(())
}

/// The start and the end of the name of the executable of the application, `sok-<host>.exe`.
const EXECUTABLE_PREFIX: &str = "sok-";
const EXECUTABLE_SUFFIX: &str = ".exe";

/// The executable of the application folder: the one file whose name begins with `sok-` and ends in `.exe`.
fn application_executable(folder: &Path) -> Result<PathBuf, String> {
    let entries = std::fs::read_dir(folder)
        .map_err(|error| crate::files::file_error(folder.display(), &error))?;
    let mut found = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| crate::files::file_error(folder.display(), &error))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with(EXECUTABLE_PREFIX) && name.to_lowercase().ends_with(EXECUTABLE_SUFFIX) {
            found.push(entry.path());
        }
    }
    match <[PathBuf; 1]>::try_from(found) {
        Ok([executable]) => Ok(executable),
        Err(found) => Err(format!(
            "{}: the application folder holds {} executables sok-<host>.exe, not one",
            folder.display(),
            found.len()
        )),
    }
}

/// The reason of a failed call of the system, as the file errors of sok write it.
fn reason(error: &windows::core::Error) -> String {
    crate::files::os_reason(&std::io::Error::from_raw_os_error(error.code().0 & 0xFFFF))
}

/// Writes one argument into a command line by the rule that the C runtime and CommandLineToArgvW read it with: an argument
/// without a space, a tab or a quote stays as it is, and any other is quoted, its quotes escaped and the backslashes before a
/// quote doubled. The rule names only characters of ASCII, so it applies to the UTF-16 units of any text of the system. The
/// standard library composes a command line only inside `std::process::Command`, whose start passes the process every
/// inheritable handle of sok and sets no show state.
fn push_argument(line: &mut Vec<u16>, argument: &std::ffi::OsStr) {
    let (space, tab, quote, backslash) = (
        u16::from(b' '),
        u16::from(b'\t'),
        u16::from(b'"'),
        u16::from(b'\\'),
    );
    let units: Vec<u16> = argument.encode_wide().collect();
    if !units.is_empty() && !units.iter().any(|unit| [space, tab, quote].contains(unit)) {
        line.extend(units);
        return;
    }
    line.push(quote);
    let mut backslashes = 0;
    for unit in units {
        if unit == backslash {
            backslashes += 1;
        } else if unit == quote {
            line.extend(std::iter::repeat_n(backslash, backslashes * 2 + 1));
            line.push(quote);
            backslashes = 0;
        } else {
            line.extend(std::iter::repeat_n(backslash, backslashes));
            line.push(unit);
            backslashes = 0;
        }
    }
    line.extend(std::iter::repeat_n(backslash, backslashes * 2));
    line.push(quote);
}

/// Closes the handles that the start duplicated and returns the failure of each close.
fn close_handles(handles: &[HANDLE]) -> Vec<String> {
    handles
        .iter()
        // SAFETY: the start duplicated each handle, and nothing else closes it.
        .filter_map(|handle| unsafe { CloseHandle(*handle) }.err())
        .map(|error| {
            format!(
                "close a standard stream of the application: {}",
                reason(&error)
            )
        })
        .collect()
}

/// Starts the executable of the application folder with the arguments in a new process group without a console, with the
/// standard input and output on NUL and the standard error of sok. A start without activation asks the first show of the window
/// not to activate it through the startup information (STARTF_USESHOWWINDOW with SW_SHOWNOACTIVATE), so the active window stays
/// active; a start with activation gives no show state. `std::process::Command` sets no show state and passes the process every
/// inheritable handle of sok, so the start calls CreateProcessW with the startup information itself and passes the process only
/// the three handles of its standard streams through PROC_THREAD_ATTRIBUTE_HANDLE_LIST. The application outlives sok, which
/// ends after the update. A handle of the start that fails to close stays open in sok, and the failure is reported with the
/// start.
pub fn open(bundle: &Path, arguments: &[String], activate: bool) -> Result<(), String> {
    let executable = application_executable(bundle)?;
    let null_file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open("NUL")
        .map_err(|error| crate::files::file_error("NUL", &error))?;
    let null = HANDLE(null_file.as_raw_handle());
    // SAFETY: GetStdHandle reads the standard error of this process.
    let error_output = match unsafe { GetStdHandle(STD_ERROR_HANDLE) } {
        Ok(handle) if !handle.is_invalid() && !handle.0.is_null() => handle,
        // A sok without a standard error gives the application none either: its errors go to NUL.
        _ => null,
    };
    let mut streams = [HANDLE::default(); 3];
    for (index, handle) in [null, null, error_output].into_iter().enumerate() {
        // SAFETY: the handles are open handles of this process, and streams[index] receives the duplicate.
        let duplicated = unsafe {
            DuplicateHandle(
                GetCurrentProcess(),
                handle,
                GetCurrentProcess(),
                &mut streams[index],
                0,
                true,
                DUPLICATE_SAME_ACCESS,
            )
        };
        if let Err(error) = duplicated {
            let mut failures = vec![format!(
                "start {}: the standard streams: {}",
                executable.display(),
                reason(&error)
            )];
            failures.extend(close_handles(&streams[..index]));
            return Err(failures.join("\n"));
        }
    }
    let mut failures: Vec<String> = start(&executable, arguments, activate, &streams)
        .err()
        .into_iter()
        .collect();
    failures.extend(close_handles(&streams));
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("\n"))
    }
}

/// Creates the process of the executable with the standard streams, the only handles that it inherits, and closes the handles of
/// its process and its thread.
fn start(
    executable: &Path,
    arguments: &[String],
    activate: bool,
    streams: &[HANDLE; 3],
) -> Result<(), String> {
    let failed =
        |error: &windows::core::Error| format!("start {}: {}", executable.display(), reason(error));
    let mut size = 0usize;
    // The first call fails with ERROR_INSUFFICIENT_BUFFER and writes the size that a list of one attribute needs, which is all
    // that it is for; any other failure is reported.
    // SAFETY: the call writes only the size.
    if let Err(error) = unsafe { InitializeProcThreadAttributeList(None, 1, None, &mut size) }
        && error.code() != ERROR_INSUFFICIENT_BUFFER.to_hresult()
    {
        return Err(failed(&error));
    }
    let mut memory = vec![0u64; size.div_ceil(8)];
    let list = LPPROC_THREAD_ATTRIBUTE_LIST(memory.as_mut_ptr().cast());
    // SAFETY: the memory holds size bytes, aligned for the list.
    unsafe { InitializeProcThreadAttributeList(Some(list), 1, None, &mut size) }
        .map_err(|error| failed(&error))?;
    let created: Result<PROCESS_INFORMATION, String> = (|| {
        // SAFETY: the list is initialized, and the handles live until the process is created.
        unsafe {
            UpdateProcThreadAttribute(
                list,
                0,
                PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize,
                Some(streams.as_ptr().cast()),
                size_of_val(streams),
                None,
                None,
            )
        }
        .map_err(|error| failed(&error))?;
        let mut startup = STARTUPINFOEXW {
            StartupInfo: STARTUPINFOW {
                cb: size_of::<STARTUPINFOEXW>() as u32,
                dwFlags: STARTF_USESTDHANDLES,
                hStdInput: streams[0],
                hStdOutput: streams[1],
                hStdError: streams[2],
                ..Default::default()
            },
            lpAttributeList: list,
        };
        if !activate {
            startup.StartupInfo.dwFlags |= STARTF_USESHOWWINDOW;
            startup.StartupInfo.wShowWindow = SW_SHOWNOACTIVATE.0 as u16;
        }
        let program: Vec<u16> = executable
            .as_os_str()
            .encode_wide()
            .chain(Some(0))
            .collect();
        let mut line = Vec::new();
        push_argument(&mut line, executable.as_os_str());
        for argument in arguments {
            line.push(u16::from(b' '));
            push_argument(&mut line, std::ffi::OsStr::new(argument));
        }
        line.push(0);
        let mut process = PROCESS_INFORMATION::default();
        // SAFETY: the texts and the startup information live during the call, which writes the information of the new process.
        unsafe {
            CreateProcessW(
                PCWSTR(program.as_ptr()),
                Some(PWSTR(line.as_mut_ptr())),
                None,
                None,
                true,
                CREATE_NEW_PROCESS_GROUP
                    | DETACHED_PROCESS
                    | CREATE_UNICODE_ENVIRONMENT
                    | EXTENDED_STARTUPINFO_PRESENT,
                None,
                PCWSTR::null(),
                &startup.StartupInfo,
                &mut process,
            )
        }
        .map_err(|error| failed(&error))?;
        Ok(process)
    })();
    // SAFETY: the list was initialized above and is deleted once.
    unsafe { DeleteProcThreadAttributeList(list) };
    let process = created?;
    let failures: Vec<String> = [process.hThread, process.hProcess]
        .into_iter()
        // SAFETY: CreateProcessW opened both handles, which nothing else closes.
        .filter_map(|handle| unsafe { CloseHandle(handle) }.err())
        .map(|error| failed(&error))
        .collect();
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("\n"))
    }
}

/// Copies the application folder `source` to `destination`, which must not exist: the folders and the regular files.
pub fn copy_bundle(source: &Path, destination: &Path) -> Result<(), String> {
    std::fs::create_dir(destination)
        .map_err(|error| crate::files::file_error(destination.display(), &error))?;
    let entries = std::fs::read_dir(source)
        .map_err(|error| crate::files::file_error(source.display(), &error))?;
    for entry in entries {
        let entry = entry.map_err(|error| crate::files::file_error(source.display(), &error))?;
        let from = entry.path();
        let to = destination.join(entry.file_name());
        let kind = entry
            .file_type()
            .map_err(|error| crate::files::file_error(from.display(), &error))?;
        if kind.is_dir() {
            copy_bundle(&from, &to)?;
        } else if kind.is_file() {
            std::fs::copy(&from, &to)
                .map_err(|error| crate::files::file_error(to.display(), &error))?;
        } else {
            return Err(format!(
                "{} is neither a regular file nor a folder",
                from.display()
            ));
        }
    }
    Ok(())
}
