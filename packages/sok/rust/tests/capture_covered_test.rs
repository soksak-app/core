//! Checks `sok capture --covered` (docs/spec/cli.md#commands) against the endpoint contract cases sok-capture-covered,
//! sok-capture-covered-failure and sok-capture-covered-waiting, which the case player (support/case_player.rs) plays. The command
//! exists only in a diagnostic build.
#![cfg(feature = "diagnostics")]

#[path = "support/folder.rs"]
mod folder;

#[path = "support/case_player.rs"]
mod case_player;
#[path = "support/platform/system.rs"]
mod system;

use case_player::play_case;

fn run(args: &[&str]) -> (i32, String, String) {
    let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
    let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
    let options = soksak_sok::Options {
        identifier: "com.soksak.test",
        core_version: "0.0.2",
        config_dir_variable: None,
    };
    let code = soksak_sok::run(&args, &mut stdout, &mut stderr, &options);
    (
        code,
        String::from_utf8(stdout).expect("stdout"),
        String::from_utf8(stderr).expect("stderr"),
    )
}

// capture --covered turns on the covered drawing of the window, waits through a watch of host.window until each visible image
// region presents a frame of that drawing, naming the region that it waits for, writes the still, prints its path and turns the
// covered drawing off.
// contract: cli.diagnostics.capture-covered-draws-until-the-still
#[test]
fn capture_covered_waits_for_the_regions_and_ends_the_covered_drawing() {
    let player = play_case("sok-capture-covered");
    let dir = player.dir();
    let (code, stdout, stderr) = run(&[
        "capture",
        "--window",
        "main",
        "--covered",
        "--config-dir",
        &dir,
    ]);
    assert_eq!(
        (code, stdout.as_str(), stderr.as_str()),
        (
            0,
            "{\n  \"path\": \"/config/captures/still-main-1.png\"\n}\n",
            "sok: capture waits for image regions tab-1/raster (it presents the frame of sequence 4 that it held before the covered drawing)\n"
        )
    );
    assert_eq!(
        player.methods().join(","),
        "status.get,diagnostics.window.draw-covered,status.watch,status.get,status.unwatch,diagnostics.capture.still,diagnostics.window.draw-covered"
    );
}

// A still that fails after the regions drew still ends the covered drawing, and the command ends with the error of the still.
// contract: cli.diagnostics.capture-covered-draws-until-the-still
#[test]
fn capture_covered_ends_the_covered_drawing_after_a_failure() {
    let player = play_case("sok-capture-covered-failure");
    let dir = player.dir();
    let (code, stdout, stderr) = run(&[
        "capture",
        "--window",
        "main",
        "--covered",
        "--config-dir",
        &dir,
    ]);
    assert_eq!(
        (code, stdout.as_str(), stderr.as_str()),
        (
            1,
            "",
            "sok: still capture did not answer before the window closed (1005)\n"
        )
    );
    assert_eq!(
        player.methods().last().map(String::as_str),
        Some("diagnostics.window.draw-covered")
    );
}

// While capture --covered waits, it names each visible image region that it waits for and why on its standard error, once when the
// wait starts and again at each change of that set; a change of host.window that leaves the set as it was writes nothing. A region
// that keeps the frame it held before the covered drawing keeps the wait open until it presents another one.
// contract: cli.diagnostics.capture-covered-names-the-regions-it-waits-for
#[test]
fn capture_covered_names_the_regions_that_it_waits_for() {
    let player = play_case("sok-capture-covered-waiting");
    let dir = player.dir();
    let (code, stdout, stderr) = run(&[
        "capture",
        "--window",
        "main",
        "--covered",
        "--config-dir",
        &dir,
    ]);
    assert_eq!(
        (code, stdout.as_str(), stderr.as_str()),
        (
            0,
            "{\n  \"path\": \"/config/captures/still-main-1.png\"\n}\n",
            "sok: capture waits for image regions tab-1/raster (it presents the frame of sequence 4 that it held before the covered drawing), tab-3/raster (it has presented no frame)\n\
             sok: capture waits for image regions tab-1/raster (it presents the frame of sequence 4 that it held before the covered drawing)\n"
        )
    );
    assert_eq!(
        player.methods().join(","),
        "status.get,diagnostics.window.draw-covered,status.watch,status.get,status.unwatch,diagnostics.capture.still,diagnostics.window.draw-covered"
    );
}
