//! Main queue execution outside the framework event lock: the UI queue of the native library on the default GLib main context
//! (host_api_ui_queue.h), which runs each call in its order on the thread that runs that context.

type Work = Box<dyn FnOnce() + Send>;

unsafe extern "C" {
    fn uiEnqueue(context: usize);
}

pub fn enqueue(work: Work) {
    let context = Box::into_raw(Box::new(work)) as usize;
    // SAFETY: the library hands the context to native_ui_run once, which takes the work back.
    unsafe { uiEnqueue(context) }
}

/// The callback native_ui_run: runs the work of one enqueue and releases it.
pub extern "C" fn run(context: usize) {
    // SAFETY: context is the box of enqueue, which the library passes back once.
    let work = unsafe { Box::from_raw(context as *mut Work) };
    work();
}
