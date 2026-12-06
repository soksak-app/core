//! Checks that a reload of the window ends the open runs of the views of its surfaces (docs/spec/native-surfaces.md#program-runs).

use super::*;

// contract: program.run.window-reload-ends-the-run
#[test]
fn a_reload_of_the_window_ends_the_open_runs_of_its_views_with_process_ended() {
    let project = folder::Folder::new();
    script(project.path(), "bin/tool", HOLDING_BODY);
    let runs = runs_with(declared("bin/tool", vec![Slot::Pattern(".*".to_string())]));
    let start_four = |round: &str| {
        let markers: Vec<PathBuf> = (1..=4)
            .map(|id| project.path().join(format!("{round}-{id}")))
            .collect();
        let handles: Vec<_> = markers
            .iter()
            .enumerate()
            .map(|(index, marker)| start_holding(&runs, project.path(), index as u64 + 1, marker))
            .collect();
        let children: Vec<u32> = markers
            .iter()
            .map(|marker| wait_for_child(marker))
            .collect();
        (handles, children)
    };
    let (handles, children) = start_four("before");
    // The reload of the window removes the view of the surface; its runs end as at the end of the view process. A run that the
    // reload leaves open never ends, so the limit of the test bounds the wait for it.
    crate::documents::remove_surface_for_reload(
        &crate::documents::Documents::default(),
        &crate::documents::Streams::default(),
        &runs,
        SURFACE,
    );
    for handle in handles {
        let finished = handle.join().unwrap().unwrap();
        assert_eq!(finished.end, Some(End::ProcessEnded));
        assert_eq!(finished.signal.as_deref(), Some("SIGKILL"));
    }
    for child in children {
        assert_ends_with_group_kill(child);
    }
    // The view that the reloaded page creates on the surface runs four programs again, with the identifiers of its own calls.
    let (handles, _) = start_four("after");
    runs.end_surface(SURFACE);
    for handle in handles {
        let finished = handle.join().unwrap().unwrap();
        assert_eq!(finished.end, Some(End::SurfaceClosed));
    }
}
