//! The work area of a window ([groups](../../../docs/spec/groups.md), [card tabs](../../../docs/spec/example-model.md#card-tabs)):
//! the row of the spaces of the shown project and the stage of its active space, whose plane holds the cards at the rectangles that
//! the layout model gives them. Each card shows its head with its tabs and its tools ([card tools](../../../docs/spec/example-model.md#card-tools)),
//! its body and its status line.

use gpui_kit::{Bounds, IntoElement, Pixels, Point, Size, px};
use serde_json::{Value, json};

use crate::{
    binder::Binder,
    components_cards::{
        CardHead, CardTab, Frame, HeadPresses, HeadTool, OverlayToggle, card_body, card_frame,
        card_place, card_status_row, stage, status_note,
    },
    components_chrome::BarAdd,
    components_plane::{plane_element, rule},
    components_spaces::{SpaceRow, space_row_height},
    components_tabs::{BarTab, TabClose, TabKind},
    components_work::{ProjectTabs, WorkParts, work_area, work_column},
    declarations::declarations,
    layout::{
        card_data,
        groups::{GroupOptions, GroupTree},
        outline::Rect,
        state::{Axis, read_state},
        tree::is_place,
    },
    program_state::ProgramState,
    shell::{Draw, Model, Project},
    tab_overlays::TabOverlayState,
};

/// card_count returns the number of the content cards of the active space of project, without the places of the window sidebars,
/// which are no cards ([status bar](../../../docs/spec/external-sidebars.md#status-bar)).
pub fn card_count(project: &Project) -> usize {
    project
        .active_space()
        .and_then(|space| read_state(&space["layout"]["state"]).ok())
        .map_or(0, |root| {
            root.cards()
                .into_iter()
                .filter(|card| !is_place(&card.id))
                .count()
        })
}

/// work draws the work area of width by height for project: its space row and the stage of its active space.
pub fn work(draw: &Draw, project: &Project, width: Pixels, height: Pixels) -> impl IntoElement {
    let row = space_row_height(&draw.frame);
    work_area(
        width,
        height,
        ProjectTabs::default(),
        WorkParts {
            work: work_column(
                spaces(draw, project, width),
                plane(draw, project, width, (height - row).max(px(0.))),
            )
            .into_any_element(),
            left: None,
            right: None,
            bottom: None,
        },
    )
}

/// spaces draws the space row of project, width wide: a tab for each space, with its close control while the project has more than
/// one space, and the button that adds a space.
fn spaces(draw: &Draw, project: &Project, width: Pixels) -> impl IntoElement {
    let list = project.record["spaces"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let active = project
        .active_space()
        .and_then(|space| space["id"].as_str());
    let closable = list.len() > 1;
    let mut row = SpaceRow::new(width, draw.frame);
    for space in &list {
        let id = space["id"].as_str().unwrap_or_default().to_string();
        let title = space["title"].as_str().unwrap_or_default().to_string();
        let mut tab = BarTab::new(
            draw.binder,
            "core.space-tab",
            id.clone(),
            title,
            TabKind::Space,
            draw.frame,
        )
        .on(active == Some(id.as_str()))
        .on_press(draw.press("core.space.activate", json!({"id": id})));
        if closable {
            tab = tab.close(TabClose {
                name: "core.space-tab.close".into(),
                label: "닫기".into(),
                press: draw.press("core.space.close", json!({"id": id})),
            });
        }
        row = row.part(tab);
    }
    row.part(
        BarAdd::new(
            draw.binder,
            "core.space-tab.add",
            TabKind::Space,
            draw.frame,
        )
        .on_press(draw.press("core.space.add", json!({}))),
    )
}

/// plane draws the stage of the active space of project, width by height: the plane at the inset of the stage, the gap of the theme
/// or the border width at the seam, each card that the plane shows at its rectangle, and at the seam the rules where the cards break
/// on a line; a fullscreen card stands alone across the plane, without rules
/// ([card fullscreen](../../../docs/spec/example-model.md#card-fullscreen)).
fn plane(draw: &Draw, project: &Project, width: Pixels, height: Pixels) -> impl IntoElement {
    let p = draw.palette();
    let gap = theme_gap(&draw.applied.theme);
    let seam = gap == 0.;
    let inset = if seam { f32::from(p.bw) } else { gap };
    let plane = Size {
        width: (width - px(2. * inset)).max(px(0.)),
        height: (height - px(2. * inset)).max(px(0.)),
    };
    let mut parts =
        vec![plane_element(draw.binder, px(inset), plane.width, plane.height).into_any_element()];
    match space_tree(project, &draw.applied.theme, plane) {
        None => {}
        Some(Err(error)) => {
            parts.push(
                status_note(&draw.look, format!("{}: {error}", project.title), p.no)
                    .into_any_element(),
            );
        }
        Some(Ok(tree)) => {
            let grid = tree.grid();
            let fullscreen = draw.model.fullscreen.as_deref();
            let at = |x: f64, y: f64, w: f64, h: f64| Bounds {
                origin: Point {
                    x: px(x as f32 + inset),
                    y: px(y as f32 + inset),
                },
                size: Size {
                    width: px(w as f32),
                    height: px(h as f32),
                },
            };
            if seam && fullscreen.is_none() {
                for line in grid.rules() {
                    if line["virtual"] == true {
                        continue;
                    }
                    let number = |key: &str| line[key].as_f64().unwrap_or_default();
                    let rect = at(number("x"), number("y"), number("w"), number("h"));
                    parts.push(rule(&draw.look, rect, false).into_any_element());
                }
            }
            for (id, rect) in shown_cards(&tree, fullscreen) {
                let data = grid
                    .card(&id)
                    .and_then(|cell| cell.data.clone())
                    .unwrap_or(Value::Null);
                let rect = at(rect.x, rect.y, rect.w, rect.h);
                let whole = fullscreen == Some(id.as_str());
                let tools = head_tools(draw, &tree, &id, whole);
                parts.push(card(draw, &id, &data, rect, (seam, whole), tools).into_any_element());
            }
        }
    }
    stage(width, height, parts)
}

/// shown_cards returns the content cards that the plane of tree draws, in the order of the grid, each at its rectangle in the plane:
/// every content card at its rectangle of the grid, or the fullscreen card fullscreen alone at the whole plane
/// ([card fullscreen](../../../docs/spec/example-model.md#card-fullscreen)).
pub fn shown_cards(tree: &GroupTree, fullscreen: Option<&str>) -> Vec<(String, Rect)> {
    let grid = tree.grid();
    if let Some(id) = fullscreen.filter(|id| grid.card(id).is_some()) {
        let area = Rect {
            x: 0.,
            y: 0.,
            w: grid.width(),
            h: grid.height(),
        };
        return vec![(id.to_string(), area)];
    }
    grid.rects()
        .into_iter()
        .filter(|(id, _)| !is_place(id))
        .collect()
}

/// space_tree returns the group tree of the active space of project on a plane of the size plane, with the gap of the theme theme,
/// or None for a project without a space.
pub fn space_tree(
    project: &Project,
    theme: &str,
    plane: Size<Pixels>,
) -> Option<Result<GroupTree, String>> {
    let gap = theme_gap(theme);
    project.active_space().map(|space| {
        GroupTree::read(
            &space["layout"],
            &json!({"gap": gap, "width": f32::from(plane.width), "height": f32::from(plane.height)}),
            GroupOptions {
                head: f64::from(f32::from(declarations().length("head-h"))),
                seam: gap == 0.,
            },
        )
    })
}

/// grid returns the value of the status `core.grid` of the window that shows model and whose elements record into binder, with
/// the plane of the size plane that the window drew last ([status and queries](../../../docs/spec/groups.md#status-and-queries)):
/// null while the window shows no project, has drawn no plane or its project has no space. It reports the plane in the window,
/// `{0, 0, 0, 0}` while the last frame drew no plane, its lines, the content cards in workbench order at their drawn rectangles,
/// and the group cards. A card reports its tabs with their program states and their overlays and with no report of a surface,
/// which the window does not show, its active tab, the text of its status line, its level and the `acts` that its head reported in
/// the last frame, which gives it its pane, or null for both when the last frame drew no head of it. While a card is fullscreen,
/// `fullscreen` names it, it reports the whole plane as its rectangle, and every other card reports an empty rectangle
/// ([card fullscreen](../../../docs/spec/example-model.md#card-fullscreen)). No card of the window is focused, and no card shows a
/// notice or a card sidebar.
pub fn grid(model: &Model, binder: &Binder, plane: Option<Size<Pixels>>) -> Result<Value, String> {
    let (Some(project), Some(applied), Some(size)) = (model.opened(), model.look()?, plane) else {
        return Ok(Value::Null);
    };
    let tree = match space_tree(project, &applied.theme, size) {
        None => return Ok(Value::Null),
        Some(tree) => tree.map_err(|error| format!("{}: {error}", project.title))?,
    };
    let grid = tree.grid();
    let number = |pixels: Pixels| f64::from(f32::from(pixels));
    let plane = drawn_plane(binder).map_or(json!({"x": 0., "y": 0., "w": 0., "h": 0.}), |bounds| {
        json!({
            "x": number(bounds.origin.x),
            "y": number(bounds.origin.y),
            "w": number(bounds.size.width),
            "h": number(bounds.size.height),
        })
    });
    let lines = |axis| {
        (0..grid.lines(axis).len())
            .map(|line| grid.boundary_pos(axis, line as f64))
            .collect::<Vec<_>>()
    };
    let level = |id: &str| {
        let parent = tree.parent(id);
        let leader = tree.leader(parent.as_deref()).as_deref() == Some(id);
        (parent, leader)
    };
    let fullscreen = model
        .fullscreen
        .as_deref()
        .filter(|id| grid.card(id).is_some());
    let (mut cards, mut groups, mut pane) = (Vec::new(), Vec::new(), 0);
    for id in tree.cards() {
        if is_place(&id) {
            continue;
        }
        let rect = match fullscreen {
            None => tree
                .rect(&id)
                .ok_or_else(|| format!("card {id} has no rectangle"))?,
            Some(shown) => shown_cards(&tree, Some(shown))
                .into_iter()
                .find(|(card, _)| *card == id)
                .map_or(
                    Rect {
                        x: 0.,
                        y: 0.,
                        w: 0.,
                        h: 0.,
                    },
                    |(_, rect)| rect,
                ),
        };
        let (parent, leader) = level(&id);
        if tree.is_group(&id) {
            groups.push(json!({
                "id": id, "x": rect.x, "y": rect.y, "w": rect.w, "h": rect.h, "parent": parent, "leader": leader,
                "group": {
                    "name": tree.name(&id).unwrap_or_default(),
                    "level": tree.level(&id).map(|level| level + 1),
                    "leader": tree.leader(Some(&id)).unwrap_or_default(),
                },
            }));
            continue;
        }
        let cell = grid
            .card(&id)
            .ok_or_else(|| format!("card {id} is no card of the grid"))?;
        let data = cell.data.clone().unwrap_or(Value::Null);
        let tabs = card_data::tabs_of(&data)
            .iter()
            .filter_map(|tab| {
                let tab_id = tab["id"].as_str()?;
                let mut entry = card_data::tab_description(&data, tab_id, None)?;
                let program = model
                    .program(tab_id)
                    .map_or(Value::Null, ProgramState::value);
                let overlays = model
                    .tab_overlay_states(tab)
                    .iter()
                    .map(TabOverlayState::value)
                    .collect::<Vec<_>>();
                for (key, value) in [
                    ("label", Value::Null),
                    ("footer", Value::Null),
                    ("modified", json!(false)),
                    ("error", Value::Null),
                    ("program", program),
                    ("overlays", Value::Array(overlays)),
                ] {
                    entry[key] = value;
                }
                Some(entry)
            })
            .collect::<Vec<_>>();
        let active = card_data::active_tab(&data).map(|tab| tab["id"].clone());
        let acts = binder.reported("core.card.header", &id);
        let shown = acts.as_ref().map(|_| {
            pane += 1;
            pane - 1
        });
        cards.push(json!({
            "fullscreen": fullscreen == Some(id.as_str()), "id": id, "x": rect.x, "y": rect.y, "w": rect.w, "h": rect.h,
            "c0": cell.c0, "c1": cell.c1, "r0": cell.r0, "r1": cell.r1, "fixed": cell.fixed, "width": cell.width,
            "focused": false, "pane": shown, "tabs": tabs, "status": status_text(&data), "notice": null,
            "active": active, "acts": acts, "sidebars": {}, "parent": parent, "leader": leader,
        }));
    }
    Ok(json!({
        "fullscreen": fullscreen,
        "width": grid.width(),
        "height": grid.height(),
        "gap": grid.gap(),
        "minimum": {"width": grid.min_width(), "height": grid.min_height()},
        "plane": plane,
        "lines": {"x": lines(Axis::X), "y": lines(Axis::Y)},
        "cards": cards,
        "groups": groups,
    }))
}

/// drawn_plane returns the bounds of the plane in the window in the last frame, or None when the last frame drew no plane.
pub fn drawn_plane(binder: &Binder) -> Option<Bounds<Pixels>> {
    binder
        .tree()
        .into_iter()
        .find(|element| element.name == "core.plane")
        .and_then(|element| element.bounds)
}

/// status_text returns the text that the status line of a card with data shows: the plugin of its active tab, empty without one.
fn status_text(data: &Value) -> String {
    card_data::active_tab(data)
        .and_then(|tab| tab["plugin"].as_str().map(str::to_string))
        .unwrap_or_default()
}

/// ToolState is the state of a tool of the head of a content card: its element name, the command that it runs with its parameters,
/// its member of `acts`, its key in the ⋯ menu, its declared icon, its title, whether it is enabled and its pressed state for a
/// switch ([card tools](../../../docs/spec/example-model.md#card-tools)).
#[derive(Clone, Debug, PartialEq)]
pub struct ToolState {
    pub name: &'static str,
    pub command: &'static str,
    pub params: Value,
    pub status: &'static str,
    pub key: &'static str,
    pub icon: &'static str,
    pub title: String,
    pub enabled: bool,
    pub pressed: Option<bool>,
}

/// tool_states returns the tools of the head of the content card id of tree in their order ([card tools](../../../docs/spec/example-model.md#card-tools)):
/// add, the two splits and the two group splits, each enabled while its change of the layout would succeed, the leader tool in a
/// level of two or more cards that can lead, pressed on the leader ([headers](../../../docs/spec/groups.md#headers)), the fullscreen
/// toggle and the close, which states its refusal while no neighbour can fill its place. While the card is fullscreen the toggle
/// is pressed and restores the arrangement, and the tools that change the layout are disabled with the reason of a fullscreen
/// layout ([card fullscreen](../../../docs/spec/example-model.md#card-fullscreen)). The names and the refusals are those of
/// `cardTools`.
pub fn tool_states(tree: &GroupTree, id: &str, fullscreen: bool) -> Vec<ToolState> {
    let d = declarations();
    let succeeds = |change: &dyn Fn(&mut GroupTree) -> bool| change(&mut tree.clone());
    let card = json!({ "card": id });
    let tool =
        |name, command, (status, key): (&'static str, &'static str), icon, params| ToolState {
            name,
            command,
            params,
            status,
            key,
            icon,
            title: d.card_tool(status).to_string(),
            enabled: true,
            pressed: None,
        };
    // A tool that changes the layout is enabled while its change would succeed and the card is not fullscreen.
    let changes = |mut tool: ToolState, can: bool| {
        tool.enabled = can && !fullscreen;
        if fullscreen {
            tool.title = d.card_tool("layout-held").to_string();
        }
        tool
    };
    let menu = |name, (status, key), icon, can| {
        changes(
            tool(
                name,
                "core.card.menu",
                (status, key),
                icon,
                json!({"card": id, "menu": status}),
            ),
            can,
        )
    };
    let mut tools = vec![
        menu("core.card.add", ("add", "add"), "card-add", true),
        menu(
            "core.card.split-x",
            ("split-x", "x"),
            "card-split-x",
            succeeds(&|tree| tree.split(id, "right").is_ok()),
        ),
        menu(
            "core.card.split-y",
            ("split-y", "y"),
            "card-split-y",
            succeeds(&|tree| tree.split(id, "bottom").is_ok()),
        ),
        menu(
            "core.card.group-x",
            ("group-x", "gx"),
            "card-split-x",
            succeeds(&|tree| tree.create(id, "right").is_ok()),
        ),
        menu(
            "core.card.group-y",
            ("group-y", "gy"),
            "card-split-y",
            succeeds(&|tree| tree.create(id, "bottom").is_ok()),
        ),
    ];
    let level = tree.parent(id);
    let leads = tree
        .members(level.as_deref())
        .iter()
        .filter(|member| !is_place(member))
        .count();
    if leads >= 2 {
        let leader = ToolState {
            pressed: Some(tree.leader(level.as_deref()).as_deref() == Some(id)),
            ..tool(
                "core.card.leader",
                "core.group.leader",
                ("leader", "leader"),
                "card-leader",
                card.clone(),
            )
        };
        tools.push(changes(leader, true));
    }
    let mut whole = ToolState {
        pressed: Some(fullscreen),
        ..tool(
            "core.card.fullscreen",
            "core.card.fullscreen",
            ("fullscreen", "fullscreen"),
            "card-expand",
            card.clone(),
        )
    };
    if fullscreen {
        whole.title = d.card_tool("restore").to_string();
        whole.icon = "card-restore";
    }
    tools.push(whole);
    let closes = succeeds(&|tree| tree.close(id).is_ok());
    let mut close = tool(
        "core.card.close",
        "core.card.close",
        ("close", "close"),
        "card-close",
        card,
    );
    if !closes {
        close.title = d.card_tool("close-refused").to_string();
    }
    tools.push(changes(close, closes));
    tools
}

/// head_tools returns the tools of the head of the content card id of tree, fullscreen or not, with the presses that run their
/// commands.
fn head_tools(draw: &Draw, tree: &GroupTree, id: &str, fullscreen: bool) -> Vec<HeadTool> {
    tool_states(tree, id, fullscreen)
        .into_iter()
        .map(|tool| HeadTool {
            name: tool.name,
            command: tool.command,
            status: tool.status,
            icon: tool.icon,
            title: tool.title.into(),
            enabled: tool.enabled,
            pressed: tool.pressed,
            press: draw.press(tool.command, tool.params),
        })
        .collect()
}

/// card draws the content card id with its data at rect in the stage: the frame with the edge line and the radius of the theme, no
/// line and no radius at the seam, the head with the tabs of the card and its tools, with the space apps button in place of ≡ while
/// the card is fullscreen, the body and the status line of its active tab.
fn card(
    draw: &Draw,
    id: &str,
    data: &Value,
    rect: Bounds<Pixels>,
    (seam, fullscreen): (bool, bool),
    tools: Vec<HeadTool>,
) -> impl IntoElement {
    let d = declarations();
    let p = draw.palette();
    let border = if seam { px(0.) } else { p.bw };
    let frame = Frame {
        border,
        radius: if seam { px(0.) } else { p.r },
        color: p.edge,
    };
    let inner = (rect.size.width - border * 2.).max(px(0.));
    let active = card_data::active_tab(data);
    let active_id = active
        .as_ref()
        .and_then(|tab| tab["id"].as_str())
        .unwrap_or_default();
    let tabs = card_data::tabs_of(data).into_iter().map(|tab| {
        let key = tab["id"].as_str().unwrap_or_default().to_string();
        CardTab::new(
            draw.binder,
            key.clone(),
            card_data::tab_name(&tab, None, false),
            draw.look,
        )
        .on(key == active_id)
        .on_press(draw.press("core.tab.select", json!({"tab": key})))
        .on_close(draw.press("core.tab.close", json!({"tab": key})))
    });
    // The head draws the toggles of the overlays of the shown tab of a loaded plugin
    // ([tab overlays](../../../docs/spec/plugins.md#tab-overlays)).
    let overlays = active
        .as_ref()
        .filter(|tab| {
            draw.model
                .plugins
                .iter()
                .any(|plugin| tab["plugin"] == plugin.id.as_str())
        })
        .map(|tab| {
            draw.model
                .tab_overlay_states(tab)
                .into_iter()
                .map(|overlay| {
                    let params = json!({"tab": active_id, "overlay": overlay.overlay, "shown": !overlay.shown});
                    OverlayToggle::new(
                        draw.binder,
                        format!("{active_id}/{}", overlay.overlay),
                        overlay.label,
                        overlay.shown,
                        draw.look,
                        draw.press("core.tab.overlay", params),
                    )
                })
                .collect()
        })
        // default: a card without a shown tab of a loaded plugin draws no toggle.
        .unwrap_or_default();
    let status = status_text(data);
    card_place(
        draw.binder,
        id.to_string(),
        rect,
        draw.press("core.card.focus", json!({"card": id})),
        card_frame(
            &draw.look,
            frame,
            rect.size.width,
            rect.size.height,
            [
                CardHead::new(
                    draw.binder,
                    id.to_string(),
                    draw.look,
                    p.line,
                    (inner, d.length("head-h")),
                    HeadPresses {
                        tab_list: draw.press("core.card.tab-list", json!({ "card": id })),
                        space_apps: draw.press("core.space.apps", json!({ "card": id })),
                        tools: draw.press("core.card.tools", json!({ "card": id })),
                    },
                )
                .tabs(tabs)
                .overlays(overlays)
                .tools(tools)
                .fullscreen(fullscreen)
                .into_any_element(),
                card_body().into_any_element(),
                card_status_row(
                    draw.binder,
                    &draw.look,
                    p.line,
                    d.length("foot-h"),
                    status_note(&draw.look, status, p.muted),
                )
                .into_any_element(),
            ],
        ),
    )
}

/// theme_gap returns the gap between the cards that the theme theme declares in its shape, in points.
fn theme_gap(theme: &str) -> f32 {
    declarations()
        .theme_shape(theme, "gap")
        .unwrap_or_else(|error| panic!("{error}"))
}
