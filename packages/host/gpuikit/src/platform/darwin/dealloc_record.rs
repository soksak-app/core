//! The record of an Objective-C exception that AppKit raises while it deallocates a GPUI window or view. The dealloc of a GPUI class
//! is `extern "C"`, so the GPUI fork catches the exception there, where it would abort the application, and logs it through the
//! `log` crate to the target [`TARGET`] (`dealloc_superclass` of gpui-pre-macos `window.rs`). The host installs the logger of the
//! process, which gives the records of that target to the host and drops every other record, as a process without a logger does.

/// The target of the records, `DEALLOC_LOG_TARGET` of gpui-pre-macos.
const TARGET: &str = "gpui_macos::dealloc";

/// The logger of the process, which gives the text of each record of TARGET to record.
struct DeallocLogger<F>(F);

impl<F: Fn(String) + Send + Sync> log::Log for DeallocLogger<F> {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        metadata.target() == TARGET
    }

    fn log(&self, entry: &log::Record<'_>) {
        if self.enabled(entry.metadata()) {
            (self.0)(entry.args().to_string());
        }
    }

    fn flush(&self) {}
}

/// Gives record the text of each exception that a dealloc of GPUI raises from now on. A process has one logger, so the call fails
/// when one is installed.
pub fn record_dealloc_failures(
    record: impl Fn(String) + Send + Sync + 'static,
) -> Result<(), String> {
    log::set_boxed_logger(Box::new(DeallocLogger(record)))
        .map_err(|error| format!("the record of the dealloc of GPUI: {error}"))?;
    log::set_max_level(log::LevelFilter::Error);
    Ok(())
}
