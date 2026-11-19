//! Theme storage and delivery.
//!
//! Surfaces and modals are separate documents and do not inherit the stylesheet of the main page. The theme value is
//! therefore passed on, and each page sets it on its own root.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Mutex, PoisonError};

use crate::framework::Window;
use serde::{Deserialize, Serialize};

use crate::windows::{emit_window, window_data};

/// The theme of the page. It is passed to the pages that the host creates. `surfaces` maps a surface id to the tokens that the card
/// of the surface replaces, such as the card background `--card` of a tinted party card (docs/spec/native-surfaces.md#view-surfaces).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Theme {
    scheme: String,
    tokens: HashMap<String, String>,
    surfaces: HashMap<String, HashMap<String, String>>,
}

/// The theme of one view surface, {scheme, tokens}: the view reads it as window.sokTheme and in the theme message. The tokens are
/// ordered by name, as the Go host writes a map.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ViewTheme {
    scheme: String,
    tokens: BTreeMap<String, String>,
}

impl Theme {
    /// Returns the theme of the view of surface: the tokens of the window with the tokens that the card of the surface replaces.
    pub fn for_surface(&self, surface: &str) -> ViewTheme {
        let mut tokens: BTreeMap<String, String> = self.tokens.clone().into_iter().collect();
        if let Some(card) = self.surfaces.get(surface) {
            tokens.extend(card.clone());
        }
        ViewTheme {
            scheme: self.scheme.clone(),
            tokens,
        }
    }
}

/// Returns the surfaces, in their order, whose view theme differs between the themes before and after.
pub fn changed_view_themes(before: &Theme, after: &Theme, surfaces: &[String]) -> Vec<String> {
    surfaces
        .iter()
        .filter(|surface| before.for_surface(surface) != after.for_surface(surface))
        .cloned()
        .collect()
}

/// The theme that the page declared last.
#[derive(Default)]
pub(crate) struct CurrentTheme(Mutex<Theme>);

/// Returns the current theme. The page requests it when it loads.
pub fn get(window: &Window) -> Result<Theme, String> {
    let context = window_data(window)?;
    let theme = context
        .theme
        .0
        .lock()
        // default: a lock that a panicking thread poisoned still holds the theme of the window, which is only read; the
        // panic hook records the panic.
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    Ok(theme)
}

/// Returns whether the current theme of the window uses the dark scheme.
pub(crate) fn is_dark(window: &Window) -> Result<bool, String> {
    Ok(get(window)?.scheme == "dark")
}

/// Records the theme that the page currently uses and passes it to the pages of the window. The page calls it when it
/// selects a theme and not at every rendering.
pub fn set(window: &Window, theme: Theme) -> Result<(), String> {
    let context = window_data(window)?;
    let before = std::mem::replace(
        &mut *context
            .theme
            .0
            .lock()
            // default: a lock that a panicking thread poisoned still holds the theme of the window, which this call replaces;
            // the panic hook records the panic.
            .unwrap_or_else(PoisonError::into_inner),
        theme.clone(),
    );
    let documents = context.documents.all();
    let dark = theme.scheme == "dark";
    if let Some(main) = crate::windows::root_view(window) {
        let platform = crate::platform::current()?;
        crate::exposure::with_view(&main, move |view| platform.set_main_appearance(view, dark))?;
    }
    let platform = crate::platform::current()?;
    for document in documents {
        platform.set_document_appearance(document, dark)?;
    }
    // A view receives the theme after its ready message, so the views with a ready document whose theme changed receive the change
    // here.
    crate::documents::post_theme_to_views(window, &before)?;
    emit_window(window, "theme", theme).map_err(|e| e.to_string())
}
