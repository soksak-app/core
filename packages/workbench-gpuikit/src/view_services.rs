//! The view calls that the window answers with a host call of the surface of the view or with what the window holds, as the main page
//! and the mygo workbench answer them ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)). Each function here reads
//! the params of one call and returns the argument of its host call or its answer, and refuses params of another form with the text of
//! the view surfaces; the shell makes the host call and answers the view.

use serde_json::{Value, json};

/// text reads params, the params of the view call command, as a text.
fn text<'a>(command: &str, params: &'a Value) -> Result<&'a str, String> {
    params
        .as_str()
        .ok_or_else(|| format!("view call {command} requires a string"))
}

/// error_line reads the params `{where, text}` of the view call `runtime.error` of the view of surface and returns the place
/// `surface <surface> <where>` and the text of the error line that the window records. A where that is empty, holds a control
/// character or `: `, and a text that is empty are refused, and nothing is recorded.
pub fn error_line(surface: &str, params: &Value) -> Result<(String, String), String> {
    let place = params["where"].as_str().filter(|place| {
        !place.is_empty()
            && !place.contains(": ")
            && !place
                .chars()
                .any(|character| matches!(character, '\u{0}'..='\u{1f}' | '\u{7f}'))
    });
    let Some(place) = place else {
        return Err(
            r#"view call runtime.error requires a non-empty where without a control character or ": ""#
                .to_string(),
        );
    };
    let text = params["text"]
        .as_str()
        .filter(|text| !text.is_empty())
        .ok_or_else(|| "view call runtime.error requires a non-empty text".to_string())?;
    Ok((format!("surface {surface} {place}"), text.to_string()))
}

/// link reads the params of the view call `runtime.links.open`, a non-empty URL text, and returns the argument `{url}` of the host
/// call `linkOpen`.
pub fn link(params: &Value) -> Result<Value, String> {
    let url = text("runtime.links.open", params)?;
    if url.is_empty() {
        return Err("view call runtime.links.open requires a non-empty URL".to_string());
    }
    Ok(json!({ "url": url }))
}
