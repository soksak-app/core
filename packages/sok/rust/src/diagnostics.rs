//! Commands of the diagnostic build (docs/spec/cli.md). The sok of a regular build has no diagnostic methods.

use std::collections::HashMap;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::value::RawValue;
use serde_json::{Value, json};

use crate::endpoint::{self, Client};
use crate::{Error, Mode, Request, compact, indent, platform};

/// A capture request. It writes the screen of the window to an image file without bringing the window to the front.
pub(crate) fn capture(window: String) -> Request {
    Request {
        method: "diagnostics.capture.still",
        params: Some(compact(vec![("window", Some(Value::String(window)))])),
        mode: Mode::Once,
        field: None,
    }
}

/// The drawing state of one image region in host.window.
struct RegionDrawing {
    visible: bool,
    drawing: bool,
    presented: Value,
}

/// Reads the image regions of a host.window value by surface and name.
fn regions_of(window: &Value) -> Result<HashMap<(String, String), RegionDrawing>, String> {
    let mut regions = HashMap::new();
    // default: a window without image regions has none to wait for.
    let Some(list) = window.get("regions") else {
        return Ok(regions);
    };
    let list = list
        .as_array()
        .ok_or("host.window has unexpected regions: not an array")?;
    for region in list {
        let text = |name: &str| {
            region
                .get(name)
                .and_then(Value::as_str)
                .map(str::to_string)
                .ok_or_else(|| {
                    format!("host.window has unexpected regions: a region has no {name}")
                })
        };
        // default: a region without a visible or a drawing flag is read as neither visible nor drawing, as the Go command decodes it.
        let flag = |name: &str| region.get(name).and_then(Value::as_bool).unwrap_or(false);
        regions.insert(
            (text("surface")?, text("name")?),
            RegionDrawing {
                visible: flag("visible"),
                drawing: flag("drawing"),
                // default: a region without a presented value has presented no frame, as a null value says.
                presented: region.get("presented").cloned().unwrap_or(Value::Null),
            },
        );
    }
    Ok(regions)
}

/// Each visible image region of the host.window value `now` that has not drawn and presented a frame for the covered drawing, as
/// `<surface>/<name> (<reason>)` sorted by surface and name: a region that drew before the drawing started keeps its frame, and any
/// other region presents a frame other than the one it held before (docs/spec/cli.md#commands). The regions drew when it returns none.
fn regions_waiting(
    before: &HashMap<(String, String), RegionDrawing>,
    now: &Value,
) -> Result<Vec<String>, String> {
    let mut regions: Vec<_> = regions_of(now)?.into_iter().collect();
    regions.sort_by(|(a, _), (b, _)| a.cmp(b));
    let mut waiting = Vec::new();
    for ((surface, name), region) in regions {
        if !region.visible {
            continue;
        }
        let earlier = before.get(&(surface.clone(), name.clone()));
        let reason = if !region.drawing {
            "it does not draw".to_string()
        } else if region.presented.is_null() {
            "it has presented no frame".to_string()
        } else if let Some(earlier) = earlier
            && !(earlier.drawing && !earlier.presented.is_null())
            && earlier.presented == region.presented
        {
            let sequence = match region.presented.get("sequence") {
                Some(sequence @ Value::Number(_)) => sequence.to_string(),
                _ => {
                    return Err(format!(
                        "host.window has unexpected regions: the presented frame of {surface}/{name} has no sequence"
                    ));
                }
            };
            format!(
                "it presents the frame of sequence {sequence} that it held before the covered drawing"
            )
        } else {
            continue;
        };
        waiting.push(format!("{surface}/{name} ({reason})"));
    }
    Ok(waiting)
}

/// The end of the listening of the covered capture once the regions drew.
const REGIONS_DRAWN: &str = "the image regions drew";

/// Ends the covered drawing of the window on the connection of `client`.
fn end_covered(client: &mut Client, window: &str) -> Result<(), String> {
    client
        .request(
            "diagnostics.window.draw-covered",
            Some(json!({"window": window, "draw": false})),
            &mut |_: &str, _: &RawValue| Ok(()),
        )
        .map(|_| ())
        .map_err(|failure| failure.to_string())
}

/// `capture --covered`: makes the image regions of the window draw while it is covered (diagnostics.window.draw-covered), waits
/// through a watch of host.window until every visible region presented a frame of that drawing, writes the still of the window and
/// prints its path. While it waits, it writes to `stderr` the regions that it waits for and why, when the wait starts and at each
/// change of that set, so a wait that a region keeps open names the region. The covered drawing ends when the command ends, also
/// after a failure; an interrupt ends it through another connection to the endpoint of `config_dir`, because the connection of the
/// wait stays in its read until the process ends. The wait has no time limit: it ends by the change of host.window, a failure of
/// the endpoint or an interrupt.
pub(crate) fn capture_covered(
    client: &mut Client,
    window: &str,
    config_dir: PathBuf,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> Result<(), Error> {
    let mut quiet = |_: &str, _: &RawValue| Ok(());
    let target = json!({"window": window, "name": "host.window"});
    let raw = client.request("status.get", Some(target.clone()), &mut quiet)?;
    let before_value: Value = serde_json::from_str(&raw).map_err(|error| error.to_string())?;
    let before = regions_of(&before_value)?;
    client.request(
        "diagnostics.window.draw-covered",
        Some(json!({"window": window, "draw": true})),
        &mut quiet,
    )?;
    let stopped = Arc::new(AtomicBool::new(false));
    let ended = Arc::new(Mutex::new(false));
    {
        let stopped = stopped.clone();
        let ended = ended.clone();
        let owner = window.to_string();
        platform::current()?.on_interrupt(Box::new(move |_signal| {
            // default: a poisoned lock still holds whether the command ended.
            let done = *ended.lock().unwrap_or_else(PoisonError::into_inner);
            if done {
                crate::routine::interrupted(Ok(()));
            }
            stopped.store(true, Ordering::SeqCst);
            // Another connection ends the covered drawing, and the end of the process then closes the connection of the wait. The routine
            // holds no handle of that connection, so the connection closes when the command ends without an interrupt.
            let ending = endpoint::read_endpoint(&config_dir)
                .and_then(|found| Client::dial(&found))
                .and_then(|mut other| {
                    let off = end_covered(&mut other, &owner);
                    let closed = other.close();
                    off.and(closed)
                })
                .map_err(|error| {
                    format!("the covered drawing of window {owner} did not end: {error}")
                });
            crate::routine::interrupted(ending);
        }))?;
    }
    let outcome = wait_and_capture(client, window, &target, &before, stdout, stderr);
    // default: a poisoned lock still holds whether the command ended.
    *ended.lock().unwrap_or_else(PoisonError::into_inner) = true;
    if stopped.load(Ordering::SeqCst) {
        // The routine of the interrupt ends the covered drawing and the process.
        loop {
            std::thread::park();
        }
    }
    let off = end_covered(client, window);
    outcome?;
    off.map_err(Error::Failed)
}

/// Writes the regions that the wait waits for to `stderr` when they differ from those that `reported` holds, the line written last.
fn report_waiting(
    waiting: &[String],
    reported: &mut String,
    stderr: &mut dyn Write,
) -> Result<(), String> {
    let line = format!(
        "sok: capture waits for image regions {}\n",
        waiting.join(", ")
    );
    if line == *reported {
        return Ok(());
    }
    stderr
        .write_all(line.as_bytes())
        .map_err(|error| error.to_string())?;
    *reported = line;
    Ok(())
}

/// Watches host.window of the window until the regions drew, ends the watch, writes the still and prints its path.
fn wait_and_capture(
    client: &mut Client,
    window: &str,
    target: &Value,
    before: &HashMap<(String, String), RegionDrawing>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> Result<(), Error> {
    // A change that shows the regions drawn while a request waits for its answer is noted, so the answer is still read; only the
    // listening after the requests ends at such a change.
    let mut listening = false;
    let mut drawn_seen = false;
    let mut reported = String::new();
    let notify = |method: &str,
                  raw: &RawValue,
                  listening: bool,
                  drawn_seen: &mut bool,
                  reported: &mut String,
                  stderr: &mut dyn Write|
     -> Result<(), String> {
        if method != "status.changed" && method != "status.ended" {
            return Ok(());
        }
        let notice: Value = serde_json::from_str(raw.get())
            .map_err(|error| format!("{method} has unexpected params: {error}"))?;
        if notice.get("window").and_then(Value::as_str) != Some(window)
            || notice.get("name").and_then(Value::as_str) != Some("host.window")
            || notice
                .get("surface")
                .is_some_and(|surface| !surface.is_null())
        {
            return Ok(());
        }
        if method == "status.ended" {
            let reason = match &notice["reason"] {
                Value::String(reason) => reason.clone(),
                other => other.to_string(),
            };
            return Err(format!("status host.window ended: {reason}"));
        }
        let waiting = regions_waiting(before, &notice["value"])?;
        if !waiting.is_empty() {
            if listening {
                return report_waiting(&waiting, reported, stderr);
            }
            return Ok(());
        }
        *drawn_seen = true;
        if listening {
            return Err(REGIONS_DRAWN.into());
        }
        Ok(())
    };
    client.request("status.watch", Some(target.clone()), &mut |method, raw| {
        notify(
            method,
            raw,
            listening,
            &mut drawn_seen,
            &mut reported,
            stderr,
        )
    })?;
    let current = client.request("status.get", Some(target.clone()), &mut |method, raw| {
        notify(
            method,
            raw,
            listening,
            &mut drawn_seen,
            &mut reported,
            stderr,
        )
    })?;
    let current: Value = serde_json::from_str(&current).map_err(|error| error.to_string())?;
    let waiting = regions_waiting(before, &current)?;
    if !waiting.is_empty() && !drawn_seen {
        listening = true;
        report_waiting(&waiting, &mut reported, stderr)?;
        let reason = client.listen(&mut |method, raw| {
            notify(
                method,
                raw,
                listening,
                &mut drawn_seen,
                &mut reported,
                stderr,
            )
        });
        if reason != REGIONS_DRAWN {
            return Err(Error::Failed(reason));
        }
    }
    let mut quiet = |_: &str, _: &RawValue| Ok(());
    client.request("status.unwatch", Some(target.clone()), &mut quiet)?;
    let result = client.request(
        "diagnostics.capture.still",
        Some(json!({"window": window})),
        &mut quiet,
    )?;
    let out = indent(&result)?;
    stdout
        .write_all(out.as_bytes())
        .map_err(|error| error.to_string())?;
    Ok(())
}

#[cfg(test)]
#[path = "diagnostics_test.rs"]
mod tests;
