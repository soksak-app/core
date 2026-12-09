//! The gpuikit replay of the shared cases of the generic kinds (docs/spec/cases/spec-kinds.json): the surface resolves each spec to the
//! drawn tree of its case, an elapsed text gives the label of its case at each frame clock, the elapsed texts tick through one timer,
//! and a text area commits its draft on an Enter of no modifier and clears it after the commit. The page and
//! mygo replay the same file. A case of a row of its own (Each, Avatar, Column) resolves against a row that only the renderer gives,
//! so the drawn replay leaves it to the page and mygo.

use serde_json::{Map, Value, json};
use soksak_sok::ui_protocol::DEFAULT_UI_CAPS;
use soksak_workbench_gpuikit::spec_surface::{
    SpecClock, SpecDrawn, SpecListAnchor, SpecListHeights, SpecListMeasure, SpecSurface,
    spec_elapsed_label, spec_elapsed_label_at, spec_list_anchor, spec_list_measure, spec_list_rows,
    spec_stick_end, spec_suggest_side,
};

fn cases() -> Vec<Value> {
    let text = include_str!("../../../docs/spec/cases/spec-kinds.json");
    let file: Value = serde_json::from_str(text).unwrap();
    file["cases"].as_array().unwrap().clone()
}

/// surface mounts the spec of each and applies its state and lists.
fn surface(each: &Value) -> SpecSurface {
    let mut surface =
        SpecSurface::new("probe", "tab-1", &each["spec"].to_string(), DEFAULT_UI_CAPS).unwrap();
    let state = each.get("state").cloned().unwrap_or_else(|| json!({}));
    let lists = each.get("lists").cloned().unwrap_or_else(|| json!({}));
    surface.offer(
        "ui.state",
        json!({"surface": "tab-1", "revision": 1, "state": state, "lists": lists}),
        Box::new(|_| {}),
    );
    surface.frame();
    surface
}

fn holds(drawn: &SpecDrawn, want: &Value, at: &str) {
    assert_eq!(drawn.kind, want["kind"].as_str().unwrap(), "{at} kind");
    if let Some(expose) = want.get("expose").and_then(Value::as_str) {
        assert_eq!(drawn.expose, expose, "{at} expose");
    }
    if let Some(item) = want.get("item").and_then(Value::as_str) {
        assert_eq!(drawn.item, item, "{at} item");
    }
    let empty = Map::new();
    for (name, value) in want
        .get("props")
        .and_then(Value::as_object)
        .unwrap_or(&empty)
    {
        assert_eq!(
            drawn.props.get(name).unwrap_or(&Value::Null),
            value,
            "{at} props.{name}"
        );
    }
    let children = want
        .get("children")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    assert_eq!(drawn.children.len(), children.len(), "{at} children");
    for (i, child) in children.iter().enumerate() {
        holds(&drawn.children[i], child, &format!("{at}/{i}"));
    }
}

#[test]
fn the_surface_resolves_each_case_to_its_drawn_tree() {
    for each in cases() {
        let Some(want) = each.get("drawn").and_then(Value::as_array) else {
            continue;
        };
        if each.get("row").is_some() {
            continue;
        }
        let tree = surface(&each).tree();
        let name = each["name"].as_str().unwrap();
        assert_eq!(tree.len(), want.len(), "{name}");
        for (i, node) in want.iter().enumerate() {
            holds(&tree[i], node, name);
        }
    }
}

#[test]
fn a_text_area_commits_on_enter_of_no_modifier_and_clears_its_draft() {
    let each = cases()
        .into_iter()
        .find(|each| each["member"] == "TextArea.commit")
        .unwrap();
    let expose = each["spec"]["expose"].as_str().unwrap().to_string();
    for step in each["input"].as_array().unwrap() {
        let mut surface = surface(&each);
        surface.set_draft(&expose, "", step["draft"].as_str().unwrap());
        let key = step["key"].as_str().unwrap();
        let call = surface.commit_key(&expose, "", key, step["composing"] == true, false);
        if step["call"].is_null() {
            assert!(call.is_none(), "{key}");
        } else {
            let call = call.unwrap();
            assert_eq!(call.command, step["call"]["command"].as_str().unwrap());
            assert_eq!(Value::Object(call.params), step["call"]["params"]);
            surface.committed(&expose, "");
        }
        assert_eq!(
            surface.draft(&expose, ""),
            step["after"].as_str().unwrap(),
            "{key} after"
        );
    }
    let mut surface = surface(&each);
    surface.set_draft(&expose, "", "hello");
    assert!(
        surface
            .commit_key(&expose, "", "Enter", false, true)
            .is_none(),
        "an open suggestion list takes the Enter"
    );
}

#[test]
fn an_elapsed_text_gives_the_label_of_its_case_at_each_frame_clock() {
    for each in cases() {
        let Some(clock) = each.get("clock").and_then(Value::as_array) else {
            continue;
        };
        let tree = surface(&each).tree();
        let name = each["name"].as_str().unwrap();
        // A case of an offset reads the local time of that zone, minutes east of UTC; the host reads the zone of the system.
        let offset = each.get("offset").and_then(Value::as_i64);
        for tick in clock {
            let now = tick["now"].as_u64().unwrap();
            let (text, next) = match offset {
                Some(minutes) => spec_elapsed_label_at(&tree[0], now, &|_| minutes),
                None => spec_elapsed_label(&tree[0], now),
            };
            assert_eq!(text, tick["label"].as_str().unwrap(), "{name} at {now}");
            if let Some(want) = tick.get("next") {
                assert_eq!(next, want.as_u64(), "{name} next at {now}");
            }
        }
    }
}

#[test]
fn the_clock_arms_one_timer_at_the_earliest_next_change_and_none_after_it_fired() {
    let mut clock = SpecClock::default();
    assert!(clock.wants(7000), "the first change arms the timer");
    assert!(clock.wants(6500), "an earlier change arms it again");
    assert!(!clock.wants(7000), "a later change keeps it");
    clock.fired();
    assert!(clock.wants(7000), "after it fired, the next change arms it");
}

/// The suggestion list of a text area opens for a word that starts with @ and filters the rows of its list by the prefix of their name,
/// draws each row by its item, marks the first row, moves the mark with the arrows, closes on Escape, runs its command on Enter and on
/// the press of a row, applies the answer {text, caret} of the command and counts the caret in code points; it sits above where it fits.
#[test]
fn a_text_area_suggests_the_rows_of_a_list_for_a_word_that_starts_with_at() {
    let each = cases()
        .into_iter()
        .find(|each| each["member"] == "TextArea.suggest")
        .unwrap();
    let expose = each["spec"]["expose"].as_str().unwrap().to_string();
    let mut surface = surface(&each);
    surface.tree();
    for step in each["input"].as_array().unwrap() {
        let draft = step["draft"].as_str().unwrap();
        let caret = step["caret"].as_u64().unwrap() as usize;
        surface.set_draft(&expose, "", draft);
        let mut shown = surface.suggestions(&expose, "", caret);
        if let Some(drawn) = step.get("drawn").and_then(Value::as_array) {
            for (i, want) in drawn.iter().enumerate() {
                let want = want.as_array().unwrap();
                assert_eq!(shown.rows[i].nodes.len(), want.len(), "{draft} row {i}");
                for (j, node) in want.iter().enumerate() {
                    holds(&shown.rows[i].nodes[j], node, "suggest");
                }
            }
        }
        let key = step.get("key").and_then(Value::as_str);
        let pick = step.get("pick").and_then(Value::as_str);
        if key.is_some() || pick.is_some() {
            let call = match pick {
                Some(pick) => surface.suggest_pick(&expose, "", pick, caret),
                None => surface.suggest_key(&expose, "", key.unwrap(), caret),
            };
            match step.get("call") {
                Some(want) => {
                    let call = call.unwrap();
                    assert_eq!(call.command, want["command"].as_str().unwrap());
                    assert_eq!(Value::Object(call.params), want["params"]);
                }
                None => assert!(call.is_none(), "{draft} {key:?}"),
            }
            shown = surface.suggestions(&expose, "", caret);
        }
        let open: Vec<Value> = shown.rows.iter().map(|row| json!(row.key)).collect();
        assert_eq!(Value::Array(open), step["open"], "{draft} {key:?} open");
        if let Some(mark) = step.get("mark").and_then(Value::as_str) {
            assert_eq!(shown.mark.as_deref(), Some(mark), "{draft} {key:?} mark");
        }
        if let Some(answer) = step.get("answer") {
            assert_eq!(
                surface.suggested(&expose, "", answer),
                answer["caret"].as_u64().map(|caret| caret as usize),
                "answer caret"
            );
            assert_eq!(
                surface.draft(&expose, ""),
                answer["text"].as_str().unwrap(),
                "answer text"
            );
        }
    }
    for place in each["place"].as_array().unwrap() {
        let at = |value: &Value| value.as_f64().unwrap() as f32;
        assert_eq!(
            spec_suggest_side(
                at(&place["caret"]["top"]),
                at(&place["caret"]["bottom"]),
                at(&place["list"]),
                at(&place["window"])
            ),
            place["side"].as_str().unwrap(),
            "{place}"
        );
    }
}

/// number is the number of field of a measure of the case file.
fn number(value: &Value, field: &str) -> f32 {
    value[field].as_f64().unwrap() as f32
}

#[test]
fn a_drawn_list_names_its_list_and_keeps_the_end_only_while_its_view_was_there() {
    let each = cases()
        .into_iter()
        .find(|each| each["member"] == "List.stick")
        .unwrap();
    let mut surface = surface(&each);
    let drawn = surface.tree();
    let list = drawn[0].list.clone().unwrap();
    assert_eq!(
        (list.surface.as_str(), list.id.as_str(), list.stick.as_str()),
        ("tab-1", "lines", "end")
    );
    for step in each["view"].as_array().unwrap() {
        assert_eq!(
            spec_stick_end(&drawn[0], step["atEnd"].as_bool().unwrap()),
            step["atEndAfter"].as_bool().unwrap(),
            "{step}"
        );
    }
}

#[test]
fn a_windowed_list_asks_for_the_window_of_its_view_and_an_overscan_of_one_screen() {
    let each = cases()
        .into_iter()
        .find(|each| each["member"] == "List.virtual")
        .unwrap();
    let mut surface = surface(&each);
    for step in each["view"].as_array().unwrap() {
        surface.view(
            "lines",
            step["first"].as_u64().unwrap() as usize,
            step["visible"].as_u64().unwrap() as usize,
        );
        let rows = surface.frame().rows;
        let asked: Vec<Value> = rows
            .iter()
            .map(|row| json!({"list": row.list, "from": row.from, "count": row.count}))
            .collect();
        assert_eq!(asked, vec![step["ask"].clone()]);
    }
}

#[test]
fn a_list_measures_its_view_from_its_scroll_and_the_space_of_the_rows_it_does_not_draw() {
    let each = cases()
        .into_iter()
        .find(|each| each["member"] == "List.view")
        .unwrap();
    for step in each["measure"].as_array().unwrap() {
        let count = |field: &str| step[field].as_u64().unwrap() as usize;
        let view = spec_list_measure(&SpecListMeasure {
            from: count("from"),
            count: count("count"),
            length: count("length"),
            top: number(step, "top"),
            viewport: number(step, "viewport"),
            content: number(step, "content"),
            before: number(step, "before"),
            after: number(step, "after"),
        });
        let want = &step["want"];
        assert_eq!(
            (
                view.row,
                view.first,
                view.visible,
                view.at_end,
                view.before,
                view.after
            ),
            (
                number(want, "row"),
                want["first"].as_u64().unwrap() as usize,
                want["visible"].as_u64().unwrap() as usize,
                want["atEnd"].as_bool().unwrap(),
                number(want, "before"),
                number(want, "after"),
            ),
            "{step}"
        );
    }
}

#[test]
fn a_list_of_rows_of_their_own_heights_scrolls_the_sum_of_the_heights_and_keeps_its_end_row_whole()
{
    let each = cases()
        .into_iter()
        .find(|each| each["member"] == "List.heights")
        .unwrap();
    for step in each["rows"].as_array().unwrap() {
        let count = |field: &str| step[field].as_u64().unwrap() as usize;
        let heights: Vec<f32> = step["heights"]
            .as_array()
            .unwrap()
            .iter()
            .map(|height| height.as_f64().unwrap() as f32)
            .collect();
        let got = spec_list_rows(&SpecListHeights {
            heights: heights.clone(),
            from: count("from"),
            count: count("count"),
            top: number(step, "top"),
            viewport: number(step, "viewport"),
        });
        let want = &step["want"];
        assert_eq!(
            (
                got.estimate,
                got.content,
                got.before,
                got.after,
                got.first,
                got.visible,
                got.at_end,
                got.end_top
            ),
            (
                number(want, "estimate"),
                number(want, "content"),
                number(want, "before"),
                number(want, "after"),
                want["first"].as_u64().unwrap() as usize,
                want["visible"].as_u64().unwrap() as usize,
                want["atEnd"].as_bool().unwrap(),
                number(want, "endTop"),
            ),
            "{step}"
        );
    }
}

#[test]
fn a_list_keeps_its_first_visible_row_in_place_as_the_rows_above_it_measure_and_scrolls_to_its_end_when_stuck()
 {
    let each = cases()
        .into_iter()
        .find(|each| each["member"] == "List.anchor")
        .unwrap();
    for step in each["rows"].as_array().unwrap() {
        let floats = |field: &str| -> Vec<f32> {
            step[field]
                .as_array()
                .unwrap()
                .iter()
                .map(|height| height.as_f64().unwrap() as f32)
                .collect()
        };
        let count = |field: &str| step[field].as_u64().unwrap() as usize;
        let (heights, viewport) = (floats("heights"), number(step, "viewport"));
        let top = spec_list_anchor(&SpecListAnchor {
            old: floats("old"),
            heights: heights.clone(),
            from: count("from"),
            count: count("count"),
            top: number(step, "top"),
            viewport,
            stick: step["stick"].as_str().unwrap().to_string(),
        });
        let first = spec_list_rows(&SpecListHeights {
            heights,
            from: count("from"),
            count: count("count"),
            top,
            viewport,
        })
        .first;
        let want = &step["want"];
        assert_eq!(
            (top, first),
            (
                number(want, "top"),
                want["first"].as_u64().unwrap() as usize
            ),
            "{step}"
        );
    }
}
