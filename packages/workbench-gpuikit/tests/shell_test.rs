//! The shell is the root view of a window of the workbench and draws its root element
//! ([gpuikit workbench](../../../docs/spec/hosts.md#gpuikit-workbench)).

use std::rc::Rc;

use gpui_kit::TestAppContext;
use soksak_workbench_gpuikit::{binder::Binder, shell::Shell};

#[test]
fn a_frame_of_the_shell_commits_the_tree_of_that_frame() {
    let binder = Rc::new(Binder::default());
    binder.begin();
    binder.record("core.card.tab".into(), None, None, None, None, None);
    binder.commit();
    let mut app = TestAppContext::single();
    let (_, cx) = app.add_window_view(|_, _| Shell::new(binder.clone()));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(
        binder.tree().is_empty(),
        "the shell kept the tree of an earlier frame"
    );
}
