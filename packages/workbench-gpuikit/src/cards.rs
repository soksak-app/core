//! The work area of a window ([groups](../../../docs/spec/groups.md), [card tabs](../../../docs/spec/example-model.md#card-tabs)):
//! the row of the spaces of the shown project and the stage of its active space, whose plane holds the cards at the rectangles that
//! the layout model gives them. Each card shows its head with its tabs and its tools ([card tools](../../../docs/spec/example-model.md#card-tools)),
//! its body and its status line.

use std::rc::Rc;

use gpui_kit::{Bounds, IntoElement, Pixels, Point, SharedString, Size, px};
use serde_json::{Value, json};

use crate::{
    binder::{Binder, Press},
    card_badge,
    card_sidebars::DrawnSides,
    components_bars::StatusSpacer,
    components_binder::Bound,
    components_binder::Reported,
    components_cards::{
        CardBody, CardButton, CardHead, CardLineHold, CardStatus, CardStatusText, CardTab, Frame,
        GroupChoices, GroupColors, GroupHeader, GroupPresses, HeadPresses, HeadTool, OverlayToggle,
        PlaneDivider, PlaneDropPreview, PlaneFocusMark, PlaneGutter, PlaneRule, plane_rail_from_path, PlaneRailBox,
        PlaneStage, SideColumn, SpaceRow, SpaceTab, SpaceTabClose, TAB_LIST, card_frame,
        card_place, card_status, dragged, group_card, group_focus_color, head_dot_look, sided,
        space_row_height,
    },
    components_chrome::ChromeBarAdd,
    components_home::{ProjectColumn, ProjectColumnTab, ProjectColumnTabClose, ProjectRow},
    components_notice::{
        NoticeCardAction, NoticeCardClose, NoticeCardLine, NoticeCardMark, NoticeCardText,
        NoticeCardTitle,
    },
    components_sidebar::{
        SetCalls, SidebarFold, SidebarFoldHold, SidebarHead, SidebarHeadLayout, SidebarHeadOrder,
        SidebarHeadTitle, SidebarLook, SidebarNoSet, SidebarWindow, WindowSidebarPlace, sidebar_set,
    },
    components_work::{ProjectTabs, WorkParts, empty_state, placeholder, work_area, work_column},
    declarations::declarations,
    layout::{
        card_data,
        groups::{DrawnDivider, GroupOptions, GroupTree, clear_of_heads},
        outline::{OutlineOptions, Rect, outline},
        state::{Axis, read_state},
        tree::is_place,
    },
    notices::{Line, Notice, counted_title},
    program_state::ProgramState,
    settings_controls::{Command, Gesture, Gestures},
    shell::{Draw, Model, Project, Screen},
    sidebar_sections::DrawnSidebar,
    tab_overlays::TabOverlayState,
};

/// card_count returns the number of the content cards of the active space of project, without the places of the window sidebars,
/// which are no cards ([status bar](../../../docs/spec/external-sidebars.md#status-bar)).
pub fn card_count(project: &Project) -> usize {
    project
        .active_space()
        // silent: a space whose state does not read draws no plane; the read of the space reports the error.
        .and_then(|space| read_state(&space["layout"]["state"]).ok())
        .map_or(0, |root| {
            root.cards()
                .into_iter()
                .filter(|card| !is_place(&card.id))
                .count()
        })
}

/// work draws the work area of width by height for project: its space row and the stage of its active space, beside the column of
/// the project tabs while projectTabs is `left` or `right` and above their row while it is `bottom`
/// ([values](../../../docs/spec/settings.md#values)).
pub fn work(draw: &Draw, project: &Project, width: Pixels, height: Pixels) -> impl IntoElement {
    let row = space_row_height(&draw.frame);
    let place = crate::chrome::project_tabs_place(draw);
    let look = draw.frame;
    let column = look.length("project-column-w");
    let tabs = match place.as_str() {
        "left" => ProjectTabs {
            left: column,
            ..ProjectTabs::default()
        },
        "right" => ProjectTabs {
            right: column,
            ..ProjectTabs::default()
        },
        // The row is a project chip with the padding above and below it and the line of its top edge.
        "bottom" => ProjectTabs {
            bottom: look.length("project-chip-h")
                + look.length("project-column-pad") * 2.
                + look.palette.bw,
            ..ProjectTabs::default()
        },
        _ => ProjectTabs::default(),
    };
    let side = |at: &str| (place == at).then(|| project_column(draw, at).into_any_element());
    let plane_width = (width - tabs.left - tabs.right).max(px(0.));
    let plane_height = (height - tabs.bottom - row).max(px(0.));
    work_area(
        width,
        height,
        tabs,
        WorkParts {
            work: work_column(
                spaces(draw, project),
                plane(draw, project, plane_width, plane_height),
            )
            .into_any_element(),
            left: side("left"),
            right: side("right"),
            bottom: (place == "bottom").then(|| project_row(draw).into_any_element()),
        },
    )
}

/// project_column draws the column of the project tabs at place, `left` or `right` of the work area: the component projectColumn
/// with a tab of the column for each project of the window, or its rename field while it is renamed, then the add button.
fn project_column(draw: &Draw, place: &str) -> impl IntoElement {
    let model = draw.model;
    let mut column = ProjectColumn::new(
        draw.binder,
        "core.projects.column",
        "프로젝트 탭",
        place.to_string(),
        draw.frame,
    );
    for id in &model.open {
        let Some(project) = model.project(id) else {
            continue;
        };
        if crate::chrome::renamed(draw, "project", &project.id) {
            column = column.part(crate::chrome::rename_field(draw, false));
            continue;
        }
        // The tab is projectColumnTab of the spec, and its close control projectColumnTabClose.
        column = column.part(
            ProjectColumnTab::new(
                draw.binder,
                "core.project-tab",
                project.id.clone(),
                project.title.clone(),
                draw.frame,
            )
            .on(model.shown.as_deref() == Some(project.id.as_str()))
            .tint(crate::components::project_tint(&project.record))
            .activity(
                "core.activity.project",
                model.project_activity(&project.id).map(str::to_string),
            )
            .command(Command::new(
                "core.project.activate",
                json!({"id": project.id}),
            ))
            .on_rename(draw.press(
                "core.rename.begin",
                json!({"kind": "project", "id": project.id}),
            ))
            .close(ProjectColumnTabClose::new(
                draw.binder,
                "core.project-tab.close",
                draw.press("core.project.close", json!({"id": project.id})),
                draw.frame,
            )),
        );
    }
    column.part(
        ChromeBarAdd::new(
            draw.binder,
            "core.project-tab.add",
            "+",
            "column",
            draw.frame,
        )
        .on_press(draw.press("core.projects.browse", json!({}))),
    )
}

/// project_row draws the row of the project tabs under the work area: the component projectRow with the bar tabs of the projects of
/// the window, then the add button.
fn project_row(draw: &Draw) -> impl IntoElement {
    ProjectRow::new("프로젝트 탭", draw.frame)
        .children(crate::chrome::bar_tabs(draw))
        .child(
            ChromeBarAdd::new(
                draw.binder,
                "core.project-tab.add",
                "+",
                "project",
                draw.frame,
            )
            .on_press(draw.press("core.projects.browse", json!({}))),
        )
}

/// spaces draws the space row of project, as wide as the work column: a tab for each space, with its close control while the project has more than
/// one space, and the button that adds a space.
fn spaces(draw: &Draw, project: &Project) -> impl IntoElement {
    let list = project.record["spaces"]
        .as_array()
        .cloned()
        // default: a project without spaces lists none.
        .unwrap_or_default();
    let active = project
        .active_space()
        .and_then(|space| space["id"].as_str());
    let closable = list.len() > 1;
    let mut row = SpaceRow::new(draw.frame);
    for space in &list {
        // default: a space without a text id shows the empty id.
        let id = space["id"].as_str().unwrap_or_default().to_string();
        // default: a space without a text title shows the empty title.
        let title = space["title"].as_str().unwrap_or_default().to_string();
        if crate::chrome::renamed(draw, "space", &id) {
            row = row.part(crate::chrome::rename_field(draw, false));
            continue;
        }
        // The tab is spaceTab of the spec, and its close control spaceTabClose.
        let mut tab = SpaceTab::new(draw.binder, "core.space-tab", id.clone(), title, draw.frame)
            .on(active == Some(id.as_str()))
            .activity(
                "core.activity.space",
                draw.model
                    .space_activity(&project.id, &id)
                    .map(str::to_string),
            )
            .command(Command::new("core.space.activate", json!({"id": id})))
            .on_rename(draw.press("core.rename.begin", json!({"kind": "space", "id": id})));
        if closable {
            tab = tab.close(SpaceTabClose::new(
                draw.binder,
                "core.space-tab.close",
                draw.press("core.space.close", json!({"id": id})),
                draw.frame,
            ));
        }
        row = row.part(tab);
    }
    row.part(
        ChromeBarAdd::new(draw.binder, "core.space-tab.add", "+", "space", draw.frame)
            .on_press(draw.press("core.space.add", json!({}))),
    )
}

/// plane draws the stage of the active space of project, width by height: the plane at the inset of the stage, the gap setting
/// or the border width at the seam, each card and group card that the plane shows at its drawn rectangle in workbench order, so a
/// group card stands below the cards inside it, and at the seam the rules where the cards break on a line, cut where they would
/// cross a group header ([drawing](../../../docs/spec/groups.md#drawing)), and each window sidebar at its rectangle; a fullscreen card
/// stands alone across the plane, and a fullscreen group card with the cards inside it, without rules and window sidebars
/// ([card fullscreen](../../../docs/spec/example-model.md#card-fullscreen)). While `focusInd` is `corner`, the focus mark of the
/// focused content card that shows a tab stands over every card ([focus](../../../docs/spec/groups.md#focus)). The stage draws its line
/// in rule with the radius and half the gap, none at the seam, where it starts on the bottom line of the space bar and is that much
/// higher ([values](../../../docs/spec/settings.md#values)).
fn plane(draw: &Draw, project: &Project, width: Pixels, height: Pixels) -> impl IntoElement {
    let p = draw.palette();
    let gap = draw.applied.gap;
    let seam = gap == 0.;
    let edge = PlaneStage::new(px(gap), head_dot_look(draw.look));
    // At the seam the stage lies on the bottom line of the space bar and, while the project column stands at the left of the work
    // screen, on its right line; the generated share of planeStage gives each side, and the stage is that much larger (F1987-62.02).
    let share = PlaneStage::share(seam, p.bw, crate::chrome::project_tabs_place(draw) == "left");
    let (width, height) = (width + share[1] + share[3], height + share[0] + share[2]);
    let inset = draw.applied.stage_inset(&p);
    let plane = Size {
        width: (width - px(2. * inset)).max(px(0.)),
        height: (height - px(2. * inset)).max(px(0.)),
    };
    let mut parts = vec![
        PlaneGutter::plane(
            draw.binder,
            "core.plane",
            px(inset),
            plane.width,
            plane.height,
        )
        .into_any_element(),
    ];
    match space_tree(project, gap, plane) {
        None => {}
        Some(Err(error)) => {
            parts.push(
                CardStatusText::new(
                    format!("{}: {error}", project.title),
                    p.no,
                    draw.look.unframed(),
                )
                .into_any_element(),
            );
        }
        Some(Ok(mut tree)) => {
            // The drag of a divider draws its line where the drag puts it, as the release of the drag moves it there
            // ([drawing](../../../docs/spec/groups.md#drawing)).
            if let Some((axis, line, position)) = draw.model.divider_preview() {
                tree.move_boundary(axis, line, position);
            }
            let sidebars = match draw.model.drawn_sidebars(Some(plane)) {
                Ok(sidebars) => sidebars,
                // silent: the status core.sidebars reads the same sidebars and fails with this error, so the sidebars draw no sections
                // and the error stays observable there.
                Err(_) => Vec::new(),
            };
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
            let fullscreen = fullscreen.filter(|id| tree.holds(id));
            let focused = project
                .active_space()
                .and_then(|space| space["layout"]["focusedId"].as_str());
            let corner = draw.model.applied("focusInd").0 == "corner";
            let mut marks = Vec::new();
            let pad = f64::from(draw.applied.stage_pad(&p));
            let rules = plane_rules(&tree, fullscreen, pad);
            let place = draw.model.applied("fullRule").0;
            // default: a value that is not a choice of the setting draws no virtual stretch.
            let place = place.as_str().unwrap_or("none");
            // Each stretch is planeRule of the spec, in its layer by the setting fullRule.
            let rule_layer = |over: bool| {
                rules
                    .iter()
                    .filter(|stretch| rule_drawn(stretch.r#virtual, place, over))
                    .map(|stretch| {
                        let rect = at(
                            stretch.rect.x,
                            stretch.rect.y,
                            stretch.rect.w,
                            stretch.rect.h,
                        );
                        PlaneRule::new(rect, stretch.r#virtual, head_dot_look(draw.look))
                            .into_any_element()
                    })
                    .collect::<Vec<_>>()
            };
            parts.extend(rule_layer(false));
            for (id, rect) in shown_cards(&tree, fullscreen) {
                let tools = head_tools(draw, &tree, &id, fullscreen);
                let drawn = (rect.w, rect.h);
                let rect = at(rect.x, rect.y, rect.w, rect.h);
                if tree.is_group(&id) {
                    parts.push(group(draw, &tree, &id, rect, seam, tools).into_any_element());
                    continue;
                }
                let data = grid
                    .card(&id)
                    .and_then(|cell| cell.data.clone())
                    // default: a card without data has the data null.
                    .unwrap_or(Value::Null);
                let whole = fullscreen == Some(id.as_str());
                let border = if seam { px(0.) } else { p.bw };
                let mark = (corner
                    && focused == Some(id.as_str())
                    && card_data::active_tab(&data).is_some())
                .then(|| focus_mark_rect(rect, border));
                marks.extend(mark);
                let mark = mark.map(|mark| Bounds {
                    origin: Point {
                        x: mark.origin.x - px(inset),
                        y: mark.origin.y - px(inset),
                    },
                    size: mark.size,
                });
                // The sides of a card draw in its drawn rectangle, that of a fullscreen card included.
                let sides = match draw.model.drawn_sides(&tree, &id, drawn) {
                    Ok(sides) => sides,
                    // silent: the status core.grid reads the same presentation of the sides and fails with this error, so the card
                    // draws without sides and the error stays observable there.
                    Err(_) => DrawnSides::default(),
                };
                parts.push(
                    card(
                        draw,
                        &id,
                        &data,
                        rect,
                        (seam, whole),
                        (tools, mark),
                        (sides, &sidebars),
                    )
                    .into_any_element(),
                );
            }
            // A fullscreen card hides the window sidebars with the other cards.
            for (id, rect) in shown_places(&tree, fullscreen) {
                let rect = at(rect.x, rect.y, rect.w, rect.h);
                parts.push(window_sidebar(draw, &id, rect, seam, &sidebars).into_any_element());
            }
            // The rail outline joins the focused card with the window sidebars that its plugin overrides, over the cards
            // ([override context and rail border](../../../docs/spec/external-sidebars.md#override-context-and-rail-border)).
            // The plane reports the outline that it draws, which the status core.rail reads (railStatus of mygo).
            let rail_drawn = rail_outline(&tree, focused, fullscreen, &sidebars, gap, &p, seam);
            let groups = rail_drawn
                .as_ref()
                .map_or_else(Vec::new, |(_, group)| vec![group.clone()]);
            // The binder starts the reports of a frame when its root prepaints, after this render, so the report is an element.
            parts.push(
                Reported::new(
                    draw.binder.clone(),
                    RAIL_REPORT,
                    "",
                    json!({"groups": groups}),
                )
                .into_any_element(),
            );
            if let Some((path, _)) = rail_drawn {
                parts.push(
                    PlaneRailBox::new(px(inset), (plane.width, plane.height))
                        .child(plane_rail_from_path(path, head_dot_look(draw.look)))
                    .into_any_element(),
                );
            }
            parts.extend(rule_layer(true));
            // The grip length of the drawn stretches is the length of the grip that the divider draws.
            let grip = f64::from(f32::from(declarations().length("sp-grip-length")));
            if fullscreen.is_none() {
                match tree.drawn_dividers(grip) {
                    Ok(drawn) => parts.extend(
                        drawn
                            .into_iter()
                            .map(|stretch| plane_divider(draw, stretch, &at).into_any_element()),
                    ),
                    Err(error) => parts.push(
                        CardStatusText::new(
                            format!("{}: {error}", project.title),
                            p.no,
                            draw.look.unframed(),
                        )
                        .into_any_element(),
                    ),
                }
            }
            parts.extend(marks.into_iter().map(|mark| {
                // The corners are planeFocusMark of the spec.
                PlaneFocusMark::new(mark, head_dot_look(draw.look)).into_any_element()
            }));
            // The drag of the chip of a layer shows its drop target, the card under the point, with the same preview (F1980-3).
            let preview = draw
                .model
                .dragging
                .as_ref()
                .and_then(|dragging| dragging.preview())
                .or_else(|| draw.model.layer_drop_preview());
            if let Some(preview) = preview {
                let rect = at(preview.x, preview.y, preview.w, preview.h);
                parts.push(
                    // The preview is planeDropPreview of the spec.
                    PlaneDropPreview::new(
                        draw.binder,
                        draw.surfaces,
                        rect,
                        "core.drop",
                        "놓을 자리",
                        seam,
                        head_dot_look(draw.look),
                    )
                    .into_any_element(),
                );
            }
        }
    }
    dragged(
        PlaneGutter::stage(edge, share, width, height, parts),
        draw.stage_drag(px(inset)),
    )
}

/// plane_divider draws the grab area of stretch, a drawn stretch of a boundary of the plane, over the cards beside it, cut where it
/// would cross a group header, with its grip while the stretch holds `sp-grip-length` ([drawing](../../../docs/spec/groups.md#drawing));
/// at places a rectangle of the plane in the stage. The divider is planeDivider of the spec: a press of the binder and a double press
/// center its boundary between its neighbouring lines with `core.boundary.center`, and a drag moves it with `core.boundary.move`, the
/// plane drawing the line where the drag puts it while the drag holds the divider.
fn plane_divider(
    draw: &Draw,
    stretch: DrawnDivider,
    at: &dyn Fn(f64, f64, f64, f64) -> Bounds<Pixels>,
) -> impl IntoElement {
    let (axis, line) = (stretch.axis.name(), stretch.line);
    let held = draw
        .model
        .divider_preview()
        .is_some_and(|(held, at, _)| held == stretch.axis && at == line as f64);
    let center = Command::new("core.boundary.center", json!({"axis": axis, "line": line}));
    let r = stretch.rect;
    PlaneDivider::new(
        draw.binder,
        at(r.x, r.y, r.w, r.h),
        "core.divider",
        stretch.key,
        axis,
        (stretch.grip, held),
        draw.look.unframed(),
    )
    .command(center.clone())
    .double_command(center.clone())
    .drag_command(Command::new(
        "core.boundary.move",
        json!({"axis": axis, "line": line}),
    ))
    .on_hold(draw.divider_hold())
}

/// window_sidebar draws the fixed window sidebar of side at rect, a card of the plane in the frame of a content card, 0 wide at the
/// seam: its head shows the number of the side in `sidebarOrder`, the title of the set that it shows or the side name, the layout
/// word of the set, and the fold control, which runs `core.settings.change {key: side, value: false, scope}` with the scope of the
/// applied value of the side and stands out of the layout, as while the pointer is not on the sidebar
/// ([sidebar head and edge](../../../docs/spec/external-sidebars.md#sidebar-head-and-edge)). A head that the settings do not give
/// shows its error. Below the head the set of the sidebar among sidebars shows its sections ([sections](../../../docs/spec/plugins.md#sections)).
fn window_sidebar(
    draw: &Draw,
    side: &str,
    rect: Bounds<Pixels>,
    seam: bool,
    sidebars: &[DrawnSidebar],
) -> impl IntoElement {
    let p = draw.palette();
    let look = SidebarLook::declared(&draw.frame);
    let frame = Frame::content(&p, seam, false);
    let border = f32::from(frame.border);
    let set = sidebars
        .iter()
        .find(|sidebar| sidebar.window && sidebar.sidebar == side)
        .and_then(|sidebar| {
            section_set(
                draw,
                &look,
                sidebar,
                (
                    f32::from(rect.size.width) - 2. * border,
                    f32::from(rect.size.height) - 2. * border - look.head_h,
                ),
            )
            .map(IntoElement::into_any_element)
        });
    let scope = draw.model.applied(side).1;
    let press = draw.press(
        "core.settings.change",
        json!({"key": side, "value": false, "scope": scope}),
    );
    let (binder, frame_look, error_look) = (draw.binder.clone(), draw.frame, draw.look.unframed());
    let shown = (
        draw.model.window_sidebar_head(side),
        crate::settings_sets::side_name(side),
    );
    let key = side.to_string();
    // The head is drawn with the hover of the card: the × is SidebarFold of the spec in SidebarFoldHold, which the hover of the card or
    // the focus of the hold shows, and a fold that does not show keeps its element without an area, as the page keeps its button.
    // The head is SidebarHead of the spec, or CardStatusText of its error; each arm erases its component by into_any_element.
    let head = move |hovered: bool| {
        match shown {
            // The head row is SidebarHead of the spec, keyed by its side as mygo keys it.
            (Ok(head), Ok(name)) => {
                let fold = if hovered {
                    SidebarFoldHold::new(key.clone(), true, frame_look)
                        .part(
                            SidebarFold::new(
                                &binder,
                                "core.sidebar.fold",
                                format!("{name} 창 사이드바 숨기기"),
                                "card-close",
                                key.clone(),
                                frame_look,
                            )
                            .on_press(press),
                        )
                        .into_any_element()
                } else {
                    Bound::absent(binder.clone(), "core.sidebar.fold")
                        .item(key.clone())
                        .role("button")
                        .text(format!("{name} 창 사이드바 숨기기"))
                        .on_press(press)
                        .into_any_element()
                };
                SidebarHead::new(
                    &binder,
                    "core.sidebar.head",
                    format!("{name} 창 사이드바"),
                    key.clone(),
                    frame_look,
                )
                .children(
                    [
                        Some(
                            SidebarHeadOrder::new(head.number.to_string(), frame_look)
                                .into_any_element(),
                        ),
                        Some(SidebarHeadTitle::new(head.title, frame_look).into_any_element()),
                        head.badge.map(|badge| {
                            SidebarHeadLayout::new(badge, frame_look).into_any_element()
                        }),
                        Some(StatusSpacer.into_any_element()),
                        Some(fold),
                    ]
                    .into_iter()
                    .flatten(),
                )
                .into_any_element()
            }
            (Err(error), _) | (_, Err(error)) => {
                CardStatusText::new(error, p.no, error_look).into_any_element()
            }
        }
    };
    // The frame of the window sidebar is SidebarWindow of the spec, keyed by its side as mygo keys it, at the origin of its place, which
    // keeps the hover of the card that the head is drawn with (F1987-35.30, F1987-70.09).
    let (binder, frame_look, key) = (draw.binder.clone(), draw.frame, side.to_string());
    WindowSidebarPlace::new(side.to_string(), rect, move |hovered| {
        SidebarWindow::new(
            &binder,
            "core.card",
            key.clone(),
            key,
            px(0.),
            px(0.),
            rect.size.width,
            rect.size.height,
            seam,
            frame_look,
        )
        .children([head(hovered)].into_iter().chain(set))
        .into_any_element()
    })
    .into_any_element()
}

/// NO_SET is the text of a window sidebar of no set, which names where a set is chosen.
const NO_SET: &str = "세트 없음 — 설정 › 작업 공간에서 고른다";

/// section_set draws the set of the sections of sidebar in a set area of (width, room) with the native views of its section
/// surfaces and the presses that select its tabs ([sections](../../../docs/spec/plugins.md#sections)).
fn section_set(
    draw: &Draw,
    look: &SidebarLook,
    sidebar: &DrawnSidebar,
    area: (f32, f32),
) -> Option<impl IntoElement> {
    let seat = |surface: &str| draw.seat(surface).into_any_element();
    let select = |section: &str| {
        draw.press(
            "core.sidebar.section.select",
            json!({"sidebar": sidebar.sidebar, "section": section}),
        )
    };
    let empty = || SidebarNoSet::new(NO_SET, draw.frame).into_any_element();
    sidebar_set(
        draw.binder,
        look,
        sidebar,
        area,
        draw.palette().rail.into(),
        SetCalls {
            seat: &seat,
            select: &select,
            empty: &empty,
        },
    )
}

/// focus_mark_rect returns the rectangle of the focus mark of the content card at rect whose frame has the border width border: the
/// body of the card, inside the border below the head of `head-h` and above the status line of `foot-h`, outside it on every side by
/// `focus-mark-t`, so the arms of the mark lie outside the body, as the page places `.focus-mark` around the slot of the card
/// ([focus](../../../docs/spec/groups.md#focus)).
fn focus_mark_rect(rect: Bounds<Pixels>, border: Pixels) -> Bounds<Pixels> {
    let d = declarations();
    let (head, foot, out) = (
        d.length("head-h"),
        d.length("foot-h"),
        d.length("focus-mark-t"),
    );
    let body = (rect.size.height - border * 2. - head - foot).max(px(0.));
    Bounds {
        origin: Point {
            x: rect.origin.x + border - out,
            y: rect.origin.y + border + head - out,
        },
        size: Size {
            width: (rect.size.width - border * 2.).max(px(0.)) + out * 2.,
            height: body + out * 2.,
        },
    }
}

/// RuleStretch is a stretch of a boundary line in plane points, and whether it is of the virtual rule of the line across the plane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RuleStretch {
    pub rect: Rect,
    pub r#virtual: bool,
}

/// The span of rect across a line of axis and along it. A line of the axis `x` runs along y.
fn spans(axis: Axis, rect: &Rect) -> ((f64, f64), (f64, f64)) {
    let (x, y) = ((rect.x, rect.x + rect.w), (rect.y, rect.y + rect.h));
    match axis {
        Axis::X => (x, y),
        Axis::Y => (y, x),
    }
}

/// How near the edge of the plane an end of a rule stands to be at that edge, in points.
const RULE_EDGE: f64 = 0.5;

/// plane_rules returns the stretches of the boundary lines that the plane of tree draws, in plane points, none while a card is
/// fullscreen: each rule of a line, the solid ones where cards meet and the virtual one across the plane, cut where it would cross the
/// header of a group card. A stretch inside a group card is cut to the inside of its frame below its header. A stretch outside every
/// group card is cut where it would cross a frame, and its end at the edge of the plane goes on across pad, the margin between the
/// plane and the border of the stage ([drawing](../../../docs/spec/groups.md#drawing)).
pub fn plane_rules(tree: &GroupTree, fullscreen: Option<&str>, pad: f64) -> Vec<RuleStretch> {
    if fullscreen.is_some() {
        return Vec::new();
    }
    let heads = tree.head_rects();
    // The frame of each group card and the inside of the frame below its header.
    let frames: Vec<(Rect, Rect)> = tree
        .cards()
        .iter()
        .filter_map(|id| {
            let (frame, head) = (tree.rect(id)?, tree.head_rect(id)?);
            let top = head.y + head.h;
            let inner = Rect {
                y: top,
                h: frame.y + frame.h - top,
                ..frame
            };
            Some((frame, inner))
        })
        .collect();
    let plane = Rect {
        x: 0.,
        y: 0.,
        w: tree.grid().width(),
        h: tree.grid().height(),
    };
    let mut stretches = Vec::new();
    for line in tree.grid().rules() {
        let r#virtual = line["virtual"] == true;
        // default: a member that the line does not report is 0.
        let number = |key: &str| line[key].as_f64().unwrap_or_default();
        let whole = Rect {
            x: number("x"),
            y: number("y"),
            w: number("w"),
            h: number("h"),
        };
        // A rule no wider than it is high is the rule of a line of the axis x.
        let axis = if whole.w <= whole.h { Axis::X } else { Axis::Y };
        let length = spans(axis, &plane).1.1;
        for part in clear_of_heads(axis, whole, &heads) {
            for (mut from, mut to, outside) in clear_of_frames(axis, &whole, part, &frames) {
                if outside && from <= RULE_EDGE {
                    from -= pad;
                }
                if outside && to >= length - RULE_EDGE {
                    to += pad;
                }
                let rect = stretch_of(axis, &whole, (from, to));
                stretches.push(RuleStretch { rect, r#virtual });
            }
        }
    }
    stretches
}

/// The stretch from..to along the line of axis of the rule whole.
fn stretch_of(axis: Axis, whole: &Rect, (from, to): (f64, f64)) -> Rect {
    match axis {
        Axis::X => Rect {
            y: from,
            h: to - from,
            ..*whole
        },
        Axis::Y => Rect {
            x: from,
            w: to - from,
            ..*whole
        },
    }
}

/// clear_of_frames cuts the stretch part of the rule whole of a line of axis by the group cards, each its frame and the inside of it
/// below its header: inside the innermost frame that holds the middle of the stretch and the line, the stretch keeps only that inside;
/// outside every frame, it loses every stretch where it would cross a frame. Each cut states whether it stands outside every frame.
fn clear_of_frames(
    axis: Axis,
    whole: &Rect,
    part: (f64, f64),
    frames: &[(Rect, Rect)],
) -> Vec<(f64, f64, bool)> {
    let (a0, a1) = spans(axis, whole).0;
    let middle = (part.0 + part.1) / 2.;
    let holder = frames
        .iter()
        .filter(|(frame, _)| {
            let ((c0, c1), (s0, s1)) = spans(axis, frame);
            a0 >= c0 && a1 <= c1 && middle > s0 && middle < s1
        })
        .min_by(|(a, _), (b, _)| (a.w * a.h).total_cmp(&(b.w * b.h)));
    if let Some((_, inner)) = holder {
        let (s0, s1) = spans(axis, inner).1;
        let (from, to) = (part.0.max(s0), part.1.min(s1));
        return match to > from {
            true => vec![(from, to, false)],
            false => Vec::new(),
        };
    }
    let outer: Vec<Rect> = frames.iter().map(|(frame, _)| *frame).collect();
    clear_of_heads(axis, stretch_of(axis, whole, part), &outer)
        .into_iter()
        .map(|(from, to)| (from, to, true))
        .collect()
}

/// rule_drawn tells whether a stretch, virtual or solid, draws in the layer under the cards or, when over, in the layer over them and
/// their surfaces: a solid stretch lies under the cards, and the virtual one where the setting fullRule place puts it, under them,
/// over them or nowhere for none ([drawing](../../../docs/spec/groups.md#drawing)).
pub fn rule_drawn(r#virtual: bool, place: &str, over: bool) -> bool {
    match r#virtual {
        false => !over,
        true => place != "none" && (place == "over") == over,
    }
}

/// shown_cards returns the content cards and the group cards that the plane of tree draws, in workbench order, each at its drawn
/// rectangle in the plane ([drawn rectangles](../../../docs/spec/groups.md#drawn-rectangles)): every card and group card, or the
/// fullscreen content card fullscreen alone at the whole plane, or the fullscreen group card fullscreen with the cards and the group
/// cards inside it laid out across the whole plane ([card commands on a group card](../../../docs/spec/groups.md#card-commands-on-a-group-card)).
pub fn shown_cards(tree: &GroupTree, fullscreen: Option<&str>) -> Vec<(String, Rect)> {
    let grid = tree.grid();
    let area = Rect {
        x: 0.,
        y: 0.,
        w: grid.width(),
        h: grid.height(),
    };
    match fullscreen {
        Some(id) if grid.card(id).is_some() => vec![(id.to_string(), area)],
        // default: a group card without a fullscreen plane draws no card.
        Some(id) if tree.is_group(id) => tree.fullscreen(id, area).unwrap_or_default(),
        _ => tree
            .cards()
            .into_iter()
            .filter(|id| !is_place(id))
            .filter_map(|id| tree.rect(&id).map(|rect| (id, rect)))
            .collect(),
    }
}

/// shown_places returns the window sidebars that the plane of tree draws, each at its rectangle in the plane, in the reading order of
/// their places, from the top and then from the left: none while the card or the group card fullscreen hides them with the other
/// cards ([example model](../../../docs/spec/example-model.md#example-model), [groups](../../../docs/spec/groups.md#model)).
pub fn shown_places(tree: &GroupTree, fullscreen: Option<&str>) -> Vec<(String, Rect)> {
    if fullscreen.is_some() {
        return Vec::new();
    }
    let mut places: Vec<(String, Rect)> = tree
        .cards()
        .into_iter()
        .filter(|id| is_place(id))
        .filter_map(|id| tree.rect(&id).map(|rect| (id, rect)))
        .collect();
    places.sort_by(|(_, a), (_, b)| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
    places
}

/// space_tree returns the group tree of the active space of project on a plane of the size plane, with the gap setting gap and the
/// minimum card width of the declaration ([minimum size](../../../docs/spec/groups.md#minimum-size)), or None for a project without
/// a space.
pub fn space_tree(
    project: &Project,
    gap: f32,
    plane: Size<Pixels>,
) -> Option<Result<GroupTree, String>> {
    project
        .active_space()
        .map(|space| layout_tree(&space["layout"], gap, plane))
}

/// layout_tree returns the group tree of the stored layout of a space on a plane of the size plane, with the gap setting gap and the
/// minimum card width of the declaration.
pub fn layout_tree(layout: &Value, gap: f32, plane: Size<Pixels>) -> Result<GroupTree, String> {
    let d = declarations();
    GroupTree::read(
        layout,
        &json!({
            "gap": gap, "minWidth": d.card_minimum_width()?,
            "width": f32::from(plane.width), "height": f32::from(plane.height),
        }),
        GroupOptions {
            head: f64::from(f32::from(d.length("head-h"))),
            seam: gap == 0.,
        },
    )
}

/// rail_outline returns the path text of the rail outline in plane points: the outline of the focused card and the window sidebars
/// whose set the plugin of its active tab overrides, each grown by half the gap and drawn half the line width inside, with the radius of
/// a card grown by the same, with its group as the status `core.rail` reports it: the outline, its `card`, its `sidebars` and the
/// `rects` that it joins, or None while no card is focused, a card is fullscreen or no sidebar is overridden, as railGroups of mygo.
fn rail_outline(
    tree: &GroupTree,
    focused: Option<&str>,
    fullscreen: Option<&str>,
    sidebars: &[DrawnSidebar],
    gap: f32,
    p: &crate::components::Palette,
    seam: bool,
) -> Option<(String, Value)> {
    let focused = focused.filter(|_| fullscreen.is_none())?;
    let sides: Vec<&str> = sidebars
        .iter()
        .filter(|sidebar| sidebar.window && sidebar.plugin.is_some())
        .map(|sidebar| sidebar.sidebar.as_str())
        .filter(|side| tree.holds(side))
        .collect();
    if sides.is_empty() {
        return None;
    }
    let rects: Vec<Rect> = std::iter::once(focused)
        .chain(sides.iter().copied())
        .filter_map(|id| tree.rect(id))
        .filter(|rect| rect.w > 0. && rect.h > 0.)
        .collect();
    if rects.len() != sides.len() + 1 {
        return None;
    }
    let pad = f64::from(gap) / 2.;
    let inset = f64::from(f32::from(p.bw)) / 2.;
    let radius = f64::from(f32::from(Frame::content(p, seam, false).radius));
    let radius = if radius == 0. {
        0.
    } else {
        radius + pad - inset
    };
    let shape = outline(
        &rects,
        OutlineOptions {
            pad,
            radius: Some(radius),
            inset,
        },
    );
    let group = json!({
        "path": shape.path,
        "loops": shape.loops.iter().map(|corners| corners.iter().map(|at| json!({"x": at.x, "y": at.y})).collect::<Vec<_>>()).collect::<Vec<_>>(),
        "corners": shape.corners,
        "sharp": shape.sharp,
        "card": focused,
        "sidebars": sides,
        "rects": rects.iter().map(|rect| json!({"x": rect.x, "y": rect.y, "w": rect.w, "h": rect.h})).collect::<Vec<_>>(),
    });
    Some((shape.path, group))
}

/// The name under which the plane reports the rail outline that the last frame drew.
const RAIL_REPORT: &str = "core.rail";

/// rail returns the value of the status `core.rail` of the window that shows model and whose elements record into binder, with the
/// plane of the size plane that the window drew last: null while `core.grid` is null, and otherwise the rail outline `path` and its
/// `groups`, which join a content card with the fixed window sidebars that its plugin overrides
/// ([override context and rail border](../../../docs/spec/external-sidebars.md#override-context-and-rail-border)), and `focusMark`,
/// the rectangle of the focus mark of the focused content card in plane points that the last frame drew, or null without one
/// ([focus](../../../docs/spec/groups.md#focus)). The path and the groups are those of the rail outline that the last frame drew
/// ([rail_outline]): the paths of the groups joined by a space, and no group while the last frame drew none.
pub fn rail(model: &Model, binder: &Binder, plane: Option<Size<Pixels>>) -> Result<Value, String> {
    let grid = grid(model, binder, plane)?;
    let Some(cards) = grid["cards"].as_array() else {
        return Ok(Value::Null);
    };
    let mark = cards
        .iter()
        .filter_map(|card| card["id"].as_str())
        .filter_map(|id| binder.reported("core.card", id))
        .map(|report| report["mark"].clone())
        .find(|mark| !mark.is_null())
        // default: no tab of the card reports a mark.
        .unwrap_or(Value::Null);
    let groups = binder
        .reported(RAIL_REPORT, "")
        .and_then(|report| report["groups"].as_array().cloned())
        // default: a frame that drew no plane reported no rail.
        .unwrap_or_default();
    let path = groups
        .iter()
        .filter_map(|group| group["path"].as_str())
        .collect::<Vec<_>>()
        .join(" ");
    Ok(json!({"path": path, "groups": groups, "focusMark": mark}))
}

/// grid returns the value of the status `core.grid` of the window that shows model and whose elements record into binder, with
/// the plane of the size plane that the window drew last ([status and queries](../../../docs/spec/groups.md#status-and-queries)):
/// null while the window shows no project, has drawn no plane or its project has no space. It reports the plane in the window,
/// `{0, 0, 0, 0}` while the last frame drew no plane, its lines, the content cards in workbench order at their drawn rectangles,
/// and the group cards. A card reports its tabs with their program states and their overlays and with no report of a surface,
/// which the window does not show, its active tab, the text of its status line, its level and the `acts` that its head reported in
/// the last frame, which gives it its pane, or null for both when the last frame drew no head of it. While a card is fullscreen,
/// `fullscreen` names it, it reports the whole plane as its rectangle, and every other card reports an empty rectangle
/// ([card fullscreen](../../../docs/spec/example-model.md#card-fullscreen)). The card that the stored layout of the space focuses
/// reports `focused: true` and every other card `false` ([focus](../../../docs/spec/groups.md#focus)). A card reports the `id`, the
/// `kind` and the title of the notice that its status line shows as `notice`, with the status text null while it shows one, and no
/// card shows a card sidebar ([card status line](../../../docs/spec/notifications.md#card-status-line)).
pub fn grid(model: &Model, binder: &Binder, plane: Option<Size<Pixels>>) -> Result<Value, String> {
    let (Some(project), Some(applied), Some(size)) = (model.opened(), model.look()?, plane) else {
        return Ok(Value::Null);
    };
    let tree = match space_tree(project, applied.gap, size) {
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
    let fullscreen = model.fullscreen.as_deref().filter(|id| tree.holds(id));
    let focused = project
        .active_space()
        .and_then(|space| space["layout"]["focusedId"].as_str());
    let shown = shown_cards(&tree, fullscreen);
    // describe returns the entry of the tab of the card data data in core.grid, with visible, whether the person sees it now.
    let describe = |data: &Value, tab: &Value, visible: bool| -> Option<Value> {
        let tab_id = tab["id"].as_str()?;
        let label = model.tab_label(tab_id);
        let mut entry = card_data::tab_description(data, tab_id, label)?;
        let program = model
            .program(tab_id)
            .map_or(Value::Null, ProgramState::value);
        let overlays = model
            .tab_overlay_states(tab)
            .iter()
            .map(TabOverlayState::value)
            .collect::<Vec<_>>();
        for (key, value) in [
            ("label", label.map_or(Value::Null, |label| json!(label))),
            (
                "footer",
                model
                    .tab_footer(tab_id)
                    .map_or(Value::Null, |footer| json!(footer)),
            ),
            ("modified", json!(model.modified.contains(tab_id))),
            (
                "error",
                model
                    .tab_error(tab_id)
                    .map_or(Value::Null, |error| Value::String(error.text.clone())),
            ),
            ("program", program),
            ("overlays", Value::Array(overlays)),
            ("layer", json!(card_data::is_layer_tab(tab))),
            ("visible", json!(visible)),
            // The card of a tab reports its notice on the tab; a card row sets it, and a layer without a home has none.
            ("notice", Value::Null),
        ] {
            entry[key] = value;
        }
        Some(entry)
    };
    // The window shows the work screen by the state of the window and not by what a frame drew.
    let work = model.screen() == Screen::Work;
    let (mut cards, mut groups, mut pane) = (Vec::new(), Vec::new(), 0);
    for id in tree.cards() {
        // A card that the fullscreen card hides reports an empty rectangle.
        let rect = shown.iter().find(|(card, _)| *card == id).map_or(
            Rect {
                x: 0.,
                y: 0.,
                w: 0.,
                h: 0.,
            },
            |(_, rect)| *rect,
        );
        let (parent, leader) = level(&id);
        if tree.is_group(&id) {
            groups.push(json!({
                "id": id, "x": rect.x, "y": rect.y, "w": rect.w, "h": rect.h, "parent": parent, "leader": leader,
                "group": {
                    // default: a group without a name has the empty name.
                    "name": tree.name(&id).unwrap_or_default(),
                    "level": tree.level(&id).map(|level| level + 1),
                    // default: a level without a leader has the empty leader.
                    "leader": tree.leader(Some(&id)).unwrap_or_default(),
                },
            }));
            continue;
        }
        let cell = grid
            .card(&id)
            .ok_or_else(|| format!("card {id} is no card of the grid"))?;
        // default: a card without data has the data null.
        let data = cell.data.clone().unwrap_or(Value::Null);
        let acts = binder.reported("core.card.header", &id);
        let active = card_data::active_tab(&data).map(|tab| tab["id"].clone());
        // The arrangement shows the card by the state of the window and not by what a frame drew.
        let arranged = shown.iter().any(|(card, _)| *card == id);
        let (status, notice) = match model.card_line(&id) {
            // A fixed window sidebar has no status line, so its status is null
            // ([fixed placement](../../../docs/spec/external-sidebars.md#fixed-placement-and-persistence)).
            None if is_place(&id) => (Value::Null, Value::Null),
            Some((_, entry)) => (
                Value::Null,
                json!({"id": entry.id, "kind": entry.kind, "title": entry.title}),
            ),
            None => (json!(status_text(model, &data)), Value::Null),
        };
        let tabs = card_data::tabs_of(&data)
            .iter()
            .filter_map(|tab| {
                // The tab of a layer stays among the tabs of its home card with layer true; visible tells whether the person sees the
                // tab now, the tab of a shown layer or the active tab of a card that the arrangement shows
                // ([layers](../../../docs/spec/plugins.md#layers)).
                let visible = work
                    && match tab.get("layer") {
                        Some(mark) => mark["shown"] == json!(true),
                        None => arranged && active.as_ref() == Some(&tab["id"]),
                    };
                describe(&data, tab, visible).map(|mut entry| {
                    entry["notice"] = notice.clone();
                    entry
                })
            })
            .collect::<Vec<_>>();
        let shown = acts.as_ref().map(|_| {
            pane += 1;
            pane - 1
        });
        cards.push(json!({
            "fullscreen": fullscreen == Some(id.as_str()), "id": id, "x": rect.x, "y": rect.y, "w": rect.w, "h": rect.h,
            "c0": cell.c0, "c1": cell.c1, "r0": cell.r0, "r1": cell.r1, "fixed": cell.fixed, "width": cell.width,
            "focused": focused == Some(id.as_str()), "pane": shown, "tabs": tabs, "status": status, "notice": notice,
            "active": active, "acts": acts, "sidebars": model.card_sides(&tree, &id)?, "parent": parent, "leader": leader,
            "badge": model.badge_value(&id),
        }));
    }
    // The tabs of the layers without a home of the space, which no card holds and no card selects, with the members of a tab of a
    // card ([layers](../../../docs/spec/plugins.md#layers)).
    let layers = project
        .active_space()
        .and_then(|space| space["layout"]["layers"].as_array())
        .into_iter()
        .flatten()
        .filter_map(|tab| {
            let data = json!({"tabs": [tab], "activeId": null});
            describe(&data, tab, work && tab["layer"]["shown"] == json!(true))
        })
        .collect::<Vec<_>>();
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
        "layers": layers,
    }))
}

/// FAILED_PLACEHOLDER is the state label that the card of a placeholder of the reasons `unread` and `params` shows in place of its
/// line, which the error display shows ([plugins that are not loaded](../../../docs/spec/plugins.md#plugins-that-are-not-loaded)).
pub const FAILED_PLACEHOLDER: &str = "열 수 없음";

/// drawn_plane returns the bounds of the plane in the window in the last frame, or None when the last frame drew no plane.
pub fn drawn_plane(binder: &Binder) -> Option<Bounds<Pixels>> {
    binder
        .tree()
        .into_iter()
        .find(|element| element.name == "core.plane")
        .and_then(|element| element.bounds)
}

/// notice_line draws the notice entry that the status line of a card with data shows through line, as
/// `● <title> · <text> · [<action>] · ×` with the name of its tab before the title when that tab is not the active tab and the count
/// after a title that merged occurrences ([card status line](../../../docs/spec/notifications.md#card-status-line)).
fn notice_line(draw: &Draw, line: &Line, entry: &Notice, data: &Value) -> impl IntoElement {
    let mut title = counted_title(&entry.title, entry.count);
    let active = card_data::active_tab(data).and_then(|tab| tab["id"].as_str().map(str::to_string));
    if active.as_deref() != Some(line.tab.as_str()) {
        // default: a source without a text label shows the empty label before the title.
        let label = entry.source["label"].as_str().unwrap_or_default();
        title = format!("{label} · {title}");
    }
    // The line holds its notice while the pointer is on it or the keyboard focus is in it, across the width of the status line.
    CardLineHold::new(draw.frame)
        .hold(draw.line_hold(&entry.id))
        .part(notice_card(draw, line.card.clone(), title, entry))
}

/// notice_card draws the notice line of entry keyed by item, the card or the sidebar whose status line shows it: the generated
/// NoticeCardLine with the mark of its kind, title, the text, the first action and the close control, tinted in the tone of a warning or
/// an error ([card status line](../../../docs/spec/notifications.md#card-status-line)).
fn notice_card(
    draw: &Draw,
    item: impl Into<SharedString>,
    title: String,
    entry: &Notice,
) -> NoticeCardLine {
    let tone = match entry.kind.as_str() {
        "warning" | "error" => entry.kind.as_str(),
        _ => "plain",
    };
    let mut tail = Vec::new();
    if !entry.text.is_empty() {
        tail.push(NoticeCardText::new(entry.text.clone(), draw.frame).into_any_element());
    }
    // The line shows the first action only.
    if let Some(action) = entry.actions.first() {
        // default: check_action_form requires a text label of each action.
        let label = action["label"].as_str().unwrap_or_default();
        tail.push(
            NoticeCardAction::new(
                draw.binder,
                "core.notices.action",
                // default: a notice action without a label shows an empty button text, as on the other hosts.
                action["label"].as_str().unwrap_or_default().to_string(),
                entry.id.clone(),
                draw.frame,
            )
            .on_press(draw.press(
                // default: check_action_form requires a text command of each action.
                action["command"].as_str().unwrap_or_default(),
                // default: an action without params runs its command with the empty params.
                action.get("params").cloned().unwrap_or_else(|| json!({})),
            ))
            .into_any_element(),
        );
    }
    tail.push(
        NoticeCardClose::new(draw.binder, "core.notices.close", "×", draw.frame)
            .on_press(draw.press("core.notices.close", json!({"id": entry.id})))
            .into_any_element(),
    );
    NoticeCardLine::new(
        draw.binder,
        "core.card.notice",
        item,
        title.clone(),
        tone,
        draw.frame,
    )
    .part(NoticeCardMark::new(entry.kind.clone(), draw.frame))
    .part(NoticeCardTitle::new(title, draw.frame))
    .children(tail)
}

/// status_text returns the text that the status line of a card with data shows: the footer text that its active tab reported, empty
/// without one ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
fn status_text(model: &Model, data: &Value) -> String {
    card_data::active_tab(data)
        .and_then(|tab| {
            tab["id"]
                .as_str()
                .and_then(|tab| model.tab_footer(tab))
                .map(str::to_string)
        })
        // default: a card without an active tab, or whose active tab reported no footer, shows the empty text.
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
/// toggle and the close, which states its refusal while no neighbour can fill its place. While a card or a group card is fullscreen
/// (fullscreen), the tools that change the layout are disabled with the reason of a fullscreen layout, and the toggle of the
/// fullscreen card is pressed and restores the arrangement ([card fullscreen](../../../docs/spec/example-model.md#card-fullscreen)).
/// The names and the refusals are those of `cardTools`.
pub fn tool_states(tree: &GroupTree, id: &str, fullscreen: Option<&str>) -> Vec<ToolState> {
    let d = declarations();
    let held = fullscreen.is_some();
    let whole = fullscreen == Some(id);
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
    // A tool that changes the layout is enabled while its change would succeed and no card is fullscreen.
    let changes = |mut tool: ToolState, can: bool| {
        tool.enabled = can && !held;
        if held {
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
    tools.push(fullscreen_tool(
        tool(
            "core.card.fullscreen",
            "core.card.fullscreen",
            ("fullscreen", "fullscreen"),
            "card-expand",
            card.clone(),
        ),
        whole,
    ));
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
    // The row follows the table of card_tool_row over the holds of the card: owned-held hides the tools that the nearest owned group
    // does not declare ([card tools](../../../docs/spec/example-model.md#card-tools)).
    let row = card_tool_row(&CardToolState {
        fullscreen: held,
        owned: tree.owned_tools(id),
        can: CardToolCan {
            close: closes,
            x: succeeds(&|tree| tree.split(id, "right").is_ok()),
            y: succeeds(&|tree| tree.split(id, "bottom").is_ok()),
            gx: succeeds(&|tree| tree.create(id, "right").is_ok()),
            gy: succeeds(&|tree| tree.create(id, "bottom").is_ok()),
        },
        leads: leads >= 2,
        leader: false,
    });
    tools
        .into_iter()
        .filter_map(|mut tool| {
            let shown = row.iter().find(|shown| shown.key == tool.key)?;
            // The fullscreen toggle keeps its state: it restores the arrangement only on the fullscreen card itself.
            if tool.key != "fullscreen" {
                tool.enabled = shown.enabled;
                tool.title = shown.title.clone();
            }
            Some(tool)
        })
        .collect()
}

/// CardToolState is the holds of a card that its tool row follows (`docs/spec/cases/card-tools.json`): fullscreen, layout-held; owned,
/// None for a card of the person or `Some(tools)` of the nearest owned group, `None` tools when it stores none, owned-held; can,
/// whether each close, split and group split would succeed; leads, whether the level of the card holds two or more members; and
/// leader, whether the card leads it, which presses the leader tool and does not change the row.
pub struct CardToolState {
    pub fullscreen: bool,
    pub owned: Option<Option<Vec<String>>>,
    pub can: CardToolCan,
    pub leads: bool,
    pub leader: bool,
}

/// CardToolCan tells whether the close, the splits and the group splits of a card would succeed.
pub struct CardToolCan {
    pub close: bool,
    pub x: bool,
    pub y: bool,
    pub gx: bool,
    pub gy: bool,
}

/// ShownTool is a shown tool of the row: its key, whether it is enabled and its tooltip.
pub struct ShownTool {
    pub key: &'static str,
    pub enabled: bool,
    pub title: String,
}

/// CARD_TOOL_TABLE is the tool table of the card head in the order of the row: the key of each tool, its name in `cardTools` and
/// whether it changes the layout, which layout-held disables ([card tools](../../../docs/spec/example-model.md#card-tools)).
const CARD_TOOL_TABLE: [(&str, &str, bool); 8] = [
    ("add", "add", true),
    ("x", "split-x", true),
    ("y", "split-y", true),
    ("gx", "group-x", true),
    ("gy", "group-y", true),
    ("leader", "leader", true),
    ("fullscreen", "fullscreen", false),
    ("close", "close", true),
];

/// card_tool_row returns the tool row of a card over its holds: each shown tool in the order of the row with whether it is enabled
/// and its tooltip, as `cardToolRow` of `packages/workbench/card-tools.js` does. An owned group that stores no tools shows the
/// fullscreen tool alone, because the owner arranges its group.
pub fn card_tool_row(state: &CardToolState) -> Vec<ShownTool> {
    let d = declarations();
    let declared = state.owned.as_ref().map(|tools| {
        tools
            .clone()
            // default: an owned group that stores no tools shows the fullscreen tool alone.
            .unwrap_or_else(|| vec!["fullscreen".to_string()])
    });
    let can = |key: &str| match key {
        "close" => state.can.close,
        "x" => state.can.x,
        "y" => state.can.y,
        "gx" => state.can.gx,
        "gy" => state.can.gy,
        _ => true,
    };
    CARD_TOOL_TABLE
        .iter()
        .filter(|(key, ..)| *key != "leader" || state.leads)
        .filter(|(key, ..)| {
            declared
                .as_ref()
                .is_none_or(|tools| tools.iter().any(|tool| tool.as_str() == *key))
        })
        .map(|&(key, name, layout)| {
            let (enabled, title) = if state.fullscreen && layout {
                (false, d.card_tool("layout-held"))
            } else if key == "fullscreen" && state.fullscreen {
                (true, d.card_tool("restore"))
            } else if key == "close" && !can(key) {
                (false, d.card_tool("close-refused"))
            } else {
                (can(key), d.card_tool(name))
            };
            ShownTool {
                key,
                enabled,
                title: title.to_string(),
            }
        })
        .collect()
}

/// tab_close_shown tells whether a tab shows its close button: every tab of a card of the person, and only a closable tab of a card
/// of an owned group ([card tools](../../../docs/spec/example-model.md#card-tools)).
pub fn tab_close_shown(owned: bool, closable: bool) -> bool {
    !owned || closable
}

/// in_owned_group tells whether the card id of the stored tree node stands inside a group that a plugin owns, at any depth, where
/// owned tells whether a box above node is owned; None when node does not hold the card.
fn in_owned_group(node: &Value, id: &str, owned: bool) -> Option<bool> {
    if node["card"] == id {
        return Some(owned);
    }
    if let Some(inner) = node.get("inner") {
        return in_owned_group(inner, id, owned || node["data"].get("owner").is_some());
    }
    node["kids"]
        .as_array()?
        .iter()
        .find_map(|kid| in_owned_group(&kid["node"], id, owned))
}

/// fullscreen_tool returns the fullscreen toggle tool, pressed with the title and the icon of the restore while whole is true. The
/// toggle stays enabled while its card is fullscreen, so a second press restores the arrangement.
fn fullscreen_tool(mut tool: ToolState, whole: bool) -> ToolState {
    tool.pressed = Some(whole);
    if whole {
        tool.title = declarations().card_tool("restore").to_string();
        tool.icon = "card-restore";
    }
    tool
}

/// group_tool_states returns the head buttons of the group card id of tree in the order of [headers](../../../docs/spec/groups.md#headers):
/// the two splits and the two group splits, each enabled while its change of the layout would succeed, the leader tool in a level of
/// two or more members that can lead, pressed on the leader, the fullscreen toggle and the close button, which opens the close menu
/// of the group; a group header holds no add button. While a card or a group card is fullscreen (fullscreen), every button that
/// changes the layout is disabled with the reason of a fullscreen layout, and the toggle of the fullscreen group card is pressed and
/// restores the arrangement. The names are those of `groupHeadTools` of the page.
pub fn group_tool_states(tree: &GroupTree, id: &str, fullscreen: Option<&str>) -> Vec<ToolState> {
    let d = declarations();
    let held = fullscreen.is_some();
    let succeeds = |change: &dyn Fn(&mut GroupTree) -> bool| change(&mut tree.clone());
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
    let changes = |mut tool: ToolState, can: bool| {
        tool.enabled = can && !held;
        if held {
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
        menu(
            "core.group.split-x",
            ("split-x", "x"),
            "card-split-x",
            succeeds(&|tree| tree.split(id, "right").is_ok()),
        ),
        menu(
            "core.group.split-y",
            ("split-y", "y"),
            "card-split-y",
            succeeds(&|tree| tree.split(id, "bottom").is_ok()),
        ),
        menu(
            "core.group.group-x",
            ("group-x", "gx"),
            "card-split-x",
            succeeds(&|tree| tree.create(id, "right").is_ok()),
        ),
        menu(
            "core.group.group-y",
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
                json!({ "card": id }),
            )
        };
        tools.push(changes(leader, true));
    }
    tools.push(fullscreen_tool(
        tool(
            "core.group.fullscreen",
            "core.card.fullscreen",
            ("fullscreen", "fullscreen"),
            "card-expand",
            json!({ "card": id }),
        ),
        fullscreen == Some(id),
    ));
    let close = ToolState {
        title: d.card_tool("group-menu").to_string(),
        ..tool(
            "core.group.close",
            "core.group.menu",
            ("close", "group-menu"),
            "card-close",
            json!({ "group": id }),
        )
    };
    tools.push(changes(close, true));
    tools
}

/// head_tool_states returns the tools of the head of the card id of tree: the head buttons of a group card or the tools of a content
/// card, while the card fullscreen is fullscreen.
pub fn head_tool_states(tree: &GroupTree, id: &str, fullscreen: Option<&str>) -> Vec<ToolState> {
    match tree.is_group(id) {
        true => group_tool_states(tree, id, fullscreen),
        false => tool_states(tree, id, fullscreen),
    }
}

/// EmptyCardState is the empty state of the body of an empty card: its line, the label of its button, whether the button is enabled
/// and the tooltip of the button ([empty card](../../../docs/spec/example-model.md#empty-card)).
#[derive(Clone, Debug, PartialEq)]
pub struct EmptyCardState {
    pub line: String,
    pub action: String,
    pub enabled: bool,
    pub title: Option<String>,
}

/// empty_card_body returns what the body of a card of tabs tabs shows, fullscreen or not: None for a card that holds a tab, and
/// otherwise its empty state (`docs/spec/cases/empty-card.json`). The button runs the add menu of the head tool, so it takes the name
/// `add` of `cardTools` and, in a fullscreen card, the disabled state and the reason `layout-held` of the tool as its tooltip; an
/// enabled button has no tooltip, because its label names the action.
pub fn empty_card_body(tabs: usize, fullscreen: bool) -> Option<EmptyCardState> {
    let d = declarations();
    (tabs == 0).then(|| EmptyCardState {
        line: d.card_tool("empty").to_string(),
        action: d.card_tool("add").to_string(),
        enabled: !fullscreen,
        title: fullscreen.then(|| d.card_tool("layout-held").to_string()),
    })
}

/// head_tools returns the tools of the head of the card or the group card id of tree, while the card fullscreen is fullscreen, with
/// the presses that run their commands.
fn head_tools(draw: &Draw, tree: &GroupTree, id: &str, fullscreen: Option<&str>) -> Vec<HeadTool> {
    head_tool_states(tree, id, fullscreen)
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

/// group_focus returns the number of levels from the focused card focused of tree up to the group card id, 1 for the group card
/// that holds it directly, or None when id holds no focused card ([focus](../../../docs/spec/groups.md#focus)).
pub fn group_focus(tree: &GroupTree, focused: Option<&str>, id: &str) -> Option<usize> {
    let path = tree.groups(focused?)?;
    let index = path.iter().position(|group| group == id)?;
    Some(path.len() - index)
}

/// group draws the group card id of tree at rect in the stage with its head buttons tools ([drawing](../../../docs/spec/groups.md#drawing)):
/// its body in the colors of the level of its members, its header of `head-h` at its top with its name and its buttons, and its frame
/// with the edge line and the radius of the theme, no frame at the seam. A group card that holds the focused card of the shown space
/// marks its frame line with the focus color faded for each level up to it while `focusInd` is `border`, also at the seam. A press of
/// the group card or of its name clears the focus, since a group card takes no focus ([focus](../../../docs/spec/groups.md#focus)).
/// group_owned reports whether a plugin owns the group card id of tree, whose frame is then rail
/// ([drawing](../../../docs/spec/groups.md#drawing)). No group of this tree records an owner yet: the owner record of the owned groups
/// (F1973) gives it from the box of the group.
fn group_owned(_tree: &GroupTree, _id: &str) -> bool {
    false
}

fn group(
    draw: &Draw,
    tree: &GroupTree,
    id: &str,
    rect: Bounds<Pixels>,
    seam: bool,
    tools: Vec<HeadTool>,
) -> impl IntoElement {
    let d = declarations();
    let p = draw.palette();
    let border = if seam { px(0.) } else { p.bw };
    let focused = draw
        .model
        .opened()
        .and_then(Project::active_space)
        .and_then(|space| space["layout"]["focusedId"].as_str());
    let focus = group_focus(tree, focused, id);
    let marked = draw.model.applied("focusInd").0 == "border";
    // default: a group card of the tree has a level.
    let level = tree.level(id).unwrap_or_default() as i32 + 1;
    let owned = group_owned(tree, id);
    let colors = GroupColors::level(&draw.look, level, seam, owned);
    // The frame of an owned group is rail, which the mark of the focus does not color
    // ([drawing](../../../docs/spec/groups.md#drawing)).
    let frame = Frame {
        border,
        radius: if seam { px(0.) } else { p.r },
        color: match focus {
            Some(depth) if marked && !owned => group_focus_color(&p, depth),
            _ => colors.frame,
        },
    };
    let head = GroupHeader::new(
        draw.binder,
        id.to_string(),
        (draw.look, colors),
        ((rect.size.width, d.length("head-h")), seam),
        // default: a group without a name has the empty name.
        tree.name(id).unwrap_or_default(),
        GroupPresses {
            tools: draw.press("core.card.tools", json!({ "card": id })),
        },
    )
    .tools(tools)
    // The name clears the focus on a press, renames the group on a double press and moves it on a drag, whose release completes
    // core.card.move with the target of the drop ([moving and dropping](../../../docs/spec/groups.md#moving-and-dropping)).
    .gestures(
        Gestures::default()
            .on(
                Gesture::Press,
                Command::new("core.card.focus", json!({ "card": null })),
            )
            .on(
                Gesture::DoublePress,
                Command::new("core.rename.begin", json!({"kind": "group", "id": id})),
            )
            .on(
                Gesture::Drag,
                Command::new("core.card.move", json!({ "card": id })),
            ),
    )
    .on_hold(draw.header_hold());
    // The field of a group name has the text size of the name, and its text starts where the text of the name started.
    let head = match crate::chrome::renamed(draw, "group", id) {
        true => head.renaming(crate::chrome::rename_field(draw, true)),
        false => head,
    };
    // The owner offers its choices after the name; stored choices that the Segmented cannot show draw none.
    let head = match draw.model.group_choices(id) {
        Some((choices, choice)) if choices.len() >= 2 && choices.contains(&choice) => {
            let presses: Vec<(String, Press)> = choices
                .iter()
                .map(|choice| {
                    let params = json!({"group": id, "choice": choice});
                    (choice.clone(), draw.press("core.group.choice", params))
                })
                .collect();
            head.choices(GroupChoices {
                choices: choices.into_iter().map(SharedString::from).collect(),
                choice: choice.into(),
                choose: Rc::new(move |chosen, window, cx| {
                    if let Some((_, press)) = presses.iter().find(|(choice, _)| *choice == *chosen)
                    {
                        press(window, cx);
                    }
                }),
            })
        }
        _ => head,
    };
    let space = draw
        .model
        .opened()
        .and_then(|project| Some((project.id.as_str(), project.active_space()?["id"].as_str()?)));
    let head =
        match space.and_then(|(project, space)| draw.model.group_activity(project, space, id)) {
            Some(activity) => head.activity(activity.to_string()),
            None => head,
        };
    // The body of the group clears the focus on a press, as the name did before its gestures (core.card.focus).
    let blur = || draw.press("core.card.focus", json!({ "card": null }));
    group_card(
        draw.binder,
        &draw.look,
        (id.to_string().into(), rect),
        blur(),
        (colors, frame),
        focus,
        head,
    )
}

/// card draws the content card id with its data at rect in the stage: the frame with the edge line and the radius of the theme, no
/// line and no radius at the seam, in the focus color of the ring for the focused card of the shown space while `focusInd` is
/// `border`, also at the seam ([focus](../../../docs/spec/groups.md#focus)), the head with the tabs of the card, whose active tab draws the focus border while the card is focused
/// ([card tabs](../../../docs/spec/example-model.md#card-tabs)), and its tools, with the space apps button in place of ≡ while
/// the card is fullscreen, the body, which shows the empty state of a card without tabs, its line and the add button that runs
/// `core.card.empty-add` ([empty card](../../../docs/spec/example-model.md#empty-card)), and the status line of its active tab. The card
/// reports mark, the rectangle of its focus mark in plane points, which the plane draws.
fn card(
    draw: &Draw,
    id: &str,
    data: &Value,
    rect: Bounds<Pixels>,
    (seam, fullscreen): (bool, bool),
    (tools, mark): (Vec<HeadTool>, Option<Bounds<Pixels>>),
    (sides, sidebars): (DrawnSides, &[DrawnSidebar]),
) -> impl IntoElement {
    let d = declarations();
    let p = draw.palette();
    let focused = draw
        .model
        .opened()
        .and_then(Project::active_space)
        .and_then(|space| space["layout"]["focusedId"].as_str());
    let ring = focused == Some(id) && draw.model.applied("focusInd").0 == "border";
    let frame = Frame::content(&p, seam, ring);
    let border = frame.border;
    let inner = (rect.size.width - border * 2.).max(px(0.));
    let active = card_data::active_tab(data);
    let active_id = active
        .as_ref()
        .and_then(|tab| tab["id"].as_str())
        // default: a card without an active tab has no active key.
        .unwrap_or_default();
    let activities = draw
        .model
        .window_activities()
        .map(|activities| activities.tabs)
        // silent: a layout that the derivation cannot read shows its error from the publication of the activities, and its tabs draw no
        // activity.
        .unwrap_or_default();
    // default: checkStoredTab (stored.go:357) does not require a text id, so a tab without one is keyed by the empty id.
    let tab_keys: Vec<String> = card_data::tabs_of(data)
        .iter()
        // default: checkStoredTab (stored.go:357) does not require a text id, so a tab without one is keyed by the empty id.
        .map(|tab| tab["id"].as_str().unwrap_or_default().to_string())
        .collect();
    // owned-held: a tab of a card of an owned group shows its close button only when it is closable
    // ([card tools](../../../docs/spec/example-model.md#card-tools)).
    let owned = draw
        .model
        .opened()
        .and_then(Project::active_space)
        .and_then(|space| in_owned_group(&space["layout"]["state"]["root"], id, false))
        // default: a card that the stored tree does not hold is a card of the person.
        .unwrap_or(false);
    // The tab row draws the tabs of the card without the tabs of its layers ([layers](../../../docs/spec/plugins.md#layers)).
    let tabs = card_data::drawn_tabs(data).into_iter().map(|tab| {
        // default: checkStoredTab (stored.go:357) does not require a text id, so a tab without one is keyed by the empty id.
        let key = tab["id"].as_str().unwrap_or_default().to_string();
        let closes = tab_close_shown(owned, tab["closable"] == true);
        let activity = activities
            .get(&key)
            .and_then(Value::as_str)
            .map(str::to_string);
        let name = card_data::tab_name(
            &tab,
            draw.model.tab_label(&key),
            draw.model.modified.contains(&key),
        );
        // While the permission is denied, the tooltip of a tab with a kept system notice ends with the denied line
        // ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
        let tip = draw.model.tab_tip(&key, &name);
        let chip = CardTab::new(draw.binder, key.clone(), name, draw.look)
            .tip(tip)
            .on(key == active_id)
            .activity(activity)
            .command(Command::new("core.tab.select", json!({"tab": key})))
            // A drag of the tab moves it, and its release completes core.tab.move with the target of the drop
            // ([moving and dropping](../../../docs/spec/groups.md#moving-and-dropping)).
            .drag_command(Command::new("core.tab.move", json!({"tab": key})))
            .on_hold(draw.tab_hold())
            .dragging(draw.model.dragging.as_ref().is_some_and(|drag| {
                drag.moved() && drag.tab.as_deref() == Some(key.as_str())
            }))
            .on_menu(draw.tab_menu(&key));
        match closes {
            true => chip.on_close(draw.press("core.tab.close", json!({"tab": key}))),
            false => chip,
        }
    });
    // The head draws the toggles of the overlays of the shown tab of a loaded plugin
    // ([tab overlays](../../../docs/spec/plugins.md#tab-overlays)).
    let overlays = draw
        .model
        .head_overlays(data)
        .map(|(tab, states)| {
            states
                .into_iter()
                .map(|overlay| {
                    let params =
                        json!({"tab": tab, "overlay": overlay.overlay, "shown": !overlay.shown});
                    OverlayToggle::new(
                        draw.binder,
                        format!("{tab}/{}", overlay.overlay),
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
    // The surface of the shown tab whose view stopped shows its failed state before the status text
    // ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)).
    let failed =
        (!active_id.is_empty() && draw.model.stopped_view(active_id).is_some()).then(|| {
            (
                active_id,
                draw.press("core.tab.reload", json!({ "tab": active_id })),
            )
        });
    // The status line shows the newest notice of the card that is not closed, and else the status text of the card.
    let status = match draw.model.card_line(id) {
        Some((line, entry)) => notice_line(draw, line, entry, data).into_any_element(),
        None => {
            // The content footer shows the footer of the active tab followed by the sides folded for lack of space
            // ([example model](../../../docs/spec/example-model.md#example-model)).
            let text = [
                status_text(draw.model, data),
                // default: a card with no folded sides has no folded text.
                sides.fold.clone().unwrap_or_default(),
            ]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
            card_status(draw.binder, &draw.look, text, p.muted, failed).into_any_element()
        }
    };
    let side_params = |side: &str| json!({"card": id, "side": side});
    let side_tools = sides
        .sides
        .iter()
        .map(|drawn| {
            let open = !drawn.folded;
            let tool = HeadTool {
                name: "core.card.sidebar.fold",
                command: "core.card.sidebar.toggle",
                status: drawn.side,
                icon: match drawn.side {
                    "top" => "panel-top",
                    "bottom" => "panel-bottom",
                    "left" => "panel-left",
                    _ => "panel-right",
                },
                title: format!(
                    "{} 사이드바 {}",
                    drawn.name,
                    if open { "접기" } else { "펼치기" }
                )
                .into(),
                enabled: true,
                pressed: Some(open),
                press: draw.press("core.card.sidebar.toggle", side_params(drawn.side)),
            };
            (SharedString::from(format!("{id}:{}", drawn.side)), tool)
        })
        .collect();
    // The set area of a side is its column without its border, and the band of its grip; a top or bottom side lies
    // between the left and the right side ([example model](../../../docs/spec/example-model.md#example-model)).
    let sidebar_look = SidebarLook::declared(&draw.frame);
    let (bw, divider) = (f32::from(p.bw), f32::from(d.length("divider")));
    let body_h =
        f32::from(rect.size.height) - 2. * f32::from(border) - f32::from(d.length("head-h"));
    let across = f32::from(inner)
        - sides
            .sides
            .iter()
            .filter(|drawn| matches!(drawn.side, "left" | "right"))
            .map(|drawn| drawn.extent as f32)
            .sum::<f32>();
    let columns: Vec<SideColumn> = sides
        .sides
        .iter()
        .map(|drawn| {
            let extent = drawn.extent as f32;
            let area = match drawn.side {
                // A side draws no status line, so its set takes the room of the side to the bottom edge of the card.
                "top" | "bottom" => (across, extent - bw - divider),
                _ => (extent - bw - divider, body_h),
            };
            let key = format!("{id}:{}", drawn.side);
            let set = sidebars
                .iter()
                .find(|sidebar| !sidebar.window && sidebar.sidebar == key)
                .and_then(|sidebar| {
                    section_set(draw, &sidebar_look, sidebar, area)
                        .map(IntoElement::into_any_element)
                });
            SideColumn::new(
                draw.binder,
                draw.look,
                (id.to_string(), drawn.side),
                (drawn.folded, drawn.auto),
                drawn.extent,
                (
                    draw.press("core.card.sidebar.toggle", side_params(drawn.side)),
                    draw.amount("core.card.sidebar.size", side_params(drawn.side), "size"),
                ),
                sides.limits,
            )
            .set(set)
        })
        .collect();
    // The body of the card draws at the effective factor of the card; the slot of the card keeps its rectangle.
    let content = draw.look.scaled(card_data::card_text_size(data) as f32);
    // A place of a window sidebar is no content card, so it shows no empty state. The active tab of a plugin with a surface shows its
    // surface through the native view element of the surface, whose id is the id of the tab, or the id of the tab overlay that the
    // tab shows in its seat ([tab overlays](../../../docs/spec/plugins.md#tab-overlays)); a tab whose stored params do not match the
    // declaration of its plugin shows the placeholder `params` and no view.
    let shown = active
        .as_ref()
        .filter(|tab| {
            let plugin = tab["plugin"].as_str();
            draw.model
                .plugins
                .iter()
                .any(|loaded| loaded.surface && Some(loaded.id.as_str()) == plugin)
                && draw.model.stored_params_problem(tab).is_none()
        })
        .map(|tab| draw.seat(&draw.model.seat_of(tab)).into_any_element());
    // The active tab of a plugin that the window did not load shows the placeholder of its reason, with the action button of the
    // reason when it has one. The reasons `unread` and `params` state a failure, so their card shows the state label (FAILED_PLACEHOLDER) without
    // an action, and the error display shows their line ([Model::show_placeholder_errors],
    // [plugins that are not loaded](../../../docs/spec/plugins.md#plugins-that-are-not-loaded)).
    let missing = active.as_ref().filter(|_| !is_place(id)).and_then(|tab| {
        let plugin = tab["plugin"].as_str()?;
        if draw.model.stored_params_problem(tab).is_some() {
            return Some(placeholder(&content, FAILED_PLACEHOLDER, None).into_any_element());
        }
        if draw.model.plugins.iter().any(|loaded| loaded.id == plugin) {
            return None;
        }
        let state = draw.model.placeholder(plugin);
        if state.reason == "unread" {
            return Some(placeholder(&content, FAILED_PLACEHOLDER, None).into_any_element());
        }
        let button = state.action.map(|(command, label)| {
            CardButton::new(
                draw.binder,
                "core.card.placeholder-action",
                label,
                plugin.to_string(),
                "",
                "",
                false,
                false,
                false,
                content.unframed(),
            )
            .on_press(draw.press(command, json!({ "plugin": plugin })))
            .into_any_element()
        });
        Some(placeholder(&content, state.line, button).into_any_element())
    });
    // A card whose every tab is a layer tab draws the empty state ([empty card](../../../docs/spec/example-model.md#empty-card)).
    let empty = empty_card_body(card_data::drawn_tabs(data).len(), fullscreen)
        .filter(|_| !is_place(id))
        .map(|state| {
            let button = CardButton::new(
                draw.binder,
                "core.card.empty-add",
                state.action,
                id.to_string(),
                // default: a card button without a title has an empty label.
                state.title.unwrap_or_default(),
                "",
                !state.enabled,
                false,
                false,
                content.unframed(),
            )
            .on_press(draw.press("core.card.empty-add", json!({ "card": id })));
            empty_state(&content, state.line, button).into_any_element()
        });
    card_place(
        draw.binder,
        (id.to_string(), rect),
        (
            draw.press("core.card.focus", json!({"card": id})),
            draw.press_card(id),
        ),
        (
            ring,
            mark,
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
                    .tab_list_tip(draw.model.tab_list_tip(&tab_keys, TAB_LIST))
                    .overlays(overlays)
                    .tools(tools)
                    .fullscreen(fullscreen)
                    .badge(
                        draw.model.card_badge(id).map(|badge| {
                            (badge.text.clone().into(), card_badge::tone(&badge.tone))
                        }),
                    )
                    .sides(side_tools)
                    .into_any_element(),
                    sided(
                        columns,
                        // The body is cardBody of the spec.
                        CardBody::new().children(empty.or(missing).or(shown)),
                        // The status line is cardStatus of the spec, named by its card.
                        CardStatus::new(
                            draw.binder,
                            "core.card.status",
                            id.to_string(),
                            d.length("foot-h"),
                            seam,
                            draw.look.unframed(),
                        )
                        .child(status),
                    )
                    .into_any_element(),
                ],
            ),
        ),
    )
}
