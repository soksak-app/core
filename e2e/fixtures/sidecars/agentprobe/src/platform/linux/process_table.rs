// The process table of Linux: the start time of a process from procfs (docs/spec/sidecars.md#process-identity).

/// The start time of the process `pid` in milliseconds since the Unix epoch, which the host computes the same way
/// (docs/spec/sidecars.md#process-identity): `btime` of `/proc/stat` times 1000 plus the start ticks, field 22 of
/// `/proc/<pid>/stat`, times 1000 divided by `sysconf(_SC_CLK_TCK)`.
pub fn start_time(pid: u32) -> Result<i64, String> {
    let path = format!("/proc/{pid}/stat");
    let stat = std::fs::read_to_string(&path)
        .map_err(|error| format!("read process {pid}: {path}: {error}"))?;
    // The command name, field 2, is in parentheses and may hold spaces and parentheses, so the fields count from its last `)`.
    let (_, fields) = stat
        .rsplit_once(')')
        .ok_or_else(|| format!("read process {pid}: {path} has no command name: {stat:?}"))?;
    let ticks = fields
        .split_whitespace()
        .nth(22 - 3)
        .ok_or_else(|| format!("read process {pid}: {path} has no field 22: {stat:?}"))?;
    let ticks: i64 = ticks
        .parse()
        .map_err(|error| format!("read process {pid}: field 22 {ticks:?} of {path}: {error}"))?;
    let system = std::fs::read_to_string("/proc/stat")
        .map_err(|error| format!("read /proc/stat: {error}"))?;
    let boot = system
        .lines()
        .find_map(|line| line.strip_prefix("btime "))
        .ok_or_else(|| "read /proc/stat: it has no btime line".to_string())?;
    let boot: i64 = boot
        .trim()
        .parse()
        .map_err(|error| format!("read /proc/stat: btime {boot:?}: {error}"))?;
    // SAFETY: sysconf takes a name and returns its value or -1.
    let hertz = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
    if hertz <= 0 {
        return Err(format!("sysconf(_SC_CLK_TCK) answered {hertz}"));
    }
    Ok(boot * 1000 + ticks * 1000 / hertz)
}
