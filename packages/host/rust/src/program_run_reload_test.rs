//! Checks that a reload of the window ends the open runs of the views of its surfaces (docs/spec/native-surfaces.md#program-runs).

use super::*;

// contract: program.run.window-reload-ends-the-run
#[test]
fn a_reload_of_the_window_ends_the_open_runs_of_its_views_with_process_ended() {
    let project = folder::Folder::new();
    let runs = group_runs(project.path());
    let start_four = || -> Vec<_> {
        (1..=4)
            .map(|id| start_group(&runs, project.path(), id))
            .collect()
    };
    let handles = start_four();
    // The reload of the window removes the view of the surface; its runs end as at the end of the view process. The sleeper of
    // each group holds the standard output of its run, so a run ends only when the kill ends its whole group, and a run that the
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
    // The view that the reloaded page creates on the surface runs four programs again, with the identifiers of its own calls.
    let handles = start_four();
    runs.end_surface(SURFACE);
    for handle in handles {
        let finished = handle.join().unwrap().unwrap();
        assert_eq!(finished.end, Some(End::SurfaceClosed));
    }
}
