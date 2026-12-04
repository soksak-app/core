//! The fold stage of a card head ([card tabs](../../../../docs/spec/example-model.md#card-tabs)).

/// The measured widths of a card head and the chrome metrics that its fold reads.
#[derive(Clone, Debug, Default)]
pub struct HeadWidths {
    pub width: f64,
    pub padding_left: f64,
    pub padding_right: f64,
    /// The leading button, ≡ or the space apps button.
    pub lead: f64,
    /// The gap between the elements of the head.
    pub gap: f64,
    pub tools_width: f64,
    /// The ⋯ button.
    pub more_width: f64,
    /// The tools that a folded head keeps beside ⋯: the fullscreen toggle and the leader mark.
    pub kept_width: f64,
    pub tab_gap: f64,
    /// `tab-peek-w`.
    pub peek: f64,
    /// `tab-min-w`.
    pub min_tab: f64,
    /// `tab-grab-w`.
    pub grab: f64,
    pub tab_widths: Vec<f64>,
}

/// The tabs that a head shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabsFit {
    /// Every tab.
    Strip,
    /// The active tab.
    One,
    /// No tab.
    Ham,
}

/// The tools that a head shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolsFit {
    /// Every tool in the bar.
    Bar,
    /// The ⋯ menu with the kept tools beside it.
    Menu,
    /// The ⋯ menu alone.
    All,
}

impl TabsFit {
    pub fn name(self) -> &'static str {
        match self {
            TabsFit::Strip => "strip",
            TabsFit::One => "one",
            TabsFit::Ham => "ham",
        }
    }
}

impl ToolsFit {
    pub fn name(self) -> &'static str {
        match self {
            ToolsFit::Bar => "bar",
            ToolsFit::Menu => "menu",
            ToolsFit::All => "all",
        }
    }
}

/// The stage of the tabs and of the tools of a head. Each condition reads the widest tab in place of the active tab,
/// so the stage is the same whichever tab is active.
pub fn fold(head: &HeadWidths) -> (TabsFit, ToolsFit) {
    let widest = head.tab_widths.iter().copied().fold(0.0, f64::max);
    let all_tabs: f64 = head.tab_widths.iter().sum::<f64>()
        + head.tab_gap * head.tab_widths.len().saturating_sub(1) as f64;
    // The room of the tabs beside each set of controls: the head less its padding, the leading button, the
    // controls after the tabs and the two gaps that separate the tabs from both.
    let frame = head.width - head.padding_left - head.padding_right - head.lead - 2.0 * head.gap;
    let beside_tools = frame - head.tools_width;
    let beside_menu = frame - head.kept_width - head.more_width;
    let beside_more = frame - head.more_width;
    if all_tabs <= beside_tools || widest + head.peek <= beside_tools {
        return (TabsFit::Strip, ToolsFit::Bar);
    }
    let tools = if widest <= beside_tools {
        ToolsFit::Bar
    } else if widest <= beside_menu || head.min_tab <= beside_menu {
        ToolsFit::Menu
    } else {
        ToolsFit::All
    };
    if tools == ToolsFit::All && beside_more < widest && beside_more < head.grab {
        return (TabsFit::Ham, ToolsFit::All);
    }
    (TabsFit::One, tools)
}
