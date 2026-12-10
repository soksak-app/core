//! The SetupStatus component decides the rows, the summary and the actions of the agent group from the setup parts and draws the row
//! of a part at the measures of its look ([agents](../../../docs/spec/settings.md#agents)).

#[path = "support/frame.rs"]
mod frame;

use frame::{draw, find, rect};
use gpui_kit::{IntoElement, ParentElement, Styled, div, px};
use soksak_workbench_gpuikit::{
    components_settings::SettingsPane,
    components_setup::{SetupAction, SetupPart, setup_row, setup_state_tone, setup_status},
    declarations::declarations,
};

fn part(kind: &str, state: &str, reason: &str, enabled: Option<bool>) -> SetupPart {
    SetupPart {
        part: kind.into(),
        file: format!("/{kind}"),
        state: state.into(),
        reason: reason.into(),
        enabled,
        error: if state == "error" {
            "read failed".into()
        } else {
            String::new()
        },
    }
}

#[test]
fn the_state_badge_tone_of_a_setup_part() {
    let cases = [
        ("ready part", "ok", false, None, "ok"),
        ("differing part", "missing", false, None, "warn"),
        ("absent part", "missing", true, None, "err"),
        ("failed part", "error", false, None, "err"),
        ("switched-off path", "missing", true, Some(false), "neutral"),
    ];
    for (name, state, absent, enabled, want) in cases {
        assert_eq!(setup_state_tone(state, absent, enabled), want, "{name}");
    }
}

#[test]
fn each_part_has_its_row_with_the_state_label_and_action_of_the_contract() {
    let status = setup_status(&[
        part("path", "ok", "", Some(true)),
        part("skill", "missing", "skill differs", None),
        part("mcp", "missing", "absent", None),
        part("hook", "error", "", None),
    ])
    .expect("the parts are known");
    let rows: Vec<_> = status
        .rows
        .iter()
        .map(|row| {
            (
                row.key.as_str(),
                row.name,
                row.state.as_str(),
                row.tone,
                row.action.clone(),
                row.absent,
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            (
                "setup:path:/path",
                "명령 경로",
                "설치됨",
                "ok",
                Some(SetupAction::Change {
                    label: "끄기",
                    enabled: false
                }),
                false
            ),
            (
                "setup:skill:/skill",
                "스킬",
                "다름",
                "warn",
                Some(SetupAction::Install {
                    label: "고치기",
                    parts: vec!["skill".into()]
                }),
                false
            ),
            (
                "setup:mcp:/mcp",
                "MCP 등록",
                "없음",
                "err",
                Some(SetupAction::Install {
                    label: "설치",
                    parts: vec!["mcp".into()]
                }),
                true
            ),
            ("setup:hook:/hook", "훅", "오류", "err", None, false),
        ]
    );
    assert_eq!(status.rows[3].error.as_deref(), Some("read failed"));
    assert_eq!(status.summary, "4개 중 2개가 다름");
    assert_eq!(
        (status.summary_tone, status.summary_icon),
        ("warn", Some("badge-warn"))
    );
    assert_eq!(status.install_kinds, ["skill", "mcp"]);
}

#[test]
fn a_switched_off_path_is_neutral_and_offers_to_switch_it_on() {
    let status =
        setup_status(&[part("path", "missing", "absent", Some(false))]).expect("the part is known");
    let row = &status.rows[0];
    assert_eq!(
        (row.state.as_str(), row.tone, row.absent),
        ("사용 안 함", "neutral", false)
    );
    assert_eq!(
        row.action,
        Some(SetupAction::Change {
            label: "켜기",
            enabled: true
        })
    );
    assert!(
        status.install_kinds.is_empty(),
        "the install-all button is disabled without a skill or mcp part"
    );
}

#[test]
fn every_part_ok_shows_all_installed() {
    let status = setup_status(&[part("skill", "ok", "", None), part("mcp", "ok", "", None)])
        .expect("the parts are known");
    assert_eq!(
        (status.summary.as_str(), status.summary_tone),
        ("모두 설치됨", "ok")
    );
    assert!(status.install_kinds.is_empty());
}

#[test]
fn a_part_of_an_unknown_kind_or_state_is_refused_with_its_name() {
    assert_eq!(
        setup_status(&[part("daemon", "ok", "", None)]),
        Err("setupState: unknown setup part \"daemon\"".to_string())
    );
    assert_eq!(
        setup_status(&[part("hook", "stale", "", None)]),
        Err("setupState: unknown state \"stale\" of the part hook".to_string())
    );
}

#[test]
fn the_row_of_a_part_holds_its_control_area_at_the_control_width() {
    let pane = SettingsPane::declared("midnight", "dark", declarations().number("text-base"))
        .expect("the declaration holds the pane");
    let row_min_h = pane.row_min_h();
    let (binder, _cx) = draw(move |binder| {
        div()
            .w(px(500.))
            .child(setup_row(
                binder,
                "/skill",
                &pane,
                vec![div().flex_grow_1().h(px(20.)).into_any_element()],
                None::<gpui_kit::Div>,
                Some(div().w(px(40.)).h(px(24.))),
            ))
            .into_any_element()
    });
    let row = find(&binder, "core.settings-tab.status-row", 0);
    assert_eq!(row.role, None);
    assert_eq!(rect(&row).size.width, px(500.));
    assert!(
        rect(&row).size.height >= row_min_h,
        "the row is {:?} high, below the least row height {row_min_h:?}",
        rect(&row).size.height
    );
}
