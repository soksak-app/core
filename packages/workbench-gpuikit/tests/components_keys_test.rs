//! Each key of `shortcuts.json` pressed with the focus in each control of the component set that holds a key context of the gpui-base
//! key bindings reaches the root of the window, where the window runs its row, or runs the binding of the control, the same edit for
//! an edit key of the menu ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)).

use std::{cell::RefCell, rc::Rc};

use gpui_kit::{
    AnyElement, App, AppContext, Context, Div, Entity, FocusHandle, IntoElement, Render,
    ScrollHandle, TestAppContext, VisualTestContext, Window, base::input::InputState, div, px,
};
use soksak_workbench_gpuikit::{
    binder::Binder,
    components::{FontStack, FrameLook, Look, Palette, read_font_families},
    components_binder::Root,
    components_chrome::WindowRoot,
    components_controls::{ControlsSelect, Number, Search, SelectOption, Text},
    components_debug::{DebugHead, DebugStyle, DebugTitle, debug_pane, debug_view},
    declarations::declarations,
    platform::MAC_KEYS,
    shortcuts::keystroke,
};

/// Control is a control of the component set whose element holds a key context of gpui-base.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Control {
    /// Text is a text field, the key context `Input`.
    Text,
    /// Search is a search field, the key context `Input`.
    Search,
    /// Number is a number field, the key context `NumberInput` around `Input`.
    Number,
    /// Select is a closed select, the key context `Select`.
    Select,
    /// Dialog is the debug view, the key context `Dialog`, a layer above the window that holds the focus inside it.
    Dialog,
}

fn look() -> Look {
    Look {
        palette: Palette::declared("midnight", "dark").expect("the palette"),
        size: 13.,
    }
}

/// draw returns the element of control over input.
fn draw(
    control: Control,
    binder: &Rc<Binder>,
    input: &Entity<InputState>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    match control {
        Control::Text => Text::new(binder, "core.settings-tab.text", input, look())
            .key("name")
            .into_any_element(),
        Control::Search => {
            Search::new(binder, "core.settings-tab.find", input, look()).into_any_element()
        }
        Control::Number => Number::new(
            binder,
            "core.settings-tab.stepper",
            "core.settings-tab.step",
            input,
            (5, 0, 9),
            look(),
        )
        .key("gap")
        .into_any_element(),
        Control::Select => ControlsSelect::new(
            binder,
            "core.settings-tab.choice",
            "core.settings-tab.choice",
            "core.settings-tab.select-value",
            ["a", "b"]
                .into_iter()
                .map(|value| SelectOption {
                    value: value.into(),
                    text: value.into(),
                    hint: None,
                })
                .collect(),
            look().unframed(),
        )
        .item("pick")
        .now("a")
        .into_any_element(),
        Control::Dialog => {
            let style = DebugStyle::declared("midnight", "dark", 13.).expect("the debug style");
            let head = DebugHead::new(style.look.unframed())
                .part(DebugTitle::new("debug", style.look.unframed()))
                .part(div());
            let scroll = ScrollHandle::new();
            let pane = debug_pane(&style, &scroll, false, None::<Div>, div());
            debug_view(
                window,
                cx,
                binder,
                &style,
                "debug",
                Rc::new(|_, _| {}),
                head,
                pane,
            )
            .into_any_element()
        }
    }
}

/// Page is the root of a window, which records the keys that reach it, over one control.
struct Page {
    binder: Rc<Binder>,
    control: Control,
    input: Entity<InputState>,
    root: FocusHandle,
    reached: Rc<RefCell<Vec<String>>>,
}

impl Render for Page {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let reached = self.reached.clone();
        let look = FrameLook {
            palette: look().palette,
            size: 13.,
            frame: 1.,
        };
        let font = FontStack::read("system-ui").expect("the font stack");
        Root::new(self.binder.clone()).part(
            WindowRoot::new((px(400.), px(300.)), look, font)
                .on_key(&self.root, move |pressed, _, _, _| {
                    reached.borrow_mut().push(pressed.key.clone());
                    true
                })
                .part(draw(self.control, &self.binder, &self.input, window, cx)),
        )
    }
}

/// reaches opens a window of control, gives the control the keyboard, presses key and returns whether the key reached the root.
fn reaches(app: &mut TestAppContext, control: Control, key: &str) -> bool {
    reaches_after(app, control, "", key).0
}

/// reaches_after opens a window of control, gives the control the keyboard, sets the text of a text control to typed, presses key and returns
/// whether the key reached the root and the text of the input after the key.
fn reaches_after(
    app: &mut TestAppContext,
    control: Control,
    typed: &str,
    key: &str,
) -> (bool, String) {
    let binder = Rc::new(Binder::default());
    let reached = Rc::new(RefCell::new(Vec::new()));
    let (page, cx): (Entity<Page>, &mut VisualTestContext) = app.add_window_view({
        let reached = reached.clone();
        move |window, cx| Page {
            binder,
            control,
            input: cx.new(|cx| InputState::new(window, cx)),
            root: cx.focus_handle(),
            reached,
        }
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let binder = cx.update(|_, cx| page.read(cx).binder.clone());
    match control {
        Control::Select => {
            // A press opens the select and gives its list the keyboard; Escape closes it and gives the box the keyboard.
            let element = binder
                .tree()
                .into_iter()
                .find(|element| element.name == "core.settings-tab.choice")
                .expect("the box of the select");
            let press = element.press.expect("the press of the box");
            cx.update(|window, cx| press(window, cx));
            cx.run_until_parked();
            cx.update(|window, cx| window.draw(cx).clear(cx));
            cx.simulate_keystrokes("escape");
        }
        // The view gives its layer the keyboard when it is drawn.
        Control::Dialog => {}
        _ => {
            let input = cx.update(|_, cx| page.read(cx).input.clone());
            cx.update(|window, cx| input.update(cx, |input, cx| input.focus(window, cx)));
            // The root of the page takes each key that reaches it, a typed key too, so the field gets its text directly.
            cx.update(|window, cx| {
                input.update(cx, |input, cx| {
                    input.set_value(typed.to_string(), window, cx)
                })
            });
        }
    }
    cx.update(|window, cx| window.draw(cx).clear(cx));
    reached.borrow_mut().clear();
    cx.simulate_keystrokes(key);
    cx.run_until_parked();
    let reached = !reached.borrow().is_empty();
    let text = cx.update(|_, cx| page.read(cx).input.read(cx).value().to_string());
    cx.update(|window, _| window.remove_window());
    (reached, text)
}

/// EDITS are the edit roles of the menu, whose keys a text control runs as the same edit.
const EDITS: [&str; 6] = [
    "edit/undo",
    "edit/redo",
    "edit/cut",
    "edit/copy",
    "edit/paste",
    "edit/select-all",
];

/// HOME_ROWS is the reason of a key of a row that holds only on the project home or in the menu layer, whose launcher and layer
/// bind or take the key first and hold none of the controls.
const HOME_ROWS: &str = "the row holds only on the project home or in the menu layer, which hold none of these controls";

/// KEPT holds each key of a row that a control takes, other than the same edit, with the commands of the rows of the key and the
/// reason that the control keeps it: the row does not hold while the control has the keyboard, the control is the place of the
/// row, the control takes the key first as the focused element, or the control is a modal layer over the window.
const KEPT: [(Control, &str, &[&str], &str); 11] = [
    (
        Control::Text,
        "cmd+Backspace",
        &["core.home.confirm"],
        HOME_ROWS,
    ),
    (
        Control::Search,
        "cmd+Backspace",
        &["core.home.confirm"],
        HOME_ROWS,
    ),
    (
        Control::Number,
        "cmd+Backspace",
        &["core.home.confirm"],
        HOME_ROWS,
    ),
    (
        Control::Number,
        "ArrowUp",
        &["core.home.select", "core.picker.focus"],
        HOME_ROWS,
    ),
    (
        Control::Number,
        "ArrowDown",
        &["core.home.select", "core.picker.focus"],
        HOME_ROWS,
    ),
    (
        Control::Select,
        "ArrowUp",
        &["core.home.select", "core.picker.focus"],
        HOME_ROWS,
    ),
    (
        Control::Select,
        "ArrowDown",
        &["core.home.select", "core.picker.focus"],
        HOME_ROWS,
    ),
    (
        Control::Select,
        "Enter",
        &["core.rename.commit", "core.home.open"],
        "the rows hold in the rename field and on the project home, which hold no select",
    ),
    (
        Control::Select,
        " ",
        &["core.settings.change"],
        "the select is the settings picker of the row, whose binding chooses the option",
    ),
    (
        Control::Dialog,
        "Escape",
        &[
            "core.home.search",
            "core.rename.cancel",
            "core.picker.close",
            "core.toasts.list",
            "core.notices.toggle",
            "core.modal.dismiss",
        ],
        "the debug view is the modal layer above the window, and Escape closes the topmost layer before a row of the window under it",
    ),
    (
        Control::Dialog,
        "Enter",
        &["core.rename.commit", "core.home.open"],
        "the debug view is the modal layer above the window and keeps Enter, so no row of the window under it runs",
    ),
];

/// Each key of the rows of the workbench and of the native menu, pressed in each control, reaches the root of the window, unless the
/// control takes it: an edit key of the menu, for which the control runs the same edit, or a key that KEPT states with its reason.
#[test]
fn each_key_reaches_the_root_or_runs_the_same_edit_from_each_control() {
    let mut app = TestAppContext::single();
    app.update(|cx| {
        gpui_kit::init(cx);
        read_font_families(cx);
    });
    let mut kept: Vec<(Control, String, Vec<String>)> = Vec::new();
    for row in declarations()
        .shortcuts()
        .iter()
        .filter(|row| row.owner != "view")
        .filter(|row| {
            !row.menu
                .as_deref()
                .is_some_and(|menu| EDITS.contains(&menu))
        })
    {
        let key = keystroke(&row.command, &row.key, MAC_KEYS).expect("the keystroke");
        for control in [
            Control::Text,
            Control::Search,
            Control::Number,
            Control::Select,
            Control::Dialog,
        ] {
            if reaches(&mut app, control, &key) {
                continue;
            }
            match kept
                .iter_mut()
                .find(|(at, pressed, _)| *at == control && *pressed == row.key)
            {
                Some((_, _, commands)) => commands.push(row.command.clone()),
                None => kept.push((control, row.key.clone(), vec![row.command.clone()])),
            }
        }
    }
    let stated: Vec<(Control, String, Vec<String>)> = KEPT
        .iter()
        .map(|(control, key, commands, _)| {
            (
                *control,
                key.to_string(),
                commands.iter().map(|command| command.to_string()).collect(),
            )
        })
        .collect();
    let sorted = |mut list: Vec<(Control, String, Vec<String>)>| {
        list.sort_by(|a, b| format!("{a:?}").cmp(&format!("{b:?}")));
        list
    };
    assert_eq!(sorted(kept), sorted(stated));
}

/// A search field with a query keeps Escape and empties the query, as the field of the project home does; with an empty query it has no
/// use for the key and passes it to the root of the window, where the Escape rows of the toast list and of the notice center hold
/// ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)).
#[test]
fn a_search_field_keeps_escape_only_while_it_holds_a_query() {
    let mut app = TestAppContext::single();
    app.update(|cx| {
        gpui_kit::init(cx);
        read_font_families(cx);
    });
    assert_eq!(
        reaches_after(&mut app, Control::Search, "abc", "escape"),
        (false, String::new())
    );
    assert_eq!(
        reaches_after(&mut app, Control::Search, "", "escape"),
        (true, String::new())
    );
}
