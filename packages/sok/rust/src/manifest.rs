//! The plugin.json checks of the page reader (validateManifest of packages/plugin-api/index.js). `validate_manifest`
//! applies the reader's checks in the reader's order with the reader's error texts, so pack and install refuse exactly
//! the manifests that the page refuses (docs/spec/installation.md#plugin-release). The reader checks the members of each
//! object in sorted key order, and so does this file, so the first refused member is the same in both. The checks use
//! the reader's own rules: its version regular expressions and the UTF-16 length that its string checks count.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use serde_json::{Map, Value};

use crate::absolute_path::is_absolute_path;
use crate::hook::has_control_character;
use crate::install::RANGE_SEPARATOR;

/// The limits that the reader names (PLUGIN_DESCRIPTION_MAX, SETTING_LABEL_MAX, SETTING_DESCRIPTION_MAX, ADDRESS_MAX,
/// SET_TITLE_MAX and the menu title limit), in characters. A folder path takes the limit of an address, as in the reader.
const PLUGIN_DESCRIPTION_MAX: usize = 200;

/// The longest maker of a plugin.json (docs/spec/plugins.md#pluginjson).
const MAKER_MAX: usize = 100;
const SETTING_LABEL_MAX: usize = 40;
const SETTING_DESCRIPTION_MAX: usize = 200;
const ADDRESS_MAX: usize = 2048;
const SET_TITLE_MAX: usize = 40;
const MENU_TITLE_MAX: usize = 40;

/// The members that plugin.json may hold (validateManifest).
const TOP_LEVEL_KEYS: [&str; 28] = [
    "id",
    "name",
    "description",
    "maker",
    "mark",
    "icon",
    "surface",
    "sections",
    "service",
    "preview",
    "dependencies",
    "background",
    "programs",
    "exposes",
    "settings",
    "data",
    "sidebars",
    "dialogs",
    "extends",
    "contributes",
    "sessions",
    "events",
    "accounts",
    "categories",
    "requires",
    "grants",
    "tabOverlays",
    "ui",
];

/// The case file of the plugin categories (docs/spec/cases/plugin-categories.json), the one authored list of core. Rust sok includes it
/// from the source tree, as it includes the core workbench declaration.
const PLUGIN_CATEGORY_CASES: &str =
    include_str!("../../../../docs/spec/cases/plugin-categories.json");

/// The plugin categories of core (docs/spec/plugins.md#plugin-categories), read from the case file.
pub static PLUGIN_CATEGORIES: LazyLock<Vec<String>> = LazyLock::new(|| case_list("categories"));

/// The plugin categories that have a function, which requires may name (docs/spec/plugins.md#plugin-categories).
static PLUGIN_CATEGORY_FUNCTIONS: LazyLock<Vec<String>> = LazyLock::new(|| case_list("functions"));

fn case_list(key: &str) -> Vec<String> {
    let case: Value =
        serde_json::from_str(PLUGIN_CATEGORY_CASES).expect("plugin-categories.json is valid JSON");
    case[key]
        .as_array()
        .expect("plugin-categories.json has the list")
        .iter()
        .map(|item| {
            item.as_str()
                .expect("a plugin category is text")
                .to_string()
        })
        .collect()
}

/// The entries of the categories or the requires member of a plugin.json that the installation reads. A member that is absent
/// holds no entry; a member that is not a list of text is refused, because the reader refused it at install.
pub fn plugin_category_list(value: &Value, member: &str) -> Result<Vec<String>, String> {
    let Some(raw) = value.get(member) else {
        return Ok(vec![]);
    };
    let refused = || format!("{member} must be a list of plugin categories");
    raw.as_array()
        .ok_or_else(refused)?
        .iter()
        .map(|item| item.as_str().map(str::to_string).ok_or_else(refused))
        .collect()
}

/// Checks surface.presentations: a list of different presentations among tab, modal and layer that holds tab, because a
/// surface is a tab surface first (docs/spec/plugins.md#presentations).
fn check_presentations(where_: &str, raw: &Value) -> Result<(), String> {
    let items = raw.as_array().ok_or_else(|| {
        format!("{where_}: surface.presentations must be a list of presentations")
    })?;
    let mut seen: Vec<&str> = vec![];
    for item in items {
        let name = match item.as_str() {
            Some(name @ ("tab" | "modal" | "layer")) => name,
            _ => {
                return Err(format!(
                    "{where_}: surface.presentations {} is not tab, modal or layer",
                    js_value_text(item)
                ));
            }
        };
        if seen.contains(&name) {
            return Err(format!(
                "{where_}: surface.presentations {name} is repeated"
            ));
        }
        seen.push(name);
    }
    if !seen.contains(&"tab") {
        return Err(format!("{where_}: surface.presentations must hold tab"));
    }
    Ok(())
}

/// Checks a list of plugin categories of plugin.json, the categories or the requires member (checkPluginCategories of the
/// reader). Each entry is a plugin category of core and occurs once; an entry of requires may not be one that categories
/// lists, so listed holds the categories for requires and None for categories. It returns the entries in order.
fn check_plugin_categories(
    member: &str,
    raw: &Value,
    listed: Option<&[String]>,
) -> Result<Vec<String>, String> {
    let items = raw
        .as_array()
        .ok_or_else(|| format!("{member} must be a list of plugin categories"))?;
    let mut seen = BTreeSet::new();
    let mut names = vec![];
    for item in items {
        // A value that is not text names no plugin category of core, so it is refused as one.
        let name = item
            .as_str()
            .map_or_else(|| item.to_string(), str::to_string);
        if !PLUGIN_CATEGORIES.iter().any(|category| category == &name) {
            return Err(format!(
                "{member} category {name} is not a plugin category of core"
            ));
        }
        if member == "requires" && !PLUGIN_CATEGORY_FUNCTIONS.contains(&name) {
            return Err(format!(
                "{member} category {name} is catalog-only: no plugin provides it"
            ));
        }
        if !seen.insert(name.clone()) {
            return Err(format!("{member} category {name} repeats"));
        }
        if listed.is_some_and(|listed| listed.contains(&name)) {
            return Err(format!("{member} category {name} is in categories"));
        }
        names.push(name);
    }
    Ok(names)
}

/// The keywords that a schema may hold (checkSchema of packages/plugin-api).
const SCHEMA_KEYWORDS: [&str; 8] = [
    "type",
    "properties",
    "required",
    "items",
    "enum",
    "minimum",
    "maximum",
    "secret",
];

/// The names that a schema type may use (SCHEMA_TYPES of packages/plugin-api).
const SCHEMA_TYPES: [&str; 7] = [
    "string", "number", "integer", "boolean", "object", "array", "null",
];

/// The kinds of an exposes declaration (EXPOSE_KINDS of packages/plugin-api).
const EXPOSE_KINDS: [&str; 3] = ["status", "commands", "element"];

/// The sorted keys of an object: the order in which the checks read the members.
fn sorted_keys(map: &Map<String, Value>) -> Vec<&String> {
    let mut keys: Vec<&String> = map.keys().collect();
    keys.sort();
    keys
}

/// Refuses the first member that is not in keys, in sorted key order (only of the reader).
fn only(at: &str, map: &Map<String, Value>, keys: &[&str]) -> Result<(), String> {
    match sorted_keys(map)
        .into_iter()
        .find(|key| !keys.contains(&key.as_str()))
    {
        Some(key) => Err(format!("{at}: unknown field {key}")),
        None => Ok(()),
    }
}

/// The length of a string in characters, the count of every text limit (docs/spec/text-limits.md#unit).
fn char_length(text: &str) -> usize {
    text.chars().count()
}

/// The text of a value the way the reader's template text shows it: null as null, a list joined by commas with null
/// entries empty, and an object as [object Object].
fn js_value_text(value: &Value) -> String {
    match value {
        Value::Null => "null".to_string(),
        Value::String(text) => text.clone(),
        Value::Bool(flag) => flag.to_string(),
        Value::Number(number) => number.to_string(),
        Value::Array(items) => items
            .iter()
            .map(|item| {
                if item.is_null() {
                    String::new()
                } else {
                    js_value_text(item)
                }
            })
            .collect::<Vec<_>>()
            .join(","),
        Value::Object(_) => "[object Object]".to_string(),
    }
}

/// The text of a member of an object the way the reader's template text shows it: undefined when it is absent.
fn js_field_text(map: &Map<String, Value>, key: &str) -> String {
    map.get(key)
        .map_or_else(|| "undefined".to_string(), js_value_text)
}

/// The value of a member when it is a number with an integer value.
fn integer_value(value: Option<&Value>) -> Option<f64> {
    value
        .and_then(Value::as_f64)
        .filter(|number| number.fract() == 0.0)
}

/// A setting value of the declaration: a non-empty text or an integer, with its kind and its text form.
fn setting_value_form(value: &Value) -> Option<(&'static str, String)> {
    if let Some(text) = value.as_str() {
        return (!text.is_empty()).then(|| ("text", text.to_string()));
    }
    value
        .as_f64()
        .filter(|number| number.is_finite())
        .map(|number| ("number", format!("{number}")))
}

/// Whether the member is an absolute path (`is_absolute_path`) or a path that starts with ~/, of at most 2048 characters
/// (isSettingFolder, [controls](../../../../docs/spec/settings.md#controls)), the value of a Folder setting and its default.
pub fn is_setting_folder(value: Option<&Value>) -> bool {
    value.and_then(Value::as_str).is_some_and(|text| {
        (1..=ADDRESS_MAX).contains(&char_length(text))
            && (is_absolute_path(text) || text.starts_with("~/"))
    })
}

/// Whether the member is a non-empty string (isText of the reader).
fn is_text(value: Option<&Value>) -> bool {
    value
        .and_then(Value::as_str)
        .is_some_and(|text| !text.is_empty())
}

/// Whether an entry of rowControls is "toggle", or {select: "sidebar-sets", prefix} with a text prefix
/// (docs/spec/settings.md#controls).
fn is_row_control(entry: &Value) -> bool {
    if entry == "toggle" {
        return true;
    }
    entry.as_object().is_some_and(|object| {
        object.len() == 2
            && object.get("select").and_then(Value::as_str) == Some("sidebar-sets")
            && object.get("prefix").is_some_and(Value::is_string)
    })
}

/// Whether the value holds the four sides, each once (isSideOrder of the reader).
fn is_side_order(value: &Value) -> bool {
    const SIDES: [&str; 4] = ["left", "right", "top", "bottom"];
    value.as_array().is_some_and(|list| {
        list.len() == SIDES.len()
            && SIDES.iter().all(|side| {
                list.iter()
                    .filter(|item| item.as_str() == Some(side))
                    .count()
                    == 1
            })
    })
}

/// Whether the value is a JavaScript path inside the package (isModulePath of the reader).
fn is_module_path(value: Option<&Value>) -> bool {
    value.and_then(Value::as_str).is_some_and(|path| {
        !path.is_empty()
            && !path.starts_with('/')
            && !path.split('/').any(|part| part == "..")
            && path.ends_with(".js")
    })
}

/// Whether the text is an identifier of the form `[a-z][a-z0-9-]*` (ID of the reader).
fn is_id(text: &str) -> bool {
    text.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        && text
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Whether the text is a package name `name` or `@scope/name` (PACKAGE of the reader).
fn is_package(text: &str) -> bool {
    let (scope, name) = match text.strip_prefix('@') {
        Some(rest) => match rest.split_once('/') {
            Some((scope, name)) => (Some(scope), name),
            None => return false,
        },
        None => (None, text),
    };
    let lower = |part: &str| {
        !part.is_empty()
            && part
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    };
    scope.is_none_or(lower) && lower(name)
}

/// Whether the text is a theme token name `--name` (TOKEN of the reader).
fn is_token(text: &str) -> bool {
    match text.strip_prefix("--") {
        Some(rest) => {
            rest.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
                && rest
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        }
        None => false,
    }
}

/// Whether the text is a setting name (SETTING of the reader): dot-separated parts that start with a lowercase letter.
fn is_setting_name(text: &str) -> bool {
    text.split('.').all(|part| {
        part.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
            && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    })
}

/// Whether the text is a region or overlay name (REGION of the reader): a lowercase letter or digit, then up to 63
/// lowercase letters, digits or hyphens.
fn is_region_name(text: &str) -> bool {
    let bytes = text.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 64
        && (bytes[0].is_ascii_lowercase() || bytes[0].is_ascii_digit())
        && bytes[1..]
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-')
}

/// Whether the text is a name of an exposure entry (NAME of the reader): lowercase letters and digits joined by single
/// dots or hyphens.
fn is_expose_name(text: &str) -> bool {
    let mut separator = true;
    for c in text.chars() {
        match c {
            'a'..='z' | '0'..='9' => separator = false,
            '.' | '-' if !separator => separator = true,
            _ => return false,
        }
    }
    !text.is_empty() && !separator
}

/// Whether the text is `x.y.z` with numeric parts and no leading zeros (VERSION of the reader).
fn is_version(text: &str) -> bool {
    let parts: Vec<&str> = text.split('.').collect();
    parts.len() == 3
        && parts.iter().all(|part| {
            !part.is_empty()
                && part.bytes().all(|b| b.is_ascii_digit())
                && (*part == "0" || !part.starts_with('0'))
        })
}

/// Compares two versions by their numeric parts, the first differing part deciding (compareVersion of the reader). The
/// parts have no leading zeros (is_version), so a longer part is the larger number and equal lengths compare as text.
fn compare_version(a: &str, b: &str) -> std::cmp::Ordering {
    a.split('.')
        .zip(b.split('.'))
        .map(|(x, y)| x.len().cmp(&y.len()).then_with(|| x.cmp(y)))
        .find(|order| !order.is_eq())
        // default: the versions have equal parts up to the shorter one; a missing part compares as equal.
        .unwrap_or(std::cmp::Ordering::Equal)
}

/// Whether the member is a version range with the reader's forms: `*`, `x.y.z`, `^x.y.z`, `~x.y.z`, `>=x.y.z`, and
/// `>=x.y.z <a.b.c` whose lower bound is below the upper bound, or a union of such forms joined by RANGE_SEPARATOR (isRange
/// of the reader).
fn is_range(value: Option<&Value>) -> bool {
    let Some(text) = value.and_then(Value::as_str) else {
        return false;
    };
    text.split(RANGE_SEPARATOR).all(is_range_form)
}

/// Whether the text is one form of a range, as is_range reads it.
fn is_range_form(text: &str) -> bool {
    if text == "*" {
        return true;
    }
    if let Some(rest) = text.strip_prefix(">=") {
        if let Some((low, high)) = rest.split_once(" <")
            && !low.contains(' ')
            && !high.contains(' ')
        {
            return is_version(low)
                && is_version(high)
                && compare_version(low, high) == std::cmp::Ordering::Less;
        }
        if !rest.contains(' ') {
            return is_version(rest);
        }
        return false;
    }
    let bare = text
        .strip_prefix('^')
        .or_else(|| text.strip_prefix('~'))
        // default: a range without an operator is the exact version.
        .unwrap_or(text);
    is_version(bare)
}

/// Whether two JSON values are equal as the reader compares them: objects have the same members in any order, lists have
/// equal items in order, and numbers have the same value.
fn same_json(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same_json(p, q))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .all(|(key, value)| y.get(key).is_some_and(|other| same_json(value, other)))
        }
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        _ => a == b,
    }
}

/// Whether a value satisfies a type name (the matchers of SCHEMA_TYPES).
fn schema_type_matches(name: &str, value: &Value) -> bool {
    match name {
        "string" => value.is_string(),
        "number" => value.is_number(),
        "integer" => integer_value(Some(value)).is_some(),
        "boolean" => value.is_boolean(),
        "object" => value.is_object(),
        "array" => value.is_array(),
        "null" => value.is_null(),
        _ => false,
    }
}

/// Whether a value satisfies a schema that check_schema accepted (matchesSchema of the reader). Properties check only the
/// members that the value has, and an object lacks no member that required names.
pub fn matches_schema(schema: &Map<String, Value>, value: &Value) -> bool {
    if let (Some(names), Some(object)) = (
        schema.get("required").and_then(Value::as_array),
        value.as_object(),
    ) && names
        .iter()
        .any(|name| name.as_str().is_none_or(|key| !object.contains_key(key)))
    {
        return false;
    }
    if let Some(list) = schema.get("enum").and_then(Value::as_array)
        && !list.iter().any(|item| same_json(item, value))
    {
        return false;
    }
    if let Some(raw) = schema.get("type") {
        let names: Vec<&Value> = match raw.as_array() {
            Some(list) => list.iter().collect(),
            None => vec![raw],
        };
        if !names
            .iter()
            .any(|name| name.as_str().is_some_and(|n| schema_type_matches(n, value)))
        {
            return false;
        }
    }
    // The range limits a number only; a value of another kind is not limited by it. check_schema refused a bound that is no number
    // before a value is matched.
    if let Some(number) = value.as_f64() {
        if schema
            .get("minimum")
            .and_then(Value::as_f64)
            .is_some_and(|minimum| number < minimum)
            || schema
                .get("maximum")
                .and_then(Value::as_f64)
                .is_some_and(|maximum| number > maximum)
        {
            return false;
        }
    }
    if let (Some(properties), Some(object)) = (
        schema.get("properties").and_then(Value::as_object),
        value.as_object(),
    ) {
        for key in sorted_keys(properties) {
            if let Some(sub) = object.get(key)
                && let Some(sub_schema) = properties[key.as_str()].as_object()
                && !matches_schema(sub_schema, sub)
            {
                return false;
            }
        }
    }
    if let (Some(items), Some(list)) = (schema.get("items"), value.as_array()) {
        let item_schema = items.as_object();
        for item in list {
            if let Some(item_schema) = item_schema
                && !matches_schema(item_schema, item)
            {
                return false;
            }
        }
    }
    true
}

/// Whether a type of a schema is a name of SCHEMA_TYPES or a non-empty list of such names (a JSON null is refused).
fn valid_schema_type(raw: &Value) -> bool {
    let names: &[Value] = match raw.as_array() {
        Some(list) => list.as_slice(),
        None => std::slice::from_ref(raw),
    };
    !names.is_empty()
        && names.iter().all(|name| {
            name.as_str()
                .is_some_and(|text| SCHEMA_TYPES.contains(&text))
        })
}

/// Whether required is a non-empty list of distinct names of the members of properties.
fn valid_required(raw: &Value, properties: Option<&Value>) -> bool {
    let (Some(names), Some(members)) = (raw.as_array(), properties.and_then(Value::as_object))
    else {
        return false;
    };
    let mut seen = BTreeSet::new();
    !names.is_empty()
        && names.iter().all(|name| {
            name.as_str()
                .is_some_and(|key| members.contains_key(key) && seen.insert(key))
        })
}

/// Checks a schema the way the reader does (checkSchema of packages/plugin-api). `at` names the schema in the error.
fn check_schema(at: &str, value: Option<&Value>) -> Result<(), String> {
    let schema = value
        .and_then(Value::as_object)
        .ok_or_else(|| format!("{at}: schema must be an object"))?;
    only(at, schema, &SCHEMA_KEYWORDS)?;
    if let Some(raw) = schema.get("secret")
        && !raw.is_boolean()
    {
        return Err(format!("{at}: secret must be a boolean"));
    }
    if let Some(raw) = schema.get("type")
        && !valid_schema_type(raw)
    {
        return Err(format!("{at}: unknown schema type {}", value_text(raw)));
    }
    if let Some(raw) = schema.get("properties") {
        let properties = raw
            .as_object()
            .ok_or_else(|| format!("{at}: properties must be an object"))?;
        for key in sorted_keys(properties) {
            check_schema(&format!("{at}.{key}"), properties.get(key))?;
        }
    }
    if let Some(raw) = schema.get("required")
        && !valid_required(raw, schema.get("properties"))
    {
        return Err(format!(
            "{at}: required must be a non-empty list of distinct names of properties"
        ));
    }
    if let Some(raw) = schema.get("items") {
        check_schema(&format!("{at}[]"), Some(raw))?;
    }
    if let Some(raw) = schema.get("enum")
        && !raw.as_array().is_some_and(|list| !list.is_empty())
    {
        return Err(format!("{at}: enum must be a non-empty array"));
    }
    let mut bounds = [None, None];
    for (bound, name) in bounds.iter_mut().zip(["minimum", "maximum"]) {
        if let Some(raw) = schema.get(name) {
            *bound = Some(
                raw.as_f64()
                    .filter(|number| raw.is_number() && number.is_finite())
                    .ok_or_else(|| format!("{at}: {name} must be a number"))?,
            );
        }
    }
    if let [Some(minimum), Some(maximum)] = bounds
        && minimum > maximum
    {
        return Err(format!("{at}: minimum must not be greater than maximum"));
    }
    Ok(())
}

/// The JSON text of a value, as JSON.stringify writes it.
fn value_text(value: &Value) -> String {
    value.to_string()
}

/// Checks the exposes declaration of the plugin `owner` (validateExposes of the reader): the kinds status, commands and
/// element, and for each entry a name `<owner>.<name>`, a description, the schemas of its fields, an object params schema
/// of a command and a boolean many of an element entry; a command has no timeout. A name is declared once per kind.
fn check_exposes(owner: &str, exposes: &Value) -> Result<(), String> {
    let at = format!("{owner} exposes");
    let declared = exposes
        .as_object()
        .ok_or_else(|| format!("{at}: expected an object"))?;
    only(&at, declared, &EXPOSE_KINDS)?;
    let mut seen = BTreeSet::new();
    let prefix = format!("{owner}.");
    for kind in sorted_keys(declared) {
        let entries = declared[kind.as_str()]
            .as_array()
            .ok_or_else(|| format!("{at}: {kind} must be an array"))?;
        let fields: &[&str] = match kind.as_str() {
            "status" => &["schema"],
            "commands" => &["params", "result"],
            _ => &[],
        };
        for item in entries {
            let entry = item
                .as_object()
                .ok_or_else(|| format!("{at}: {kind} entry must be an object"))?;
            let name = match entry.get("name").and_then(Value::as_str) {
                Some(name) if name.starts_with(&prefix) && is_expose_name(name) => name,
                _ => {
                    return Err(format!(
                        "{at}: name {} must be {owner}.<name> with lowercase letters, digits, dots, and hyphens",
                        js_field_text(entry, "name")
                    ));
                }
            };
            if !seen.insert(format!("{kind} {name}")) {
                return Err(format!("{at}: duplicate {kind} {name}"));
            }
            let at_entry = format!("{at} {name}");
            // A command ends by its reply or by the end of its peer (docs/spec/exposure.md, command timeout), so the former
            // member is refused by its own name.
            if kind == "commands" && entry.get("timeout").is_some() {
                return Err(format!(
                    "{at_entry}: timeout is not a member of a command declaration"
                ));
            }
            let mut allowed = vec!["name", "description"];
            allowed.extend_from_slice(fields);
            if kind == "element" {
                allowed.push("many");
            }
            if kind == "status" {
                allowed.extend_from_slice(&["summary", "activity"]);
            }
            only(&at_entry, entry, &allowed)?;
            if !is_text(entry.get("description")) {
                return Err(format!("{at_entry}: description is required"));
            }
            for field in fields {
                let raw = entry
                    .get(*field)
                    .ok_or_else(|| format!("{at_entry}: {field} is required"))?;
                check_schema(&format!("{at_entry} {field}"), Some(raw))?;
            }
            if kind == "commands"
                && entry
                    .get("params")
                    .and_then(|params| params.get("type"))
                    .and_then(Value::as_str)
                    != Some("object")
            {
                return Err(format!("{at_entry}: params must be an object schema"));
            }
            if entry.get("many").is_some_and(|raw| !raw.is_boolean()) {
                return Err(format!("{at_entry}: many must be a boolean"));
            }
            // A status with summary true is a tab summary (docs/spec/exposure.md#entry-fields).
            if entry.get("summary").is_some_and(|raw| !raw.is_boolean()) {
                return Err(format!("{at_entry}: summary must be a boolean"));
            }
            // A status with activity true reports the activity of its surface as its value
            // (docs/spec/activity.md#declaration).
            if entry
                .get("activity")
                .is_some_and(|raw| raw != &Value::Bool(true))
            {
                return Err(format!("{at_entry}: activity must be true"));
            }
        }
    }
    Ok(())
}

/// The program states of a tab, from the first to the last (docs/spec/program-state.md#value).
const PROGRAM_STATES: [&str; 3] = ["idle", "working", "blocked"];

/// Checks surface.program: the name of a status of exposes whose schema is of type object and null, requires state, gives state the
/// three program states, and declares pid as an integer or null (docs/spec/program-state.md#declaration).
fn check_program(where_: &str, raw: &Value, manifest: &Map<String, Value>) -> Result<(), String> {
    let name = raw
        .as_str()
        .ok_or_else(|| format!("{where_}: surface program must be a status name"))?;
    // default: exposes or its status list that is absent or not a list declares no status, so the name is refused.
    let statuses = manifest
        .get("exposes")
        .and_then(|exposes| exposes.get("status"))
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    let schema = statuses
        .iter()
        .find(|entry| entry.get("name").and_then(Value::as_str) == Some(name))
        .ok_or_else(|| {
            format!("{where_}: surface program {name} must name a status declared in exposes")
        })?
        .get("schema")
        .and_then(Value::as_object);
    let members = |key: &str| {
        schema
            .and_then(|schema| schema.get(key))
            .and_then(Value::as_array)
            .map_or(&[][..], Vec::as_slice)
    };
    let types = members("type");
    let has_text =
        |items: &[Value], want: &str| items.iter().any(|item| item.as_str() == Some(want));
    let states = schema
        .and_then(|schema| schema.get("properties"))
        .and_then(|properties| properties.get("state"))
        .and_then(|state| state.get("enum"))
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    let pid_types = schema
        .and_then(|schema| schema.get("properties"))
        .and_then(|properties| properties.get("pid"))
        .and_then(|pid| pid.get("type"))
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    let app_types = schema
        .and_then(|schema| schema.get("properties"))
        .and_then(|properties| properties.get("app"))
        .and_then(|app| app.get("type"))
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    let valid = types.len() == 2
        && has_text(types, "object")
        && has_text(types, "null")
        && has_text(members("required"), "state")
        && states.len() == PROGRAM_STATES.len()
        && PROGRAM_STATES.iter().all(|want| has_text(states, want))
        && pid_types.len() == 2
        && has_text(pid_types, "integer")
        && has_text(pid_types, "null")
        && app_types.len() == 2
        && has_text(app_types, "string")
        && has_text(app_types, "null");
    if !valid {
        return Err(format!(
            "{where_}: surface program {name} must have a schema of type object and null whose state is one of {}, whose pid is an integer or null and whose app is a string or null",
            PROGRAM_STATES.join(", ")
        ));
    }
    Ok(())
}

/// The command names that exposes declares (`exposes.commands` when it is a list, else none).
fn declared_commands(manifest: &Map<String, Value>) -> Vec<&str> {
    manifest
        .get("exposes")
        .and_then(|exposes| exposes.get("commands"))
        .and_then(Value::as_array)
        .map(|commands| {
            commands
                .iter()
                .filter_map(|command| command.get("name").and_then(Value::as_str))
                .collect()
        })
        // default: names that are not text declare no command; the menu, save and drop checks then refuse the name.
        .unwrap_or_default()
}

/// The most overlays that tabOverlays lists, the most characters of the label of one, and the most characters of a program name of
/// its apps (docs/spec/plugins.md#tab-overlays).
const TAB_OVERLAYS_MAX: usize = 8;
const TAB_OVERLAY_LABEL_MAX: usize = 16;
const TAB_OVERLAY_APP_MAX: usize = 64;

/// Checks tabOverlays (checkTabOverlays of the reader): 1 to 8 overlays {id, label, on: {category, apps?}, state?, composition},
/// each id of the form of an id and listed once, a label of 1 to 16 characters, a category that a plugin provides, apps as different
/// program names of 1 to 64 characters, a state {format, maxBytes} of positive integers (docs/spec/plugins.md#overlay-state), and a
/// view composition of the form of surface.composition (docs/spec/plugins.md#tab-overlays).
fn check_tab_overlays(
    where_: &str,
    raw: &Value,
    sidecars: &[&str],
    ui_surfaces: Option<&Map<String, Value>>,
) -> Result<(), String> {
    let overlays = raw
        .as_array()
        .filter(|overlays| (1..=TAB_OVERLAYS_MAX).contains(&overlays.len()))
        .ok_or_else(|| {
            format!("{where_}: tabOverlays must be a list of 1 to {TAB_OVERLAYS_MAX} overlays")
        })?;
    let in_range = |text: &str, max: usize| (1..=max).contains(&text.chars().count());
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    for overlay in overlays {
        let overlay = overlay
            .as_object()
            .ok_or_else(|| format!("{where_}: a tab overlay must be an object"))?;
        only(
            &format!("{where_} tab overlay"),
            overlay,
            &["id", "label", "on", "state", "composition"],
        )?;
        let id = overlay
            .get("id")
            .and_then(Value::as_str)
            .filter(|id| is_id(id))
            .ok_or_else(|| {
                format!(
                    "{where_}: tab overlay id {} must have the form [a-z][a-z0-9-]*",
                    js_field_text(overlay, "id")
                )
            })?;
        let at = format!("{where_}: tab overlay {id}");
        if !seen.insert(id) {
            return Err(format!("{at} is repeated"));
        }
        if !overlay
            .get("label")
            .and_then(Value::as_str)
            .is_some_and(|label| in_range(label, TAB_OVERLAY_LABEL_MAX))
        {
            return Err(format!(
                "{at} label must be 1 to {TAB_OVERLAY_LABEL_MAX} characters"
            ));
        }
        let on = overlay
            .get("on")
            .and_then(Value::as_object)
            .ok_or_else(|| format!("{at} on must be an object"))?;
        only(
            &format!("{where_} tab overlay {id} on"),
            on,
            &["category", "apps"],
        )?;
        if !on
            .get("category")
            .and_then(Value::as_str)
            .is_some_and(|category| {
                PLUGIN_CATEGORIES.iter().any(|name| name == category)
                    && PLUGIN_CATEGORY_FUNCTIONS
                        .iter()
                        .any(|name| name == category)
            })
        {
            return Err(format!(
                "{at} category {} must be a plugin category that a plugin provides",
                js_field_text(on, "category")
            ));
        }
        if let Some(apps) = on.get("apps") {
            let names: Option<Vec<&str>> = apps
                .as_array()
                .filter(|apps| !apps.is_empty())
                .and_then(|apps| {
                    apps.iter()
                        .map(|app| {
                            app.as_str()
                                .filter(|name| in_range(name, TAB_OVERLAY_APP_MAX))
                        })
                        .collect()
                });
            let names = names.ok_or_else(|| {
                format!("{at} apps must be a list of program names of 1 to {TAB_OVERLAY_APP_MAX} characters")
            })?;
            let mut listed: BTreeSet<&str> = BTreeSet::new();
            for name in names {
                if !listed.insert(name) {
                    return Err(format!("{at} app {name} is repeated"));
                }
            }
        }
        // default: state is optional; an overlay without it keeps no overlay state (docs/spec/plugins.md#overlay-state).
        if let Some(state) = overlay.get("state") {
            check_state_declaration(where_, &format!("tab overlay {id}"), "state", state)?;
        }
        let composition = overlay
            .get("composition")
            .ok_or_else(|| format!("{at} requires a composition"))?;
        check_composition(
            &format!("{where_} tab overlay {id}"),
            composition,
            sidecars,
            ui_surfaces,
        )?;
    }
    Ok(())
}

/// Checks the folder grants of plugin.json: each names a dependency sidecar and a global folder setting of the plugin, once per pair
/// (docs/spec/sidecars.md#folder-grant). It runs after check_settings, so the settings have their shape.
fn check_grants(
    where_: &str,
    raw: &Value,
    dependencies: &Map<String, Value>,
    settings: Option<&Value>,
) -> Result<(), String> {
    let grants = raw
        .as_array()
        .ok_or_else(|| format!("{where_}: grants must be an array"))?;
    let items = setting_items_by_key(settings);
    let mut seen: Vec<(String, String)> = vec![];
    for raw_grant in grants {
        let grant = raw_grant
            .as_object()
            .ok_or_else(|| format!("{where_}: grant must be an object"))?;
        only(&format!("{where_} grant"), grant, &["sidecar", "setting"])?;
        let sidecar = js_field_text(grant, "sidecar");
        let declared = grant
            .get("sidecar")
            .and_then(Value::as_str)
            .is_some_and(|name| dependencies.contains_key(name));
        if !declared {
            return Err(format!(
                "{where_}: grant sidecar {sidecar} is not a dependency"
            ));
        }
        let setting = js_field_text(grant, "setting");
        let folder = grant
            .get("setting")
            .and_then(Value::as_str)
            .and_then(|key| items.get(key))
            .is_some_and(|item| {
                item.get("component").and_then(Value::as_str) == Some("Folder")
                    && item.get("scope").and_then(Value::as_str) == Some("global")
            });
        if !folder {
            return Err(format!(
                "{where_}: grant setting {setting} is not a global folder setting"
            ));
        }
        let pair = (sidecar.clone(), setting.clone());
        if seen.contains(&pair) {
            return Err(format!("{where_}: grant {sidecar} {setting} is repeated"));
        }
        seen.push(pair);
    }
    Ok(())
}

/// Maps each keyed item of a settings declaration to its first item with that key. A value that is not a page, section or item
/// holds no item, since check_settings has checked the form.
fn setting_items_by_key(settings: Option<&Value>) -> std::collections::HashMap<&str, &Value> {
    let mut items = std::collections::HashMap::new();
    for page in settings.and_then(Value::as_array).into_iter().flatten() {
        for section in page
            .get("sections")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            for item in section
                .get("items")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                if let Some(key) = item.get("key").and_then(Value::as_str) {
                    items.entry(key).or_insert(item);
                }
            }
        }
    }
    items
}

/// Checks the dependencies of plugin.json and returns the names with their ranges (checkDependencies of the reader).
fn check_dependencies(where_: &str, raw: &Value) -> Result<Map<String, Value>, String> {
    let deps = raw.as_object().ok_or_else(|| {
        format!("{where_}: dependencies must map sidecars and plugins to version ranges")
    })?;
    for name in sorted_keys(deps) {
        if !is_package(name) {
            return Err(format!(
                "{where_}: dependencies: {name} is not a sidecar or plugin name"
            ));
        }
        if !is_range(deps.get(name)) {
            return Err(format!(
                "{where_}: dependencies {name}: invalid range {}",
                js_value_text(&deps[name.as_str()])
            ));
        }
    }
    Ok(deps.clone())
}

/// Checks the extension point declarations of a provider (checkExtends of the reader).
fn check_extends(where_: &str, raw: &Value) -> Result<(), String> {
    let points = raw
        .as_object()
        .ok_or_else(|| format!("{where_}: extends must be an object"))?;
    for name in sorted_keys(points) {
        if !is_id(name) {
            return Err(format!("{where_}: invalid extension point {name}"));
        }
        let at = format!("{where_} extension point {name}");
        let point = points[name.as_str()]
            .as_object()
            .ok_or_else(|| format!("{at}: must be an object"))?;
        only(&at, point, &["version", "schema", "modules"])?;
        let version = point.get("version").and_then(Value::as_str);
        if !version.is_some_and(is_version) {
            return Err(format!("{at} version must be x.y.z"));
        }
        check_schema(&format!("{at} schema"), point.get("schema"))?;
        if let Some(modules_raw) = point.get("modules") {
            let modules = modules_raw
                .as_object()
                .ok_or_else(|| format!("{at}: modules must be an object"))?;
            for specifier in sorted_keys(modules) {
                if !is_bare_specifier(specifier) {
                    return Err(format!("{at} module {specifier} is not a bare specifier"));
                }
                if !is_module_path(modules.get(specifier)) {
                    return Err(format!(
                        "{at} module {specifier} must be a JavaScript path inside the package"
                    ));
                }
            }
        }
    }
    Ok(())
}

/// Whether the text is a bare specifier (BARE of the reader): a package name or a name with a subpath.
fn is_bare_specifier(text: &str) -> bool {
    let (package, subpath) = match text.strip_prefix('@') {
        Some(rest) => match rest.split_once('/') {
            Some((scope, tail)) => {
                if !scope
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
                    || scope.is_empty()
                {
                    return false;
                }
                match tail.split_once('/') {
                    Some((name, sub)) => (name, Some(sub)),
                    None => (tail, None),
                }
            }
            None => return false,
        },
        None => match text.split_once('/') {
            Some((name, sub)) => (name, Some(sub)),
            None => (text, None),
        },
    };
    let package_ok = package
        .as_bytes()
        .first()
        .is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        && package.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'_' || b == b'-'
        });
    let subpath_ok = subpath.is_none_or(|sub| {
        !sub.is_empty()
            && sub.split('/').all(|part| {
                !part.is_empty()
                    && part
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_' || b == b'-')
            })
    });
    package_ok && subpath_ok
}

/// Checks the contributions of a contributor (checkContributes of the reader).
fn check_contributes(where_: &str, id: &str, raw: &Value) -> Result<(), String> {
    let contributes = raw
        .as_object()
        .ok_or_else(|| format!("{where_}: contributes must be an object"))?;
    for name in sorted_keys(contributes) {
        let dot = name.find('.');
        let Some(dot) = dot.filter(|&dot| is_id(&name[..dot]) && is_id(&name[dot + 1..])) else {
            return Err(format!(
                "{where_}: contributes {name} must be <plugin id>.<point>"
            ));
        };
        if &name[..dot] == id {
            return Err(format!(
                "{where_}: contributes to its own extension point {name}"
            ));
        }
        let items = contributes[name.as_str()]
            .as_array()
            .filter(|items| !items.is_empty())
            .ok_or_else(|| format!("{where_}: contributes {name} must be a non-empty array"))?;
        for (index, item) in items.iter().enumerate() {
            let at = format!("{where_}: contributes {name} item {}", index + 1);
            let entry = item
                .as_object()
                .ok_or_else(|| format!("{at} must be an object"))?;
            if !is_range(entry.get("range")) {
                return Err(format!(
                    "{at} range {} is invalid",
                    js_field_text(entry, "range")
                ));
            }
            if !is_module_path(entry.get("module")) {
                return Err(format!(
                    "{at} module must be a JavaScript path inside the package"
                ));
            }
        }
    }
    Ok(())
}

/// Limits of the programs declaration (docs/spec/plugins.md#pluginjson). Byte limits count UTF-8 bytes, as the reader does.
const PROGRAM_TEXT_MAX_BYTES: usize = 255;
const PROGRAM_SLOTS_MAX: usize = 16;
const PROGRAM_PATTERN_MAX_BYTES: usize = 512;

/// Reports whether a program name has the form `[a-z][a-z0-9-]*`.
fn is_program_name(name: &str) -> bool {
    let mut chars = name.chars();
    matches!(chars.next(), Some('a'..='z'))
        && chars.all(|c| matches!(c, 'a'..='z' | '0'..='9' | '-'))
}

/// The prefix of a program that names a file of the plugin itself, resolved in its installed version folder.
pub const PROGRAM_PLUGIN_PREFIX: &str = "plugin:";

/// Reports whether path, the text after PROGRAM_PLUGIN_PREFIX, is a relative path of `/` separated segments that are none empty,
/// `.` or `..`, and has no backslash (docs/spec/native-surfaces.md#program-runs). The hosts check the same rule.
pub fn plugin_path_valid(path: &str) -> bool {
    !path.is_empty()
        && !path.contains('\\')
        && path
            .split('/')
            .all(|segment| !segment.is_empty() && segment != "." && segment != "..")
}

/// The expression that a program pattern compiles to: it must match the whole argument (docs/spec/native-surfaces.md#program-runs).
/// The host matcher compiles this same source.
pub(crate) fn program_pattern_source(pattern: &str) -> String {
    format!("^(?:{pattern})$")
}

/// The most characters of the label of an account kind (docs/spec/plugins.md#accounts).
const ACCOUNT_LABEL_MAX: usize = 40;

fn has_whitespace(text: &str) -> bool {
    text.chars().any(char::is_whitespace)
}

fn check_provider_models(at: &str, interface_kind: &str, raw: &Value) -> Result<(), String> {
    let models = raw
        .as_array()
        .ok_or_else(|| format!("{at} models must be a list of {{alias, model}}"))?;
    let mut seen = BTreeSet::new();
    for (index, row) in models.iter().enumerate() {
        let row = row
            .as_object()
            .filter(|row| row.len() == 2 && row.contains_key("alias") && row.contains_key("model"))
            .ok_or_else(|| format!("{at} models must be a list of {{alias, model}}"))?;
        let alias = row.get("alias").and_then(Value::as_str);
        let model = row.get("model").and_then(Value::as_str);
        let reason = match alias {
            None | Some("") => Some("별칭을 입력한다."),
            Some(alias) if seen.contains(alias) => Some("이미 있는 별칭이다."),
            Some(alias) if interface_kind == "claude" && !["opus", "sonnet", "haiku", "fast"].contains(&alias) => {
                Some("opus, sonnet, haiku, fast 중 하나다.")
            }
            Some(alias) if has_whitespace(alias) => Some("별칭에 공백을 쓸 수 없다."),
            _ if model.is_none_or(|model| model.is_empty() || has_whitespace(model)) => Some("모델을 입력한다."),
            _ => None,
        };
        if let Some(reason) = reason {
            return Err(format!("{at} models row {}: {reason}", index + 1));
        }
        // default: a row without an alias returned its reason above, so the alias is a text here.
        seen.insert(alias.unwrap_or_default().to_string());
    }
    Ok(())
}

fn check_account_providers(at: &str, raw: &Value, kinds: &BTreeSet<String>) -> Result<(), String> {
    let providers = raw
        .as_array()
        .ok_or_else(|| format!("{at} providers must be a list of {{id, label, interface, base, models?}}"))?;
    let mut seen = BTreeSet::new();
    for provider in providers {
        let provider = provider
            .as_object()
            .filter(|provider| {
                (provider.len() == 4 || provider.len() == 5)
                    && ["id", "label", "interface", "base"].iter().all(|key| provider.contains_key(*key))
                    && provider.keys().all(|key| ["id", "label", "interface", "base", "models"].contains(&key.as_str()))
            })
            .ok_or_else(|| format!("{at} providers must be a list of {{id, label, interface, base, models?}}"))?;
        let id = provider
            .get("id")
            .and_then(Value::as_str)
            .filter(|id| is_id(id));
        let Some(id) = id else {
            return Err(format!(
                "{at} provider {} is not of the form [a-z][a-z0-9-]*",
                provider.get("id").map_or_else(|| "undefined".to_string(), js_value_text)
            ));
        };
        if !seen.insert(id.to_string()) || kinds.contains(id) {
            return Err(format!("{at} provider {id} repeats or names a kind"));
        }
        let label = provider.get("label").and_then(Value::as_str);
        if !label.is_some_and(|label| (1..=ACCOUNT_LABEL_MAX).contains(&char_length(label))) {
            return Err(format!("{at} provider {id} label must be the label of a kind"));
        }
        let interface_kind = provider.get("interface").and_then(Value::as_str);
        if !interface_kind.is_some_and(|interface_kind| kinds.contains(interface_kind)) {
            return Err(format!(
                "{at} provider {id} interface {} is not a declared kind",
                provider.get("interface").map_or_else(|| "undefined".to_string(), js_value_text)
            ));
        }
        let base = provider.get("base").and_then(Value::as_str);
        let base_valid = base.is_some_and(|base| {
            let Some(address) = base.strip_prefix("https://").or_else(|| base.strip_prefix("http://")) else {
                return false;
            };
            // default: an address without a slash is a host without a path.
            let (host, path) = address.split_once('/').unwrap_or((address, ""));
            !host.is_empty()
                && !host.chars().any(char::is_whitespace)
                && !path.chars().any(char::is_whitespace)
                && !base.ends_with('/')
        });
        if !base_valid {
            return Err(format!("{at} provider {id} base must be an http or https address without a trailing slash"));
        }
        if let Some(models) = provider.get("models") {
            // default: a provider without an interface of a kind returned its error above, so the interface is a text here.
            check_provider_models(&format!("{at} provider {id}"), interface_kind.unwrap_or_default(), models)?;
        }
    }
    Ok(())
}

/// Checks the accounts declaration (docs/spec/plugins.md#accounts): the kinds of the accounts and the programs that the
/// workbench runs for them.
fn check_accounts(where_: &str, manifest: &Map<String, Value>) -> Result<(), String> {
    let at = format!("{where_}: accounts");
    let accounts = manifest
        .get("accounts")
        .and_then(Value::as_object)
        .filter(|accounts| {
            accounts.contains_key("kinds")
                && accounts.contains_key("programs")
                && accounts.keys().all(|key| ["kinds", "programs", "providers"].contains(&key.as_str()))
        })
        .ok_or_else(|| format!("{at} must be {{kinds, programs}}"))?;
    let kinds = accounts
        .get("kinds")
        .and_then(Value::as_array)
        .filter(|kinds| !kinds.is_empty())
        .and_then(|kinds| {
            kinds
                .iter()
                .map(|kind| {
                    kind.as_object().filter(|kind| {
                        kind.len() == 2 && kind.contains_key("value") && kind.contains_key("label")
                    })
                })
                .collect::<Option<Vec<_>>>()
        })
        .ok_or_else(|| format!("{at} kinds must be a non-empty list of {{value, label}}"))?;
    let mut seen = std::collections::HashSet::new();
    let mut kind_values = BTreeSet::new();
    for kind in kinds {
        let value = kind
            .get("value")
            .and_then(Value::as_str)
            .filter(|value| is_id(value))
            .ok_or_else(|| {
                format!(
                    "{at} kind {} is not of the form [a-z][a-z0-9-]*",
                    js_field_text(kind, "value")
                )
            })?;
        kind_values.insert(value.to_string());
        if !seen.insert(value) {
            return Err(format!("{at} kind {value} repeats"));
        }
        let count = kind
            .get("label")
            .and_then(Value::as_str)
            .map(|label| label.chars().count());
        if !count.is_some_and(|count| (1..=ACCOUNT_LABEL_MAX).contains(&count)) {
            return Err(format!(
                "{at} kind {value} label must be 1 to {ACCOUNT_LABEL_MAX} characters"
            ));
        }
    }
    if let Some(providers) = accounts.get("providers") {
        check_account_providers(&at, providers, &kind_values)?;
    }
    let roles = ["status", "login", "logout"];
    let programs = accounts
        .get("programs")
        .and_then(Value::as_object)
        .filter(|programs| {
            programs.len() == roles.len()
                && roles
                    .iter()
                    .all(|role| programs.get(*role).is_some_and(Value::is_string))
        })
        .ok_or_else(|| format!("{at} programs must be {{status, login, logout}}"))?;
    let declared = manifest
        .get("programs")
        .and_then(Value::as_object)
        .ok_or_else(|| format!("{where_}: accounts need a programs declaration"))?;
    for role in roles {
        // default: the filter above holds a text for each role, so the empty name never stands.
        let name = programs[role].as_str().unwrap_or_default();
        let entry = declared
            .get(name)
            .and_then(Value::as_object)
            .ok_or_else(|| format!("{at} program {name} is not declared"))?;
        // The workbench passes the kind and the home folder of the account as the two arguments
        // (docs/spec/native-surfaces.md#account-runs).
        let two_patterns = entry
            .get("args")
            .and_then(Value::as_array)
            .is_some_and(|args| args.len() == 2 && args.iter().all(Value::is_object));
        if !two_patterns {
            return Err(format!(
                "{at} program {name} must take two pattern arguments"
            ));
        }
    }
    let key = manifest
        .get("data")
        .and_then(Value::as_object)
        .and_then(|data| data.get("accounts"))
        .and_then(Value::as_object);
    let declared_key = key.is_some_and(|key| {
        key.get("scope").and_then(Value::as_str) == Some("plugin")
            && key
                .get("default")
                .and_then(Value::as_array)
                .is_some_and(Vec::is_empty)
    });
    if !declared_key {
        return Err(format!(
            "{at} requires the data key accounts with the scope plugin and the default []"
        ));
    }
    Ok(())
}

/// Checks the programs declaration: the programs that a page runs through a view call.
fn check_programs(where_: &str, raw: &Value) -> Result<(), String> {
    let programs = raw
        .as_object()
        .ok_or_else(|| format!("{where_}: programs must be an object"))?;
    let mut names: Vec<&String> = programs.keys().collect();
    names.sort();
    for name in names {
        if !is_program_name(name) {
            return Err(format!(
                "{where_}: programs.{name} name must match [a-z][a-z0-9-]*"
            ));
        }
        let at = format!("{where_}: programs.{name}");
        let entry = programs[name]
            .as_object()
            .ok_or_else(|| format!("{at} must be an object"))?;
        let mut members: Vec<&String> = entry.keys().collect();
        members.sort();
        for member in members {
            if member != "program" && member != "args" {
                return Err(format!("{at} member {member} is unknown"));
            }
        }
        let program = entry
            .get("program")
            .and_then(Value::as_str)
            .filter(|program| {
                !program.is_empty() && program.len() <= PROGRAM_TEXT_MAX_BYTES && !has_control_character(program)
            })
            .ok_or_else(|| {
                format!(
                    "{at} program must be a non-empty text of at most {PROGRAM_TEXT_MAX_BYTES} bytes without a control character"
                )
            })?;
        if let Some(path) = program.strip_prefix(PROGRAM_PLUGIN_PREFIX)
            && !plugin_path_valid(path)
        {
            return Err(format!(
                "{at} program plugin path must be a relative path of / separated segments that are not empty, . or .., without a backslash"
            ));
        }
        let Some(raw_args) = entry.get("args") else {
            continue;
        };
        let slots = raw_args
            .as_array()
            .filter(|slots| slots.len() <= PROGRAM_SLOTS_MAX)
            .ok_or_else(|| {
                format!("{at} args must be an array of at most {PROGRAM_SLOTS_MAX} slots")
            })?;
        for (index, slot) in slots.iter().enumerate() {
            let number = index + 1;
            if slot.is_string() {
                continue;
            }
            let slot_error = format!(
                "{at} args slot {number} must be a text or an object with the member pattern only"
            );
            let object = slot
                .as_object()
                .filter(|object| object.len() == 1)
                .ok_or_else(|| slot_error.clone())?;
            let pattern = object.get("pattern").ok_or(slot_error)?;
            match pattern.as_str() {
                Some(text) if text.len() <= PROGRAM_PATTERN_MAX_BYTES => {
                    if let Err(error) = regex::Regex::new(&program_pattern_source(text)) {
                        return Err(format!("{at} pattern does not compile: {error}"));
                    }
                }
                _ => {
                    return Err(format!(
                        "{at} args slot {number} pattern must be a text of at most {PROGRAM_PATTERN_MAX_BYTES} bytes"
                    ));
                }
            }
        }
    }
    Ok(())
}

/// Returns the declared keys of the settings declaration of a plugin: the key of each item of each section of each page
/// (docs/spec/settings.md#declarations). An item with a source declares no key. A declaration that is not an array of pages
/// of sections of items is refused, because a background cannot name its keys.
fn declared_setting_keys(
    where_: &str,
    settings: Option<&Value>,
) -> Result<BTreeSet<String>, String> {
    let malformed = || format!("{where_} background: settings must be an array of pages");
    let mut keys = BTreeSet::new();
    let Some(settings) = settings else {
        return Ok(keys); // default: a plugin without a settings declaration declares no key.
    };
    for page in settings.as_array().ok_or_else(malformed)? {
        let sections = page["sections"].as_array().ok_or_else(malformed)?;
        for section in sections {
            let items = section["items"].as_array().ok_or_else(malformed)?;
            for item in items {
                let item = item.as_object().ok_or_else(malformed)?;
                if let Some(key) = item.get("key").and_then(Value::as_str) {
                    keys.insert(key.to_string());
                }
            }
        }
    }
    Ok(keys)
}

/// Checks the background declaration (checkBackground of the reader). `sidecars` are the dependency names.
fn check_background(
    where_: &str,
    raw: &Value,
    sidecars: &[&str],
    settings: Option<&Value>,
) -> Result<(), String> {
    let background = raw
        .as_object()
        .ok_or_else(|| format!("{where_}: background must be an object"))?;
    only(
        &format!("{where_} background"),
        background,
        &["sidecar", "operation", "settings", "directory", "params"],
    )?;
    if let Some(fields_raw) = background.get("settings") {
        let fields = fields_raw.as_object().ok_or_else(|| {
            format!("{where_} background: settings must map request fields to setting names")
        })?;
        let mut declared: Option<BTreeSet<String>> = None;
        for field in sorted_keys(fields) {
            if field == "operation" {
                return Err(format!(
                    "{where_} background: a setting cannot replace operation"
                ));
            }
            if declared.is_none() {
                declared = Some(declared_setting_keys(where_, settings)?);
            }
            let setting = fields[field.as_str()].as_str();
            let is_declared =
                setting.is_some_and(|s| declared.as_ref().is_some_and(|keys| keys.contains(s)));
            if !is_declared {
                return Err(format!(
                    "{where_} background: setting {} is not declared by the plugin",
                    js_value_text(&fields[field.as_str()])
                ));
            }
        }
    }
    // directory names the request field that receives the start directory of the tab, and params maps request fields to tab
    // parameters (docs/spec/plugins.md#background-sessions). Neither names a field of settings.
    let setting_fields = background.get("settings").and_then(Value::as_object);
    let names_setting =
        |field: &str| setting_fields.is_some_and(|fields| fields.contains_key(field));
    if let Some(raw) = background.get("directory") {
        let directory = raw
            .as_str()
            .filter(|text| !text.is_empty())
            .ok_or_else(|| {
                format!("{where_} background: directory must be a request field name")
            })?;
        if directory == "operation" {
            return Err(format!(
                "{where_} background: directory cannot replace operation"
            ));
        }
        if names_setting(directory) {
            return Err(format!(
                "{where_} background: field {directory} of settings is named again by directory"
            ));
        }
    }
    if let Some(raw) = background.get("params") {
        let params = raw.as_object().ok_or_else(|| {
            format!("{where_} background: params must map request fields to tab parameter names")
        })?;
        for field in sorted_keys(params) {
            if field == "operation" {
                return Err(format!(
                    "{where_} background: a tab parameter cannot replace operation"
                ));
            }
            if !params[field.as_str()]
                .as_str()
                .is_some_and(|param| !param.is_empty())
            {
                return Err(format!(
                    "{where_} background: the tab parameter of field {field} must be a non-empty name"
                ));
            }
            if names_setting(field) {
                return Err(format!(
                    "{where_} background: field {field} of settings is named again by params"
                ));
            }
        }
    }
    let sidecar = background.get("sidecar").and_then(Value::as_str);
    if !sidecar.is_some_and(|s| sidecars.contains(&s)) {
        return Err(format!(
            "{where_} background: sidecar must be declared by the plugin"
        ));
    }
    if !background
        .get("operation")
        .and_then(Value::as_str)
        .is_some_and(|op| !op.is_empty())
    {
        return Err(format!(
            "{where_} background: operation must be a non-empty string"
        ));
    }
    Ok(())
}

/// Whether the value is the page of a view: a path inside the release that ends in .html, with no empty, `.`, `..` or
/// `.binary` segment (isViewPage of the reader).
fn is_view_page(value: Option<&Value>) -> bool {
    value.and_then(Value::as_str).is_some_and(|page| {
        !page.is_empty()
            && page.ends_with(".html")
            && page
                .split('/')
                .all(|segment| !matches!(segment, "" | "." | ".." | ".binary"))
    })
}

/// Checks the service of plugin.json (checkService of the reader): {page}, whose page is a path inside the plugin release
/// that ends in .html (docs/spec/plugins.md#services).
fn check_service(where_: &str, raw: &Value) -> Result<(), String> {
    let Some(service) = raw
        .as_object()
        .filter(|service| service.len() == 1 && service.contains_key("page"))
    else {
        return Err(format!("{where_}: service must be {{page}}"));
    };
    if !is_view_page(service.get("page")) {
        return Err(format!(
            "{where_}: service page must be a path inside the plugin release that ends in .html"
        ));
    }
    Ok(())
}

/// The major and minor version of the plugin UI vocabulary of core (UI_VOCABULARY of docs/spec/plugin-ui.json).
const UI_VOCABULARY_MAJOR: &str = "1";
const UI_VOCABULARY_MINOR: &str = "0";
/// The largest state of a spec surface in bytes (UI_CAPS of docs/spec/plugin-ui.json).
const UI_STATE_BYTES: f64 = 4194304.0;

/// Whether the text is a version number without a leading zero: 0|[1-9][0-9]*.
fn is_version_number(text: &str) -> bool {
    text == "0"
        || (!text.is_empty()
            && !text.starts_with('0')
            && text.bytes().all(|byte| byte.is_ascii_digit()))
}

/// Whether the name is a ui surface name: ^[a-z][a-z0-9-]{0,63}$.
fn is_ui_surface_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 64
        && bytes[0].is_ascii_lowercase()
        && bytes[1..]
            .iter()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-')
}

/// Whether the value is a spec file: a path inside the release that ends in .json, with no empty, `.`, `..` or `.binary`
/// segment (isSpecFile of the reader).
fn is_spec_file(value: Option<&Value>) -> bool {
    value.and_then(Value::as_str).is_some_and(|path| {
        !path.is_empty()
            && path.ends_with(".json")
            && path
                .split('/')
                .all(|segment| !matches!(segment, "" | "." | ".." | ".binary"))
    })
}

/// Checks the ui of plugin.json (checkUi of the reader): {vocabulary, surfaces, components?}
/// (docs/spec/plugin-ui.md#declaration). The map of serde_json is sorted, so the names are read in the sorted order of
/// the other readers.
fn check_ui(where_: &str, raw: &Value) -> Result<(), String> {
    let Some(ui) = raw.as_object().filter(|ui| {
        ui.contains_key("vocabulary")
            && ui.contains_key("surfaces")
            && ui
                .keys()
                .all(|key| matches!(key.as_str(), "vocabulary" | "surfaces" | "components"))
    }) else {
        return Err(format!(
            "{where_}: ui must be {{vocabulary, surfaces, components?}}"
        ));
    };
    let vocabulary = ui.get("vocabulary").and_then(Value::as_str);
    let Some((text, major, minor)) = vocabulary.and_then(|text| {
        text.split_once('.')
            .filter(|(major, minor)| is_version_number(major) && is_version_number(minor))
            .map(|(major, minor)| (text, major, minor))
    }) else {
        return Err(format!("{where_}: ui vocabulary must be <major>.<minor>"));
    };
    // The numbers have no leading zero, so a longer number is the larger one and numbers of one length compare as texts.
    let minor_above = (minor.len(), minor) > (UI_VOCABULARY_MINOR.len(), UI_VOCABULARY_MINOR);
    if major != UI_VOCABULARY_MAJOR || minor_above {
        return Err(format!(
            "{where_}: ui vocabulary {text} is not supported by core {UI_VOCABULARY_MAJOR}.{UI_VOCABULARY_MINOR}"
        ));
    }
    if ui.contains_key("components") && !is_spec_file(ui.get("components")) {
        return Err(format!(
            "{where_}: ui components must be a path inside the plugin release that ends in .json"
        ));
    }
    let Some(surfaces) = ui
        .get("surfaces")
        .and_then(Value::as_object)
        .filter(|surfaces| !surfaces.is_empty())
    else {
        return Err(format!("{where_}: ui surfaces must be a non-empty object"));
    };
    for name in sorted_keys(surfaces) {
        if !is_ui_surface_name(name) {
            return Err(format!(
                "{where_}: ui surface name {name} must match ^[a-z][a-z0-9-]{{0,63}}$"
            ));
        }
        let Some(surface) = surfaces[name.as_str()].as_object().filter(|surface| {
            surface.contains_key("spec")
                && surface.keys().all(|key| key == "spec" || key == "state")
        }) else {
            return Err(format!(
                "{where_}: ui surface {name} must be {{spec, state?}}"
            ));
        };
        if !is_spec_file(surface.get("spec")) {
            return Err(format!(
                "{where_}: ui surface {name} spec must be a path inside the plugin release that ends in .json"
            ));
        }
        let Some(raw) = surface.get("state") else {
            continue;
        };
        let Some(state) = raw
            .as_object()
            .filter(|state| state.keys().all(|key| key == "maxBytes"))
        else {
            return Err(format!(
                "{where_}: ui surface {name} state must be {{maxBytes?}}"
            ));
        };
        if let Some(max_bytes) = state.get("maxBytes")
            && !integer_value(Some(max_bytes))
                .is_some_and(|bytes| (1.0..=UI_STATE_BYTES).contains(&bytes))
        {
            return Err(format!(
                "{where_}: ui surface {name} state maxBytes must be a positive integer up to {}",
                UI_STATE_BYTES as u64
            ));
        }
    }
    Ok(())
}

/// The compositions of plugin.json that name a spec surface: the surface, the sections and the tab overlays
/// (specCompositions of the reader).
fn spec_compositions(manifest: &Map<String, Value>) -> Vec<&Map<String, Value>> {
    let mut compositions = vec![];
    if let Some(surface) = manifest.get("surface") {
        compositions.push(&surface["composition"]);
    }
    for list in ["sections", "tabOverlays"] {
        if let Some(items) = manifest.get(list).and_then(Value::as_array) {
            compositions.extend(items.iter().map(|item| &item["composition"]));
        }
    }
    compositions
        .into_iter()
        .filter_map(Value::as_object)
        .filter(|composition| composition.get("kind").and_then(Value::as_str) == Some("spec"))
        .collect()
}

/// Runs the cross checks of ui (checkUiNames of the reader): a spec composition requires ui and a service, and every
/// spec surface is named by a composition.
fn check_ui_names(where_: &str, manifest: &Map<String, Value>) -> Result<(), String> {
    let specs = spec_compositions(manifest);
    if !specs.is_empty() && !manifest.contains_key("ui") {
        return Err(format!("{where_}: a spec composition requires ui"));
    }
    if !specs.is_empty() && !manifest.contains_key("service") {
        return Err(format!("{where_}: a spec composition requires a service"));
    }
    // check_ui has accepted the ui, so its surfaces are an object.
    let Some(surfaces) = manifest
        .get("ui")
        .and_then(|ui| ui.get("surfaces"))
        .and_then(Value::as_object)
    else {
        return Ok(());
    };
    let named: BTreeSet<&str> = specs
        .iter()
        .filter_map(|composition| composition.get("ui").and_then(Value::as_str))
        .collect();
    for name in sorted_keys(surfaces) {
        if !named.contains(name.as_str()) {
            return Err(format!(
                "{where_}: ui surface {name} is named by no composition"
            ));
        }
    }
    Ok(())
}

/// Checks the dialogs of plugin.json (checkDialogs of the reader): each name has the form of a region name and maps to
/// {page, regions?}, whose page is a page of the plugin as the page of a view composition and whose regions are the regions
/// of a view composition (docs/spec/plugins.md#dialogs). The map of serde_json is sorted, so the names are read in the
/// sorted order of the other readers.
fn check_dialogs(where_: &str, raw: &Value, sidecars: &[&str]) -> Result<(), String> {
    let Some(dialogs) = raw.as_object() else {
        return Err(format!("{where_}: dialogs must be an object"));
    };
    for (name, dialog) in dialogs {
        if !is_region_name(name) {
            return Err(format!("{where_}: dialogs.{name} is not a dialog name"));
        }
        let Some(dialog) = dialog.as_object().filter(|dialog| {
            dialog.contains_key("page")
                && dialog.keys().all(|key| key == "page" || key == "regions")
        }) else {
            return Err(format!(
                "{where_}: dialogs.{name} must be {{page, regions?}}"
            ));
        };
        if !is_view_page(dialog.get("page")) {
            return Err(format!(
                "{where_}: dialogs.{name} page must be a path inside the plugin release that ends in .html"
            ));
        }
        let Some(raw) = dialog.get("regions") else {
            continue;
        };
        let regions = raw
            .as_array()
            .filter(|list| !list.is_empty())
            .ok_or_else(|| {
                format!("{where_}: dialogs.{name} composition: regions must be a non-empty array")
            })?;
        check_regions(&format!("{where_}: dialogs.{name}"), regions, &[], sidecars)?;
    }
    Ok(())
}

/// Checks the regions and the overlays of a view (checkRegions of the reader).
fn check_regions(
    where_: &str,
    regions: &[Value],
    overlays: &[Value],
    sidecars: &[&str],
) -> Result<(), String> {
    let mut names = BTreeSet::new();
    for item in regions {
        let region = item
            .as_object()
            .ok_or_else(|| format!("{where_} composition region: expected an object"))?;
        let name = match region.get("name").and_then(Value::as_str) {
            Some(name) if is_region_name(name) => name,
            _ => {
                return Err(format!(
                    "{where_} composition: invalid region name {}",
                    js_field_text(region, "name")
                ));
            }
        };
        if !names.insert(name) {
            return Err(format!("{where_} composition: duplicate name {name}"));
        }
        let region_where = format!("{where_} composition region {name}");
        match region.get("kind").and_then(Value::as_str) {
            Some("document") => {
                only(&region_where, region, &["name", "kind", "input"])?;
                if region.get("input").and_then(Value::as_str) != Some("native") {
                    return Err(format!("{region_where}: document input must be native"));
                }
            }
            Some("image") => {
                only(
                    &region_where,
                    region,
                    &["name", "kind", "sidecar", "present", "input"],
                )?;
                if region.get("input").and_then(Value::as_str) != Some("dom") {
                    return Err(format!("{region_where}: image input must be dom"));
                }
                let sidecar = region.get("sidecar").and_then(Value::as_str);
                if !sidecar.is_some_and(|s| sidecars.contains(&s)) {
                    return Err(format!(
                        "{region_where}: sidecar must be declared by the plugin"
                    ));
                }
                // The presentation mode has no default (docs/spec/native-surfaces.md#image-regions).
                if !matches!(
                    region.get("present").and_then(Value::as_str),
                    Some("copy" | "lease")
                ) {
                    return Err(format!(
                        "{region_where}: image present must be copy or lease"
                    ));
                }
            }
            _ => return Err(format!("{region_where}: kind must be document or image")),
        }
    }
    for item in overlays {
        match item.as_str() {
            Some(overlay) if is_region_name(overlay) => {
                if !names.insert(overlay) {
                    return Err(format!("{where_} composition: duplicate name {overlay}"));
                }
            }
            _ => {
                return Err(format!(
                    "{where_} composition: invalid overlay name {}",
                    js_value_text(item)
                ));
            }
        }
    }
    Ok(())
}

/// Checks the composition of a surface (checkComposition of the reader). `sidecars` are the dependency names, and
/// `ui_surfaces` the surfaces of ui.surfaces when plugin.json declares ui.
fn check_composition(
    where_: &str,
    raw: &Value,
    sidecars: &[&str],
    ui_surfaces: Option<&Map<String, Value>>,
) -> Result<(), String> {
    let composition = raw
        .as_object()
        .ok_or_else(|| format!("{where_}: composition must be an object"))?;
    match composition.get("kind").and_then(Value::as_str) {
        Some("spec") => {
            if !composition.contains_key("ui") || composition.len() != 2 {
                return Err(format!(
                    "{where_} composition: spec composition must be {{kind, ui}}"
                ));
            }
            // Without ui the cross check of validate_manifest refuses the plugin with "a spec composition requires ui".
            if let Some(surfaces) = ui_surfaces
                && !composition
                    .get("ui")
                    .and_then(Value::as_str)
                    .is_some_and(|name| surfaces.contains_key(name))
            {
                return Err(format!(
                    "{where_} composition: ui {} is not a surface of ui.surfaces",
                    js_field_text(composition, "ui")
                ));
            }
            Ok(())
        }
        Some("dom") => Err(format!(
            "{where_} composition: kind dom is removed; the composition takes kind view"
        )),
        Some("view") => {
            only(
                &format!("{where_} composition"),
                composition,
                &["kind", "page", "regions", "overlays"],
            )?;
            if !composition.contains_key("page") {
                return Err(format!(
                    "{where_} composition: view composition requires page"
                ));
            }
            if !is_view_page(composition.get("page")) {
                return Err(format!(
                    "{where_} composition: page must be a path inside the plugin release that ends in .html"
                ));
            }
            let regions: &[Value] = match composition.get("regions") {
                None => &[],
                Some(raw) => raw
                    .as_array()
                    .filter(|list| !list.is_empty())
                    .map(Vec::as_slice)
                    .ok_or_else(|| {
                        format!("{where_} composition: regions must be a non-empty array")
                    })?,
            };
            let overlays: &[Value] = match composition.get("overlays") {
                None => &[],
                Some(raw) => raw
                    .as_array()
                    .map(Vec::as_slice)
                    .ok_or_else(|| format!("{where_} composition: overlays must be an array"))?,
            };
            check_regions(where_, regions, overlays, sidecars)
        }
        Some("hybrid") => Err(format!(
            "{where_} composition: kind hybrid is removed; the composition takes kind view"
        )),
        _ => Err(format!(
            "{where_} composition: composition kind must be view or spec"
        )),
    }
}

/// Checks the menu of a surface (checkMenu of the reader).
fn check_menu(where_: &str, raw: &Value, commands: &[&str]) -> Result<(), String> {
    let menu = raw
        .as_array()
        .filter(|list| !list.is_empty() && list.len() <= 16)
        .ok_or_else(|| format!("{where_}: surface menu must be an array of 1 to 16 items"))?;
    let mut seen = BTreeSet::new();
    for item in menu {
        let entry = item
            .as_object()
            .ok_or_else(|| format!("{where_}: a surface menu item must be an object"))?;
        only(
            &format!("{where_} surface menu item"),
            entry,
            &["command", "title"],
        )?;
        let command = entry.get("command").and_then(Value::as_str);
        let Some(command) = command.filter(|c| !c.is_empty() && commands.contains(c)) else {
            return Err(format!(
                "{where_}: surface menu command {} must name a command declared in exposes",
                js_field_text(entry, "command")
            ));
        };
        if !seen.insert(command) {
            return Err(format!(
                "{where_}: surface menu command {command} is repeated"
            ));
        }
        let title = entry.get("title").and_then(Value::as_str);
        if !title.is_some_and(|t| (1..=MENU_TITLE_MAX).contains(&char_length(t))) {
            return Err(format!(
                "{where_}: surface menu title of {command} must be 1 to {MENU_TITLE_MAX} characters"
            ));
        }
    }
    Ok(())
}

/// Checks the files that a surface opens (checkOpens of the reader). `params` is the surface params schema.
fn check_opens(where_: &str, raw: &Value, params: Option<&Value>) -> Result<(), String> {
    let opens = raw
        .as_object()
        .ok_or_else(|| format!("{where_}: surface opens must be an object"))?;
    only(&format!("{where_} surface opens"), opens, &["extensions"])?;
    let path_type = params
        .and_then(|p| p.get("properties"))
        .and_then(|p| p.get("path"))
        .and_then(|p| p.get("type"))
        .and_then(Value::as_str);
    if path_type != Some("string") {
        return Err(format!(
            "{where_}: surface opens requires surface params with a string property path"
        ));
    }
    let extensions = opens
        .get("extensions")
        .and_then(Value::as_array)
        .filter(|list| !list.is_empty())
        .ok_or_else(|| format!("{where_}: surface opens extensions must be a non-empty array"))?;
    let mut seen = BTreeSet::new();
    for item in extensions {
        let extension = item.as_str();
        match extension {
            Some(e)
                if !e.is_empty()
                    && e.bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()) => {}
            _ => {
                return Err(format!(
                    "{where_}: surface opens extension {} must be lowercase letters and digits",
                    js_value_text(item)
                ));
            }
        }
        // default: a non-text extension was refused above, so this key is never empty.
        if !seen.insert(extension.unwrap_or_default()) {
            return Err(format!(
                "{where_}: surface opens extension {} is repeated",
                js_value_text(item)
            ));
        }
    }
    Ok(())
}

/// Checks an unload declaration of a surface or a section (docs/spec/plugins.md#memory-saver).
fn check_unload(where_: &str, label: &str, raw: &Value) -> Result<(), String> {
    check_state_declaration(where_, label, "unload", raw)
}

/// Checks a stored state declaration {format, maxBytes} with positive integers: the unload of a surface or a section
/// (docs/spec/plugins.md#memory-saver) and the state of a tab overlay (docs/spec/plugins.md#overlay-state). `label` names the owner
/// and `member` the declaring member in the messages.
fn check_state_declaration(
    where_: &str,
    label: &str,
    member: &str,
    raw: &Value,
) -> Result<(), String> {
    let declaration = raw.as_object();
    let valid = declaration.is_some_and(|d| {
        integer_value(d.get("format")).is_some_and(|f| f >= 1.0)
            && integer_value(d.get("maxBytes")).is_some_and(|m| m >= 1.0)
    });
    let declaration = match (valid, declaration) {
        (true, Some(declaration)) => declaration,
        _ => {
            return Err(format!(
                "{where_}: {label} {member} must be {{format, maxBytes}} with positive integers"
            ));
        }
    };
    only(
        &format!("{where_} {label} {member}"),
        declaration,
        &["format", "maxBytes"],
    )
}

/// Checks the surface declaration (validateManifest of the reader).
fn check_surface(
    where_: &str,
    manifest: &Map<String, Value>,
    raw: &Value,
    sidecars: &[&str],
    ui_surfaces: Option<&Map<String, Value>>,
) -> Result<(), String> {
    let surface = raw
        .as_object()
        .ok_or_else(|| format!("{where_}: surface must be an object"))?;
    only(
        &format!("{where_} surface"),
        surface,
        &[
            "module",
            "composition",
            "drop",
            "program",
            "params",
            "opens",
            "save",
            "menu",
            "unload",
            "presentations",
        ],
    )?;
    if let Some(raw) = surface.get("presentations") {
        check_presentations(where_, raw)?;
    }
    let commands = declared_commands(manifest);
    if let Some(raw) = surface.get("menu") {
        check_menu(where_, raw, &commands)?;
    }
    if let Some(raw) = surface.get("save")
        && !raw.as_str().is_some_and(|name| commands.contains(&name))
    {
        return Err(format!(
            "{where_}: surface save must name a command declared in exposes"
        ));
    }
    if let Some(raw) = surface.get("params") {
        let is_object_schema = raw
            .as_object()
            .is_some_and(|schema| schema.get("type").and_then(Value::as_str) == Some("object"));
        if !is_object_schema {
            return Err(format!(
                "{where_}: surface params must be a schema of type object"
            ));
        }
        check_schema(&format!("{where_} surface params"), Some(raw))?;
    }
    if let Some(raw) = surface.get("opens") {
        check_opens(where_, raw, surface.get("params"))?;
    }
    if let Some(raw) = surface.get("drop")
        && !raw.as_str().is_some_and(|name| commands.contains(&name))
    {
        return Err(format!(
            "{where_}: surface drop must name a command declared in exposes"
        ));
    }
    if let Some(raw) = surface.get("program") {
        check_program(where_, raw, manifest)?;
    }
    if surface.contains_key("module") {
        return Err(format!(
            "{where_}: surface module is removed; a surface is a view (docs/spec/plugins.md#view-surfaces)"
        ));
    }
    let composition = surface
        .get("composition")
        .ok_or_else(|| format!("{where_}: surface requires a composition"))?;
    check_composition(
        &format!("{where_} surface"),
        composition,
        sidecars,
        ui_surfaces,
    )?;
    if let Some(raw) = surface.get("unload") {
        if manifest.contains_key("background") {
            return Err(format!(
                "{where_}: surface unload is forbidden beside background"
            ));
        }
        check_unload(where_, "surface", raw)?;
    }
    if !is_text(manifest.get("mark")) {
        return Err(format!("{where_}: mark is required with a surface"));
    }
    if !is_text(manifest.get("icon")) {
        return Err(format!("{where_}: icon is required with a surface"));
    }
    Ok(())
}

/// Checks the sections of plugin.json (validateManifest of the reader). A section is a view with a composition and a height.
fn check_sections(
    where_: &str,
    id: &str,
    sidecars: &[&str],
    ui_surfaces: Option<&Map<String, Value>>,
    raw: &Value,
) -> Result<(), String> {
    let sections = raw
        .as_array()
        .ok_or_else(|| format!("{where_}: sections must be an array"))?;
    let mut seen = BTreeSet::new();
    for item in sections {
        let section = item
            .as_object()
            .ok_or_else(|| format!("{where_}: section must be an object"))?;
        // The status, module, fill and actions members are removed (docs/spec/plugins.md#sections).
        for field in ["fill", "module", "status", "actions"] {
            if section.contains_key(field) {
                return Err(format!(
                    "{where_}: section {} {field} is removed; a section takes composition and height",
                    js_field_text(section, "id")
                ));
            }
        }
        only(
            &format!("{where_} section"),
            section,
            &["id", "name", "composition", "height", "unload", "caption"],
        )?;
        let section_id = section.get("id").and_then(Value::as_str);
        let section_id = match section_id {
            Some(s) if s.starts_with(&format!("{id}.")) && is_id(&s[id.len() + 1..]) => s,
            _ => {
                return Err(format!(
                    "{where_}: section id {} must be {id}.<name>",
                    js_field_text(section, "id")
                ));
            }
        };
        if !seen.insert(section_id) {
            return Err(format!("{where_}: duplicate section {section_id}"));
        }
        if !is_text(section.get("name")) {
            return Err(format!("{where_}: section {section_id} requires a name"));
        }
        let composition = section
            .get("composition")
            .ok_or_else(|| format!("{where_}: section {section_id} requires composition"))?;
        check_composition(
            &format!("{where_} section {section_id}"),
            composition,
            sidecars,
            ui_surfaces,
        )?;
        let height = section
            .get("height")
            .ok_or_else(|| format!("{where_}: section {section_id} requires height"))?;
        let height_ok = height.as_str() == Some("fill")
            || integer_value(Some(height)).is_some_and(|h| h >= 1.0);
        if !height_ok {
            return Err(format!(
                "{where_}: section {section_id} height must be \"fill\" or a positive integer"
            ));
        }
        // default: caption is optional; a section without it has no caption row in a list set.
        if section.get("caption").is_some_and(|raw| !raw.is_boolean()) {
            return Err(format!(
                "{where_}: section {section_id} caption must be a boolean"
            ));
        }
        if let Some(raw) = section.get("unload") {
            check_unload(where_, &format!("section {section_id}"), raw)?;
        }
    }
    Ok(())
}

/// Checks the preview colors (validateManifest of the reader).
fn check_preview(where_: &str, raw: &Value) -> Result<(), String> {
    let preview = raw
        .as_object()
        .ok_or_else(|| format!("{where_}: preview must be an object"))?;
    only(&format!("{where_} preview"), preview, &["ink"])?;
    if !preview
        .get("ink")
        .and_then(Value::as_str)
        .is_some_and(is_token)
    {
        return Err(format!("{where_}: preview.ink must be a theme token name"));
    }
    Ok(())
}

/// Whether an address setting value is empty, absent or an http or https address of at most 2048 characters
/// ([controls](../../../../docs/spec/settings.md#controls)), the value of an address setting and its default.
pub fn is_setting_address(value: &Value) -> bool {
    match value.as_str() {
        _ if value.is_null() => true,
        Some("") => true,
        Some(text) => {
            char_length(text) <= ADDRESS_MAX
                && ["http://", "https://"].iter().any(|scheme| {
                    text.get(..scheme.len())
                        .is_some_and(|head| head.eq_ignore_ascii_case(scheme))
                        && text[scheme.len()..]
                            .chars()
                            .next()
                            .is_some_and(|c| c != '/')
                })
        }
        None => false,
    }
}

/// The fields that every item may hold (docs/spec/settings.md#declarations).
const SETTING_COMMON_FIELDS: [&str; 6] = [
    "component",
    "label",
    "description",
    "dependsOn",
    "validate",
    "scope",
];

/// The fields that each component takes beyond the common fields (docs/spec/settings.md#controls).
/// The components whose source is a status of core; a plugin page does not hold them.
const SETTING_CORE_STATUS_COMPONENTS: [&str; 8] = [
    "LookPreview",
    "SetList",
    "SetupStatus",
    "PluginHead",
    "InstalledList",
    "BrowseHead",
    "BrowseRow",
    "PluginRow",
];

fn setting_component_fields(component: &str) -> Option<&'static [&'static str]> {
    Some(match component {
        "Toggle" => &["key", "source", "command", "default"],
        "Folder" => &["key", "command", "default"],
        "Segmented" => &[
            "key", "values", "default", "category", "icons", "warnIf", "warn",
        ],
        "Select" => &["key", "values", "category", "default", "warnIf", "warn"],
        "Text" => &[
            "key",
            "kind",
            "consumer",
            "maxLength",
            "default",
            "placeholder",
        ],
        "Number" => &["key", "min", "max", "step", "unit", "default"],
        "Slider" => &["key", "min", "max", "step", "unit", "default"],
        "Search" => &["command", "placeholder", "shortcut"],
        "Badge" => &["source", "tone"],
        "Chip" => &["values", "source", "command", "remove"],
        "Order" => &["key", "default", "rowControls", "note"],
        "Theme" => &["key", "default"],
        "Button" => &["command", "variant", "size", "icon", "iconOnly", "disabled"],
        "Status" | "PluginHead" | "PluginRow" | "InstalledList" | "BrowseHead" | "BrowseRow"
        | "SetList" => &["source", "commands"],
        "LookPreview" => &["source"],
        "AccountList" => &["source", "commands"],
        "SetupStatus" => &["source", "commands"],
        _ => return None,
    })
}

/// The components that show a status, so each names its source.
const SETTING_DATA_COMPONENTS: [&str; 11] = [
    "Status",
    "Badge",
    "PluginHead",
    "PluginRow",
    "InstalledList",
    "BrowseHead",
    "BrowseRow",
    "LookPreview",
    "SetList",
    "AccountList",
    "SetupStatus",
];

/// The data components that name their rows by commands (docs/spec/settings.md#controls).
const SETTING_COMMANDS_COMPONENTS: [&str; 9] = [
    "Status",
    "PluginHead",
    "PluginRow",
    "InstalledList",
    "BrowseHead",
    "BrowseRow",
    "SetList",
    "AccountList",
    "SetupStatus",
];

/// The components that store a value under a key, so they need a key or a source and, with a key, a default.
const SETTING_KEYED_COMPONENTS: [&str; 9] = [
    "Folder",
    "Toggle",
    "Segmented",
    "Select",
    "Text",
    "Number",
    "Slider",
    "Order",
    "Theme",
];

/// The error of a settings declaration: the plugin, then the page, section or item that holds the error.
/// The shape of each rule of a section: its name, the fields it takes, and the fields that name an item (docs/spec/settings.md#declarations).
const SETTING_RULE_SHAPES: [(&str, &[&str], &[&str]); 2] = [
    ("minBelowMax", &["rule", "min", "max"], &["min", "max"]),
    (
        "inRange",
        &["rule", "key", "min", "max", "fix"],
        &["key", "min", "max"],
    ),
];

/// Checks the rules of a section: each names minBelowMax or inRange, takes the fields of that rule, names its items by text, and has
/// a boolean fix.
fn check_setting_rules(where_: &str, place: &str, raw: &Value) -> Result<(), String> {
    let rules = raw
        .as_array()
        .ok_or_else(|| setting_error(where_, place, "rules must be an array"))?;
    for (index, rule) in rules.iter().enumerate() {
        let rule_place = format!("{place}, rule {index}");
        let object = rule
            .as_object()
            .ok_or_else(|| setting_error(where_, &rule_place, "a rule must be an object"))?;
        // default: an absent or non-text rule has the empty name, which no rule shape has, so the check below refuses it.
        let name = object.get("rule").and_then(Value::as_str).unwrap_or("");
        let Some((_, fields, names)) = SETTING_RULE_SHAPES
            .iter()
            .find(|(known, _, _)| *known == name)
        else {
            return Err(setting_error(
                where_,
                &rule_place,
                "rule must be minBelowMax or inRange",
            ));
        };
        setting_unknown(where_, &rule_place, object, fields)?;
        for field in names.iter() {
            if !object.get(*field).is_some_and(Value::is_string) {
                return Err(setting_error(
                    where_,
                    &rule_place,
                    &format!("{field} must be the name of an item"),
                ));
            }
        }
        if object.get("fix").is_some_and(|fix| !fix.is_boolean()) {
            return Err(setting_error(where_, &rule_place, "fix must be a boolean"));
        }
    }
    Ok(())
}

fn setting_error(where_: &str, place: &str, message: &str) -> String {
    if place.is_empty() {
        format!("{where_}: plugin.json settings: {message}")
    } else {
        format!("{where_}: plugin.json settings: {place}: {message}")
    }
}

/// Checks the settings declaration of plugin.json: an array of pages, each of sections, each of items
/// (docs/spec/settings.md#declarations). The flat form of a map of setting names is refused by name.
fn check_settings(where_: &str, raw: &Value, declared: &[&str]) -> Result<(), String> {
    if raw.is_object() {
        return Err(setting_error(
            where_,
            "",
            "the flat form is removed; declare settings as an array of pages (docs/spec/settings.md#declarations)",
        ));
    }
    let pages = raw
        .as_array()
        .ok_or_else(|| setting_error(where_, "", "settings must be an array of pages"))?;
    for page in pages {
        check_setting_page(where_, page, declared)?;
    }
    Ok(())
}

/// Whether the member is a string of from low to high UTF-16 code units (settingText of the reader).
fn setting_text(value: Option<&Value>, low: usize, high: usize) -> bool {
    value
        .and_then(Value::as_str)
        .is_some_and(|text| (low..=high).contains(&char_length(text)))
}

/// Reports the first field of the object that the allowed fields do not name.
fn setting_unknown(
    where_: &str,
    place: &str,
    object: &Map<String, Value>,
    allowed: &[&str],
) -> Result<(), String> {
    match sorted_keys(object)
        .into_iter()
        .find(|key| !allowed.contains(&key.as_str()))
    {
        Some(key) => Err(setting_error(
            where_,
            place,
            &format!("unknown field {key}"),
        )),
        None => Ok(()),
    }
}

/// Whether the member is absent or null.
fn is_absent(map: &Map<String, Value>, key: &str) -> bool {
    map.get(key).is_none_or(Value::is_null)
}

/// Checks one page of the settings declaration.
fn check_setting_page(where_: &str, raw: &Value, declared: &[&str]) -> Result<(), String> {
    let page = raw
        .as_object()
        .ok_or_else(|| setting_error(where_, "", "a page must be an object"))?;
    // default: an absent or non-text id is empty, which the id check below refuses.
    let id = page.get("id").and_then(Value::as_str).unwrap_or("");
    let place = format!("page {id}");
    if !is_id(id) {
        return Err(setting_error(where_, &place, "id must be a lowercase name"));
    }
    setting_unknown(
        where_,
        &place,
        page,
        &["id", "label", "description", "scope", "sections"],
    )?;
    if !setting_text(page.get("label"), 1, SETTING_LABEL_MAX) {
        return Err(setting_error(
            where_,
            &place,
            &format!("label must be 1 to {SETTING_LABEL_MAX} characters"),
        ));
    }
    if !setting_text(page.get("description"), 1, SETTING_DESCRIPTION_MAX) {
        return Err(setting_error(
            where_,
            &place,
            &format!("description must be 1 to {SETTING_DESCRIPTION_MAX} characters"),
        ));
    }
    if let Some(scope) = page.get("scope")
        && scope.as_str() != Some("global")
    {
        return Err(setting_error(where_, &place, r#"scope must be "global""#));
    }
    let sections = page
        .get("sections")
        .and_then(Value::as_array)
        .filter(|sections| !sections.is_empty())
        .ok_or_else(|| setting_error(where_, &place, "sections must be a non-empty array"))?;
    for section in sections {
        check_setting_section(where_, &place, section, declared)?;
    }
    check_depends_on(where_, &place, sections)
}

/// Checks the dependsOn of each item of a checked page: the key of a Toggle of the same page, whose off state disables the item
/// (docs/spec/settings.md#declarations).
fn check_depends_on(where_: &str, page: &str, sections: &[Value]) -> Result<(), String> {
    // default: a section without items has no items, so it declares no toggle.
    let items = |section: &Value| section["items"].as_array().cloned().unwrap_or_default();
    let toggles: Vec<String> = sections
        .iter()
        .flat_map(items)
        .filter(|item| item["component"] == "Toggle")
        .filter_map(|item| item["key"].as_str().map(str::to_string))
        .collect();
    for section in sections {
        for (index, item) in items(section).iter().enumerate() {
            let Some(dependency) = item.get("dependsOn") else {
                continue;
            };
            if !dependency
                .as_str()
                .is_some_and(|key| toggles.iter().any(|toggle| toggle == key))
            {
                // default: the id names the section only in this message.
                let id = section["id"].as_str().unwrap_or_default();
                return Err(setting_error(
                    where_,
                    &format!("{page}, section {id}, item {index}"),
                    "dependsOn must name the key of a Toggle of the page",
                ));
            }
        }
    }
    Ok(())
}

/// Checks one section of a page.
fn check_setting_section(
    where_: &str,
    page: &str,
    raw: &Value,
    declared: &[&str],
) -> Result<(), String> {
    let section = raw
        .as_object()
        .ok_or_else(|| setting_error(where_, page, "a section must be an object"))?;
    // default: an absent or non-text id is empty, which the id check below refuses.
    let id = section.get("id").and_then(Value::as_str).unwrap_or("");
    let place = format!("{page}, section {id}");
    if !is_id(id) {
        return Err(setting_error(where_, &place, "id must be a lowercase name"));
    }
    setting_unknown(
        where_,
        &place,
        section,
        &["id", "label", "description", "items", "rules"],
    )?;
    // default: the label of a section is optional; a section without one draws no group title (docs/spec/settings.md#sidebar-sets).
    if let Some(label) = section.get("label")
        && !setting_text(Some(label), 1, SETTING_LABEL_MAX)
    {
        return Err(setting_error(
            where_,
            &place,
            &format!("label must be 1 to {SETTING_LABEL_MAX} characters"),
        ));
    }
    if let Some(described) = section.get("description")
        && !setting_text(Some(described), 1, SETTING_DESCRIPTION_MAX)
    {
        return Err(setting_error(
            where_,
            &place,
            &format!("description must be 1 to {SETTING_DESCRIPTION_MAX} characters"),
        ));
    }
    if let Some(rules) = section.get("rules") {
        check_setting_rules(where_, &place, rules)?;
    }
    let items = section
        .get("items")
        .and_then(Value::as_array)
        .ok_or_else(|| setting_error(where_, &place, "items must be an array"))?;
    for (index, item) in items.iter().enumerate() {
        check_setting_item(where_, &place, index, item, declared)?;
    }
    Ok(())
}

/// Checks one item of a section: its component, its key or source, the fields the component takes and the value rules
/// of the component (docs/spec/settings.md#controls).
fn check_setting_item(
    where_: &str,
    section: &str,
    index: usize,
    raw: &Value,
    declared: &[&str],
) -> Result<(), String> {
    let place = format!("{section}, item {index}");
    let item = raw
        .as_object()
        .ok_or_else(|| setting_error(where_, &place, "item must be an object"))?;
    // default: an absent or non-text component is empty, which the component checks below refuse.
    let component = item.get("component").and_then(Value::as_str).unwrap_or("");
    let category_select = component == "Select" && item.contains_key("category");
    let Some(takes) = (if category_select {
        Some(&["key", "category"][..])
    } else {
        setting_component_fields(component)
    }) else {
        return Err(setting_error(
            where_,
            &place,
            &format!(
                "component {} is not in the component set",
                js_field_text(item, "component")
            ),
        ));
    };
    // A plugin item reads only the statuses that its plugin declares, so a component whose source is a core status is refused
    // (docs/spec/settings.md#declarations).
    if SETTING_CORE_STATUS_COMPONENTS.contains(&component) {
        return Err(setting_error(
            where_,
            &place,
            &format!(
                "component {component} reads a core status and is not allowed on a plugin page"
            ),
        ));
    }
    let allowed: Vec<&str> = SETTING_COMMON_FIELDS
        .iter()
        .chain(takes.iter())
        .copied()
        .collect();
    setting_unknown(where_, &place, item, &allowed)?;
    if !setting_text(item.get("label"), 1, SETTING_LABEL_MAX) {
        return Err(setting_error(
            where_,
            &place,
            &format!("label must be 1 to {SETTING_LABEL_MAX} characters"),
        ));
    }
    if let Some(described) = item.get("description")
        && !setting_text(Some(described), 1, SETTING_DESCRIPTION_MAX)
    {
        return Err(setting_error(
            where_,
            &place,
            &format!("description must be 1 to {SETTING_DESCRIPTION_MAX} characters"),
        ));
    }
    let has_key = item.contains_key("key");
    let has_source = item.contains_key("source");
    if has_key && has_source {
        return Err(setting_error(
            where_,
            &place,
            "an item sets key or source, not both",
        ));
    }
    if let Some(key) = item.get("key")
        && !key.as_str().is_some_and(is_setting_name)
    {
        return Err(setting_error(
            where_,
            &place,
            &format!("invalid setting name {}", js_value_text(key)),
        ));
    }
    if let Some(source) = item.get("source")
        && source.as_str().is_none_or(str::is_empty)
    {
        return Err(setting_error(where_, &place, "source must be a name"));
    }
    if SETTING_DATA_COMPONENTS.contains(&component) && !has_source {
        return Err(setting_error(
            where_,
            &place,
            &format!("component {component} needs a source"),
        ));
    }
    if component == "Chip" && !has_source && is_absent(item, "values") {
        return Err(setting_error(
            where_,
            &place,
            "component Chip needs values or a source",
        ));
    }
    if SETTING_KEYED_COMPONENTS.contains(&component) && !has_key && !has_source {
        return Err(setting_error(
            where_,
            &place,
            &format!("component {component} needs a key or a source"),
        ));
    }
    let secret = item.get("kind").and_then(Value::as_str) == Some("secret");
    if SETTING_KEYED_COMPONENTS.contains(&component)
        && has_key
        && !category_select
        && !(component == "Text" && secret)
        && !item.contains_key("default")
    {
        return Err(setting_error(where_, &place, "default is required"));
    }
    if let Some(scope) = item.get("scope") {
        if scope.as_str() != Some("global") {
            return Err(setting_error(where_, &place, "scope must be \"global\""));
        }
        if !has_key {
            return Err(setting_error(where_, &place, "scope needs a key"));
        }
    }
    if item
        .get("default")
        .and_then(Value::as_object)
        .is_some_and(|theme| theme.contains_key("theme"))
    {
        return Err(setting_error(
            where_,
            &place,
            "theme default is core-only: a plugin declares no theme token",
        ));
    }
    if SETTING_COMMANDS_COMPONENTS.contains(&component) {
        let commands = item.get("commands").and_then(Value::as_array);
        if !commands.is_some_and(|c| !c.is_empty()) {
            return Err(setting_error(
                where_,
                &place,
                &format!("component {component} needs commands"),
            ));
        }
        if commands.is_some_and(|c| {
            c.iter()
                .any(|name| !name.as_str().is_some_and(|t| !t.is_empty()))
        }) {
            return Err(setting_error(
                where_,
                &place,
                "commands must be a list of command names",
            ));
        }
        if component == "AccountList" && commands.map_or(0, Vec::len) != 5 {
            return Err(setting_error(
                where_,
                &place,
                "component AccountList needs the five commands add, remove, login, login-cancel and logout",
            ));
        }
        if component == "SetupStatus" && commands.map_or(0, Vec::len) != 3 {
            return Err(setting_error(
                where_,
                &place,
                "component SetupStatus needs the three commands check, install and change",
            ));
        }
        if component == "BrowseHead" && commands.map_or(0, Vec::len) != 1 {
            return Err(setting_error(
                where_,
                &place,
                "component BrowseHead needs the one command browse",
            ));
        }
        if component == "BrowseRow" && commands.map_or(0, Vec::len) != 3 {
            return Err(setting_error(
                where_,
                &place,
                "component BrowseRow needs the three commands install, open and more",
            ));
        }
        if component == "PluginHead" && commands.map_or(0, Vec::len) != 6 {
            return Err(setting_error(
                where_,
                &place,
                "component PluginHead needs the six commands search, filter, update-all, release, app-update and replace",
            ));
        }
        if component == "InstalledList" && commands.map_or(0, Vec::len) != 6 {
            return Err(setting_error(
                where_,
                &place,
                "component InstalledList needs the six commands install, update, enable, disable, open and browse",
            ));
        }
        // Each position names a command the plugin exposes; the position carries the role (docs/spec/settings.md#controls).
        if component == "AccountList" || component == "SetupStatus" {
            for (position, name) in commands.into_iter().flatten().enumerate() {
                // default: a command that is not text is empty, which no declared command equals, so the check below refuses it.
                let text = name.as_str().unwrap_or("");
                if !declared.contains(&text) {
                    return Err(setting_error(
                        where_,
                        &place,
                        &format!(
                            "component {component} command {} {text} is not a declared command",
                            position + 1
                        ),
                    ));
                }
            }
        }
    }
    check_setting_component(where_, &place, component, item)?;
    if let Some(validate) = item.get("validate") {
        let valid = validate.as_object().is_some_and(|v| {
            setting_text(v.get("pattern"), 1, usize::MAX)
                && setting_text(v.get("message"), 1, usize::MAX)
        });
        if !valid {
            return Err(setting_error(
                where_,
                &place,
                "validate must be an object with a pattern and a message",
            ));
        }
    }
    Ok(())
}

/// Checks the value rules and the limits of the component of an item.
fn check_setting_component(
    where_: &str,
    place: &str,
    component: &str,
    item: &Map<String, Value>,
) -> Result<(), String> {
    let at = |message: &str| setting_error(where_, place, message);
    match component {
        "Toggle" => {
            if item.contains_key("source") && is_absent(item, "command") {
                return Err(at("component Toggle with a source needs a command"));
            }
            if let Some(default) = item.get("default")
                && !default.is_boolean()
            {
                return Err(at("default must be a boolean"));
            }
        }
        "Segmented" | "Select" => {
            if item.contains_key("category") {
                if component != "Select" {
                    return Err(at("category needs component Select"));
                }
                let category = item.get("category").and_then(Value::as_str);
                if !category
                    .is_some_and(|name| PLUGIN_CATEGORIES.iter().any(|category| category == name))
                {
                    return Err(at(&format!(
                        "category {} is not a plugin category of core",
                        js_field_text(item, "category")
                    )));
                }
                if !category.is_some_and(|name| {
                    PLUGIN_CATEGORY_FUNCTIONS
                        .iter()
                        .any(|function| function == name)
                }) {
                    return Err(at(&format!(
                        "category {} is catalog-only: no plugin provides it",
                        js_field_text(item, "category")
                    )));
                }
                return Ok(());
            }
            let values = item
                .get("values")
                .and_then(Value::as_array)
                .ok_or_else(|| at(&format!("component {component} needs values")))?;
            if component == "Segmented" && !(2..=3).contains(&values.len()) {
                return Err(at("component Segmented takes 2 or 3 values"));
            }
            if component == "Select" && values.len() < 2 {
                return Err(at("component Select takes 2 or more values"));
            }
            // The values are all text or all finite numbers. seen holds each value by its kind and value, and forms holds its text
            // form, which an icon key names (docs/spec/settings.md#declarations).
            let mut seen = BTreeSet::new();
            let mut forms = BTreeSet::new();
            let mut kinds = BTreeSet::new();
            for raw in values {
                let value = raw.as_object();
                let form = value
                    .and_then(|v| v.get("value"))
                    .and_then(setting_value_form);
                let label_ok =
                    setting_text(value.and_then(|v| v.get("label")), 1, SETTING_LABEL_MAX);
                let message =
                    "values must be distinct non-empty strings or distinct finite numbers";
                let Some((kind, text)) = form else {
                    return Err(at(message));
                };
                if !seen.insert(format!("{kind}:{text}")) || !label_ok {
                    return Err(at(message));
                }
                forms.insert(text);
                kinds.insert(kind);
            }
            if kinds.len() > 1 {
                return Err(at(
                    "values must be distinct non-empty strings or distinct finite numbers",
                ));
            }
            if let Some(icons) = item.get("icons") {
                let map = icons
                    .as_object()
                    .ok_or_else(|| at("icons must map values to icon names"))?;
                for (value, icon) in map {
                    let icon_ok = icon.as_str().is_some_and(|name| !name.is_empty());
                    if !forms.contains(value) || !icon_ok {
                        return Err(at("icons must map values to icon names"));
                    }
                }
            }
            let known = item
                .get("default")
                .and_then(setting_value_form)
                .is_some_and(|(kind, text)| seen.contains(&format!("{kind}:{text}")));
            if !known {
                return Err(at("default must be one of values"));
            }
            // A warning line shows when the value equals warnIf; the two props go together (docs/spec/settings.md#declarations).
            let has_warn_if = item.get("warnIf").is_some();
            let has_warn = item.get("warn").is_some();
            if has_warn_if || has_warn {
                if !(has_warn_if && has_warn) {
                    return Err(at("warnIf and warn go together"));
                }
                let warn_if_known = item
                    .get("warnIf")
                    .and_then(setting_value_form)
                    .is_some_and(|(kind, text)| seen.contains(&format!("{kind}:{text}")));
                if !warn_if_known {
                    return Err(at("warnIf must be one of values"));
                }
                if !setting_text(item.get("warn"), 1, SETTING_DESCRIPTION_MAX) {
                    return Err(at(&format!(
                        "warn must be 1 to {SETTING_DESCRIPTION_MAX} characters"
                    )));
                }
            }
        }
        "Folder" => {
            if is_absent(item, "command") {
                return Err(at("component Folder needs a command"));
            }
            if !is_text(item.get("command")) {
                return Err(at("command must be a command name"));
            }
            if !is_setting_folder(item.get("default")) {
                return Err(at(
                    "default must be an absolute path or a path that starts with ~/",
                ));
            }
        }
        "Text" => {
            if let Some(placeholder) = item.get("placeholder")
                && !placeholder.as_str().is_some_and(|text| !text.is_empty())
            {
                return Err(at("placeholder must be a text"));
            }
            let kind = item.get("kind").and_then(Value::as_str);
            if !matches!(kind, Some("text" | "address" | "secret")) {
                return Err(at("kind must be text, address or secret"));
            }
            if item.contains_key("consumer") && kind != Some("secret") {
                return Err(at("unknown field consumer"));
            }
            if kind == Some("secret") {
                // default: the key names the secret only in this message.
                let key = item.get("key").map(|k| k.to_string()).unwrap_or_default();
                let Some(consumer) = item.get("consumer") else {
                    return Err(at(&format!("secret {key} consumer is required")));
                };
                if !consumer.as_str().is_some_and(is_id) {
                    return Err(at(&format!("secret {key} consumer must be a plugin id")));
                }
                if item.contains_key("default") {
                    return Err(at(&format!("secret {key} takes no default")));
                }
                if item.contains_key("maxLength") {
                    return Err(at("unknown field maxLength"));
                }
                if item.contains_key("scope") {
                    return Err(at(&format!("secret {key} takes no scope")));
                }
                return Ok(());
            }
            if kind == Some("address") {
                if item.contains_key("maxLength") {
                    return Err(at("unknown field maxLength"));
                }
                // default: an absent default is null, which the address form accepts as empty.
                if !is_setting_address(item.get("default").unwrap_or(&Value::Null)) {
                    return Err(at(
                        "address default must be empty or an http or https address",
                    ));
                }
                return Ok(());
            }
            let value = item.get("default").and_then(Value::as_str);
            let valid = integer_value(item.get("maxLength"))
                .is_some_and(|n| n >= 1.0 && value.is_some_and(|v| char_length(v) as f64 <= n));
            if !valid {
                return Err(at("string default and maxLength are invalid"));
            }
        }
        "Number" | "Slider" => {
            let low = integer_value(item.get("min"));
            let high = integer_value(item.get("max"));
            let (Some(low), Some(high)) = (low, high) else {
                return Err(at("integer default and bounds are invalid"));
            };
            if component == "Slider" {
                let step_ok = integer_value(item.get("step")).is_some();
                let unit_ok = item
                    .get("unit")
                    .and_then(Value::as_str)
                    .is_some_and(|unit| !unit.is_empty());
                if !step_ok || !unit_ok {
                    return Err(at("component Slider needs an integer step and a unit"));
                }
                if low >= high {
                    return Err(at("integer default and bounds are invalid"));
                }
            } else if low > high {
                return Err(at("integer default and bounds are invalid"));
            }
            if let Some(default) = item.get("default") {
                let n = integer_value(Some(default));
                if !n.is_some_and(|n| n >= low && n <= high) {
                    return Err(at("integer default and bounds are invalid"));
                }
            }
        }
        "Search" => {
            if is_absent(item, "command") {
                return Err(at("component Search needs a command"));
            }
            if let Some(placeholder) = item.get("placeholder")
                && !placeholder.as_str().is_some_and(|text| !text.is_empty())
            {
                return Err(at("placeholder must be a text"));
            }
            if let Some(shortcut) = item.get("shortcut")
                && !shortcut.as_str().is_some_and(|name| !name.is_empty())
            {
                return Err(at("shortcut must be a name"));
            }
        }
        "Chip" => {
            if is_absent(item, "values") && is_absent(item, "source") {
                return Err(at("component Chip needs values or a source"));
            }
            if let Some(values) = item.get("values")
                && !values.as_array().is_some_and(|list| !list.is_empty())
            {
                return Err(at("values must be a non-empty list"));
            }
            if is_absent(item, "command") {
                return Err(at("component Chip needs a command"));
            }
            if let Some(remove) = item.get("remove")
                && !remove.is_boolean()
            {
                return Err(at("remove must be a boolean"));
            }
        }
        "Order" => {
            // An Order default holds the four sides, each once (docs/spec/settings.md#controls).
            if !item.get("default").is_some_and(is_side_order) {
                return Err(at("default must hold the four sides, each once"));
            }
            if let Some(row) = item.get("rowControls") {
                let Some(list) = row.as_array() else {
                    return Err(at(
                        "rowControls must be a list of toggle and select entries",
                    ));
                };
                if !list.iter().all(is_row_control) {
                    return Err(at(
                        "rowControls entry must be toggle or a select of sidebar-sets with a prefix",
                    ));
                }
            }
            if item.get("note").is_some_and(|note| note != "focus") {
                return Err(at("note must be focus"));
            }
        }
        "Theme" => {
            if !is_text(item.get("default")) {
                return Err(at("default must be a theme name"));
            }
        }
        "Button" => {
            if let Some(disabled) = item.get("disabled")
                && !disabled.is_boolean()
            {
                return Err(at("disabled must be a boolean"));
            }
            let disabled = item
                .get("disabled")
                .and_then(Value::as_bool)
                // default: an absent disabled member is false, so the command check below applies.
                .unwrap_or(false);
            if !disabled && is_absent(item, "command") {
                return Err(at("component Button needs a command"));
            }
            if let Some(variant) = item.get("variant")
                && !matches!(
                    variant.as_str(),
                    Some("primary" | "secondary" | "ghost" | "danger")
                )
            {
                return Err(at("variant must be primary, secondary, ghost or danger"));
            }
            if let Some(size) = item.get("size")
                && !matches!(size.as_str(), Some("md" | "sm"))
            {
                return Err(at("size must be md or sm"));
            }
            if let Some(icon) = item.get("icon")
                && !icon.as_str().is_some_and(|name| !name.is_empty())
            {
                return Err(at("icon must be a name"));
            }
            if let Some(raw) = item.get("iconOnly") {
                let icon_only = raw
                    .as_bool()
                    .ok_or_else(|| at("iconOnly must be a boolean"))?;
                if icon_only && !item.contains_key("icon") {
                    return Err(at("an icon-only button needs an icon"));
                }
            }
        }
        "Badge" => {
            if let Some(tone) = item.get("tone")
                && !matches!(
                    tone.as_str(),
                    Some("ok" | "warn" | "err" | "acc" | "neutral")
                )
            {
                return Err(at("tone must be ok, warn, err, acc or neutral"));
            }
        }
        _ => {}
    }
    Ok(())
}

/// Tells whether plugin.json declares a view of the plugin: a surface, sections, a service or tab overlays
/// (docs/spec/plugins.md#services).
fn has_manifest_view(manifest: &Map<String, Value>) -> bool {
    ["surface", "sections", "service", "tabOverlays"]
        .iter()
        .any(|key| manifest.contains_key(*key))
}

/// Checks the data declarations (validateManifest of the reader): a surface, sections, a service or tab overlays is required, and each
/// key holds a schema and a default that matches it, with a positive integer format.
fn check_data(where_: &str, manifest: &Map<String, Value>, raw: &Value) -> Result<(), String> {
    if !has_manifest_view(manifest) {
        return Err(format!(
            "{where_}: data requires a surface, sections, a service or tab overlays"
        ));
    }
    let data = raw
        .as_object()
        .ok_or_else(|| format!("{where_}: data must be an object"))?;
    for key in sorted_keys(data) {
        if !is_id(key) {
            return Err(format!("{where_}: invalid data key {key}"));
        }
        let entry = data[key.as_str()].as_object();
        let schema = entry
            .and_then(|e| e.get("schema"))
            .and_then(Value::as_object);
        let entry = match (entry, schema) {
            (Some(entry), Some(_)) if entry.contains_key("default") => entry,
            _ => return Err(format!("{where_}: data {key} requires schema and default")),
        };
        let at = format!("{where_} data {key}");
        only(&at, entry, &["schema", "default", "format", "scope"])?;
        // A key of the plugin scope belongs to the plugin instead of a project (docs/spec/plugins.md#plugin-data).
        if let Some(scope) = entry.get("scope")
            && !matches!(scope.as_str(), Some("project" | "plugin"))
        {
            return Err(format!(
                "{where_}: data {key} scope must be project or plugin"
            ));
        }
        check_schema(&format!("{at} schema"), entry.get("schema"))?;
        // default: check_data refused an entry without a schema object before this point.
        if !matches_schema(schema.unwrap_or(&Map::new()), &entry["default"]) {
            return Err(format!(
                "{where_}: data {key} default does not match its schema"
            ));
        }
        if let Some(format) = entry.get("format")
            && !integer_value(Some(format)).is_some_and(|f| f >= 1.0)
        {
            return Err(format!(
                "{where_}: data {key} format must be a positive integer"
            ));
        }
    }
    Ok(())
}

/// Checks the sidebar sets and the card and window defaults of plugin.json (validatePluginSidebarDefaults and
/// validateSidebars of the reader).
fn check_sidebar_defaults(
    where_: &str,
    manifest: &Map<String, Value>,
    raw: &Value,
) -> Result<(), String> {
    let sidebars = raw
        .as_object()
        .ok_or_else(|| format!("{where_}: sidebars must be an object"))?;
    only(
        &format!("{where_} sidebars"),
        sidebars,
        &["sets", "card", "window"],
    )?;
    let sets = sidebars
        .get("sets")
        .and_then(Value::as_array)
        .ok_or_else(|| format!("{where_}: sidebars requires sets and links"))?;
    let mut set_ids: BTreeSet<&str> = BTreeSet::new();
    for item in sets {
        let every_set = format!("{where_}: every set requires id, title, and sections");
        let set = item.as_object().ok_or_else(|| every_set.clone())?;
        let set_id = match set.get("id").and_then(Value::as_str) {
            Some(id)
                if !id.is_empty()
                    && is_text(set.get("title"))
                    && set.get("sections").is_some_and(Value::is_array) =>
            {
                id
            }
            _ => return Err(every_set),
        };
        only(
            &format!("{where_} set {set_id}"),
            set,
            &["id", "title", "sections", "layout"],
        )?;
        // default: the set title was checked as text above.
        let title = set.get("title").and_then(Value::as_str).unwrap_or_default();
        if !(1..=SET_TITLE_MAX).contains(&char_length(title)) {
            return Err(format!(
                "{where_}: set {set_id} title must be 1 to {SET_TITLE_MAX} characters"
            ));
        }
        let mut listed = BTreeSet::new();
        for section in set
            .get("sections")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            match section.as_str() {
                Some(section_id) if !section_id.is_empty() => {
                    if !listed.insert(section_id) {
                        return Err(format!(
                            "{where_}: set {set_id} lists section {section_id} twice"
                        ));
                    }
                }
                _ => {
                    return Err(format!(
                        "{where_}: set {set_id} sections must be section ids"
                    ));
                }
            }
        }
        if !matches!(
            set.get("layout").and_then(Value::as_str),
            Some("list" | "tabs")
        ) {
            return Err(format!(
                "{where_}: set {set_id} layout must be list or tabs"
            ));
        }
        if matches!(set_id, "off" | "inherit") {
            return Err(format!("{where_}: set id {set_id} is reserved"));
        }
        if !set_ids.insert(set_id) {
            return Err(format!("{where_}: duplicate set {set_id}"));
        }
    }
    for item in sets {
        // default: the set id was checked as text above.
        let set_id = item["id"].as_str().unwrap_or_default();
        if !is_id(set_id) {
            return Err(format!("{where_}: invalid local set id {set_id}"));
        }
    }
    for (kind, sides) in [
        ("card", &["top", "bottom", "left", "right"][..]),
        ("window", &["left", "right", "top", "bottom"][..]),
    ] {
        let Some(mapping_raw) = sidebars.get(kind) else {
            continue;
        };
        if kind == "card" && !manifest.contains_key("surface") {
            return Err(format!("{where_}: card defaults require a surface"));
        }
        let mapping = mapping_raw
            .as_object()
            .ok_or_else(|| format!("{where_}: sidebar {kind} defaults must be an object"))?;
        only(&format!("{where_} sidebar {kind}"), mapping, sides)?;
        for side in sorted_keys(mapping) {
            let target = mapping[side.as_str()].as_str();
            if !target.is_some_and(|t| set_ids.contains(t)) {
                return Err(format!(
                    "{where_}: {kind} {side} names unknown set {}",
                    js_value_text(&mapping[side.as_str()])
                ));
            }
        }
    }
    Ok(())
}

/// Validates a parsed plugin.json with the rules of the page reader and returns the first refused member as the reader's
/// error text (validateManifest of packages/plugin-api/index.js).
pub fn validate_manifest(value: &Value) -> Result<(), String> {
    let manifest = value
        .as_object()
        .ok_or_else(|| "plugin.json: expected an object".to_string())?;
    if manifest.contains_key("state") {
        return Err(format!(
            "plugin {}: state is removed; a plugin declares its project data with data (docs/spec/plugins.md#project-data)",
            js_field_text(manifest, "id")
        ));
    }
    // The plugin host members are removed: a section is a view of the plugin (docs/spec/plugins.md#sections).
    for member in ["host", "hostOperations"] {
        if manifest.contains_key(member) {
            return Err(format!(
                "plugin {}: {member} is removed; a section is a view of the plugin",
                js_field_text(manifest, "id")
            ));
        }
    }
    // The settings view is removed: a plugin declares its settings, which the settings tab draws (docs/spec/settings.md#controls).
    if manifest.contains_key("settingsView") {
        return Err(format!(
            "plugin {}: settingsView is removed; a plugin declares its settings",
            js_field_text(manifest, "id")
        ));
    }
    // The tab actions are removed: a plugin draws its view of a tab as a tab overlay over that tab (docs/spec/plugins.md#tab-overlays).
    if manifest.contains_key("tabActions") {
        return Err(format!(
            "plugin {}: tabActions is removed; a plugin declares tabOverlays",
            js_field_text(manifest, "id")
        ));
    }
    only("plugin.json", manifest, &TOP_LEVEL_KEYS)?;
    if let Some(events) = manifest.get("events") {
        let valid = events.as_str().is_some_and(|path| {
            !path.is_empty() && !path.starts_with('/') && !path.split('/').any(|part| part == "..")
        });
        if !valid {
            return Err("plugin.json: events must be a path inside the package".to_string());
        }
    }
    let id = match manifest.get("id").and_then(Value::as_str) {
        Some(id) if is_id(id) => id,
        _ => {
            return Err(format!(
                "plugin.json: invalid id {}",
                js_field_text(manifest, "id")
            ));
        }
    };
    if id == "core" {
        return Err("plugin.json: plugin id core is reserved for the core root".to_string());
    }
    let where_ = format!("plugin {id}");
    // The spec surfaces of the plugin (docs/spec/plugin-ui.md#declaration), read before the compositions that name them.
    if let Some(raw) = manifest.get("ui") {
        check_ui(&where_, raw)?;
    }
    let ui_surfaces = manifest
        .get("ui")
        .and_then(Value::as_object)
        .and_then(|ui| ui.get("surfaces"))
        .and_then(Value::as_object);
    if !is_text(manifest.get("name")) {
        return Err(format!("{where_}: name is required"));
    }
    let description_ok = manifest
        .get("description")
        .and_then(Value::as_str)
        .is_some_and(|d| (1..=PLUGIN_DESCRIPTION_MAX).contains(&char_length(d)));
    if !description_ok {
        return Err(format!(
            "{where_}: description must be 1 to {PLUGIN_DESCRIPTION_MAX} characters"
        ));
    }
    // maker is required: the registry index copies it (docs/spec/plugins.md#pluginjson).
    let Some(maker) = manifest.get("maker") else {
        return Err(format!("{where_}: maker is required"));
    };
    if !maker
        .as_str()
        .is_some_and(|text| (1..=MAKER_MAX).contains(&text.chars().count()))
    {
        return Err(format!(
            "{where_}: maker must be 1 to {MAKER_MAX} characters"
        ));
    }
    let has = |key: &str| manifest.contains_key(key);
    // A tab, a section and the service are the views of a plugin (docs/spec/plugins.md#services).
    let has_view = has_manifest_view(manifest);
    if let Some(raw) = manifest.get("data") {
        check_data(&where_, manifest, raw)?;
    }
    let mut dependencies = Map::new();
    if let Some(raw) = manifest.get("dependencies") {
        if !has_view && !has("contributes") {
            return Err(format!(
                "{where_}: dependencies require a surface, sections, a service, tab overlays or contributes"
            ));
        }
        dependencies = check_dependencies(&where_, raw)?;
    }
    let mut categories = vec![];
    if let Some(raw) = manifest.get("categories") {
        if !has("surface") {
            return Err(format!("{where_}: categories require a surface"));
        }
        categories = check_plugin_categories("categories", raw, None)
            .map_err(|error| format!("{where_}: {error}"))?;
        // A web plugin opens an address as a tab or a modal with the params {url} (docs/spec/plugins.md#plugin-categories).
        let url_type = manifest
            .get("surface")
            .and_then(|surface| surface.pointer("/params/properties/url/type"));
        if categories.iter().any(|name| name == "web") && url_type != Some(&Value::from("string")) {
            return Err(format!(
                "{where_}: category web requires surface.params with a string url"
            ));
        }
    }
    if let Some(raw) = manifest.get("requires") {
        if !has_view {
            return Err(format!(
                "{where_}: requires require a surface, sections, a service or tab overlays"
            ));
        }
        check_plugin_categories("requires", raw, Some(&categories))
            .map_err(|error| format!("{where_}: {error}"))?;
    }
    if let Some(raw) = manifest.get("grants") {
        check_grants(&where_, raw, &dependencies, manifest.get("settings"))?;
    }
    let sidecars: Vec<&str> = sorted_keys(&dependencies)
        .into_iter()
        .map(String::as_str)
        .collect();
    if let Some(raw) = manifest.get("dialogs") {
        if !has("surface") && !has("sections") {
            return Err(format!("{where_}: dialogs requires a surface or sections"));
        }
        check_dialogs(&where_, raw, &sidecars)?;
    }
    if let Some(raw) = manifest.get("extends") {
        if !has_view {
            return Err(format!(
                "{where_}: extends requires a surface, sections, a service or tab overlays"
            ));
        }
        check_extends(&where_, raw)?;
    }
    if let Some(raw) = manifest.get("contributes") {
        check_contributes(&where_, id, raw)?;
    }
    if let Some(raw) = manifest.get("background") {
        if !has("surface") {
            return Err(format!("{where_}: background requires a surface"));
        }
        check_background(&where_, raw, &sidecars, manifest.get("settings"))?;
    }
    if let Some(raw) = manifest.get("sessions") {
        if raw != &Value::Bool(true) {
            return Err(format!("{where_}: sessions must be true"));
        }
        if !has("surface") && !has("service") {
            return Err(format!(
                "{where_}: sessions requires a surface or a service"
            ));
        }
        if sidecars.len() != 1 {
            return Err(format!(
                "{where_}: sessions requires one sidecar in dependencies"
            ));
        }
    }
    if let Some(raw) = manifest.get("programs") {
        if !has_view {
            return Err(format!(
                "{where_}: programs requires a surface, sections, a service or tab overlays"
            ));
        }
        check_programs(&where_, raw)?;
    }
    if manifest.contains_key("accounts") {
        check_accounts(&where_, manifest)?;
    }
    if let Some(raw) = manifest.get("surface") {
        check_surface(&where_, manifest, raw, &sidecars, ui_surfaces)?;
    }
    if let Some(raw) = manifest.get("sections") {
        check_sections(&where_, id, &sidecars, ui_surfaces, raw)?;
    }
    if let Some(raw) = manifest.get("service") {
        check_service(&where_, raw)?;
    }
    check_ui_names(&where_, manifest)?;
    if let Some(raw) = manifest.get("preview") {
        if !has("surface") {
            return Err(format!("{where_}: preview requires a surface"));
        }
        check_preview(&where_, raw)?;
    }
    if let Some(raw) = manifest.get("tabOverlays") {
        check_tab_overlays(&where_, raw, &sidecars, ui_surfaces)?;
    }
    if let Some(raw) = manifest.get("exposes") {
        if !has_view {
            return Err(format!(
                "{where_}: exposes require a surface, sections, a service or tab overlays"
            ));
        }
        // The member dom is removed: an exposed element is declared in exposes.element (docs/spec/exposure.md#declarations).
        if raw.get("dom").is_some() {
            return Err(format!(
                "{where_}: exposes.dom is removed; an exposed element is declared in exposes.element"
            ));
        }
        check_exposes(id, raw)?;
    }
    if let Some(raw) = manifest.get("settings") {
        check_settings(&where_, raw, &declared_commands(manifest))?;
    }
    if !has_view && !has("contributes") {
        return Err(format!(
            "{where_}: a plugin requires a surface, sections, a service, tab overlays or contributes"
        ));
    }
    if let Some(raw) = manifest.get("sidebars") {
        check_sidebar_defaults(&where_, manifest, raw)?;
    }
    Ok(())
}

/// The core declarations that a plugin's settings items name: the icon map and the shortcut commands of
/// packages/workbench. Install checks each name against them, because the core shows no icon and no shortcut for a name it
/// does not declare (docs/spec/settings.md#declarations).
const CORE_WORKBENCH: &str = include_str!("../../../workbench/workbench.json");
const CORE_SHORTCUTS: &str = include_str!("../../../workbench/shortcuts.json");

/// Checks that the icons and the shortcut of the settings items of plugin.json are declared by the core files. It runs after
/// validate_manifest, so the settings declaration has its shape.
pub fn validate_core_references(value: &Value) -> Result<(), String> {
    let manifest = value
        .as_object()
        .ok_or_else(|| "plugin.json: expected an object".to_string())?;
    let Some(pages) = manifest.get("settings") else {
        return Ok(());
    };
    let pages = pages
        .as_array()
        .ok_or_else(|| "plugin.json: settings must be an array".to_string())?;
    let core: Value =
        serde_json::from_str(CORE_WORKBENCH).map_err(|error| format!("workbench.json: {error}"))?;
    let icons = core
        .get("icons")
        .and_then(Value::as_object)
        .ok_or_else(|| "workbench.json: icons must be an object".to_string())?;
    let shortcuts: Value =
        serde_json::from_str(CORE_SHORTCUTS).map_err(|error| format!("shortcuts.json: {error}"))?;
    let commands: Vec<&str> = shortcuts
        .get("shortcuts")
        .and_then(Value::as_array)
        .ok_or_else(|| "shortcuts.json: shortcuts must be an array".to_string())?
        .iter()
        .filter_map(|entry| entry.get("command").and_then(Value::as_str))
        .collect();
    let where_ = format!("plugin {}", js_field_text(manifest, "id"));
    let icon_error = |place: &str, icon: &str| {
        setting_error(
            &where_,
            place,
            &format!("icon {icon} is not in the icon map of workbench.json"),
        )
    };
    for page in pages {
        let page_map = page.as_object().ok_or_else(|| {
            format!("{where_}: plugin.json settings: each page must be an object")
        })?;
        let page_id = js_field_text(page_map, "id");
        let sections = page
            .get("sections")
            .and_then(Value::as_array)
            .ok_or_else(|| format!("{where_}: plugin.json settings: sections must be an array"))?;
        for section in sections {
            let section_map = section.as_object().ok_or_else(|| {
                format!("{where_}: plugin.json settings: each section must be an object")
            })?;
            let section_id = js_field_text(section_map, "id");
            let items = section
                .get("items")
                .and_then(Value::as_array)
                .ok_or_else(|| format!("{where_}: plugin.json settings: items must be an array"))?;
            for (index, item) in items.iter().enumerate() {
                let place = format!("page {page_id}, section {section_id}, item {index}");
                match item.get("component").and_then(Value::as_str) {
                    Some("Button") => {
                        if let Some(icon) = item.get("icon").and_then(Value::as_str)
                            && !icons.contains_key(icon)
                        {
                            return Err(icon_error(&place, icon));
                        }
                    }
                    Some("Segmented") => {
                        if let Some(map) = item.get("icons").and_then(Value::as_object) {
                            for icon in map.values().filter_map(Value::as_str) {
                                if !icons.contains_key(icon) {
                                    return Err(icon_error(&place, icon));
                                }
                            }
                        }
                    }
                    Some("Search") => {
                        if let Some(shortcut) = item.get("shortcut").and_then(Value::as_str)
                            && !commands.contains(&shortcut)
                        {
                            return Err(setting_error(
                                &where_,
                                &place,
                                &format!(
                                    "shortcut {shortcut} is not the command of an entry of shortcuts.json"
                                ),
                            ));
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "manifest_programs_test.rs"]
mod programs_tests;

#[cfg(test)]
#[path = "manifest_accounts_test.rs"]
mod accounts_tests;

#[cfg(test)]
#[path = "manifest_grants_test.rs"]
mod grants_tests;

#[cfg(test)]
#[path = "manifest_categories_test.rs"]
mod categories_tests;

#[cfg(test)]
#[path = "manifest_depends_on_test.rs"]
mod depends_on_tests;
#[cfg(test)]
#[path = "manifest_section_rules_test.rs"]
mod section_rules_tests;

#[cfg(test)]
#[path = "manifest_setup_status_test.rs"]
mod setup_status_tests;

#[cfg(test)]
#[path = "manifest_secret_test.rs"]
mod secret_tests;

#[cfg(test)]
#[path = "manifest_values_test.rs"]
mod values_tests;

#[cfg(test)]
#[path = "manifest_test.rs"]
mod tests;
