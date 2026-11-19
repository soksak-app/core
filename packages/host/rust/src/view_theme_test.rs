//! The theme script of a view (docs/spec/native-surfaces.md#view-surfaces): the document-start script sets window.sokTheme to the
//! frozen theme value that the host holds at the creation of the view. The same cases run in the Go host.

use serde_json::json;

use super::theme_script;

// contract: view.theme.first-script
#[test]
fn the_theme_script_freezes_the_theme_value_for_the_first_page_script() {
    let theme = json!({"scheme": "dark", "tokens": {"surface": "#101010"}});
    assert_eq!(
        theme_script(&theme),
        r##"window.sokTheme = Object.freeze({"scheme":"dark","tokens":{"surface":"#101010"}});"##,
        "the script sets the frozen theme value"
    );
}

// The theme of setTheme carries the surfaces member, so a theme without it is refused with the text of the Go host
// (docs/spec/native-surfaces.md#view-surfaces).
// contract: view.theme.surfaces
#[test]
fn set_theme_refuses_a_theme_without_surfaces() {
    for (value, want) in [
        (
            json!({"scheme": "dark", "tokens": {}}),
            "argument theme.surfaces is missing",
        ),
        (
            json!({"scheme": "dark", "tokens": {}, "surfaces": {"tab-1": "#101010"}}),
            "argument theme.surfaces.tab-1 must be an object, not a string",
        ),
    ] {
        let error = crate::arguments::decode::<crate::theme::Theme>("theme", &value).err();
        assert_eq!(error.as_deref(), Some(want), "setTheme {value}");
    }
}

// A view receives the theme of its surface: the tokens of the window with the tokens that its card replaces, and a surface that no card
// gives a token receives the tokens of the window.
// contract: view.theme.surfaces
#[test]
fn the_theme_of_a_surface_replaces_the_tokens_of_its_card() {
    let theme: crate::theme::Theme = serde_json::from_value(json!({
        "scheme": "dark", "tokens": {"--bg": "#101117", "--card": "#191b24"}, "surfaces": {"tab-1": {"--card": "#242133"}}
    }))
    .expect("the theme decodes");
    for (surface, want) in [
        (
            "tab-1",
            r##"window.sokTheme = Object.freeze({"scheme":"dark","tokens":{"--bg":"#101117","--card":"#242133"}});"##,
        ),
        (
            "tab-2",
            r##"window.sokTheme = Object.freeze({"scheme":"dark","tokens":{"--bg":"#101117","--card":"#191b24"}});"##,
        ),
    ] {
        let value =
            serde_json::to_value(theme.for_surface(surface)).expect("the view theme serializes");
        assert_eq!(theme_script(&value), want, "theme script of {surface}");
    }
}

// A theme change posts the theme message only to the views whose theme changed.
// contract: view.theme.surfaces
#[test]
fn a_theme_change_names_only_the_views_whose_theme_changed() {
    let before: crate::theme::Theme = serde_json::from_value(
        json!({"scheme": "dark", "tokens": {"--card": "#191b24"}, "surfaces": {}}),
    )
    .expect("decodes");
    let after: crate::theme::Theme = serde_json::from_value(json!({
        "scheme": "dark", "tokens": {"--card": "#191b24"}, "surfaces": {"tab-1": {"--card": "#242133"}}
    }))
    .expect("decodes");
    let surfaces = ["tab-1".to_string(), "tab-2".to_string()];
    assert_eq!(
        crate::theme::changed_view_themes(&before, &after, &surfaces),
        vec!["tab-1".to_string()]
    );
    assert!(
        crate::theme::changed_view_themes(&after, &after, &surfaces).is_empty(),
        "the same theme names a view"
    );
}
