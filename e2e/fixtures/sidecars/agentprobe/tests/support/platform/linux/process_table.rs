// The process table of Linux as the tests read it: procfs.

/// `btime` of `/proc/stat` counts whole seconds and the start ticks count 1/100 s, the `_SC_CLK_TCK` of Linux, and both are rounded
/// down, so the start time in milliseconds lies up to one second and one tick before the start.
pub const START_TIME_RESOLUTION_MS: i64 = 1010;

/// The ids of the child processes of `parent`: each process of `/proc` whose parent, field 4 of `/proc/<pid>/stat`, is `parent`.
pub fn children(parent: u32) -> Vec<u32> {
    let mut ids = Vec::new();
    for entry in std::fs::read_dir("/proc").expect("/proc can be listed") {
        let entry = entry.expect("an entry of /proc can be read");
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|name| name.parse::<u32>().ok())
        else {
            continue;
        };
        // A process that ended after the listing has no stat file any more.
        let Ok(stat) = std::fs::read_to_string(entry.path().join("stat")) else {
            continue;
        };
        let (_, fields) = stat
            .rsplit_once(')')
            .unwrap_or_else(|| panic!("/proc/{pid}/stat has no command name: {stat:?}"));
        let field = fields
            .split_whitespace()
            .nth(4 - 3)
            .unwrap_or_else(|| panic!("/proc/{pid}/stat has no field 4: {stat:?}"));
        if field
            .parse::<u32>()
            .unwrap_or_else(|error| panic!("field 4 {field:?} of /proc/{pid}/stat: {error}"))
            == parent
        {
            ids.push(pid);
        }
    }
    ids
}
