//! The fold stage of a card head ([card tabs](../../../../docs/spec/example-model.md#card-tabs)).

/// The measured widths of a card head and the chrome metrics that its fold reads.
#[derive(Clone, Debug, Default)]
pub struct HeadWidths {
    pub width: f64,
    pub padding_left: f64,
    pub padding_right: f64,
    /// The elements at the start of the head: the accent dot, its gap and the leading button, ≡ or the space apps button.
    pub lead: f64,
    /// The row of the overlay toggles of the shown tab, 0 for a tab without one
    /// ([tab overlays](../../../../docs/spec/plugins.md#tab-overlays)).
    pub overlays_width: f64,
    /// The choices of an owned group in its header, 0 for a head without them
    /// ([owned groups](../../../../docs/spec/groups.md#owned-groups)).
    pub choices_width: f64,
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

/// The place of the overlay toggles of the shown tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlaysFit {
    /// In the head, counted with the lead.
    Bar,
    /// In the ⋯ menu.
    Menu,
}

/// The place of the choices of an owned group in its header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChoicesFit {
    /// After the name, counted with the lead.
    Bar,
    /// In the ⋯ menu.
    Menu,
}

impl ChoicesFit {
    pub fn name(self) -> &'static str {
        match self {
            ChoicesFit::Bar => "bar",
            ChoicesFit::Menu => "menu",
        }
    }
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

impl OverlaysFit {
    pub fn name(self) -> &'static str {
        match self {
            OverlaysFit::Bar => "bar",
            OverlaysFit::Menu => "menu",
        }
    }
}

/// The stage of the tabs, of the tools and of the overlay toggles of a head. The head folds in this order: the other
/// tabs, the tools into the ⋯ menu beside the kept tools down to `tab-min-w` of the active tab, the kept tools into the
/// menu down to `tab-grab-w`, the overlay toggles into the menu, then the active tab. Each condition reads the widest
/// tab in place of the active tab, so the stage is the same whichever tab is active.
pub fn fold(head: &HeadWidths) -> (TabsFit, ToolsFit, OverlaysFit) {
    let (tabs, tools, overlays, _) = fold_with_choices(head);
    (tabs, tools, overlays)
}

/// The stage of a head with the place of the choices of an owned group: the choices stand after the name with the
/// lead, and fold into the ⋯ menu before the toggles when the grab width of the name and ⋯ no longer fit beside them
/// ([owned groups](../../../../docs/spec/groups.md#owned-groups)).
pub fn fold_with_choices(head: &HeadWidths) -> (TabsFit, ToolsFit, OverlaysFit, ChoicesFit) {
    // The toggles stand with the lead and the head gap after them in every stage that holds them
    // ([tab overlays](../../../../docs/spec/plugins.md#tab-overlays)).
    let toggles = if head.overlays_width > 0.0 {
        head.overlays_width + head.gap
    } else {
        0.0
    };
    let choices = if head.choices_width > 0.0 {
        head.choices_width + head.gap
    } else {
        0.0
    };
    let (tabs, tools) = fold_stage(head, head.lead + choices + toggles);
    if toggles == 0.0 && choices == 0.0 || tabs != TabsFit::Ham {
        return (tabs, tools, OverlaysFit::Bar, ChoicesFit::Bar);
    }
    let one = |lead: f64| match fold_stage(head, lead).0 {
        TabsFit::Ham => TabsFit::Ham,
        _ => TabsFit::One,
    };
    // The grab width of the name and ⋯ do not fit beside the choices, so the choices fold into the menu first.
    if choices > 0.0 && (toggles == 0.0 || fold_stage(head, head.lead + toggles).0 != TabsFit::Ham)
    {
        return (
            one(head.lead + toggles),
            ToolsFit::All,
            OverlaysFit::Bar,
            ChoicesFit::Menu,
        );
    }
    // The grab width of the active tab and ⋯ do not fit beside the toggles, so the toggles fold into the menu before
    // the tab drops.
    let folded = if choices > 0.0 {
        ChoicesFit::Menu
    } else {
        ChoicesFit::Bar
    };
    (one(head.lead), ToolsFit::All, OverlaysFit::Menu, folded)
}

/// The stage of the tabs and of the tools of a head whose elements before the tabs take lead.
fn fold_stage(head: &HeadWidths, lead: f64) -> (TabsFit, ToolsFit) {
    let widest = head.tab_widths.iter().copied().fold(0.0, f64::max);
    let all_tabs: f64 = head.tab_widths.iter().sum::<f64>()
        + head.tab_gap * head.tab_widths.len().saturating_sub(1) as f64;
    // The room of the tabs beside each set of controls: the head less its padding, the lead, the controls after the
    // tabs and the two gaps that separate the tabs from both.
    let frame = head.width - head.padding_left - head.padding_right - lead - 2.0 * head.gap;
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
