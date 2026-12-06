//! The settings that the loaded plugins declare ([settings declarations](../../../docs/spec/plugins.md#settings-declarations)): each
//! keyed item of the settings pages of a plugin.json declares the setting `<plugin id>.<key>` in the value form that its component
//! fixes, with the rules and the messages of `settingDeclarations` of `@soksak/plugin-api` and of `validateValue` of the settings of the
//! page, which read the same declarations. No crate of the workbench reads the settings pages of plugin.json, so the reading is written
//! here.

use std::collections::HashSet;

use serde_json::{Map, Value};

use crate::declarations::declarations;
use crate::plugins::{LoadedPlugin, is_plugin_id};
use crate::settings_values::{boolean_text, is_order, number_text};

/// VALUE_MAX is the most UTF-16 units of an address or a folder value, as the page counts the length of a text.
const VALUE_MAX: usize = 2048;

/// Form is the value form of a plugin setting, which the component of its item fixes.
#[derive(Clone, Debug, PartialEq)]
pub enum Form {
    /// Boolean is the form of a Toggle.
    Boolean,
    /// Enum is the form of a Segmented or a Select: one of the declared values.
    Enum(Vec<String>),
    /// Order is the form of an Order: the four sides of a window, each once.
    Order,
    /// Integer is the form of a Number or a Slider: an integer from the least to the greatest.
    Integer(f64, f64),
    /// Text is the form of a Text of kind text: a text of 1 to the most UTF-16 units.
    Text(usize),
    /// Address is the form of a Text of kind address: empty, or an http or https address.
    Address,
    /// Folder is the form of a Folder: an absolute path or a path that starts with `~/`.
    Folder,
    /// Plugin is the form of an item with a category: the id of a loaded plugin of the category.
    Plugin(String),
    /// Secret is the form of a Text of kind secret, whose value the keychain holds and no settings file stores, with its consumer,
    /// the one plugin that may read the value.
    Secret(String),
}

/// PluginSetting is a setting that a loaded plugin declares: its key `<plugin id>.<key>`, its form and its default, the value of the
/// environment declaration or the declared default; a setting of the form Plugin without either takes the one loaded plugin of its
/// category, and no value when the window loaded none or more than one.
#[derive(Clone, Debug, PartialEq)]
pub struct PluginSetting {
    pub key: String,
    pub form: Form,
    pub default: Value,
}

impl PluginSetting {
    /// check returns the error of value as the value of the setting, or none for a value of its form.
    pub fn check(&self, value: &Value) -> Result<(), String> {
        let key = &self.key;
        let text = value.as_str();
        let length = text.map_or(0, |text| text.encode_utf16().count());
        let refusal = match &self.form {
            Form::Boolean if !value.is_boolean() => {
                "boolean value is not true or false".to_string()
            }
            Form::Enum(values)
                if !text.is_some_and(|text| values.iter().any(|known| known == text)) =>
            {
                "value is not declared".to_string()
            }
            Form::Order if !is_order(value, sides()) => {
                "order value must hold the four sides, each once".to_string()
            }
            Form::Integer(least, greatest)
                if !value.as_f64().is_some_and(|number| {
                    number.fract() == 0. && number >= *least && number <= *greatest
                }) =>
            {
                "integer value is outside its declared range".to_string()
            }
            Form::Text(most) if text.is_none() || length == 0 || length > *most => {
                format!("string value must be non-empty and at most {most} characters")
            }
            Form::Address if !text.is_some_and(is_address) => {
                "address value must be empty or an http or https address".to_string()
            }
            Form::Folder
                if !text.is_some_and(|text| {
                    (1..=VALUE_MAX).contains(&length)
                        && (text.starts_with('/') || text.starts_with("~/"))
                }) =>
            {
                "folder value must be an absolute path or a path that starts with ~/".to_string()
            }
            Form::Plugin(_) if !text.is_some_and(is_plugin_id) => {
                "plugin value must be a plugin id".to_string()
            }
            Form::Secret(_) => "secret value is never stored in the settings files".to_string(),
            _ => return Ok(()),
        };
        Err(format!("Invalid setting {key}: {refusal}"))
    }

    /// check_choice returns the error of value, a value of the form of the setting, when the setting has the form Plugin and value
    /// names no loaded plugin of its category ([plugin categories](../../../docs/spec/plugins.md#plugin-categories)).
    pub fn check_choice(&self, value: &Value, plugins: &[LoadedPlugin]) -> Result<(), String> {
        let (Form::Plugin(category), Some(id)) = (&self.form, value.as_str()) else {
            return Ok(());
        };
        let serves = plugins
            .iter()
            .any(|plugin| plugin.id == id && plugin.categories.contains(category));
        match serves {
            true => Ok(()),
            false => Err(format!(
                "{}: plugin {id} is not a {category} plugin",
                self.key
            )),
        }
    }

    /// control_value returns input, the value of a change of the setting: a text of a control becomes the boolean of a Toggle or the
    /// number of a Number or a Slider when it reads as one, and every other value stays as it is, so that check refuses it.
    pub fn control_value(&self, input: &Value) -> Value {
        match self.form {
            Form::Boolean => boolean_text(input),
            Form::Integer(..) => number_text(input),
            _ => input.clone(),
        }
    }
}

/// sides returns the sides of a window in the declared order of the window sidebars, the values of an order.
pub fn sides() -> &'static [Value] {
    declarations()
        .setting_order("sidebarOrder")
        .unwrap_or_else(|| panic!("workbench.json declares no order sidebarOrder"))
}

/// is_address returns whether text is an address value: empty, or an http or https address with a host of at most VALUE_MAX UTF-16
/// units, as isSettingAddress of `@soksak/plugin-api` reads it.
pub fn is_address(text: &str) -> bool {
    if text.is_empty() {
        return true;
    }
    let lower = text.to_ascii_lowercase();
    let rest = lower
        .strip_prefix("http://")
        .or_else(|| lower.strip_prefix("https://"));
    text.encode_utf16().count() <= VALUE_MAX
        && rest.is_some_and(|rest| rest.chars().next().is_some_and(|first| first != '/'))
}

/// form returns the form of the keyed item of plugin, or None for a component that holds no setting of the plugin, such as a Theme,
/// which stores the core key theme. A form whose declaration lacks a member that it needs fails, naming the plugin and the key.
fn form(plugin: &str, key: &str, item: &Map<String, Value>) -> Result<Option<Form>, String> {
    let fails = |what: &str| format!("plugin {plugin}: setting {key}: {what}");
    if let Some(category) = item.get("category") {
        let category = category
            .as_str()
            .ok_or_else(|| fails(&format!("the category {category} is not a text")))?;
        return Ok(Some(Form::Plugin(category.to_string())));
    }
    let component = item.get("component").and_then(Value::as_str);
    Ok(Some(match component {
        Some("Toggle") => Form::Boolean,
        Some("Order") => Form::Order,
        Some("Segmented" | "Select") => Form::Enum(
            item.get("values")
                .and_then(Value::as_array)
                .ok_or_else(|| fails("values is not a list"))?
                .iter()
                .map(|entry| {
                    entry["value"].as_str().map(str::to_string).ok_or_else(|| {
                        fails(&format!("the value {} is not a text", entry["value"]))
                    })
                })
                .collect::<Result<_, _>>()?,
        ),
        Some("Number" | "Slider") => {
            let bound = |name: &str| {
                item.get(name)
                    .and_then(Value::as_f64)
                    .ok_or_else(|| fails(&format!("{name} is not a number")))
            };
            Form::Integer(bound("min")?, bound("max")?)
        }
        Some("Text") => match item.get("kind").and_then(Value::as_str) {
            Some("secret") => Form::Secret(
                item.get("consumer")
                    .and_then(Value::as_str)
                    .filter(|consumer| is_plugin_id(consumer))
                    .ok_or_else(|| fails("consumer is not a plugin id"))?
                    .to_string(),
            ),
            Some("address") => Form::Address,
            _ => Form::Text(
                item.get("maxLength")
                    .and_then(Value::as_u64)
                    .filter(|most| *most > 0)
                    .and_then(|most| usize::try_from(most).ok())
                    .ok_or_else(|| fails("maxLength is not a positive integer"))?,
            ),
        },
        Some("Folder") => Form::Folder,
        _ => return Ok(None),
    }))
}

/// declared returns the settings that the plugin.json manifests of plugins declare, in the order of the plugins and of the items of
/// their settings pages, each with the value that the settings of the environment declaration give it, the declared default, or for
/// the form Plugin the one loaded plugin of its category. Settings that are no list of pages, a key that two items declare, a value of
/// the environment for a key that the plugin does not declare, a default of another form and an environment value of a secret fail,
/// naming the plugin and the key.
pub fn declared(
    environment: &Value,
    manifests: &[Value],
    plugins: &[LoadedPlugin],
) -> Result<Vec<PluginSetting>, String> {
    let mut settings = Vec::new();
    for (manifest, plugin) in manifests.iter().zip(plugins) {
        let id = plugin.id.as_str();
        let pages = match manifest.get("settings") {
            // default: settings is an optional member of plugin.json; a plugin without it declares no setting.
            None => &Vec::new(),
            Some(Value::Array(pages)) => pages,
            Some(Value::Object(_)) => {
                return Err(format!(
                    "plugin {id}: plugin.json settings: the flat form is removed; declare settings as an array of pages (docs/spec/settings.md#declarations)"
                ));
            }
            Some(_) => {
                return Err(format!(
                    "plugin {id}: plugin.json settings: settings must be an array of pages"
                ));
            }
        };
        // default: the environment declaration gives a plugin no initial value unless its settings name the plugin.
        let values = match environment
            .get("settings")
            .and_then(|values| values.get(id))
        {
            None => &Map::new(),
            Some(Value::Object(values)) => values,
            Some(values) => {
                return Err(format!(
                    "environment.json: settings {id} is {values}, not an object"
                ));
            }
        };
        let mut keys = HashSet::new();
        for page in pages {
            for section in page["sections"].as_array().ok_or_else(|| {
                format!(
                    "plugin {id}: plugin.json settings: page {}: sections is not a list",
                    page["id"]
                )
            })? {
                for item in section["items"].as_array().ok_or_else(|| {
                    format!(
                        "plugin {id}: plugin.json settings: section {}: items is not a list",
                        section["id"]
                    )
                })? {
                    let Some(item) = item.as_object() else {
                        return Err(format!(
                            "plugin {id}: plugin.json settings: the item {item} is not an object"
                        ));
                    };
                    let Some(key) = item.get("key").and_then(Value::as_str) else {
                        continue;
                    };
                    let Some(form) = form(id, key, item)? else {
                        continue;
                    };
                    if !keys.insert(key) {
                        return Err(format!("plugin {id}: setting {key} is declared twice"));
                    }
                    // default: an item without a default, such as one with a category, has no declared default.
                    let declared = item.get("default").cloned().unwrap_or(Value::Null);
                    let default = match (values.get(key), &form) {
                        (Some(value), _) => value.clone(),
                        (None, Form::Plugin(category)) => {
                            let mut serving = plugins
                                .iter()
                                .filter(|plugin| plugin.categories.contains(category));
                            match (serving.next(), serving.next()) {
                                (Some(only), None) => Value::from(only.id.as_str()),
                                _ => Value::Null,
                            }
                        }
                        (None, _) => declared,
                    };
                    settings.push(PluginSetting {
                        key: format!("{id}.{key}"),
                        form,
                        default,
                    });
                }
            }
        }
        let mut undeclared: Vec<&String> = values
            .keys()
            .filter(|name| !keys.contains(name.as_str()))
            .collect();
        undeclared.sort();
        if let Some(name) = undeclared.first() {
            return Err(format!(
                "plugin {id}: environment setting {name} is not declared by the plugin"
            ));
        }
    }
    for setting in &settings {
        match (&setting.form, &setting.default) {
            // A setting of the form Plugin without a value asks the person to choose a plugin, and a secret has no default; check
            // refuses an environment value of a secret, because the settings files hold no secret (docs/spec/settings.md#secret-settings).
            (Form::Plugin(_), Value::Null) | (Form::Secret(_), Value::Null) => {}
            (_, default) => setting.check(default)?,
        }
    }
    Ok(settings)
}

/// PluginPage is what the plugin page of the settings tab shows of a loaded plugin from its manifest
/// ([plugin page](../../../docs/spec/settings.md#plugin-page)): its id, its description and its declared settings pages.
#[derive(Clone, Debug, PartialEq)]
pub struct PluginPage {
    pub id: String,
    pub description: Option<String>,
    pub pages: Vec<Value>,
}

/// plugin_pages returns the plugin page of each of plugins from its plugin.json manifest, in the order of the plugins. A description
/// that is no text fails, naming the plugin; the settings pages are those that declared reads and checks.
pub fn plugin_pages(
    manifests: &[Value],
    plugins: &[LoadedPlugin],
) -> Result<Vec<PluginPage>, String> {
    manifests
        .iter()
        .zip(plugins)
        .map(|(manifest, plugin)| {
            let description = match manifest.get("description") {
                // default: the page of a plugin without a description shows no description line
                // ([plugin page](../../../docs/spec/settings.md#plugin-page)).
                None => None,
                Some(Value::String(description)) => Some(description.clone()),
                Some(description) => {
                    return Err(format!(
                        "plugin {}: the description is {description}, not a text",
                        plugin.id
                    ));
                }
            };
            Ok(PluginPage {
                id: plugin.id.clone(),
                description,
                // default: declared refuses settings that are no list of pages, so a plugin without settings declares no page.
                pages: manifest["settings"].as_array().cloned().unwrap_or_default(),
            })
        })
        .collect()
}
