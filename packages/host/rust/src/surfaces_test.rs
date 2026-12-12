//! Checks that a window status read during the creation and the close of a surface finds the registered surface.

// A visible surface lies on the device pixels of the backing scale that the host fitted it to, and the window can change display
// before the page reads the answer, so the placement and its trace name that scale; a hidden surface is fitted to no grid and names
// none (docs/spec/native-surfaces.md).
// contract: surface-layout.placement-names-its-scale
#[test]
fn a_seated_placement_names_the_backing_scale_of_a_visible_surface() {
    let frame = [203.0, 553.0 + 2.0 / 3.0, 1360.0, 413.0];
    let visible =
        serde_json::to_value(super::seated_placement("probe", frame, true, Some(3.0))).unwrap();
    assert_eq!(
        visible["scale"],
        serde_json::json!(3.0),
        "the visible placement {visible} does not name the scale 3"
    );
    let hidden =
        serde_json::to_value(super::seated_placement("probe", frame, false, Some(3.0))).unwrap();
    assert!(
        hidden.get("scale").is_none(),
        "the hidden placement {hidden} names a scale"
    );
    let traced =
        crate::performance::surface_record("placed", "probe", Some((frame, true, Some(3.0))));
    assert_eq!(
        traced["scale"],
        serde_json::json!(3.0),
        "the trace {traced} does not name the scale 3"
    );
    let untraced =
        crate::performance::surface_record("placed", "probe", Some((frame, false, None)));
    assert!(
        untraced.get("scale").is_none(),
        "the trace of the hidden placement {untraced} names a scale"
    );
}

// A window without a backing scale has no device pixels to fit a surface to, so the layout fails instead of seating the surface on a
// grid that no display has.
// contract: surface-layout.placement-names-its-scale
#[test]
fn a_layout_in_a_window_without_a_backing_scale_fails() {
    assert_eq!(super::backing_scale(2.0), Ok(2.0));
    assert_eq!(
        super::backing_scale(0.0),
        Err("surface alignment: the window has backing scale 0".to_string())
    );
}

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::thread;

use super::{
    Running, SurfaceComposition, SurfaceDispatchMode, abandon_waits_then_cancel_layout,
    cancel_layout_after_setup_error, clear_page_compositions, close_registered_surface,
    commit_layout_after_root_joins, committed_view_updates, complete_layout_presentation,
    create_in_open_window, create_registered_surface, end_page_layout, end_run, mark_first_commit,
    prepare_surface_visibility, pressed_surface, removed_surfaces, set_run,
    surface_dispatch_clock_from, surface_dispatch_context_with, surface_dispatch_fields,
    surface_dispatch_result_with, surface_raster_wait_with, take_seat, uncommitted_presentation,
    when_settled, with_registered_surface,
};

// contract: view.start-values.omitted-keeps-held
#[test]
fn a_view_without_start_keeps_the_values_that_the_host_holds() {
    use super::{SyncRequest, ViewStart, check_sync_request, view_start_of};
    use crate::view_lifecycle::ViewLifecycle;
    let surface = |start: &str| {
        format!(
            r#"{{"settled":true,"titlebar":40,"viewport":{{"width":800,"height":600}},"declarations":[{{}}],"surfaces":[{{"id":"probe","visible":true,"dim":false,"layer":10,"plugin":"probe","composition":{{"kind":"view","page":"ui/page.html"}},"x":0,"y":0,"w":10,"h":10{start}}}]}}"#
        )
    };
    let request = |text: String| {
        serde_json::from_str::<SyncRequest>(&text)
            .expect("request fixture")
            .resolve()
            .expect("the request resolves")
    };
    let lifecycle = ViewLifecycle::default();
    let held = Arc::new(ViewStart {
        params: Some(serde_json::json!({"path": "/work/held"})),
        ..Default::default()
    });
    lifecycle.track("probe", 7, "probe", "ui/page.html", true, held.clone());
    let omitted = request(surface("").replace(r#""declarations":[{}]"#, r#""declarations":[]"#));
    assert_eq!(
        view_start_of(&lifecycle, &omitted.surfaces[0]),
        Ok(held.clone()),
        "a view without start values uses the values that the host holds"
    );
    let carried = request(surface(
        r#","start":{"params":{"path":"/work/next"},"origin":{"directory":null},"project":null,"declarations":0,"diagnostics":null,"section":null,"dialog":null,"process":"plugin"}"#,
    ));
    assert_eq!(
        view_start_of(&lifecycle, &carried.surfaces[0])
            .expect("the request carries start values")
            .params,
        Some(serde_json::json!({"path": "/work/next"})),
        "the start values of the request replace the held values"
    );
    assert_eq!(
        view_start_of(&ViewLifecycle::default(), &omitted.surfaces[0]),
        Err(r#"surface "probe": view start is missing"#.to_string()),
        "a view without held start values is refused"
    );
    let spec_surface: SyncRequest = serde_json::from_str(
        r#"{"settled":true,"titlebar":40,"viewport":{"width":800,"height":600},"declarations":[],"surfaces":[{"id":"spec","visible":true,"dim":false,"layer":10,"plugin":"probe","composition":{"kind":"spec","ui":"room"},"x":0,"y":0,"w":10,"h":10}]}"#,
    )
    .expect("spec surface request");
    let resolved = spec_surface.resolve().expect("spec surface resolves");
    assert_eq!(
        view_start_of(&ViewLifecycle::default(), &resolved.surfaces[0]),
        Ok(Arc::new(ViewStart::default())),
        "a spec surface has no view start requirement and resolves to no start"
    );
    let unresolved: SyncRequest = serde_json::from_str(
        &surface("").replace(r#""declarations":[{}]"#, r#""declarations":[]"#),
    )
    .expect("request fixture");
    let held_composition =
        HashMap::from([("probe".to_string(), omitted.surfaces[0].composition.clone())]);
    let plugins = HashMap::from([("probe".to_string(), "probe".to_string())]);
    assert_eq!(
        check_sync_request(&unresolved, &held_composition, &plugins).map(|_| ()),
        Ok(()),
        "the check accepts a view without start values"
    );
}

mod declaration_table {
    use super::super::SyncRequest;

    // A view surface of the sync request carries the programs that its plugin declares; the host checks each run against them, and
    // refuses the sync of a surface whose programs member it rejects.
    // contract: program.run.reads-the-programs-of-the-sync-surface
    #[test]
    fn a_program_run_reads_the_programs_that_the_sync_request_carries_for_the_surface() {
        let sync = |program: &str| -> SyncRequest {
            crate::arguments::decode("request", &serde_json::json!({
                "settled": true,
                "titlebar": 40.0, "viewport": {"width": 800.0, "height": 600.0},
                "declarations": [{}],
                "surfaces": [{"id":"tab-a","x":0.0,"y":0.0,"w":10.0,"h":10.0,"visible":true,"dim":false,"layer":10,
                              "plugin":"plugin-x","composition":{"kind":"view","page":"ui/page.html"},
                              "start":{"params":{},"origin":{},"project":{"id":"p","root":"/projects/p"},"declarations":0,
                                       "diagnostics":null,"section":null,"dialog":null},
                              "programs":{"agent-file":{"program":program,"args":[{"pattern":"[a-z.]+"}]}}}]
            }))
            .expect("the page request decodes")
        };
        let resolved = sync("echo")
            .resolve()
            .expect("the declaration index resolves");
        let project = tempfile::tempdir().expect("a project folder");
        let runs = crate::program_run::ProgramRuns::new();
        runs.declare("tab-a", "plugin-x", resolved.surfaces[0].programs.clone());
        let finished = runs
            .run(crate::program_run::Request {
                surface: "tab-a".to_string(),
                plugin: "plugin-x".to_string(),
                id: 1,
                name: "agent-file".to_string(),
                args: vec!["notes.md".to_string()],
                project: Some(project.path().to_path_buf()),
                plugin_folder: Ok(project.path().join("plugin")),
                environment: std::env::vars_os().collect(),
                account: None,
            })
            .expect("the declared program of the sync surface runs");
        assert_eq!(finished.code, Some(0));
        assert_eq!(
            sync("").resolve().err().as_deref(),
            Some(
                "surface \"tab-a\": programs.agent-file program is not a text of 1 to 255 bytes without a control character"
            )
        );
    }

    // The page sends the start values of a view through the host call decoder, which skips a null member of a struct as the
    // Wails host leaves a typed field unchanged; the Wails host keeps the null of its raw start values, so this decoder keeps it.
    // contract: view.start-values.keeps-null-members
    #[test]
    fn the_host_call_decoder_keeps_the_null_start_values_of_a_view() {
        let request: SyncRequest = crate::arguments::decode("request", &serde_json::json!({
            "settled": true,
            "titlebar": 40.0, "viewport": {"width": 800.0, "height": 600.0},
            "declarations": [{"commands": []}],
            "surfaces": [{"id":"spc-aaaaaa/left/probe.tree","x":0.0,"y":0.0,"w":10.0,"h":10.0,"visible":true,"dim":false,"layer":10,
                          "plugin":"probe","composition":{"kind":"view","page":"tree.html"},
                          "start":{"params":null,"origin":{"directory":null},"project":null,"declarations":0,
                                   "diagnostics":null,"section":null,"dialog":null,"process":"plugin"}}]
        }))
        .expect("the page request decodes");
        let resolved = request.resolve().expect("the declaration index resolves");
        let start = resolved.surfaces[0]
            .start
            .as_ref()
            .expect("view start values");
        assert_eq!(start.diagnostics, Some(serde_json::Value::Null));
        assert_eq!(start.section, Some(serde_json::Value::Null));
        assert_eq!(start.origin, Some(serde_json::json!({"directory": null})));
    }

    // contract: view.start-values.declaration-table
    #[test]
    fn resolving_declaration_indices_preserves_each_complete_start_and_is_request_local() {
        let first: SyncRequest = serde_json::from_value(serde_json::json!({
            "settled": true,
            "titlebar": 40.0, "viewport": {"width": 800.0, "height": 600.0},
            "declarations": [{"commands": ["open"], "element": ["alpha"], "nested": {"keep": true}}],
            "surfaces": [
                {"id":"one","x":0.0,"y":0.0,"w":10.0,"h":10.0,"visible":true,"dim":false,"layer":10,
                 "plugin":"page","composition":{"kind":"view","page":"one.html"},
                 "start":{"params":{"path":"one.md"},"origin":{"directory":"/work/one"},
                          "project":{"id":"project-one","root":"/work/one"},"declarations":0,"diagnostics":null,"section":null,"dialog":null,"process":"plugin"}},
                {"id":"two","x":0.0,"y":0.0,"w":10.0,"h":10.0,"visible":true,"dim":false,"layer":10,
                 "plugin":"page","composition":{"kind":"view","page":"two.html"},
                 "start":{"params":null,"origin":{"directory":null},"project":null,"declarations":0,"diagnostics":null,"section":null,"dialog":null,"process":"plugin"}}
            ]
        }))
        .expect("the indexed wire request is valid");
        let resolved = first.resolve().expect("the declaration index resolves");
        let one = resolved.surfaces[0]
            .start
            .as_ref()
            .expect("view start values");
        assert_eq!(one.params, Some(serde_json::json!({"path":"one.md"})));
        assert_eq!(
            one.origin,
            Some(serde_json::json!({"directory":"/work/one"}))
        );
        assert_eq!(
            one.project.as_ref().map(|project| project.id.as_str()),
            Some("project-one")
        );
        assert_eq!(
            one.declarations,
            Some(
                serde_json::json!({"commands":["open"],"element":["alpha"],"nested":{"keep":true}})
            )
        );
        let two = resolved.surfaces[1]
            .start
            .as_ref()
            .expect("view start values");
        assert_eq!(two.params, None);
        assert_eq!(two.origin, Some(serde_json::json!({"directory":null})));
        assert_eq!(two.project, None);
        assert_eq!(two.declarations, one.declarations);
        assert_eq!(
            crate::documents::surface_start_script(
                "two",
                two,
                &soksak_sok::log_policy::LogPolicy::default().classes(),
                std::path::Path::new("/data"),
                std::path::Path::new("/accounts/probe")
            )
            .expect("the resolved start values form a valid script"),
            r##"window.sokSurface = Object.freeze({"surface":"two","params":null,"origin":Object.freeze({"directory":null}),"project":null,"declarations":Object.freeze({"commands":["open"],"element":["alpha"],"nested":{"keep":true}}),"diagnostics":null,"section":null,"dialog":null,"icon":null,"levels":Object.freeze({"call":"error","frame":"error","input":"error","io":"error","lifecycle":"error"}),"dataFolder":"/data","accountsFolder":"/accounts/probe"});"##
        );

        let next: SyncRequest = serde_json::from_value(serde_json::json!({
            "settled": true,
            "titlebar": 40.0, "viewport": {"width": 800.0, "height": 600.0},
            "declarations": [{"commands": ["save"]}],
            "surfaces": [{"id":"three","x":0.0,"y":0.0,"w":10.0,"h":10.0,"visible":true,"dim":false,"layer":10,
                          "plugin":"page","composition":{"kind":"view","page":"three.html"},
                          "start":{"origin":{"directory":null},"project":null,"params":null,"declarations":0}}]
        }))
        .expect("the next request has its own declaration table");
        let next = next
            .resolve()
            .expect("the next request resolves independently");
        assert_eq!(
            next.surfaces[0].start.as_ref().unwrap().declarations,
            Some(serde_json::json!({"commands":["save"]}))
        );
    }
}

// contract: performance.surface.dispatch-records-existing-boundaries
#[test]
fn surface_dispatch_wrapper_records_queue_entry_and_return_boundaries() {
    let mut clock_values = [Some(120), Some(140)].into_iter();
    let mut observed = Vec::new();
    let mut phases = Vec::new();
    let dispatch = surface_dispatch_context_with(
        || Some((100, SurfaceDispatchMode::Performance)),
        || "main".to_owned(),
        Some(41),
        None,
        "present",
        "present-prepare-ui",
    )
    .expect("enabled trace captures its dispatch context");
    let dispatch_for_run = dispatch.clone();
    {
        let result = surface_dispatch_result_with(
            Some(dispatch_for_run.clone()),
            || clock_values.next().flatten(),
            |dispatch, entered, returned| {
                assert_eq!(dispatch.mode, SurfaceDispatchMode::Performance);
                observed.push(surface_dispatch_fields(dispatch, entered, returned));
            },
            || {
                phases.push("work");
                7
            },
        );
        assert_eq!(result, 7);
    }
    assert_eq!(phases, ["work"]);
    assert_eq!(
        observed,
        [serde_json::json!({
            "event": "surface.dispatch",
            "window": "main",
            "ticket": 41,
            "operation": "present",
            "stage": "present-prepare-ui",
            "queued_ns": "100",
            "entered_ns": "120",
            "returned_ns": "140"
        })],
    );

    let mut off_label_reads = 0;
    let mut off_clock_reads = 0;
    let mut off_observations = 0;
    let off_dispatch = surface_dispatch_context_with(
        || None,
        || {
            off_label_reads += 1;
            "main".to_owned()
        },
        None,
        None,
        "sync",
        "sync-layout-ui",
    );
    assert!(off_dispatch.is_none());
    let value = surface_dispatch_result_with(
        off_dispatch,
        || {
            off_clock_reads += 1;
            Some(1)
        },
        |_, _, _| off_observations += 1,
        || 9,
    );
    assert_eq!(value, 9);
    assert_eq!(off_label_reads, 0, "disabled trace built a window label");
    assert_eq!(off_clock_reads, 0, "disabled trace read the host clock");
    assert_eq!(
        off_observations, 0,
        "disabled trace emitted a dispatch record"
    );
    let mut monotonic_reads = 0;
    assert_eq!(
        surface_dispatch_clock_from(
            false,
            || false,
            || false,
            || {
                monotonic_reads += 1;
                1
            }
        ),
        None
    );
    assert_eq!(monotonic_reads, 0, "disabled trace read the event clock");
}

// contract: performance.surface.dispatch-records-frame-only-boundaries
#[test]
fn surface_dispatch_records_frame_boundaries_when_performance_trace_is_off() {
    let _switch = crate::performance::test_switch();
    // The buffer holds the records of every test of the binary, so this test reads only the records of a window of its own.
    const WINDOW: &str = "frame-dispatch-window";
    let of_window = |event: &str| -> Vec<serde_json::Value> {
        crate::event_record::buffered_fields(event)
            .into_iter()
            .filter(|fields| fields["window"] == WINDOW)
            .collect()
    };
    let was_on = crate::performance::enabled();
    crate::performance::command(serde_json::json!({"action": "off"})).unwrap();
    let dispatch = surface_dispatch_context_with(
        || Some((400, SurfaceDispatchMode::Frame)),
        || WINDOW.to_owned(),
        None,
        None,
        "present",
        "present-prepare-ui",
    )
    .expect("frame-only trace captures its dispatch context");
    let mut clock_values = [Some(420), Some(440)].into_iter();
    surface_dispatch_result_with(
        Some(dispatch),
        || clock_values.next().flatten(),
        super::record_surface_dispatch,
        || (),
    );
    let got = of_window("host.frame.surface.dispatch");
    assert_eq!(
        got.last(),
        Some(&serde_json::json!({
            "window": WINDOW,
            "operation": "present",
            "stage": "present-prepare-ui",
            "queued_ns": "400",
            "entered_ns": "420",
            "returned_ns": "440"
        })),
        "frame-only dispatch must store the same clock boundaries"
    );
    assert!(
        of_window("host.trace.surface.dispatch").is_empty(),
        "frame-only dispatch must not duplicate the performance event"
    );
    if was_on {
        crate::performance::command(serde_json::json!({"action": "on"})).unwrap();
    }
}

// contract: performance.surface.dispatch-frame-fallback-is-exclusive
#[test]
fn surface_dispatch_frame_fallback_selection_and_disabled_clock() {
    assert_eq!(
        surface_dispatch_clock_from(true, || true, || true, || 1),
        Some((1, SurfaceDispatchMode::Performance)),
        "performance trace wins when both gates are open"
    );
    assert_eq!(
        surface_dispatch_clock_from(true, || false, || true, || 2),
        Some((2, SurfaceDispatchMode::Frame)),
        "frame trace is the fallback when call trace is gated"
    );
    assert_eq!(
        surface_dispatch_clock_from(false, || false, || true, || 3),
        Some((3, SurfaceDispatchMode::Frame)),
        "frame trace records when performance trace is off"
    );
    let mut reads = 0;
    assert_eq!(
        surface_dispatch_clock_from(
            false,
            || false,
            || false,
            || {
                reads += 1;
                4
            }
        ),
        None,
        "closed gates disable dispatch records"
    );
    assert_eq!(reads, 0, "closed gates must not read the clock");
}

// contract: surface-layout.setup-failure-cancels-open-transaction
#[test]
fn webview_presentation_registration_failure_cancels_open_layout() {
    let mut cancelled = false;
    let error = cancel_layout_after_setup_error("webview callback setup failed".into(), || {
        cancelled = true;
        Ok(())
    });
    assert!(
        cancelled,
        "layout transaction remained open after callback setup failed"
    );
    assert_eq!(error, "webview callback setup failed");

    let error = cancel_layout_after_setup_error("webview callback setup failed".into(), || {
        Err("layout cancellation enqueue failed".into())
    });
    assert_eq!(
        error,
        "webview callback setup failed; cancelling layout: layout cancellation enqueue failed"
    );
}

// contract: surface-layout.prepare-visible-surfaces
#[test]
fn prepare_preserves_requested_visible_state_and_hides_requested_invisible_surfaces() {
    for initially_hidden in [false, true] {
        let mut hidden = initially_hidden;
        let mut calls = Vec::new();
        prepare_surface_visibility(true, |value| {
            calls.push(value);
            hidden = value;
            Ok(())
        })
        .expect("visible prepare succeeds");
        assert_eq!(
            hidden, initially_hidden,
            "visible prepare changed the prior hidden state"
        );
        assert!(
            calls.is_empty(),
            "visible prepare called the native visibility setter"
        );
    }

    let mut hidden = false;
    let mut calls = Vec::new();
    prepare_surface_visibility(false, |value| {
        calls.push(value);
        hidden = value;
        Ok(())
    })
    .expect("invisible prepare succeeds");
    assert!(hidden, "an invisible prepare left the surface shown");
    assert_eq!(
        calls,
        vec![true],
        "an invisible prepare did not hide immediately"
    );
}

// contract: surface-layout.joins-root-views-before-awaiting-app-dom
#[test]
fn root_view_join_is_registered_before_dom_presentation_wait() {
    let (phase_tx, phase_rx) = mpsc::channel();
    let (dom_release, dom_wait) = mpsc::channel();
    let presented = Arc::new(AtomicBool::new(false));
    let pending_join = Arc::new(Mutex::new(None::<Box<dyn FnOnce() + Send>>));
    let view_presented = Arc::clone(&presented);
    let registered_join = Arc::clone(&pending_join);
    let joined_slot = Arc::clone(&pending_join);
    let worker = thread::spawn(move || {
        let ready = complete_layout_presentation(
            || {
                assert!(
                    registered_join.lock().unwrap().is_some(),
                    "DOM presentation was registered before the join of the root view stage"
                );
                assert!(
                    !view_presented.load(Ordering::SeqCst),
                    "the root view stage presented the root view before the DOM wait"
                );
                phase_tx.send("register-dom").unwrap();
                Ok(())
            },
            || {
                phase_tx.send("dom").unwrap();
                dom_wait.recv().unwrap();
                Ok(())
            },
            || {
                phase_tx.send("raster").unwrap();
                Ok(())
            },
            || {
                phase_tx.send("root-join").unwrap();
                let view_presented = Arc::clone(&view_presented);
                *joined_slot.lock().unwrap() = Some(Box::new(move || {
                    view_presented.store(true, Ordering::SeqCst);
                }));
                Ok(())
            },
        );
        if ready.is_ok() {
            phase_tx.send("commit").unwrap();
        }
    });
    let first = phase_rx
        .recv()
        .expect("layout did not register its first presentation stage");
    dom_release.send(()).unwrap();
    let mut phases = vec![first];
    while phases.last() != Some(&"commit") {
        phases.push(
            phase_rx
                .recv()
                .expect("layout did not finish its presentation stages"),
        );
    }
    worker.join().unwrap();
    assert!(
        !presented.load(Ordering::SeqCst),
        "the join of the root view stage was released before the root view presented"
    );
    pending_join
        .lock()
        .unwrap()
        .take()
        .expect("the root-view presentation callback was not retained")();
    assert!(presented.load(Ordering::SeqCst));
    assert_eq!(
        phases,
        ["root-join", "register-dom", "dom", "raster", "commit"],
        "layout did not register changed root-view joins before the DOM wait, then wait for DOM and rasters before commit"
    );
}

// contract: surface-layout.joins-root-views-before-awaiting-app-dom
#[test]
fn a_replacement_generation_is_not_committed_without_its_own_join() {
    let joined_generation = 12;
    let current_generation = 13;
    let placed = [super::Placement {
        id: "tab-recreated".into(),
        x: 30.0,
        y: 20.0,
        w: 300.0,
        h: 200.0,
        visible: true,
        scale: Some(2.0),
    }];
    let stages = Arc::new(Mutex::new(Vec::new()));
    let join_stages = Arc::clone(&stages);
    let commit_stages = Arc::clone(&stages);

    let result = commit_layout_after_root_joins(
        &placed,
        vec![("tab-recreated".into(), joined_generation)],
        |_| Some(current_generation),
        |_, _, _| true,
        |missing| {
            assert_eq!(missing.len(), 1);
            assert_eq!(missing[0].id, "tab-recreated");
            join_stages.lock().unwrap().push("join-generation-13");
            Ok(super::documents::ViewJoinOutcome {
                joined: vec![("tab-recreated".into(), current_generation)],
            })
        },
        || {
            commit_stages.lock().unwrap().push("native-commit");
            Ok(true)
        },
    )
    .expect("replacement view generation joins before commit");

    assert!(
        result
            .1
            .contains(&("tab-recreated".into(), current_generation)),
        "the replacement generation was not retained as joined"
    );
    assert_eq!(
        *stages.lock().unwrap(),
        ["join-generation-13", "native-commit"],
        "the native commit ran before the replacement generation joined"
    );
}

// contract: surface-layout.joins-root-views-before-awaiting-app-dom
#[test]
fn presentation_state_does_not_commit_an_unjoined_visible_generation() {
    let visible = [super::Placement {
        id: "tab-recreated".into(),
        x: 30.0,
        y: 20.0,
        w: 300.0,
        h: 200.0,
        visible: true,
        scale: Some(2.0),
    }];
    let prior_join = [("tab-recreated".to_string(), 12)];

    let updates = committed_view_updates(&visible, &prior_join, |_| Some(13));
    assert!(
        updates.is_empty(),
        "an unjoined replacement generation was marked committed"
    );

    let hidden = [super::Placement {
        visible: false,
        scale: None,
        ..visible[0].clone()
    }];
    let hidden_updates = committed_view_updates(&hidden, &prior_join, |_| Some(13));
    assert_eq!(
        hidden_updates.len(),
        1,
        "hiding a view lost its committed hidden placement"
    );
    assert_eq!(hidden_updates[0].1, 13);
    assert!(!hidden_updates[0].2.visible);
}

// A press or key event that ends the transaction while the presentation waits commits what the joined views presented, so a
// generation that replaced a root view meanwhile joins nothing and the commit of the ticket answers the committed state
// (docs/spec/native-surfaces.md#layout-transaction).
// contract: surface-layout.input-ended-ticket-joins-no-replaced-root
#[test]
fn a_replaced_root_of_a_transaction_that_input_ended_joins_nothing_and_does_not_fail_the_commit() {
    let placed = [super::Placement {
        id: "tab-recreated".into(),
        x: 30.0,
        y: 20.0,
        w: 300.0,
        h: 200.0,
        visible: true,
        scale: Some(2.0),
    }];
    let mut joins = 0;
    let mut commit_called = false;

    let (committed, joined) = commit_layout_after_root_joins(
        &placed,
        vec![("tab-recreated".into(), 12)],
        |_| Some(13),
        |_, _, _| true,
        |missing| {
            assert_eq!(missing.len(), 1);
            assert_eq!(missing[0].id, "tab-recreated");
            joins += 1;
            // The input ended the transaction of the ticket, so the native join finds none open.
            Ok(super::documents::ViewJoinOutcome::default())
        },
        || {
            commit_called = true;
            // The native commit of a ticket whose transaction input ended answers that it committed.
            Ok(true)
        },
    )
    .expect("a replaced root of a transaction that input ended failed the commit");

    assert_eq!(
        joins, 1,
        "the replaced root was asked to join {joins} times"
    );
    assert!(commit_called, "the commit of the ticket did not run");
    assert!(
        committed,
        "the commit answered that the ticket did not commit"
    );
    assert_eq!(
        joined,
        [("tab-recreated".to_string(), 12)],
        "the replaced generation was recorded as joined"
    );
}

// contract: surface-layout.joins-root-views-before-awaiting-app-dom
#[test]
fn an_unchanged_committed_root_does_not_join_again() {
    let placed = [super::Placement {
        id: "tab-stable".into(),
        x: 30.0,
        y: 20.0,
        w: 300.0,
        h: 200.0,
        visible: true,
        scale: Some(2.0),
    }];
    let mut join_called = false;
    let (committed, joined) = commit_layout_after_root_joins(
        &placed,
        Vec::new(),
        |_| Some(13),
        |_, _, placement| placement.frame != [30.0, 20.0, 300.0, 200.0],
        |_| {
            join_called = true;
            Ok(super::documents::ViewJoinOutcome::default())
        },
        || Ok(true),
    )
    .expect("an unchanged committed root remains settled");

    assert!(committed);
    assert!(joined.is_empty());
    assert!(
        !join_called,
        "an unchanged committed root was probed for another join"
    );
}

// contract: surface-layout.presentation-failure-stops-before-commit
#[test]
fn dom_failure_skips_raster_and_dom_and_raster_errors_are_preserved() {
    let mut raster_called = false;
    let mut roots_prepared = false;
    let ready = complete_layout_presentation(
        || Ok(()),
        || Err("application DOM failed".to_string()),
        || {
            raster_called = true;
            Ok(())
        },
        || {
            roots_prepared = true;
            Ok(())
        },
    );
    assert_eq!(ready, Err("application DOM failed".to_string()));
    assert!(
        roots_prepared,
        "root views were not prepared before DOM presentation"
    );
    assert!(!raster_called, "raster ran after DOM presentation failed");

    roots_prepared = false;
    let ready = complete_layout_presentation(
        || Ok(()),
        || Ok(()),
        || Err("image raster failed".to_string()),
        || {
            roots_prepared = true;
            Ok(())
        },
    );
    assert_eq!(ready, Err("image raster failed".to_string()));
    assert!(
        roots_prepared,
        "root views were not prepared before raster wait"
    );
}

// contract: surface.sync.closed-window-creates-nothing
#[test]
fn a_closed_window_creates_no_surface() {
    let mut created = false;
    let result = create_in_open_window(&Err("project window is closed".to_string()), || {
        created = true;
        Ok(7usize)
    });
    assert!(!created, "a closed window created a native surface");
    assert_eq!(result, Err("project window is closed".to_string()));
}

// contract: exposure.host-window.reads-during-surface-creation
#[test]
fn a_status_read_during_surface_creation_finds_the_registered_surface() {
    // The window status reads the surface ids of the native views from the surface_hosts registry. Creation names the
    // native view and registers it in one step, so a reading never sees a native view without its registration.
    let named = Mutex::new(HashMap::new());
    let surface_hosts: Mutex<HashMap<String, usize>> = Mutex::new(HashMap::new());
    create_registered_surface(&named, &surface_hosts, "tab-4leevm", || Ok(7)).unwrap();
    let status_names: HashMap<usize, String> = surface_hosts
        .lock()
        .unwrap()
        .iter()
        .map(|(id, handle)| (*handle, id.clone()))
        .collect();
    assert_eq!(
        status_names.get(&7),
        Some(&"tab-4leevm".to_string()),
        "the native view of tab-4leevm has no registered surface after creation"
    );
    // A failed creation registers nothing.
    let failed = create_registered_surface(&named, &surface_hosts, "tab-6", || {
        Err("no window".to_string())
    });
    assert!(failed.is_err());
    assert_eq!(surface_hosts.lock().unwrap().len(), 1);
}

// contract: view.placement.retires-declarations-on-page-reload
#[test]
fn clearing_page_compositions_retires_the_previous_generation() {
    let composition = SurfaceComposition {
        kind: "view".into(),
        ui: String::new(),
        page: "ui/page.html".into(),
        regions: Vec::new(),
        overlays: Some(Vec::new()),
    };
    let compositions = Mutex::new(HashMap::from([("tab-old".into(), composition)]));
    let plugins = Mutex::new(HashMap::from([("tab-old".into(), "probe".into())]));

    clear_page_compositions(&compositions, &plugins);

    assert!(compositions.lock().unwrap().is_empty());
    assert!(plugins.lock().unwrap().is_empty());
}

// contract: exposure.host-window.reads-during-surface-close
#[test]
fn a_status_read_during_surface_close_finds_the_registered_surface() {
    // The sync takes the removed surfaces in one step and closes each native surface in a later main-thread step. A
    // window status read between the two steps sees the native surface, so the surface stays registered until the
    // close step.
    let named = Mutex::new(HashMap::from([(7usize, "tab-2".to_string())]));
    let surface_hosts = Mutex::new(HashMap::from([("tab-2".to_string(), 7usize)]));
    let alive = HashSet::new();
    let removed = removed_surfaces(&surface_hosts, &alive).unwrap();
    assert_eq!(removed, vec![("tab-2".to_string(), 7)]);
    let status_names: HashMap<usize, String> = surface_hosts
        .lock()
        .unwrap()
        .iter()
        .map(|(id, handle)| (*handle, id.clone()))
        .collect();
    assert_eq!(
        status_names.get(&7),
        Some(&"tab-2".to_string()),
        "the native surface of tab-2 has no registered surface before its close"
    );
    assert!(named.lock().unwrap().contains_key(&7));
}

// contract: surface-sync.closed-handle-is-not-used
#[test]
fn a_sync_step_that_runs_after_the_close_of_its_surface_does_not_use_the_closed_handle() {
    // The sync reads the handle of tab-2 and queues a main-thread step with it; a window close queued before that step closes the
    // native surface and forgets its registration, so the handle no longer names a view when the step runs.
    let named = Mutex::new(HashMap::new());
    let surface_hosts = Mutex::new(HashMap::new());
    let handle = create_registered_surface(&named, &surface_hosts, "tab-2", || Ok(7usize)).unwrap();
    assert_eq!(
        close_registered_surface(&named, &surface_hosts, "tab-2", handle, |_| Ok(())),
        Ok(true)
    );
    let mut used = Vec::new();
    let applied = with_registered_surface(&surface_hosts, "tab-2", handle, |handle| {
        used.push(handle);
        Ok(())
    });
    assert_eq!(
        used,
        Vec::<usize>::new(),
        "the step used the handle of a closed surface"
    );
    assert_eq!(
        applied,
        Ok(None),
        "a step of a closed surface applies nothing"
    );
}

// contract: view.composition.page-and-regions
#[test]
fn a_view_composition_declares_its_page_with_optional_regions() {
    use super::{SurfaceComposition, validate_composition};
    let composition = |value: serde_json::Value| -> SurfaceComposition {
        serde_json::from_value(value).expect("the composition fixture is valid")
    };
    let region = serde_json::json!({"name": "page", "kind": "document", "input": "native"});
    assert!(
        validate_composition(
            "probe",
            &composition(serde_json::json!({"kind": "view", "page": "ui/page.html"}))
        )
        .is_ok()
    );
    assert!(
        validate_composition("probe", &composition(serde_json::json!({"kind": "view", "page": "ui/page.html", "regions": [region], "overlays": []}))).is_ok()
    );
    for value in [
        serde_json::json!({"kind": "view"}),
        serde_json::json!({"kind": "view", "page": "../page.html"}),
        serde_json::json!({"kind": "view", "page": "ui/page.js"}),
        serde_json::json!({"kind": "view", "page": "ui/.binary/page.html"}),
        serde_json::json!({"kind": "hybrid", "page": "ui/page.html", "regions": [region], "overlays": []}),
    ] {
        assert!(
            validate_composition("probe", &composition(value.clone())).is_err(),
            "composition {value} is accepted"
        );
    }
}

// contract: view.composition.dom-removed
#[test]
fn a_hybrid_composition_is_refused_with_the_plugin_and_the_field() {
    use super::{SurfaceComposition, validate_composition};
    let region = serde_json::json!({"name": "page", "kind": "document", "input": "native"});
    for value in [
        serde_json::json!({"kind": "hybrid", "regions": [region], "overlays": []}),
        serde_json::json!({"kind": "hybrid", "page": "ui/page.html", "regions": [region], "overlays": []}),
    ] {
        let composition: SurfaceComposition =
            serde_json::from_value(value.clone()).expect("the fixture is valid");
        let error =
            validate_composition("probe", &composition).expect_err("the hybrid kind is removed");
        assert_eq!(
            error,
            "plugin probe surface composition: kind hybrid is removed; the composition takes kind view",
            "composition {value}"
        );
    }
}

// A spec composition names a surface of the ui of its plugin and has no page, regions or overlays; another kind is refused.
// contract: view.composition.spec
#[test]
fn a_spec_composition_names_its_ui_surface() {
    use super::{SurfaceComposition, validate_composition};
    let composition = |value: serde_json::Value| -> SurfaceComposition {
        serde_json::from_value(value).expect("the fixture is valid")
    };
    assert_eq!(
        validate_composition(
            "probe",
            &composition(serde_json::json!({"kind": "spec", "ui": "room"}))
        ),
        Ok(())
    );
    let region = serde_json::json!({"name": "page", "kind": "document", "input": "native"});
    for (value, want) in [
        (
            serde_json::json!({"kind": "spec", "ui": "room", "page": "ui/page.html"}),
            "spec composition must be {kind, ui}",
        ),
        (
            serde_json::json!({"kind": "spec", "ui": "room", "regions": [region]}),
            "spec composition must be {kind, ui}",
        ),
        (
            serde_json::json!({"kind": "spec", "ui": "room", "overlays": []}),
            "spec composition must be {kind, ui}",
        ),
        (
            serde_json::json!({"kind": "spec"}),
            "spec composition ui \"\" must match ^[a-z][a-z0-9-]{0,63}$",
        ),
        (
            serde_json::json!({"kind": "spec", "ui": "Room"}),
            "spec composition ui \"Room\" must match ^[a-z][a-z0-9-]{0,63}$",
        ),
        (
            serde_json::json!({"kind": "spec", "ui": "9room"}),
            "spec composition ui \"9room\" must match ^[a-z][a-z0-9-]{0,63}$",
        ),
        (
            serde_json::json!({"kind": "native"}),
            "surface composition must be view or spec",
        ),
    ] {
        assert_eq!(
            validate_composition("probe", &composition(value.clone())),
            Err(want.to_string()),
            "composition {value}"
        );
    }
}

// contract: view.composition.dom-removed
#[test]
fn a_dom_composition_is_refused_with_the_plugin_and_the_field() {
    use super::{SurfaceComposition, validate_composition};
    let composition: SurfaceComposition =
        serde_json::from_value(serde_json::json!({"kind": "dom"})).expect("the fixture is valid");
    let error = validate_composition("probe", &composition).expect_err("the dom kind is removed");
    assert_eq!(
        error,
        "plugin probe surface composition: kind dom is removed; the composition takes kind view"
    );
}

/// Poisons the lock by panicking while its guard is held.
fn poison<T>(lock: &Mutex<T>) {
    assert!(
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = lock.lock().unwrap();
            panic!("the test poisons the lock");
        }))
        .is_err(),
        "the closure must panic"
    );
    assert!(lock.is_poisoned(), "the lock was not poisoned");
}

// contract: host.locks.poisoned-state-is-recovered
#[test]
fn a_press_of_a_surface_view_is_found_when_the_surface_lock_is_poisoned() {
    let named = Mutex::new(HashMap::from([(7usize, "surf".to_string())]));
    poison(&named);
    let found = pressed_surface(&named, &[7], |_| None);
    assert_eq!(
        found.as_deref(),
        Some("surf"),
        "a press of a surface view returned no surface while the surface lock was poisoned"
    );
}

// contract: host.locks.poisoned-state-is-recovered
#[test]
fn the_first_commit_of_a_page_is_marked_when_the_running_lock_is_poisoned() {
    let running = Running::default();
    poison(&running.first);
    assert!(
        mark_first_commit(&running),
        "the first commit of a page was not marked while the running lock was poisoned"
    );
    assert!(
        !mark_first_commit(&running),
        "a second commit of a page was marked as the first"
    );
}

// contract: host.locks.poisoned-state-is-recovered
#[test]
fn a_poisoned_surface_lock_still_creates_and_closes_a_surface() {
    let named = Mutex::new(HashMap::new());
    let surface_hosts: Mutex<HashMap<String, usize>> = Mutex::new(HashMap::new());
    poison(&named);
    poison(&surface_hosts);
    let created = create_registered_surface(&named, &surface_hosts, "tab-poison", || Ok(9));
    assert_eq!(
        created.ok(),
        Some(9),
        "a creation failed while the surface locks were poisoned"
    );
    let removed = removed_surfaces(&surface_hosts, &HashSet::new())
        .ok()
        .unwrap();
    assert_eq!(
        removed,
        vec![("tab-poison".to_string(), 9)],
        "a removal found no surface while the surface lock was poisoned"
    );
    let closed = close_registered_surface(&named, &surface_hosts, "tab-poison", 9, |_| Ok(()));
    assert_eq!(
        closed.ok(),
        Some(true),
        "a close found no registration while the surface locks were poisoned"
    );
    assert!(
        named
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_empty()
            && surface_hosts
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .is_empty(),
        "a close of a poisoned lock kept the surface registration or its name"
    );
}

// contract: view.composition.image-region-declares-present
#[test]
fn an_image_region_declares_its_presentation_mode() {
    use super::{SurfaceComposition, validate_composition};
    let compose = |region: serde_json::Value| {
        let composition: SurfaceComposition = serde_json::from_value(
            serde_json::json!({"kind": "view", "page": "ui/page.html", "regions": [region], "overlays": []}),
        )
        .expect("the composition fixture is valid");
        validate_composition("probe", &composition)
    };
    for present in ["copy", "lease"] {
        assert_eq!(
            compose(
                serde_json::json!({"name": "view", "kind": "image", "sidecar": "probe", "present": present, "input": "dom"})
            ),
            Ok(()),
            "image region with present {present}"
        );
    }
    for region in [
        serde_json::json!({"name": "view", "kind": "image", "sidecar": "probe", "input": "dom"}),
        serde_json::json!({"name": "view", "kind": "image", "sidecar": "probe", "present": "move", "input": "dom"}),
    ] {
        assert_eq!(
            compose(region),
            Err(r#"image region "view" declares present copy or lease"#.to_string())
        );
    }
    assert_eq!(
        compose(
            serde_json::json!({"name": "page", "kind": "document", "present": "lease", "input": "native"})
        ),
        Err(r#"document region "page" must own native input"#.to_string())
    );
}

// contract: surface-layout.keyboard-follows-the-focus-ring
#[test]
fn the_page_names_the_surface_that_takes_the_keyboard() {
    let surface: super::FocusRequest = serde_json::from_str(r#"{"surface":"tab-1"}"#).unwrap();
    assert_eq!(surface.surface.as_deref(), Some("tab-1"));
    let workbench: super::FocusRequest = serde_json::from_str(r#"{"surface":null}"#).unwrap();
    assert_eq!(workbench.surface, None);
    assert!(serde_json::from_str::<super::FocusRequest>(r#"{"surface":5}"#).is_err());
}

// contract: surface-layout.keys-wait-for-the-decision
#[test]
fn a_decided_call_gives_the_keys_and_a_plain_call_does_not() {
    let decided: super::FocusRequest =
        serde_json::from_str(r#"{"surface":null,"decided":true}"#).unwrap();
    assert!(decided.decided);
    let plain: super::FocusRequest = serde_json::from_str(r#"{"surface":"tab-1"}"#).unwrap();
    assert!(!plain.decided);
}

// contract: surface-layout.keyboard-follows-the-focus-ring
#[test]
fn a_surface_that_the_window_does_not_hold_cannot_take_the_keyboard() {
    let hosts = Mutex::new(HashMap::from([("tab-1".to_string(), 7)]));
    assert_eq!(super::held_surface(&hosts, "tab-1"), Ok(7));
    assert_eq!(
        super::held_surface(&hosts, "gone"),
        Err(r#"surface "gone" is not attached"#.to_string())
    );
}

// contract: surface-layout.page-cancels-preparation
#[test]
fn the_page_can_cancel_a_preparation() {
    let request: super::CancelRequest = serde_json::from_str(r#"{"ticket":42}"#).unwrap();
    assert_eq!(request.ticket, 42);
}

// contract: surface-layout.page-cancels-preparation
#[test]
fn a_cancelled_preparation_abandons_its_waits_and_then_cancels_its_layout() {
    let steps = Mutex::new(Vec::new());
    let result = abandon_waits_then_cancel_layout(
        || {
            steps.lock().unwrap().push("abandon");
            Err("abandon failed".to_string())
        },
        || {
            steps.lock().unwrap().push("cancel");
            Err("cancel failed".to_string())
        },
    );
    assert_eq!(*steps.lock().unwrap(), ["abandon", "cancel"]);
    assert_eq!(
        result,
        Err("abandon failed; cancelling layout: cancel failed".to_string())
    );
}

/// The layout transaction commits only after the presentation notice of the Frontend calls back.
// contract: surface-layout.commits-after-the-presentation-notice
#[test]
fn the_layout_commits_after_the_presentation_notice_of_the_frontend() {
    use super::{ask_presentation_notice, await_presentation_notice};
    use crate::test_framework::{FixtureFrontend, application};
    let frontend = Arc::new(FixtureFrontend::new(Ok(1)));
    let window = application().window_of(frontend.clone());
    let (ready_tx, ready_rx) = mpsc::channel();
    let (commit_tx, commit_rx) = mpsc::channel();
    // The wait for the notice returns only after the notice calls back, and the layout commits when the presentation returns.
    let past_notice = Arc::new(AtomicBool::new(false));
    let past = Arc::clone(&past_notice);
    let noticed = Arc::new(AtomicBool::new(false));
    let awaited = Arc::clone(&noticed);
    let worker = thread::spawn(move || {
        commit_tx
            .send(complete_layout_presentation(
                || ask_presentation_notice(&window, 7, ready_tx, crate::images::Images::default()),
                || {
                    let answer = await_presentation_notice(&ready_rx);
                    awaited.store(true, Ordering::SeqCst);
                    answer
                },
                || {
                    past.store(true, Ordering::SeqCst);
                    Ok(())
                },
                || Ok("prepared"),
            ))
            .unwrap();
    });
    // The Frontend holds the notice once the layout asked for it; the layout is then checked before the notice calls back, and
    // its result is read after, so no check depends on time.
    let notice = frontend.notice();
    assert!(
        !past_notice.load(Ordering::SeqCst),
        "the layout went past the presentation notice before it called back"
    );
    notice(Ok(()));
    assert_eq!(commit_rx.recv().unwrap(), Ok("prepared"));
    assert!(past_notice.load(Ordering::SeqCst));
    assert!(
        noticed.load(Ordering::SeqCst),
        "the layout reached its commit before the wait for the presentation notice returned"
    );
    worker.join().unwrap();
}

/// A presentation notice that fails ends the present with its error, without its commit.
// contract: surface-layout.commits-after-the-presentation-notice
#[test]
fn a_failed_presentation_notice_ends_the_present_with_its_error() {
    use super::{ask_presentation_notice, await_presentation_notice};
    use crate::test_framework::{FixtureFrontend, application};
    let frontend = Arc::new(FixtureFrontend::new(Ok(1)));
    let window = application().window_of(frontend.clone());
    let (ready_tx, ready_rx) = mpsc::channel();
    let notice = frontend.clone();
    let worker = thread::spawn(move || {
        complete_layout_presentation(
            || ask_presentation_notice(&window, 8, ready_tx, crate::images::Images::default()),
            || await_presentation_notice(&ready_rx),
            || panic!("a failed notice reached the raster"),
            || Ok(()),
        )
    });
    notice.notice()(Err("the window holds its frames".into()));
    assert_eq!(
        worker.join().unwrap(),
        Err("the window holds its frames".to_string())
    );
}

/// The native content and the page of one layout reach the screen in one transaction: the preparation begins the layout of its
/// ticket and sets the frame of each surface in it, the page draws that layout, and the presentation of the ticket commits it only
/// after the presentation notice of the page called back, with the frame of the preparation unchanged
/// (docs/spec/native-surfaces.md#acceptance-criteria).
// contract: surface-layout.commits-the-prepared-geometry-with-its-ticket
#[test]
fn the_geometry_of_a_preparation_is_committed_with_its_ticket_after_the_presentation_notice() {
    use super::{
        Placement, ask_presentation_notice, await_presentation_notice, begin_and_apply_layout,
        commit_presentation, seated_placement,
    };
    use crate::test_framework::{FixtureFrontend, application};
    const TICKET: u64 = 9;
    let slot = [10.0, 20.0, 300.0, 200.0];
    // The platform of the test records, in their order, the layouts that begin, the frames that it sets and the commits and
    // cancels of the layouts.
    let events = Arc::new(Mutex::new(Vec::<String>::new()));
    let frames = Arc::new(Mutex::new(HashMap::<String, [f64; 4]>::new()));
    let recorded = |events: &Mutex<Vec<String>>| events.lock().unwrap().clone();
    // The platform begins the layout and holds its ready callback, as a window whose transaction waits for its turn.
    let ready = std::cell::RefCell::new(None);
    let place = {
        let (events, frames) = (Arc::clone(&events), Arc::clone(&frames));
        move |allowed: bool| {
            assert!(allowed, "the layout of the preparation was refused");
            frames.lock().unwrap().insert("tab".into(), slot);
            events.lock().unwrap().push(format!("frame {slot:?}"));
        }
    };
    begin_and_apply_layout(
        TICKET,
        |ticket, callback| {
            events.lock().unwrap().push(format!("begin {ticket}"));
            *ready.borrow_mut() = Some(callback);
            Ok(())
        },
        place,
    )
    .unwrap();
    let begun = vec![format!("begin {TICKET}")];
    assert_eq!(
        recorded(&events),
        begun,
        "the preparation set a frame before its layout began"
    );
    let callback = ready.borrow_mut().take().unwrap();
    callback(true);
    callback(true);
    let prepared = vec![begun[0].clone(), format!("frame {slot:?}")];
    assert_eq!(
        recorded(&events),
        prepared,
        "the preparation sets the frame of its surface once, in the layout of its ticket"
    );
    let placements = vec![seated_placement("tab", slot, true, Some(2.0))];

    let frontend = Arc::new(FixtureFrontend::new(Ok(1)));
    let window = application().window_of(frontend.clone());
    let (ready_tx, ready_rx) = mpsc::channel();
    let worker = {
        let (events, frames) = (Arc::clone(&events), Arc::clone(&frames));
        thread::spawn(move || -> Result<(Vec<Placement>, bool), String> {
            complete_layout_presentation(
                || {
                    ask_presentation_notice(
                        &window,
                        TICKET,
                        ready_tx,
                        crate::images::Images::default(),
                    )
                },
                || await_presentation_notice(&ready_rx),
                || Ok(()),
                || Ok(()),
            )?;
            commit_presentation(
                TICKET,
                &placements,
                |placement| {
                    let frame = frames.lock().unwrap()[&placement.id];
                    Ok(seated_placement(
                        &placement.id,
                        frame,
                        placement.visible,
                        placement.scale,
                    ))
                },
                |ticket, _| {
                    events.lock().unwrap().push(format!("commit {ticket}"));
                    Ok(true)
                },
                || {
                    events.lock().unwrap().push(format!("cancel {TICKET}"));
                    Ok(())
                },
            )
        })
    };
    // The Frontend holds the notice once the presentation asked for it; until it calls back, the layout of the ticket is neither
    // committed nor placed again, and the result is read after it, so no check depends on time.
    let notice = frontend.notice();
    assert_eq!(
        recorded(&events),
        prepared,
        "the layout went on before the presentation notice called back"
    );
    notice(Ok(()));
    let (placed, committed) = worker.join().unwrap().unwrap();
    assert!(committed);
    assert_eq!(
        recorded(&events),
        [prepared, vec![format!("commit {TICKET}")]].concat(),
        "the layout commits the prepared ticket after the notice, with the frame of the preparation"
    );
    let frames: Vec<_> = placed
        .iter()
        .map(|p| (p.id.as_str(), [p.x, p.y, p.w, p.h]))
        .collect();
    assert_eq!(
        frames,
        [("tab", slot)],
        "the presentation answers the frames read at its commit"
    );
}

// contract: surface-layout.keyboard-follows-the-focus-ring
#[test]
fn an_image_region_declaration_keeps_the_keys_of_its_surface() {
    let region = |name: &str, kind: &str, input: &str| super::SurfaceRegion {
        name: name.into(),
        kind: kind.into(),
        sidecar: String::new(),
        present: String::new(),
        input: input.into(),
    };
    let composition = |regions| SurfaceComposition {
        kind: "view".into(),
        ui: String::new(),
        page: "ui/page.html".into(),
        regions,
        overlays: None,
    };
    assert!(!composition(vec![]).declares_image_region());
    assert!(!composition(vec![region("page", "document", "native")]).declares_image_region());
    assert!(
        composition(vec![
            region("page", "document", "native"),
            region("view", "image", "dom")
        ])
        .declares_image_region()
    );
}

// contract: surface-layout.presentation-waits-for-the-drawing-notice-of-its-ticket
// The presentation of a ticket waits for the drawing notice of that ticket, the rendering update of the page that shows the drawing
// of its preparation (docs/spec/native-surfaces.md#drawing-presentation).
#[test]
fn the_presentation_waits_for_the_drawing_notice_of_its_ticket() {
    use super::{ask_presentation_notice, await_presentation_notice};
    use crate::test_framework::{FixtureFrontend, application};
    const TICKET: u64 = 11;
    let frontend = Arc::new(FixtureFrontend::new(Ok(1)));
    let window = application().window_of(frontend.clone());
    let (ready_tx, ready_rx) = mpsc::channel();
    let worker = thread::spawn(move || -> Result<(), String> {
        ask_presentation_notice(&window, TICKET, ready_tx, crate::images::Images::default())?;
        await_presentation_notice(&ready_rx)
    });
    // The Frontend holds the notice once the presentation asked for it, and the result is read after it calls back, so no check
    // depends on time.
    let notice = frontend.notice();
    notice(Ok(()));
    assert_eq!(worker.join().unwrap(), Ok(()));
    assert_eq!(
        frontend.drawn(),
        vec![TICKET],
        "the presentation asked for the drawing notice of its ticket once"
    );
}

// contract: performance.surface.dispatch-records-the-raster-wait
// The raster stage of a presentation records when its refresh started, when its wait started and when the wait ended, also for a
// wait that fails, and a refresh that fails starts no wait and records nothing.
#[test]
fn the_raster_wait_of_a_presentation_records_its_refresh_and_its_wait() {
    let dispatch = |queued| {
        surface_dispatch_context_with(
            || Some((queued, SurfaceDispatchMode::Frame)),
            || "main".to_owned(),
            Some(12),
            None,
            "present",
            "present-raster-wait",
        )
    };
    let mut clock_values = [130, 1130, 2010, 2020].into_iter();
    let mut observed = Vec::new();
    let steps = std::cell::RefCell::new(Vec::new());
    let mut run = |queued, refresh: Result<(), String>, wait: Result<(), String>| {
        surface_raster_wait_with(
            dispatch(queued),
            || clock_values.next(),
            |dispatch, entered, returned| {
                observed.push(surface_dispatch_fields(dispatch, entered, returned))
            },
            || {
                steps.borrow_mut().push("refresh");
                refresh
            },
            || {
                steps.borrow_mut().push("wait");
                wait
            },
        )
    };
    assert_eq!(run(100, Ok(()), Ok(())), Ok(()));
    assert_eq!(
        run(2000, Ok(()), Err("raster failed".to_owned())),
        Err("raster failed".to_owned())
    );
    assert_eq!(
        run(3000, Err("refresh failed".to_owned()), Ok(())),
        Err("refresh failed".to_owned())
    );
    assert_eq!(
        *steps.borrow(),
        ["refresh", "wait", "refresh", "wait", "refresh"]
    );
    let record = |queued: &str, entered: &str, returned: &str| {
        serde_json::json!({
            "event": "surface.dispatch",
            "window": "main",
            "ticket": 12,
            "operation": "present",
            "stage": "present-raster-wait",
            "queued_ns": queued,
            "entered_ns": entered,
            "returned_ns": returned
        })
    };
    assert_eq!(
        observed,
        [record("100", "130", "1130"), record("2000", "2010", "2020")]
    );
    assert_eq!(clock_values.next(), None);
}

// contract: performance.surface.dispatch-names-its-surface
#[test]
fn a_composition_dispatch_names_its_surface() {
    let dispatch = surface_dispatch_context_with(
        || Some((100, SurfaceDispatchMode::Frame)),
        || "main".to_owned(),
        None,
        Some("tab-1".to_owned()),
        "composition",
        "composition-place-ui",
    )
    .expect("enabled trace captures its dispatch context");
    assert_eq!(
        surface_dispatch_fields(&dispatch, 120, 140,),
        serde_json::json!({
            "event": "surface.dispatch",
            "window": "main",
            "surface": "tab-1",
            "operation": "composition",
            "stage": "composition-place-ui",
            "queued_ns": "100",
            "entered_ns": "120",
            "returned_ns": "140"
        }),
    );
}

// contract: surface-layout.cancelled-ticket-is-no-longer-current
// A presentation whose ticket was cancelled while it waited ends the presentation waits of the ticket once and answers that its
// preparation is no longer current, with the failure of that end when it fails.
#[test]
fn a_presentation_whose_ticket_was_cancelled_is_no_longer_current() {
    let mut abandoned = 0;
    let answer = uncommitted_presentation(9, || {
        abandoned += 1;
        Ok(())
    });
    assert_eq!(answer, "surface preparation 9 is no longer current");
    assert_eq!(abandoned, 1, "the waits of the cancelled ticket end once");
    let answer = uncommitted_presentation(9, || Err("window data is gone".to_owned()));
    assert_eq!(
        answer,
        "surface preparation 9 is no longer current; window data is gone"
    );
}

// A run ends with the transaction of its ticket: a cancel, a failed presentation, a page start or the close of the window ends it
// in that turn, and each wait for the presented state that waited for the run ends then
// (docs/spec/native-surfaces.md#layout-transaction).
// contract: surface-layout.run-ends-with-its-transaction
#[test]
fn the_end_of_a_run_without_a_settled_presentation_ends_the_waits_for_it() {
    let running = Running::default();
    assert!(
        set_run(&running, true),
        "the start of a run changed no state"
    );
    let settled = when_settled(&running).expect("wait for the run");
    assert!(
        settled.try_recv().is_err(),
        "the wait for a run that goes ended before the run"
    );
    assert!(end_run(&running), "the end of the run changed no state");
    assert!(
        settled.try_recv().is_ok(),
        "the end of the run did not end the wait for it"
    );
    assert!(
        when_settled(&running)
            .expect("wait after the run")
            .try_recv()
            .is_ok(),
        "a wait after the end of the run waits"
    );
    assert!(
        !end_run(&running),
        "a second end of the run changed the state"
    );
}

// The end of the web content process of the main page ends the page that holds the layout tickets of the window: the run ends in
// that turn and the cancel of every layout transaction of the window is queued for the UI thread
// (docs/spec/native-surfaces.md#layout-transaction).
// contract: application.window.page-end-cancels-layout
#[test]
fn the_end_of_the_page_process_cancels_the_layout_of_its_window() {
    let running = Running::default();
    assert!(
        set_run(&running, true),
        "the start of a run changed no state"
    );
    let settled = when_settled(&running).expect("wait for the run");
    let cancelled = Arc::new(AtomicBool::new(false));
    let mut queued = None;
    let cancel = {
        let cancelled = Arc::clone(&cancelled);
        move || cancelled.store(true, Ordering::SeqCst)
    };
    end_page_layout(
        &running,
        |work| {
            queued = Some(work);
            Ok(())
        },
        cancel,
    )
    .expect("end the page layout");
    assert!(
        settled.try_recv().is_ok(),
        "the end of the page left the run"
    );
    let work = queued.expect("the end of the page queued no cancel of the layout");
    assert!(
        !cancelled.load(Ordering::SeqCst),
        "the cancel of the layout ran before the UI thread"
    );
    work();
    assert!(
        cancelled.load(Ordering::SeqCst),
        "the queued work of the end of the page cancelled no layout"
    );
}

// A surface host takes the layer of its surface when it has none and at each change of it, and a request that keeps the layer moves
// nothing; a failed call leaves the host without the new layer, so the next request gives it again
// (docs/spec/native-surfaces.md#surface-host-container).
// contract: surface-host.hosts-stand-in-the-order-of-their-layers
#[test]
fn a_surface_host_takes_the_layer_of_its_surface_at_each_change() {
    let mut taken = HashMap::new();
    let mut given = Vec::new();
    let unraised = || -> Result<(), String> { panic!("a surface without a raise was raised") };
    for layer in [10, 10, 30, 30, 20] {
        take_seat(
            &mut taken,
            "tab-1",
            layer,
            0,
            |layer| {
                given.push(layer);
                Ok(())
            },
            unraised,
        )
        .expect("the layer was refused");
    }
    assert_eq!(given, [10, 30, 20]);
    given.clear();
    assert_eq!(
        take_seat(
            &mut taken,
            "tab-1",
            30,
            0,
            |_| Err("refused".to_string()),
            unraised
        ),
        Err("refused".to_string())
    );
    take_seat(
        &mut taken,
        "tab-1",
        30,
        0,
        |layer| {
            given.push(layer);
            Ok(())
        },
        unraised,
    )
    .expect("the layer was refused");
    assert_eq!(
        given,
        [30],
        "after a refusal the host gave the layers {given:?}"
    );
}

// A surface host is raised when the raise of its surface changes and at no other request, and a host takes the raise of its surface
// with its layer without a raise, because the layer puts it at the top already; a failed raise keeps the earlier raise, so the next
// request raises the host again (docs/spec/native-surfaces.md#surface-host-container).
// contract: surface-host.a-raise-puts-a-host-at-the-top-of-its-layer
#[test]
fn a_surface_host_is_raised_at_each_change_of_the_raise_of_its_surface() {
    let mut taken = HashMap::new();
    let given = std::cell::RefCell::new(Vec::new());
    let layer = |layer: u8| {
        given.borrow_mut().push(layer.to_string());
        Ok(())
    };
    let raise = || {
        given.borrow_mut().push("raise".to_string());
        Ok(())
    };
    for (seat, lift) in [(20, 3), (20, 3), (20, 4), (20, 4), (10, 5), (20, 5)] {
        take_seat(&mut taken, "tab-1", seat, lift, layer, raise).expect("the seat was refused");
    }
    assert_eq!(*given.borrow(), ["20", "raise", "10", "20"]);
    given.borrow_mut().clear();
    assert_eq!(
        take_seat(&mut taken, "tab-1", 20, 6, layer, || Err(
            "refused".to_string()
        )),
        Err("refused".to_string())
    );
    take_seat(&mut taken, "tab-1", 20, 6, layer, raise).expect("the raise was refused");
    assert_eq!(
        *given.borrow(),
        ["raise"],
        "after a refusal the host gave {:?}",
        given.borrow()
    );
}
