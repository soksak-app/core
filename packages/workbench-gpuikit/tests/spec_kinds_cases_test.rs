//! The gpuikit replay of the shared cases of the generic kinds (docs/spec/cases/spec-kinds.json): the surface resolves each spec to the
//! drawn tree of its case, an elapsed text gives the label of its case at each frame clock, the elapsed texts tick through one timer,
//! and a text area commits its draft on an Enter of no modifier and clears it after the commit. The page and
//! mygo replay the same file. A case of a row of its own (Each, Avatar, Column) resolves against a row that only the renderer gives,
//! so the drawn replay leaves it to the page and mygo.

use serde_json::{Map, Value, json};
use soksak_sok::ui_protocol::DEFAULT_UI_CAPS;
use soksak_workbench_gpuikit::spec_surface::{
    SpecClock, SpecDrawn, SpecSurface, spec_elapsed_label, spec_elapsed_label_at,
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
