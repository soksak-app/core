//! The apply of a change of the installed plugins to a window ([applying a change](../../../docs/spec/installation.md#applying-a-change)):
//! the window asks about each modified tab of the window ([modified tabs](crate::modified_tabs)), and starts its workbench again
//! unless a tab is kept. The shell runs the steps.

use std::sync::Arc;

/// Restart starts the workbench of the window again through the framework adapter, which ends the workbench and builds it again
/// ([gpuikit host](../../../docs/spec/hosts.md#gpuikit-host)): a window of the gpuikit host has no page to reload.
pub type Restart = Arc<dyn Fn() -> Result<(), String> + Send + Sync>;

/// PluginsApply is the state of the apply of a window: whether an apply runs, whether one more apply is due after it, whether
/// `plugins-changed` arrived while no apply could run, and whether the window compared its loaded plugins with the installed ones
/// once.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PluginsApply {
    pub running: bool,
    pub due: bool,
    pub changed: bool,
    pub compared: bool,
}

/// The place of the errors of the apply, the name of its command.
pub const APPLY: &str = "core.plugins.apply";
