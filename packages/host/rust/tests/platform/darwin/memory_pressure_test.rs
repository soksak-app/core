//! The memory pressure source of the macOS module (src/platform/darwin/memory_pressure.rs) against the dispatch source of the
//! native library, on the main thread, where the library reports.

use std::cell::RefCell;
use std::rc::Rc;

// An injection before the start and an unknown level are refused, the source reports an injected level during the injection with
// a number that grows, and a second start is refused while the first source keeps its report.
// contract: platform.darwin.memory-pressure-reports-an-injected-level
pub fn the_source_reports_an_injected_level() -> Result<(), String> {
    let platform = soksak_host::platform::current()?;
    match platform.inject_memory_pressure("warn") {
        Err(error) if error == "the memory pressure source did not accept the level warn" => {}
        other => return Err(format!("an injection before the start answered {other:?}")),
    }
    let reports: Rc<RefCell<Vec<(String, u64)>>> = Rc::default();
    let held = Rc::clone(&reports);
    platform.on_memory_pressure(Box::new(move |level, seq| {
        held.borrow_mut().push((level.to_string(), seq))
    }))?;
    // The system can report a level of its own at any time, so each check looks at the reports that came during its injection.
    for level in ["critical", "normal"] {
        let mark = reports.borrow().len();
        platform.inject_memory_pressure(level)?;
        let during = reports.borrow()[mark..].to_vec();
        if !during.iter().any(|(reported, _)| reported == level) {
            return Err(format!(
                "the injection of {level} gave the reports {during:?}"
            ));
        }
    }
    if reports
        .borrow()
        .windows(2)
        .any(|pair| pair[1].1 <= pair[0].1)
    {
        return Err(format!(
            "the reports {:?} do not number in order",
            reports.borrow()
        ));
    }
    match platform.inject_memory_pressure("low") {
        Err(error) if error == "the memory pressure source did not accept the level low" => {}
        other => return Err(format!("the unknown level low answered {other:?}")),
    }
    match platform.on_memory_pressure(Box::new(|_, _| {})) {
        Err(error) if error == "failed to start the memory pressure source" => Ok(()),
        other => Err(format!("a second start answered {other:?}")),
    }
}
