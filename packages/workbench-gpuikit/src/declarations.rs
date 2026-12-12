//! The declarations of the workbench: the copies of `exposure.json`, `shortcuts.json` and `workbench.json` that the crate embeds, which
//! `make check-exposure` holds equal to their source ([workbench conformance](../../../docs/spec/host-parity.md#workbench-conformance),
//! rule 1). The reader keeps the declared statuses, commands and element names, the shortcut table and the values of `workbench.json`
//! that the components read. A declaration is part of the build, so a copy that does not parse or lacks a part is a defect of the build,
//! and the first read stops with the file and what it found; a value that a component reads and the declaration does not hold stops
//! with its name in the same way.

use std::{
    collections::{HashMap, HashSet},
    sync::OnceLock,
};

use gpui_kit::{Pixels, px};
use serde_json::{Map, Value};
use soksak_host::command_params::command_params_refusal;

/// The copy of the exposure declaration.
const EXPOSURE: &str = include_str!("exposure.json");

/// The copy of the shortcut table.
const SHORTCUTS: &str = include_str!("shortcuts.json");

/// The copy of the declaration of the workbench.
const WORKBENCH: &str = include_str!("workbench.json");

/// SURFACE_DOCUMENT names, by kind, the core entries of `exposure.json` that the view bridge registers in each surface document
/// ([surface documents](../../../docs/spec/exposure.md#surface-documents)): the start values of a view carry their declarations.
/// The surface entries in this list are the two statuses and two commands that every view document registers.
const SURFACE_DOCUMENT: [(&str, &[&str]); 3] = [
    ("status", &["core.surface.document", "core.surface.input"]),
    ("commands", &["core.surface.hit", "core.surface.clock"]),
    (
        "element",
        &[
            "core.modal.place", "core.modal.places", "core.modal.close",
            "core.layer.chip", "core.layer.move", "core.layer.resize", "core.layer.home", "core.layer.hide", "core.layer.off",
            "core.tab.overlay",
        ],
    ),
];

/// Shortcut is one row of the shortcut table.
#[derive(Clone, Debug, PartialEq)]
pub struct Shortcut {
    pub key: String,
    pub owner: String,
    pub command: String,
    /// menu is the menu item of the row, or None for a key without a menu item.
    pub menu: Option<String>,
    pub when: String,
    /// params are the parameters that the command of a workbench row gets, or None.
    pub params: Option<Map<String, Value>>,
}

/// Shadow is a declared shadow: its offset across and down, its blur in points and the alpha of its black.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    pub x: Pixels,
    pub y: Pixels,
    pub blur: Pixels,
    pub alpha: f32,
}

/// The shapes of a declared icon: lines stroked in the current color, a figure filled in the current color, or an image of its own
/// colors (F1987-6.9).
pub const ICON_SHAPES: [&str; 3] = ["stroke", "fill", "image"];

/// DeclaredIcon is a declared icon of workbench.json: its SVG elements, the box of their coordinates and its shape (F1987-6.9).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeclaredIcon<'a> {
    /// svg holds the SVG elements of the icon.
    pub svg: &'a str,
    /// view_box is the view box of the coordinates of the elements, four numbers.
    pub view_box: &'a str,
    /// shape is how the elements are drawn: one of ICON_SHAPES.
    pub shape: &'a str,
}

/// Declarations are the names and the values that the workbench reads from its declaration copies.
pub struct Declarations {
    statuses: HashSet<String>,
    /// commands holds the params schema of each declared command.
    commands: HashMap<String, Map<String, Value>>,
    elements: HashSet<String>,
    many: HashSet<String>,
    shortcuts: Vec<Shortcut>,
    chrome: Map<String, Value>,
    themes: Vec<Value>,
    icons: Map<String, Value>,
    /// icon_strokes holds the named stroke widths of an icon (`iconStrokes`), of which a place that draws an icon names one.
    icon_strokes: Map<String, Value>,
    /// card_tools holds the names of the card tools and the reasons of their refusals (`cardTools`).
    card_tools: Map<String, Value>,
    /// activities holds the names of the activities (`activities`), which an activity icon carries as its label and its tooltip.
    activities: Map<String, Value>,
    fonts: HashMap<String, String>,
    /// generic_fonts holds the family that `genericFonts` of `workbench.json` declares for each CSS generic family on the platform of
    /// the build, the family that WebKit draws for it there ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)).
    generic_fonts: HashMap<String, String>,
    /// theme_tokens are the names of the theme tokens that core sends to every view, in their order (`themeTokens`,
    /// [theme tokens](../../../docs/spec/settings.md#theme-tokens)).
    theme_tokens: Vec<String>,
    defaults: Map<String, Value>,
    /// settings holds the tables of the setting forms (`settings` without `defaults`): the choices, the switches, the orders, the
    /// ranges and the text size steps.
    settings: Map<String, Value>,
    /// languages are the ids of the languages of the application menu (`menuLanguages`).
    languages: Vec<String>,
    /// setting_keys are the keys of the core settings: the keys of the defaults and of the items of the settings pages.
    setting_keys: HashSet<String>,
    /// global are the keys of the setting items with the scope `global`, which a project does not override.
    global: HashSet<String>,
    settings_pages: Vec<Value>,
    settings_menu: Vec<Value>,
    /// category_labels holds the label of each plugin category by its name (`categoryLabels`), in the order of the declaration.
    category_labels: Vec<(String, String)>,
    /// surface_document holds, by kind, the entries of `exposure.json` that a surface document registers, in the order of the file.
    surface_document: Map<String, Value>,
    /// entries holds, by kind, every entry of `exposure.json` in the order of the file.
    entries: Map<String, Value>,
    /// scale holds the rules of the scale (`scale`), from which [Declarations::scale_steps] gives the steps
    /// ([the scale](../../../docs/spec/host-parity.md#the-scale)).
    scale: Map<String, Value>,
}

/// declarations returns the declarations of the embedded copies.
pub fn declarations() -> &'static Declarations {
    static DECLARATIONS: OnceLock<Declarations> = OnceLock::new();
    DECLARATIONS.get_or_init(
        || match Declarations::parse(EXPOSURE, SHORTCUTS, WORKBENCH) {
            Ok(declarations) => declarations,
            // invariant: the built-in declarations, which a test parses; a failure is a defect of the build.
            Err(error) => panic!("{error}"),
        },
    )
}

/// object returns the member name of the object of file as an object.
fn object(
    file: &str,
    root: &mut Map<String, Value>,
    name: &str,
) -> Result<Map<String, Value>, String> {
    match root.remove(name) {
        Some(Value::Object(object)) => Ok(object),
        Some(other) => Err(format!("{file}: {name} is {other}, not an object")),
        None => Err(format!("{file} declares no {name}")),
    }
}

/// list returns the member name of the object of file as a list.
fn list(file: &str, root: &mut Map<String, Value>, name: &str) -> Result<Vec<Value>, String> {
    match root.remove(name) {
        Some(Value::Array(list)) => Ok(list),
        Some(other) => Err(format!("{file}: {name} is {other}, not a list")),
        None => Err(format!("{file} declares no {name}")),
    }
}

/// text returns the member name of entry, an entry of the list where of file, as a text.
fn text(file: &str, where_: &str, entry: &Value, name: &str) -> Result<String, String> {
    match entry.get(name) {
        Some(Value::String(text)) => Ok(text.clone()),
        Some(other) => Err(format!(
            "{file}: {name} of an entry of {where_} is {other}, not a text"
        )),
        None => Err(format!(
            "{file}: an entry of {where_} has no {name}: {entry}"
        )),
    }
}

/// PLATFORM is the name of the platform of the build in `genericFonts`, the operating system names of Go (`darwin`, `linux`,
/// `windows`), which every host of the workbench shares.
const PLATFORM: &str = match std::env::consts::OS.as_bytes() {
    b"macos" => "darwin",
    _ => std::env::consts::OS,
};

/// generic_fonts returns the table of the platform of the build from genericFonts, the table of `workbench.json` that names the
/// family of each CSS generic family for each platform; a platform that it does not name has an empty table.
fn generic_fonts(mut table: Map<String, Value>) -> Result<HashMap<String, String>, String> {
    let Some(platform) = table.remove(PLATFORM) else {
        return Ok(HashMap::new());
    };
    let Value::Object(families) = platform else {
        return Err(format!(
            "workbench.json: genericFonts.{PLATFORM} is {platform}, not an object"
        ));
    };
    families
        .into_iter()
        .map(|(generic, family)| match family {
            Value::String(family) => Ok((generic, family)),
            other => Err(format!(
                "workbench.json: genericFonts.{PLATFORM}.{generic} is {other}, not a text"
            )),
        })
        .collect()
}

/// root returns the text of file as an object.
fn root(file: &str, source: &str) -> Result<Map<String, Value>, String> {
    match serde_json::from_str(source).map_err(|error| format!("{file}: {error}"))? {
        Value::Object(root) => Ok(root),
        other => Err(format!("{file} is {other}, not an object")),
    }
}

impl Declarations {
    /// parse reads the texts of the three declaration files.
    pub fn parse(exposure: &str, shortcuts: &str, workbench: &str) -> Result<Self, String> {
        let mut exposes = object(
            "exposure.json",
            &mut root("exposure.json", exposure)?,
            "exposes",
        )?;
        type Names = (
            HashSet<String>,
            HashSet<String>,
            HashMap<String, Map<String, Value>>,
        );
        let mut surface_document = Map::new();
        let mut entries_of = Map::new();
        let mut names = |kind: &str| -> Result<Names, String> {
            let entries = list("exposure.json", &mut exposes, kind)?;
            let mut names = HashSet::new();
            let mut many = HashSet::new();
            let mut params = HashMap::new();
            for entry in &entries {
                let name = text("exposure.json", kind, entry, "name")?;
                if kind == "commands" {
                    match entry.get("params") {
                        Some(Value::Object(schema)) => {
                            params.insert(name.clone(), schema.clone());
                        }
                        other => {
                            return Err(format!(
                                "exposure.json: params of commands {name} is {other:?}, not an object"
                            ));
                        }
                    }
                }
                match entry.get("many") {
                    None | Some(Value::Bool(false)) => {}
                    Some(Value::Bool(true)) => {
                        many.insert(name.clone());
                    }
                    Some(other) => {
                        return Err(format!(
                            "exposure.json: many of {kind} {name} is {other}, not a boolean"
                        ));
                    }
                }
                if !names.insert(name.clone()) {
                    return Err(format!("exposure.json declares {kind} {name} twice"));
                }
            }
            entries_of.insert(kind.to_string(), Value::Array(entries.clone()));
            surface_document.insert(kind.to_string(), Value::Array(entries));
            Ok((names, many, params))
        };
        let (statuses, ..) = names("status")?;
        let (_, _, commands) = names("commands")?;
        let (elements, many, _) = names("element")?;
        // Each kind keeps the entries that a surface document registers, which the declaration must hold.
        for (kind, registered) in SURFACE_DOCUMENT {
            let entries = surface_document
                .get_mut(kind)
                .and_then(Value::as_array_mut)
                .ok_or_else(|| format!("exposure.json declares no {kind}"))?;
            entries.retain(|entry| registered.iter().any(|name| entry["name"] == *name));
            if let Some(name) = registered
                .iter()
                .find(|name| !entries.iter().any(|entry| entry["name"] == **name))
            {
                return Err(format!(
                    "exposure.json declares no {kind} {name}, which a surface document registers"
                ));
            }
        }
        let shortcuts = list(
            "shortcuts.json",
            &mut root("shortcuts.json", shortcuts)?,
            "shortcuts",
        )?
        .iter()
        .map(|row| {
            let field = |name: &str| text("shortcuts.json", "shortcuts", row, name);
            let params = match row.get("params") {
                None => None,
                Some(Value::Object(params)) => Some(params.clone()),
                Some(other) => {
                    return Err(format!(
                        "shortcuts.json: params of the key {} is {other}, not an object",
                        field("key")?
                    ));
                }
            };
            Ok(Shortcut {
                key: field("key")?,
                owner: field("owner")?,
                command: field("command")?,
                menu: match row.get("menu") {
                    Some(Value::Null) => None,
                    _ => Some(field("menu")?),
                },
                when: field("when")?,
                params,
            })
        })
        .collect::<Result<_, String>>()?;
        let mut workbench = root("workbench.json", workbench)?;
        let fonts = list("workbench.json", &mut workbench, "fonts")?
            .iter()
            .map(|font| {
                Ok((
                    text("workbench.json", "fonts", font, "id")?,
                    text("workbench.json", "fonts", font, "stack")?,
                ))
            })
            .collect::<Result<_, String>>()?;
        let generic_fonts = generic_fonts(object("workbench.json", &mut workbench, "genericFonts")?)?;
        let theme_tokens = list("workbench.json", &mut workbench, "themeTokens")?
            .into_iter()
            .map(|name| match name {
                Value::String(name) => Ok(name),
                other => Err(format!(
                    "workbench.json: themeTokens holds {other}, not a text"
                )),
            })
            .collect::<Result<_, String>>()?;
        let mut chrome = object("workbench.json", &mut workbench, "chrome")?;
        let scale = object("workbench.json", &mut workbench, "scale")?;
        Self::steps_of_scale(&scale, 13., 10.)?;
        // A space step of the scale does not follow the text size or the radius, so a reader of a chrome length reads it by its name
        // ([the scale](../../../docs/spec/host-parity.md#the-scale)).
        let unit = scale
            .get("unit")
            .and_then(Value::as_f64)
            .ok_or_else(|| "workbench.json: scale declares no unit".to_string())?;
        for k in scale
            .get("space")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_f64)
        {
            chrome.insert(format!("u-{k}"), Value::String(format!("{}px", k * unit)));
        }
        // A mix step and an alpha step do not follow the text size or the radius either: a mix is a percent and an alpha a share of one,
        // so a reader of a chrome share reads a mix by its name and a reader of a chrome number an alpha by its name.
        for (kind, suffix) in [("mix", "%"), ("alpha", "")] {
            for (at, value) in scale
                .get(kind)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_f64)
                .enumerate()
            {
                chrome.insert(
                    format!("{kind}-{}", at + 1),
                    Value::String(format!("{value}{suffix}")),
                );
            }
        }
        let themes = list("workbench.json", &mut workbench, "themes")?;
        let icons = object("workbench.json", &mut workbench, "icons")?;
        // Each declared icon holds its elements, a box of four numbers and one of the shapes; another declaration is refused.
        for (name, icon) in &icons {
            let text = |key: &str| icon.get(key).and_then(Value::as_str);
            let boxed = text("box").is_some_and(|view_box| {
                let numbers: Vec<&str> = view_box.split_whitespace().collect();
                numbers.len() == 4 && numbers.iter().all(|number| number.parse::<f32>().is_ok())
            });
            if text("svg").is_none()
                || !boxed
                || !text("shape").is_some_and(|shape| ICON_SHAPES.contains(&shape))
            {
                return Err(format!(
                    "workbench.json: the icon {name} is no svg, box of four numbers and shape of {}",
                    ICON_SHAPES.join(", ")
                ));
            }
        }
        let icon_strokes = object("workbench.json", &mut workbench, "iconStrokes")?;
        // Each named stroke of an icon is a positive number; another declaration is refused.
        for (name, stroke) in &icon_strokes {
            if !stroke
                .as_str()
                // silent: a stroke that is no positive number is refused on the next line.
                .and_then(|stroke| stroke.parse::<f32>().ok())
                .is_some_and(|stroke| stroke > 0.)
            {
                return Err(format!(
                    "workbench.json: the icon stroke {name} is {stroke}, not a positive number"
                ));
            }
        }
        let card_tools = object("workbench.json", &mut workbench, "cardTools")?;
        let activities = object("workbench.json", &mut workbench, "activities")?;
        let mut settings = object("workbench.json", &mut workbench, "settings")?;
        let defaults = object("workbench.json", &mut settings, "defaults")?;
        let languages = list("workbench.json", &mut workbench, "menuLanguages")?
            .iter()
            .map(|language| text("workbench.json", "menuLanguages", language, "id"))
            .collect::<Result<_, String>>()?;
        let settings_pages = list("workbench.json", &mut workbench, "settingsPages")?;
        let mut setting_keys: HashSet<String> = defaults.keys().cloned().collect();
        let mut global = HashSet::new();
        for item in settings_pages
            .iter()
            .flat_map(|page| page["sections"].as_array().into_iter().flatten())
            .flat_map(|section| section["items"].as_array().into_iter().flatten())
        {
            let Some(key) = item.get("key").and_then(Value::as_str) else {
                continue;
            };
            setting_keys.insert(key.to_string());
            if item.get("scope").and_then(Value::as_str) == Some("global") {
                global.insert(key.to_string());
            }
        }
        let mut declared = Self {
            statuses,
            commands,
            elements,
            many,
            shortcuts,
            chrome,
            scale,
            themes,
            icons,
            icon_strokes,
            card_tools,
            activities,
            fonts,
            generic_fonts,
            theme_tokens,
            defaults,
            settings,
            languages,
            setting_keys,
            global,
            settings_pages,
            settings_menu: list("workbench.json", &mut workbench, "settingsMenu")?,
            category_labels: object("workbench.json", &mut workbench, "categoryLabels")?
                .into_iter()
                .map(|(name, label)| match label {
                    Value::String(label) => Ok((name, label)),
                    other => Err(format!(
                        "workbench.json: categoryLabels.{name} is {other}, not a text"
                    )),
                })
                .collect::<Result<_, String>>()?,
            surface_document,
            entries: entries_of,
        };
        declared.shape_defaults()?;
        Ok(declared)
    }

    /// shape_defaults adds the defaults of the shape settings `gap`, `radius`, `font` and `size`: the shape of the default theme
    /// ([values](../../../docs/spec/settings.md#values)).
    fn shape_defaults(&mut self) -> Result<(), String> {
        let theme = self
            .defaults
            .get("theme")
            .and_then(Value::as_str)
            .ok_or("workbench.json: settings.defaults.theme is no text")?
            .to_string();
        let shape = self.theme_shape_settings(&theme)?;
        self.defaults.extend(shape);
        Ok(())
    }

    /// theme_shape_settings returns the values of the shape settings `gap`, `radius`, `font` and `size` that the shape of the theme
    /// theme declares, the values that `core.settings.theme` writes ([values](../../../docs/spec/settings.md#values)). A length of the
    /// shape is a whole number of px, as the integer ranges of these settings take it.
    pub fn theme_shape_settings(&self, theme: &str) -> Result<Map<String, Value>, String> {
        let mut settings = Map::new();
        for (key, shape) in [("gap", "gap"), ("radius", "r"), ("size", "size")] {
            let text = self.theme_shape_value(theme, shape)?;
            let length = text
                .as_str()
                .and_then(|text| text.strip_suffix("px"))
                // silent: a number that is no whole length is refused below with the shape.
                .and_then(|number| number.parse::<u64>().ok())
                .ok_or_else(|| {
                    format!(
                        "workbench.json: theme {theme} shape {shape} is {text}, not a whole length in px"
                    )
                })?;
            settings.insert(key.to_string(), Value::from(length));
        }
        let font = self.theme_shape_value(theme, "font")?.clone();
        settings.insert("font".to_string(), font);
        Ok(settings)
    }

    /// is_status, is_command and is_element return whether name is a declared status, command or element name.
    pub fn is_status(&self, name: &str) -> bool {
        self.statuses.contains(name)
    }

    /// statuses returns the declared status names in their order.
    pub fn statuses(&self) -> Vec<&str> {
        let mut names: Vec<&str> = self.statuses.iter().map(String::as_str).collect();
        names.sort_unstable();
        names
    }

    pub fn is_command(&self, name: &str) -> bool {
        self.commands.contains_key(name)
    }

    /// params_refusal returns the refusal of params, the parameters of a run of the command name, by the declared params schema of
    /// the command, or None when the command may run ([command parameters](../../../docs/spec/exposure.md#command-parameters)): a
    /// command that the declaration does not hold, params that are no object, and then the refusal of the member names, of the
    /// required members and of the schema, with the texts of the page, which the endpoint of the Rust host refuses a host command
    /// with.
    pub fn params_refusal(&self, name: &str, params: &Value) -> Option<String> {
        let Some(schema) = self.commands.get(name) else {
            return Some(format!("command {name} is not registered"));
        };
        let Value::Object(params) = params else {
            return Some(format!("command.run for {name} requires params"));
        };
        command_params_refusal(name, schema, params)
    }

    /// is_inert returns whether the declaration of the command name carries `inert`: its effect lands on the workbench behind an open
    /// dialog, so the window refuses its run while it shows a dialog or a modal
    /// ([dialogs](../../../docs/spec/plugins.md#dialogs)).
    pub fn is_inert(&self, name: &str) -> bool {
        self.entries("commands")
            .iter()
            .any(|entry| entry["name"] == name && entry["inert"] == true)
    }

    pub fn is_element(&self, name: &str) -> bool {
        self.elements.contains(name)
    }

    /// entries returns every declared entry of the kind kind (`status`, `commands` or `element`) in the order of `exposure.json`.
    pub fn entries(&self, kind: &str) -> &[Value] {
        self.entries
            .get(kind)
            .and_then(Value::as_array)
            .map_or(&[], Vec::as_slice)
    }

    /// surface_document returns the declared entries of the kind kind (`status`, `commands` or `element`) that the view bridge
    /// registers in each surface document, in the order of `exposure.json`
    /// ([surface documents](../../../docs/spec/exposure.md#surface-documents)).
    pub fn surface_document(&self, kind: &str) -> &[Value] {
        self.surface_document
            .get(kind)
            .and_then(Value::as_array)
            .map_or(&[], Vec::as_slice)
    }

    /// is_many returns whether the element name is declared `many`: a name that several elements of a window carry at once.
    pub fn is_many(&self, name: &str) -> bool {
        self.many.contains(name)
    }

    /// defaults returns the declared defaults of the core settings (`settings.defaults` and the shape of the default theme) in the
    /// order of the declaration.
    pub fn defaults(&self) -> &Map<String, Value> {
        &self.defaults
    }

    /// default returns the declared default of the setting key (`settings.defaults`).
    pub fn default(&self, key: &str) -> &Value {
        match self.defaults.get(key) {
            Some(value) => value,
            None => missed(
                format!("workbench.json declares no default of the setting {key}"),
                &Value::Null,
            ),
        }
    }

    /// is_setting returns whether key is a core setting: a key of the defaults or of an item of the settings pages.
    pub fn is_setting(&self, key: &str) -> bool {
        self.setting_keys.contains(key)
    }

    /// is_global returns whether key is a global setting, the key of an item with the scope `global`.
    pub fn is_global(&self, key: &str) -> bool {
        self.global.contains(key)
    }

    /// is_switch returns whether the setting key is a switch, whose value is a boolean (`settings.switches`).
    pub fn is_switch(&self, key: &str) -> bool {
        let Some(switches) = self.settings["switches"].as_array() else {
            return missed(
                "workbench.json: settings.switches is no list".to_string(),
                false,
            );
        };
        switches.iter().any(|switch| switch == key)
    }

    /// setting_choices returns the values that the setting key takes when it is one of a list: the declared choices, the text size
    /// steps of `textSize`, the themes of `theme`, the fonts of `font` and `auto` with the menu languages of `language`.
    pub fn setting_choices(&self, key: &str) -> Option<Vec<Value>> {
        let named = |list: &[Value], member: &str| -> Vec<Value> {
            list.iter().map(|entry| entry[member].clone()).collect()
        };
        match key {
            "textSize" => self.settings["textSteps"].as_array().cloned(),
            "theme" => Some(named(&self.themes, "name")),
            "font" => {
                let mut ids: Vec<&String> = self.fonts.keys().collect();
                ids.sort();
                Some(ids.into_iter().map(|id| Value::from(id.as_str())).collect())
            }
            "language" => Some(
                std::iter::once("auto")
                    .chain(self.languages.iter().map(String::as_str))
                    .map(Value::from)
                    .collect(),
            ),
            _ => self.settings["choices"]
                .get(key)
                .and_then(Value::as_array)
                .cloned(),
        }
    }

    /// setting_sides returns the sides of every declared order (`settings.orders`), the switches of the window sides, in the order of
    /// the declaration.
    pub fn setting_sides(&self) -> Vec<String> {
        let Some(orders) = self.settings["orders"].as_object() else {
            return missed(
                "workbench.json: settings.orders is no object".to_string(),
                Vec::new(),
            );
        };
        orders
            .values()
            .flat_map(|sides| {
                let Some(sides) = sides.as_array() else {
                    return missed(
                        "workbench.json: an order of settings.orders is no list".to_string(),
                        Vec::new(),
                    );
                };
                sides
                    .iter()
                    .filter_map(|side| match side.as_str() {
                        Some(side) => Some(side.to_string()),
                        None => missed(
                            "workbench.json: a side of settings.orders is no text".to_string(),
                            None,
                        ),
                    })
                    .collect()
            })
            .collect()
    }

    /// setting_order returns the sides of the setting key when it is an order of them (`settings.orders`).
    pub fn setting_order(&self, key: &str) -> Option<&Vec<Value>> {
        self.settings["orders"].get(key).and_then(Value::as_array)
    }

    /// setting_range returns the least and the greatest integer of the setting key when it is an integer of a range: the shape and
    /// layout ranges, `memorySaverDelay` and `problemToastDismissSeconds`.
    pub fn setting_range(&self, key: &str) -> Option<(f64, f64)> {
        let range = self.settings["shapeRanges"]
            .get(key)
            .or_else(|| self.settings["layoutRanges"].get(key))
            .or_else(|| match key {
                "memorySaverDelay" | "problemToastDismissSeconds" => self.settings.get(key),
                _ => None,
            })?;
        match (range[0].as_f64(), range[1].as_f64()) {
            (Some(low), Some(high)) => Some((low, high)),
            _ => missed(
                format!(
                    "workbench.json: the range of the setting {key} is {range}, not two numbers"
                ),
                None,
            ),
        }
    }

    /// settings_pages returns the declared pages of the settings tab (`settingsPages`).
    pub fn settings_pages(&self) -> &[Value] {
        &self.settings_pages
    }

    /// category_label returns the label of the plugin category name, or the name for a category without a label
    /// ([installed](../../../docs/spec/settings.md#installed)).
    pub fn category_label<'a>(&'a self, name: &'a str) -> &'a str {
        self.category_labels
            .iter()
            .find(|(known, _)| known == name)
            .map_or(name, |(_, label)| label.as_str())
    }

    /// category_names returns the names of the plugin categories of `categoryLabels` in the order of the declaration, the order of the
    /// chips of Browse ([browse](../../../docs/spec/settings.md#browse)).
    pub fn category_names(&self) -> impl Iterator<Item = String> + '_ {
        self.category_labels.iter().map(|(name, _)| name.clone())
    }

    /// settings_menu returns the declared groups of the menu of the settings tab (`settingsMenu`).
    pub fn settings_menu(&self) -> &[Value] {
        &self.settings_menu
    }

    /// shortcuts returns the shortcut table.
    pub fn shortcuts(&self) -> &[Shortcut] {
        &self.shortcuts
    }

    /// token returns the text of the chrome token name.
    pub fn token(&self, name: &str) -> &str {
        match self.chrome.get(name) {
            Some(Value::String(text)) => text,
            Some(other) => missed(
                format!("workbench.json: chrome token {name} is {other}, not a text"),
                "",
            ),
            None => missed(
                format!("workbench.json declares no chrome token {name}"),
                "",
            ),
        }
    }

    /// chrome_number returns the chrome token name as a plain number or a length in px without its unit, or None for a name that
    /// the declarations hold no such token for, so a reader that falls back on a miss does not panic.
    pub fn chrome_number(&self, name: &str) -> Option<f32> {
        let text = self.chrome.get(name)?.as_str()?;
        // default: a plain number has no px unit; a token that is no number is None, as documented.
        text.strip_suffix("px").unwrap_or(text).parse().ok()
    }

    /// number returns the chrome token name as a number: a length in points without its unit `px`, or a plain number such as an
    /// opacity or a weight.
    pub fn number(&self, name: &str) -> f32 {
        let text = self.token(name);
        // default: a token without the unit px is a plain number, such as an opacity or a weight.
        let number = text.strip_suffix("px").unwrap_or(text);
        match number.parse() {
            Ok(number) => number,
            // A missing token queued its error already; a token of another form queues its own.
            Err(_) if text.is_empty() => 0.,
            Err(_) => missed(
                format!(
                    "workbench.json: chrome token {name} is {text:?}, not a number or a length in px"
                ),
                0.,
            ),
        }
    }

    /// unit returns the number of the chrome token name, which ends with the unit unit, such as `vh`.
    pub fn unit(&self, name: &str, unit: &str) -> f32 {
        let text = self.token(name);
        match text.strip_suffix(unit).map(str::parse) {
            Some(Ok(number)) => number,
            _ if text.is_empty() => 0.,
            _ => missed(
                format!(
                    "workbench.json: chrome token {name} is {text:?}, not a number of the unit {unit}"
                ),
                0.,
            ),
        }
    }

    /// scale_steps returns the steps of the scale of the declarations at the text size and the radius in points, by
    /// [Declarations::steps_of_scale]. The declarations refused a scale that it refuses when they were read; a refusal here gives no
    /// steps and queues its error once, so each step then draws 0.
    pub fn scale_steps(&self, size: f32, radius: f32) -> HashMap<String, f32> {
        Self::steps_of_scale(&self.scale, size, radius)
            // default: none is substituted; a refused scale panics with its refusal.
            .unwrap_or_else(|refusal| panic!("{refusal}"))
    }

    /// steps_of_scale returns the steps of scale at the text size and the radius in points, by the names of scaleOf of
    /// packages/workbench/scale.js: u-k, r-k, size-<text>, line-<text>, line-loose-<text>, mix-k, alpha-k, weight-<name>,
    /// ratio-<name>, w-<role> and bp-<role> ([the scale](../../../docs/spec/host-parity.md#the-scale)). A width or a breakpoint
    /// that is no multiple of the role step is refused, by the first in the order of the names, with the message of scaleOf.
    pub fn steps_of_scale(
        scale: &Map<String, Value>,
        size: f32,
        radius: f32,
    ) -> Result<HashMap<String, f32>, String> {
        let number = |value: &Value, what: &str| {
            value
                .as_f64()
                // default: none is substituted; a scale value that is no number panics.
                .unwrap_or_else(|| panic!("workbench.json: scale {what} is {value}, not a number"))
        };
        let numbers = |key: &str| -> Vec<f64> {
            match scale.get(key) {
                Some(Value::Array(items)) => items.iter().map(|item| number(item, key)).collect(),
                other => missed(
                    format!("workbench.json: scale {key} is {other:?}, not a list"),
                    Vec::new(),
                ),
            }
        };
        let named = |value: Option<&Value>, key: &str| -> Vec<(String, f64)> {
            match value {
                Some(Value::Object(items)) => items
                    .iter()
                    .map(|(name, item)| (name.clone(), number(item, key)))
                    .collect(),
                other => missed(
                    format!("workbench.json: scale {key} is {other:?}, not an object"),
                    Vec::new(),
                ),
            }
        };
        // round_to rounds value to a multiple of step, after an error of the floating point below 1e-9 is dropped.
        let round_to = |value: f64, step: f64, round: fn(f64) -> f64| {
            round((value / step * 1e9).round() / 1e9) * step
        };
        let unit = number(&scale["unit"], "unit");
        let line = number(&scale["line"], "line");
        // The loose line is not rounded, so it follows the text size exactly.
        let loose = number(&scale["loose"], "loose");
        let text = &scale["text"];
        let (ratio, half) = (
            number(&text["ratio"], "text ratio"),
            number(&text["round"], "text round"),
        );
        let mut steps = HashMap::new();
        for k in numbers("space") {
            steps.insert(format!("u-{k}"), (k * unit) as f32);
        }
        for k in numbers("inset") {
            steps.insert(
                format!("r-{k}"),
                (f64::from(radius) - k * unit).max(0.) as f32,
            );
        }
        for (name, n) in named(text.get("steps"), "text steps") {
            let text_size = round_to(f64::from(size) * ratio.powf(n), half, f64::round);
            steps.insert(format!("size-{name}"), text_size as f32);
            steps.insert(
                format!("line-{name}"),
                round_to(text_size * line, unit, f64::ceil) as f32,
            );
            steps.insert(
                format!("line-loose-{name}"),
                (text_size * loose).round() as f32,
            );
        }
        for (at, value) in numbers("mix").into_iter().enumerate() {
            steps.insert(format!("mix-{}", at + 1), value as f32);
        }
        for (at, value) in numbers("alpha").into_iter().enumerate() {
            steps.insert(format!("alpha-{}", at + 1), value as f32);
        }
        for (name, value) in named(scale.get("weight"), "weight") {
            steps.insert(format!("weight-{name}"), value as f32);
        }
        for (name, value) in named(scale.get("ratio"), "ratio") {
            steps.insert(format!("ratio-{name}"), value as f32);
        }
        let role_step = number(&scale["roleStep"], "roleStep") * unit;
        let mut refused = Vec::new();
        for (kind, prefix) in [("width", "w"), ("breakpoint", "bp")] {
            for (role, value) in named(scale.get(kind), kind) {
                if value <= 0. || value % role_step != 0. {
                    refused.push(format!(
                        "workbench.json: scale {kind} {role} {value} is no multiple of {role_step}"
                    ));
                }
                steps.insert(format!("{prefix}-{role}"), value as f32);
            }
        }
        // A design width is a width that the design draws exactly where a width of the role step would change the drawn control, as the
        // step of a Stepper (26); it is a w-<role> outside the role step, of a name that no width of the role step takes.
        let widths = named(scale.get("width"), "width");
        let designed = match scale.get("designWidth") {
            None => Vec::new(),
            some => named(some, "designWidth"),
        };
        for (role, value) in designed {
            if widths.iter().any(|(name, _)| *name == role) {
                refused.push(format!(
                    "workbench.json: scale design width {role} is a width of the role step too"
                ));
            } else if value <= 0. {
                refused.push(format!(
                    "workbench.json: scale design width {role} {value} is no length"
                ));
            }
            steps.insert(format!("w-{role}"), value as f32);
        }
        refused.sort();
        match refused.into_iter().next() {
            Some(refusal) => Err(refusal),
            None => Ok(steps),
        }
    }

    /// length returns the chrome token name, a length in points.
    pub fn length(&self, name: &str) -> Pixels {
        let text = self.token(name);
        if text.is_empty() {
            return px(0.);
        }
        if !text.ends_with("px") {
            return missed(
                format!("workbench.json: chrome token {name} is {text:?}, not a length in px"),
                px(0.),
            );
        }
        px(self.number(name))
    }

    /// share returns the chrome token name, a percentage such as `28%`, as a share from 0 to 1.
    pub fn share(&self, name: &str) -> f32 {
        let text = self.token(name);
        let percent: f32 = match text.strip_suffix('%').map(str::parse) {
            Some(Ok(percent)) => percent,
            _ if text.is_empty() => 0.,
            _ => missed(
                format!("workbench.json: chrome token {name} is {text:?}, not a percentage"),
                0.,
            ),
        };
        percent / 100.
    }

    /// lengths returns the chrome token name, a CSS box of one to four lengths in px, as its top, right, bottom and left edge. A
    /// length of zero may omit its unit, as CSS allows (CSS Values and Units, lengths), so `0 9px` is a box.
    pub fn lengths(&self, name: &str) -> [Pixels; 4] {
        let text = self.token(name);
        let lengths: Vec<Pixels> = text
            .split_whitespace()
            .map(|length| match length {
                "0" => px(0.),
                _ => match length.strip_suffix("px").map(str::parse::<f32>) {
                    Some(Ok(number)) => px(number),
                    _ => missed(
                        format!(
                            "workbench.json: chrome token {name} is {text:?}, not lengths in px"
                        ),
                        px(0.),
                    ),
                },
            })
            .collect();
        match lengths[..] {
            [all] => [all, all, all, all],
            [y, x] => [y, x, y, x],
            [top, x, bottom] => [top, x, bottom, x],
            [top, right, bottom, left] => [top, right, bottom, left],
            _ if text.is_empty() => [px(0.); 4],
            _ => missed(
                format!("workbench.json: chrome token {name} is {text:?}, not one to four lengths"),
                [px(0.); 4],
            ),
        }
    }

    /// shadow returns the shadow of the chrome tokens `<prefix>-y`, `<prefix>-blur` and `<prefix>-alpha`, and `<prefix>-x` when across
    /// is true; a shadow that the design draws straight down declares no x token and has the offset 0 across.
    pub fn shadow(&self, prefix: &str, across: bool) -> Shadow {
        Shadow {
            x: if across {
                self.length(&format!("{prefix}-x"))
            } else {
                px(0.)
            },
            y: self.length(&format!("{prefix}-y")),
            blur: self.length(&format!("{prefix}-blur")),
            alpha: self.number(&format!("{prefix}-alpha")),
        }
    }

    /// rgba returns the chrome token name, a color in the notation `#rrggbb` or `#rrggbbaa`, as its channels red, green, blue and alpha
    /// in one number.
    pub fn rgba(&self, name: &str) -> u32 {
        let text = self.token(name);
        match rgba(text) {
            Ok(rgba) => rgba,
            // A missing token draws transparent, the channels 0.
            Err(_) if text.is_empty() => 0,
            Err(error) => missed(format!("workbench.json: chrome token {name}: {error}"), 0),
        }
    }

    /// font_id returns the declared font id id as the declaration holds it, which lives as long as the declaration, or the error that
    /// names an id that the declaration does not hold.
    pub fn font_id(&self, id: &str) -> Result<&str, String> {
        self.fonts
            .get_key_value(id)
            .map(|(key, _)| key.as_str())
            .ok_or_else(|| format!("workbench.json declares no font {id}"))
    }

    /// generic_font returns the family that the declaration names for the CSS generic family generic on the platform of the build, or
    /// None where it names none.
    pub fn generic_font(&self, generic: &str) -> Option<&str> {
        self.generic_fonts.get(generic).map(String::as_str)
    }

    /// is_generic_font reports whether family is a family that the declaration names for a generic family on the platform of the
    /// build, which the platform holds, as WebKit draws it there.
    pub fn is_generic_font(&self, family: &str) -> bool {
        self.generic_fonts.values().any(|declared| declared == family)
    }

    /// font_stack returns the font stack of the declared font id.
    pub fn font_stack(&self, id: &str) -> &str {
        match self.fonts.get(id) {
            Some(stack) => stack,
            None => missed(format!("workbench.json declares no font {id}"), "system-ui"),
        }
    }

    /// declared_icon returns the declared icon name: its SVG elements, the box of their coordinates and its shape, which belong to
    /// the coordinates of the icon and not to a place that draws it (F1987-6.9).
    pub fn declared_icon(&self, name: &str) -> DeclaredIcon<'_> {
        // A missing icon is blank on the box of the design icons, drawn with lines.
        let blank = DeclaredIcon {
            svg: "",
            view_box: "0 0 16 16",
            shape: "stroke",
        };
        let Some(icon) = self.icons.get(name) else {
            return missed(format!("workbench.json declares no icon {name}"), blank);
        };
        let field = |key: &str, fallback: &'static str| match icon.get(key) {
            Some(Value::String(text)) => text.as_str(),
            _ => missed(
                format!("workbench.json: icon {name} has no text {key}"),
                fallback,
            ),
        };
        DeclaredIcon {
            svg: field("svg", blank.svg),
            view_box: field("box", blank.view_box),
            shape: field("shape", blank.shape),
        }
    }

    /// icon_stroke returns the declared stroke width name of `iconStrokes`, which a place that draws an icon names, since the width of
    /// its lines depends on the size at which the place draws the icon (F1987-6.9). A name that is not declared is refused.
    pub fn icon_stroke(&self, name: &str) -> &str {
        match self.icon_strokes.get(name) {
            Some(Value::String(stroke)) => stroke,
            _ => missed(
                format!("workbench.json declares no icon stroke {name}"),
                "1",
            ),
        }
    }

    /// theme_tokens returns the names of the theme tokens that core sends to every view, in the order of `themeTokens`.
    pub fn theme_tokens(&self) -> &[String] {
        &self.theme_tokens
    }

    /// theme_text returns the declared text of the color token of the theme theme in the color scheme mode, `dark` or `light`, as
    /// `workbench.json` writes it, the value that the page workbench sends as a theme token.
    pub fn theme_text(&self, theme: &str, mode: &str, token: &str) -> Result<&str, String> {
        self.theme(theme)?
            .get(mode)
            .and_then(|colors| colors.get(token))
            .and_then(Value::as_str)
            .ok_or_else(|| {
                format!("workbench.json: theme {theme} has no color {token} in {mode} mode")
            })
    }

    /// icon returns the SVG elements of the declared icon name.
    pub fn icon(&self, name: &str) -> &str {
        self.declared_icon(name).svg
    }

    /// card_tool returns the text name of `cardTools`: the name of a card tool or the reason of a refusal
    /// ([card tools](../../../docs/spec/example-model.md#card-tools)).
    pub fn card_tool(&self, name: &str) -> &str {
        match self.card_tools.get(name) {
            Some(Value::String(text)) => text,
            Some(other) => missed(
                format!("workbench.json: cardTools {name} is {other}, not a text"),
                "",
            ),
            None => missed(format!("workbench.json declares no cardTools {name}"), ""),
        }
    }

    /// activity_name returns the name of the activity activity of `activities`
    /// ([drawing](../../../docs/spec/activity.md#drawing)).
    pub fn activity_name(&self, activity: &str) -> &str {
        match self.activities.get(activity) {
            Some(Value::String(name)) => name,
            Some(other) => missed(
                format!("workbench.json: activities {activity} is {other}, not a text"),
                "",
            ),
            None => missed(
                format!("workbench.json declares no activities {activity}"),
                "",
            ),
        }
    }

    /// card_minimum_width returns the minimum width of a content card in points, the width at which the head keeps the grab width of
    /// its active tab in the menu stage ([minimum size](../../../docs/spec/groups.md#minimum-size)): two borders of the widest card
    /// border of the declared themes, two head paddings `card-head-pad`, the lead of the head (the accent dot of `u-3`, the head
    /// gap after it and ≡ of `card-button`), two head gaps `card-head-gap`, ⋯ of `card-button` and `tab-grab-w`, as `minimumCardWidth`
    /// of the page sums them.
    pub fn card_minimum_width(&self) -> Result<f64, String> {
        let border = self
            .themes
            .iter()
            .map(|theme| {
                let name = theme
                    .get("name")
                    .and_then(Value::as_str)
                    .ok_or("workbench.json: a theme has no name")?;
                self.theme_shape(name, "bw")
            })
            .try_fold(None, |widest: Option<f32>, border| {
                border.map(|border| Some(widest.map_or(border, |widest| widest.max(border))))
            })?
            .ok_or("workbench.json declares no theme, so no card border width")?;
        let length = |name: &str| f64::from(self.number(name));
        let lead = length("u-3") + length("card-head-gap") + length("card-button");
        Ok(2. * f64::from(border)
            + 2. * length("card-head-pad")
            + lead
            + 2. * length("card-head-gap")
            + length("card-button")
            + length("tab-grab-w"))
    }

    /// has_icon_stroke returns whether name is a named stroke of `iconStrokes`.
    pub fn has_icon_stroke(&self, name: &str) -> bool {
        self.icon_strokes.contains_key(name)
    }

    /// has_token returns whether name is a chrome token of a text.
    pub fn has_token(&self, name: &str) -> bool {
        matches!(self.chrome.get(name), Some(Value::String(_)))
    }

    /// has_icon returns whether name is a declared icon.
    pub fn has_icon(&self, name: &str) -> bool {
        self.icons.contains_key(name)
    }

    /// icon_names returns the names of the declared icons in the order of the declaration.
    pub fn icon_names(&self) -> impl Iterator<Item = &str> {
        self.icons.keys().map(String::as_str)
    }

    /// themes returns the theme catalog of `workbench.json` in its order, which `core.themes` reports.
    pub fn themes(&self) -> &[Value] {
        &self.themes
    }

    /// theme returns the declared theme name.
    fn theme(&self, name: &str) -> Result<&Value, String> {
        self.themes
            .iter()
            .find(|theme| theme.get("name").and_then(Value::as_str) == Some(name))
            .ok_or_else(|| format!("workbench.json declares no theme {name}"))
    }

    /// theme_color returns the color token of the theme theme in the color scheme mode, `dark` or `light`, as its channels red, green,
    /// blue and alpha in one number.
    pub fn theme_color(&self, theme: &str, mode: &str, token: &str) -> Result<u32, String> {
        if mode != "dark" && mode != "light" {
            return Err(format!(
                "the color scheme {mode:?} is neither dark nor light"
            ));
        }
        let colors = self
            .theme(theme)?
            .get(mode)
            .and_then(Value::as_object)
            .ok_or_else(|| format!("workbench.json: theme {theme} declares no mode {mode}"))?;
        let text = colors.get(token).and_then(Value::as_str).ok_or_else(|| {
            format!("workbench.json: theme {theme} has no color {token} in {mode} mode")
        })?;
        rgba(text).map_err(|error| format!("workbench.json: theme {theme} {mode} {token}: {error}"))
    }

    /// theme_shape_value returns the declared value name of the shape of the theme theme, a length or a font id.
    pub fn theme_shape_value(&self, theme: &str, name: &str) -> Result<&Value, String> {
        self.theme(theme)?
            .get("shape")
            .and_then(|shape| shape.get(name))
            .ok_or_else(|| format!("workbench.json: theme {theme} declares no shape {name}"))
    }

    /// theme_shape returns the length name of the shape of the theme theme in points.
    pub fn theme_shape(&self, theme: &str, name: &str) -> Result<f32, String> {
        let text = self
            .theme(theme)?
            .get("shape")
            .and_then(|shape| shape.get(name))
            .and_then(Value::as_str)
            .ok_or_else(|| format!("workbench.json: theme {theme} declares no shape {name}"))?;
        text.strip_suffix("px")
            // silent: a number that is no length is refused below with the shape.
            .and_then(|number| number.parse::<f32>().ok())
            .ok_or_else(|| {
                format!(
                    "workbench.json: theme {theme} shape {name} is {text:?}, not a length in px"
                )
            })
    }
}

/// rgba reads a color in the notation `#rrggbb` or `#rrggbbaa` as its channels red, green, blue and alpha in one number.
pub fn rgba(text: &str) -> Result<u32, String> {
    let value = text
        .strip_prefix('#')
        .filter(|digits| digits.len() == 6 || digits.len() == 8)
        // silent: digits that are no hexadecimal number are refused below with the color.
        .and_then(|digits| u32::from_str_radix(digits, 16).ok())
        .ok_or_else(|| format!("{text:?} is not a color #rrggbb or #rrggbbaa"))?;
    Ok(if text.len() == 7 {
        (value << 8) | 0xff
    } else {
        value
    })
}

/// missed queues the error text of a lookup that the declarations cannot answer, once, and returns the neutral fallback, so a missing
/// or malformed token never stops a frame: a length, a step and a number fall back to 0, a color to transparent and a text to empty
/// ([gpuikit component set](../../../docs/spec/hosts.md#gpuikit-component-set)).
fn missed<T>(text: String, fallback: T) -> T {
    crate::components::draw_error(text);
    fallback
}
