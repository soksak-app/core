//! The project home of a window ([project home](../../../docs/spec/projects.md#project-home)): the launcher column with the start
//! line, the search field, the action buttons, the list of the projects that the search matches in their groups or the line that
//! stands in for them, and the key hint line, which the page composes from the home components.

use gpui_kit::{App, IntoElement, KeyBinding, Pixels};
use serde_json::{Value, json};

use crate::{
    components::Parts as _,
    components_controls::{Badge, ControlsButton, Tone, Variant},
    components_home::{
        HomeActionButton, HomeActions, HomeBrand, HomeCloneProgress, HomeEntry, HomeEntryHint,
        HomeEntryValue, HomeFoot, HomeFootCap, HomeFootKey, HomeFootLabel, HomeGroupTitle,
        HomeKeys, HomeList, HomeLogo, HomeLook, HomeNoResults, HomeProject, HomeQuestion,
        HomeRowPress, HomeRowState, HomeSearch, confirm_line, home_frame, home_key_bindings,
        is_git_address, project_line,
    },
    declarations::declarations,
    platform::MAC_KEYS,
    shell::{Draw, Project, Screen},
    shortcuts::{keystroke, shortcut_hint, shortcut_row},
};

/// key_rows returns the commands and the parameters of the rows of `shortcuts.json` whose keys the project home binds, in the order
/// of [`HomeKeys`]: ↑ runs `core.home.select {step: -1}`, ↓ runs `core.home.select {step: 1}`, Enter runs `core.home.open`, which
/// opens the selected row, and the key of `core.home.confirm {answer: ask}` asks to remove the selected row
/// ([project home](../../../docs/spec/projects.md#project-home)).
fn key_rows() -> [(&'static str, Value); 4] {
    [
        ("core.home.select", json!({"step": -1})),
        ("core.home.select", json!({"step": 1})),
        ("core.home.open", json!({})),
        ("core.home.confirm", json!({"answer": "ask"})),
    ]
}

/// key_bindings returns the key bindings of the project home, each with the key of its row of `shortcuts.json` as a keystroke of
/// GPUI. The declarations are part of the build, and a test presses each key, so an error is a defect of the build.
pub fn key_bindings(cx: &App) -> Vec<KeyBinding> {
    let table = declarations().shortcuts();
    let keys = key_rows().map(|(command, params)| {
        shortcut_row(table, command, &params)
            .and_then(|row| keystroke(command, &row.key, MAC_KEYS))
            // invariant: the built-in shortcuts.json, whose keys a test presses.
            .expect("shortcuts.json")
    });
    home_key_bindings(keys.each_ref().map(String::as_str), cx)
        // invariant: the built-in keys above, which a test binds.
        .expect("the keys of the project home")
}

/// home draws the project home of width by height, with the group titles and the rows of the list: the projects that the search
/// matches, the pinned projects under the title Pinned and the others under the title Recent, each group in the order of the
/// workspace, and a group without projects left out, with the selected row marked. A query that matches no project shows the line
/// of its form in place of the rows, and while a clone runs the last output line of git follows them
/// ([project home](../../../docs/spec/projects.md#project-home)).
pub fn home(draw: &Draw, width: Pixels, height: Pixels) -> impl IntoElement {
    let look = HomeLook::declared(&draw.look);
    let binder = draw.binder;
    let search = HomeSearch::new(binder, draw.fields.home_search.state(), draw.look)
        .key(shortcut_hint("core.home.search.focus"))
        .on_query(draw.input("core.home.search", "query"));
    let button = |name: &'static str, label: &str, icon: &str, primary: bool| {
        HomeActionButton::new(
            binder,
            name,
            label.to_string(),
            icon.to_string(),
            primary,
            look.frame,
        )
        .on_press(draw.press(name, json!({})))
    };
    let actions = HomeActions::new(look.frame).parts([
        button("core.home.add", "새 프로젝트", "plus", true),
        button("core.home.open-folder", "폴더 열기", "folder", false),
        button("core.home.import", "git 저장소 가져오기", "refresh", false),
    ]);
    let matching = draw.model.matching();
    let selected = draw.model.selected_row().map(|project| project.id.as_str());
    let mut rows = Vec::new();
    for (title, pinned) in [("고정", true), ("최근", false)] {
        let projects: Vec<&Project> = matching
            .iter()
            .copied()
            .filter(|project| project.pinned == pinned)
            .collect();
        if projects.is_empty() {
            continue;
        }
        rows.push(HomeGroupTitle::new(title, look.frame).into_any_element());
        for (index, project) in projects.into_iter().enumerate() {
            let state = HomeRowState {
                selected: selected == Some(project.id.as_str()),
                separated: index > 0,
            };
            rows.push(row(draw, &look, project, state).into_any_element());
        }
    }
    // A query that matches no project shows in place of the rows the row whose button opens a query that starts with `/` or `~` as
    // a project, the row whose button clones a git address, and otherwise the line that no project matches.
    let query = draw.model.query.trim();
    let primary = |name: &'static str, label: &str, command: &'static str, params| {
        ControlsButton::new(
            binder,
            name,
            label.to_string(),
            "",
            "",
            None,
            false,
            false,
            false,
            "primary",
            "md",
            draw.look.unframed(),
        )
        .on_press(draw.press(command, params))
    };
    if matching.is_empty() && !query.is_empty() {
        let line = if query.starts_with('/') || query.starts_with('~') {
            let open = primary(
                "core.home.path",
                "열기",
                "core.home.open-path",
                json!({"path": query}),
            );
            HomeEntry::new(look.frame)
                .part(HomeEntryHint::new("이 경로를 프로젝트로 연다:", look.frame))
                .part(HomeEntryValue::new(query.to_string(), look.frame))
                .part(open)
                .into_any_element()
        } else if is_git_address(query) {
            let clone = primary(
                "core.home.clone",
                "git 저장소 가져오기",
                "core.home.clone",
                json!({"address": query}),
            );
            HomeEntry::new(look.frame)
                .part(HomeEntryValue::new(query.to_string(), look.frame))
                .part(clone)
                .into_any_element()
        } else {
            HomeNoResults::new(format!("“{query}”와 맞는 프로젝트가 없다."), look.frame)
                .named(binder, "core.home.no-results")
                .into_any_element()
        };
        rows.push(line);
    }
    if let Some(line) = draw.model.clone_progress() {
        rows.push(
            HomeCloneProgress::new(line.to_string(), look.frame)
                .named(binder, "core.home.clone-progress")
                .into_any_element(),
        );
    }
    let list = rows.into_iter().fold(
        HomeList::new(binder, "core.home.list", "프로젝트", look.frame),
        |list, row| list.part(row),
    );
    let (confirm, settings) = (
        shortcut_hint("core.home.confirm"),
        shortcut_hint("core.settings.open"),
    );
    let pairs = [
        ("↑↓", "이동"),
        ("Enter", "열기"),
        (confirm.as_str(), "목록에서 빼기"),
        (settings.as_str(), "설정 · 플러그인"),
    ];
    let shown = pairs.iter().filter(|(key, _)| !key.is_empty());
    let keys = shown.fold(HomeFoot::new(look.frame), |foot, (key, label)| {
        foot.part(
            HomeFootKey::new(look.frame)
                .part(HomeFootCap::new(key.to_string(), look.frame))
                .part(HomeFootLabel::new(label.to_string(), look.frame)),
        )
    });
    let [previous, next, open, confirm] =
        key_rows().map(|(command, params)| draw.press(command, params));
    // The key of the removal holds only while a row is selected; without one the key stays with the search field.
    let bound = HomeKeys {
        previous,
        next,
        open,
        confirm: draw.model.selected_row().map(|_| confirm),
    };
    // The home hides on the work screen, as the page hides it under body[data-screen=workspace] (screenOfWindow of settings-chip.js).
    home_frame(
        f32::from(width),
        f32::from(height),
        draw.model.screen() != Screen::Home,
        &look,
        bound,
        [
            HomeBrand::new(look.frame)
                .part(HomeLogo::new("brand-logo", "soksak", look.frame))
                .part(HomeQuestion::new("어디서 시작할까?", look.frame))
                .into_any_element(),
            search.into_any_element(),
            actions.into_any_element(),
            list.into_any_element(),
            keys.into_any_element(),
        ],
    )
    .into_any_element()
}

/// row draws the row of project in its state: whether it is the selected row and whether it follows another row. A row in its
/// removal confirm state shows the question with the cancel and remove buttons, which answer `core.home.confirm` no and yes for the
/// project ([project home](../../../docs/spec/projects.md#project-home)).
fn row(draw: &Draw, look: &HomeLook, project: &Project, state: HomeRowState) -> impl IntoElement {
    if draw.model.confirming.as_deref() == Some(project.id.as_str()) {
        let answer = |label: &str, answer: &str, variant: Variant| {
            ControlsButton::new(
                draw.binder,
                "core.home.confirm",
                label.to_string(),
                format!("{}:{answer}", project.id),
                "",
                None,
                false,
                false,
                false,
                variant.name(),
                "md",
                draw.look.unframed(),
            )
            .on_press(draw.press(
                "core.home.confirm",
                json!({"project": project.id, "answer": answer}),
            ))
        };
        let buttons = [
            answer("취소", "no", Variant::Secondary),
            answer("빼기", "yes", Variant::Danger),
        ];
        return confirm_line(&project.title, state.separated, look, buttons).into_any_element();
    }
    let spaces = project.record["spaces"].as_array().map_or(0, Vec::len);
    let shown = HomeProject {
        id: project.id.clone().into(),
        title: project.title.clone().into(),
        root: project.root.clone().into(),
        pinned: project.pinned,
        spaces,
        day: "".into(),
        missing: draw.model.folder_error(&project.root).is_some(),
        broken: draw.model.preview_error(project).is_some(),
    };
    let press = HomeRowPress {
        open: draw.press("core.home.open", json!({"project": project.id})),
        pin: draw.press("core.home.pin", json!({"project": project.id})),
        remove: draw.press(
            "core.home.confirm",
            json!({"project": project.id, "answer": "ask"}),
        ),
    };
    let open = draw.model.open.contains(&project.id);
    let badge = open.then(|| Badge::new("열림", Tone::Acc, draw.look));
    project_line(draw.binder, &shown, state, look, &press, badge).into_any_element()
}
