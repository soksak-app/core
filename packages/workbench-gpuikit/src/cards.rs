//! The work area of a window ([groups](../../../docs/spec/groups.md), [card tabs](../../../docs/spec/example-model.md#card-tabs)):
//! the row of the spaces of the shown project and the stage of its active space, whose plane holds the cards at the rectangles that
//! the layout model gives them. Each card shows its head with its tabs and its tools ([card tools](../../../docs/spec/example-model.md#card-tools)),
//! its body and its status line.

use gpui_kit::{Bounds, IntoElement, Pixels, Point, Size, px};
use serde_json::{Value, json};

use crate::{
    components_cards::{
        CardHead, CardTab, Frame, HeadPresses, HeadTool, card_body, card_frame, card_place,
        card_status_row, stage, status_note,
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
        state::read_state,
        tree::is_place,
    },
    shell::{Draw, Project},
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
/// or the border width at the seam, each card at its rectangle, and at the seam the rules where the cards break on a line.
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
    let tree = project.active_space().map(|space| {
        GroupTree::read(
            &space["layout"],
            &json!({"gap": gap, "width": f32::from(plane.width), "height": f32::from(plane.height)}),
            GroupOptions {
                head: f64::from(f32::from(declarations().length("head-h"))),
                seam,
            },
        )
    });
    match tree {
        None => {}
        Some(Err(error)) => {
            parts.push(
                status_note(&draw.look, format!("{}: {error}", project.title), p.no)
                    .into_any_element(),
            );
        }
        Some(Ok(tree)) => {
            let grid = tree.grid();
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
            if seam {
                for line in grid.rules() {
                    if line["virtual"] == true {
                        continue;
                    }
                    let number = |key: &str| line[key].as_f64().unwrap_or_default();
                    let rect = at(number("x"), number("y"), number("w"), number("h"));
                    parts.push(rule(&draw.look, rect, false).into_any_element());
                }
            }
            for (id, rect) in grid.rects() {
                if is_place(&id) {
                    continue;
                }
                let data = grid
                    .card(&id)
                    .and_then(|cell| cell.data.clone())
                    .unwrap_or(Value::Null);
                let rect = at(rect.x, rect.y, rect.w, rect.h);
                let tools = head_tools(draw, &tree, &id);
                parts.push(card(draw, &id, &data, rect, seam, tools).into_any_element());
            }
        }
    }
    stage(width, height, parts)
}

/// head_tools returns the tools of the head of the content card id of tree in their order ([card tools](../../../docs/spec/example-model.md#card-tools)):
/// add, the two splits and the two group splits, each enabled while its change of the layout would succeed, the leader tool in a
/// level of two or more cards that can lead, pressed on the leader ([headers](../../../docs/spec/groups.md#headers)), the fullscreen
/// toggle and the close, which states its refusal while no neighbour can fill its place. The names and the refusal are those of
/// `cardTools`.
fn head_tools(draw: &Draw, tree: &GroupTree, id: &str) -> Vec<HeadTool> {
    let d = declarations();
    let succeeds = |change: &dyn Fn(&mut GroupTree) -> bool| change(&mut tree.clone());
    let tool = |name, command, status: &'static str, icon, enabled, params| HeadTool {
        name,
        command,
        status,
        icon,
        title: d.card_tool(status).to_string().into(),
        enabled,
        pressed: None,
        press: draw.press(command, params),
    };
    let menu = |name, status: &'static str, icon, enabled| {
        tool(
            name,
            "core.card.menu",
            status,
            icon,
            enabled,
            json!({"card": id, "menu": status}),
        )
    };
    let card = json!({ "card": id });
    let mut tools = vec![
        menu("core.card.add", "add", "card-add", true),
        menu(
            "core.card.split-x",
            "split-x",
            "card-split-x",
            succeeds(&|tree| tree.split(id, "right").is_ok()),
        ),
        menu(
            "core.card.split-y",
            "split-y",
            "card-split-y",
            succeeds(&|tree| tree.split(id, "bottom").is_ok()),
        ),
        menu(
            "core.card.group-x",
            "group-x",
            "card-split-x",
            succeeds(&|tree| tree.create(id, "right").is_ok()),
        ),
        menu(
            "core.card.group-y",
            "group-y",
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
        tools.push(HeadTool {
            pressed: Some(tree.leader(level.as_deref()).as_deref() == Some(id)),
            ..tool(
                "core.card.leader",
                "core.group.leader",
                "leader",
                "card-leader",
                true,
                card.clone(),
            )
        });
    }
    tools.push(HeadTool {
        pressed: Some(false),
        ..tool(
            "core.card.fullscreen",
            "core.card.fullscreen",
            "fullscreen",
            "card-expand",
            true,
            card.clone(),
        )
    });
    let closes = succeeds(&|tree| tree.close(id).is_ok());
    let mut close = tool(
        "core.card.close",
        "core.card.close",
        "close",
        "card-close",
        closes,
        card,
    );
    if !closes {
        close.title = d.card_tool("close-refused").to_string().into();
    }
    tools.push(close);
    tools
}

/// card draws the content card id with its data at rect in the stage: the frame with the edge line and the radius of the theme, no
/// line and no radius at the seam, the head with the tabs of the card and its tools, the body and the status line of its active tab.
fn card(
    draw: &Draw,
    id: &str,
    data: &Value,
    rect: Bounds<Pixels>,
    seam: bool,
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
        .on_press(draw.press("core.tab.select", json!({"id": key})))
        .on_close(draw.press("core.tab.close", json!({"id": key})))
    });
    let status = active
        .as_ref()
        .and_then(|tab| tab["plugin"].as_str())
        .unwrap_or_default()
        .to_string();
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
                .tools(tools)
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
