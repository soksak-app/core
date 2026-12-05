//! The layout model of the gpuikit workbench: the slicing tree of a space layout, its group cards and the target of a
//! drop, the tabs and sidebars of a card, the fold stage of a card head, the outline of cards, the spaces of a project
//! and the checks of a stored layout ([gpuikit workbench](../../../../docs/spec/hosts.md#gpuikit-workbench)). It names
//! no GPUI crate, so the shared cases of `docs/spec/cases/layout` run without a window.

pub mod card_data;
pub mod cuts;
pub mod device_grid;
pub mod geometry;
pub mod grid;
pub mod groups;
pub mod head;
pub mod number;
pub mod outline;
pub mod sidebars;
pub mod spaces;
pub mod state;
pub mod stored;
pub mod targets;
pub mod tree;
pub mod tree_arena;
pub mod window_sidebars;
