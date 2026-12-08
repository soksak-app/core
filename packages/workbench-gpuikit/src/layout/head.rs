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
    /// The gap between the elements of the head.
    pub gap: f64,
    pub tools_width: f64,
    /// The ⋯ button.
    pub more_width: f64,
    /// The tools that a folded head keeps beside ⋯: the fullscreen toggle and the leader mark.
    pub kept_width: f64,
    pub tab_gap: f64,
    /// The chip `+N` at its widest text, `+` and the number of the tabs less one.
    pub tab_more_width: f64,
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
    /// The kept tabs and the chip `+N` of the others.
    Some,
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

impl TabsFit {
    pub fn name(self) -> &'static str {
        match self {
            TabsFit::Strip => "strip",
            TabsFit::Some => "some",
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

/// The stage of a head: its tabs, its tools, its overlay toggles and the number of the tabs that it shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fold {
    pub tabs: TabsFit,
    pub tools: ToolsFit,
    pub overlays: OverlaysFit,
    pub kept: usize,
}

/// The stage of the tabs, of the tools and of the overlay toggles of a head. The head folds in this order: the other
/// tabs into the chip `+N`, then every other tab, the tools into the ⋯ menu beside the kept tools down to `tab-min-w`
/// of the active tab, the kept tools into the menu down to `tab-grab-w`, the overlay toggles into the menu, then the
/// active tab. Each condition reads the widest tabs in place of the tabs that it keeps, so the stage is the same
/// whichever tab is active.
pub fn fold(head: &HeadWidths) -> Fold {
    // The toggles stand with the lead and the head gap after them in every stage that holds them
    // ([tab overlays](../../../../docs/spec/plugins.md#tab-overlays)).
    let toggles = if head.overlays_width > 0.0 {
        head.overlays_width + head.gap
    } else {
        0.0
    };
    let (tabs, tools, kept) = fold_stage(head, head.lead + toggles);
    if toggles == 0.0 || tabs != TabsFit::Ham {
        return Fold {
            tabs,
            tools,
            overlays: OverlaysFit::Bar,
            kept,
        };
    }
    // The grab width of the active tab and ⋯ do not fit beside the toggles, so the toggles fold into the menu before
    // the tab drops.
    let (tabs, kept) = match fold_stage(head, head.lead).0 {
        TabsFit::Ham => (TabsFit::Ham, 0),
        _ => (TabsFit::One, head.tab_widths.len().min(1)),
    };
    Fold {
        tabs,
        tools: ToolsFit::All,
        overlays: OverlaysFit::Menu,
        kept,
    }
}

/// The stage of the tabs and of the tools of a head whose elements before the tabs take lead.
fn fold_stage(head: &HeadWidths, lead: f64) -> (TabsFit, ToolsFit, usize) {
    let widest = head.tab_widths.iter().copied().fold(0.0, f64::max);
    let all_tabs: f64 = head.tab_widths.iter().sum::<f64>()
        + head.tab_gap * head.tab_widths.len().saturating_sub(1) as f64;
    // The room of the tabs beside each set of controls: the head less its padding, the lead, the controls after the
    // tabs and the two gaps that separate the tabs from both.
    let frame = head.width - head.padding_left - head.padding_right - lead - 2.0 * head.gap;
    let beside_tools = frame - head.tools_width;
    let beside_menu = frame - head.kept_width - head.more_width;
    let beside_more = frame - head.more_width;
    let count = head.tab_widths.len();
    if all_tabs <= beside_tools {
        return (TabsFit::Strip, ToolsFit::Bar, count);
    }
    // The widest tabs stand for the kept ones, so the number is the same whichever tabs the head keeps: each kept tab
    // takes a tab gap after it, the last one before the chip.
    let mut wide = head.tab_widths.clone();
    wide.sort_by(|a, b| b.total_cmp(a));
    let mut sum: f64 = wide.iter().take(count.saturating_sub(1)).sum();
    for kept in (1..count).rev() {
        if sum + kept as f64 * head.tab_gap + head.tab_more_width <= beside_tools {
            return (TabsFit::Some, ToolsFit::Bar, kept);
        }
        sum -= wide[kept - 1];
    }
    let one = count.min(1);
    let tools = if widest <= beside_tools {
        ToolsFit::Bar
    } else if widest <= beside_menu || head.min_tab <= beside_menu {
        ToolsFit::Menu
    } else {
        ToolsFit::All
    };
    if tools == ToolsFit::All && beside_more < widest && beside_more < head.grab {
        return (TabsFit::Ham, ToolsFit::All, 0);
    }
    (TabsFit::One, tools, one)
}

/// A tab of a head for [`tab_row`]: its id and its activity, None without one
/// ([drawing](../../../../docs/spec/activity.md#drawing)).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeadTab {
    pub id: String,
    pub activity: Option<String>,
}

/// The chip `+N` of a head in the stage `some`: the number of the folded tabs, and whether a folded tab needs the person
/// (activity `attention`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TabMore {
    pub count: usize,
    pub alert: bool,
}

/// The row of a head: the ids of the tabs that it draws in their order, and the chip of the others in the stage
/// `some`, None in every other stage.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TabRow {
    pub shown: Vec<String>,
    pub more: Option<TabMore>,
}

/// The tabs that a head of the stage fit with kept shown tabs draws, as `tabRow` of `packages/workbench/head-fit.js`:
/// the first kept tabs, or the first kept - 1 and the active tab when it is not among them, in their order, and no tab
/// in the stage `ham`.
pub fn tab_row(tabs: &[HeadTab], active: &str, fit: TabsFit, kept: usize) -> TabRow {
    // default: a head without its active tab among its tabs keeps the first ones.
    let at = tabs.iter().position(|tab| tab.id == active);
    let shows = |index: usize| match at {
        _ if kept == 0 => false,
        Some(at) if at >= kept => index < kept - 1 || index == at,
        _ => index < kept,
    };
    let shown: Vec<String> = tabs
        .iter()
        .enumerate()
        .filter(|(index, _)| shows(*index))
        .map(|(_, tab)| tab.id.clone())
        .collect();
    let more = (fit == TabsFit::Some).then(|| {
        let folded: Vec<&HeadTab> = tabs
            .iter()
            .enumerate()
            .filter(|(index, _)| !shows(*index))
            .map(|(_, tab)| tab)
            .collect();
        TabMore {
            count: folded.len(),
            alert: folded
                .iter()
                .any(|tab| tab.activity.as_deref() == Some("attention")),
        }
    });
    TabRow { shown, more }
}

/// The drawn box of a tab in its strip: its left edge and its width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StripBox {
    pub left: f64,
    pub width: f64,
}

/// A tab of a tab strip for [`strip_index`]: its id and its drawn box, None for a tab that the chip `+N` folds.
#[derive(Clone, Debug, PartialEq)]
pub struct StripTab {
    pub id: String,
    pub drawn: Option<StripBox>,
}

/// The index in the tab list at which a tab dropped at the point `x` of a tab strip joins it, as `stripIndex` of
/// `packages/workbench/head-fit.js` reads it ([target search](../../../../docs/spec/groups.md#target-search)): the place
/// of the first drawn tab, the moving tab left out, whose middle lies at or after `x`, or the end of the list when no
/// drawn tab does, so a point after the drawn tabs places the tab after the folded tabs as well.
pub fn strip_index(tabs: &[StripTab], tab: &str, x: f64) -> usize {
    let others: Vec<&StripTab> = tabs.iter().filter(|other| other.id != tab).collect();
    others
        .iter()
        .position(|other| {
            other
                .drawn
                .is_some_and(|drawn| drawn.left + drawn.width / 2.0 >= x)
        })
        // default: a point after every drawn tab is the end of the list, after the folded tabs as well.
        .unwrap_or(others.len())
}
