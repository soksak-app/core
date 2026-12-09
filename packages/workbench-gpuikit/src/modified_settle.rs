//! The questions about modified surfaces before an operation of the window that ends them
//! ([tab reports](../../../docs/spec/plugins.md#tab-reports)): closing the window, quitting, removing a space or a project, applying a
//! plugin change and closing a card. The window asks about the tabs of the shown space, then about the section surfaces of the shown
//! space by sidebar, then about the tabs of the other spaces in their order. The page and mygo workbenches order the same questions
//! (`docs/spec/cases/modified-settle.json`).

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};

/// SettleSpace is a space of the window for the questions: its id, whether the window shows it, its content cards and the sidebars
/// of its layout. Only the shown space holds section surfaces.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SettleSpace {
    pub id: String,
    pub shown: bool,
    pub cards: Vec<SettleCard>,
    pub sidebars: Vec<SettleSidebar>,
}

/// SettleCard is a content card and its tabs in their order.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SettleCard {
    pub id: String,
    pub tabs: Vec<SettleTab>,
}

/// SettleTab is a tab and the plugin of its surface.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SettleTab {
    pub id: String,
    pub plugin: String,
}

/// SettleSidebar is a sidebar, a window side or `<card>:<side>`, and the section surfaces of its set in their order.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SettleSidebar {
    pub id: String,
    pub sections: Vec<SettleSection>,
}

/// SettleSection is a section surface and the plugin of its section.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SettleSection {
    pub surface: String,
    pub plugin: String,
}

/// ModifiedQuestion is one question: the surface, the space, where it stands (the card of a tab or the sidebar of a section) and
/// whether 저장하고 닫기 is offered, and the error of a save that leaves the surface modified (unsaved).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum ModifiedQuestion {
    Tab {
        surface: String,
        space: String,
        card: String,
        save: bool,
        unsaved: Option<String>,
    },
    Section {
        surface: String,
        space: String,
        sidebar: String,
        save: bool,
        unsaved: Option<String>,
    },
}

impl ModifiedQuestion {
    /// surface returns the surface that the question asks about.
    pub fn surface(&self) -> &str {
        match self {
            Self::Tab { surface, .. } | Self::Section { surface, .. } => surface,
        }
    }
}

/// ModifiedSettled is the questions in the order that the window asks them and whether the operation proceeds.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ModifiedSettled {
    pub questions: Vec<ModifiedQuestion>,
    pub settled: bool,
}

const SIDES: [&str; 4] = ["left", "right", "top", "bottom"];

/// unsaved_text returns the error that the save command save shows when it answers and leaves its surface of kind `tab` or
/// `section` modified.
pub fn unsaved_text(save: &str, kind: &str) -> String {
    format!("저장하지 못했습니다 · {save} left the {kind} modified")
}

/// offer returns whether 저장하고 닫기 is offered for a surface of kind whose plugin is plugin, and the error of its save.
fn offer(saves: &BTreeMap<String, String>, plugin: &str, kind: &str) -> (bool, Option<String>) {
    match saves.get(plugin) {
        Some(save) => (true, Some(unsaved_text(save, kind))),
        None => (false, None),
    }
}

/// sidebar_order returns the place of the sidebar id among the sidebars of a space whose cards are cards: the window sidebars left,
/// right, top and bottom first, then the sidebars of the cards in the order of the cards and of their sides. A sidebar of no known
/// place goes last.
fn sidebar_order(cards: &[SettleCard], id: &str) -> usize {
    if let Some(side) = SIDES.iter().position(|side| *side == id) {
        return side;
    }
    let Some((card, side)) = id.rsplit_once(':') else {
        return usize::MAX;
    };
    match (
        cards.iter().position(|each| each.id == card),
        SIDES.iter().position(|each| *each == side),
    ) {
        (Some(card), Some(side)) => SIDES.len() * (card + 1) + side,
        _ => usize::MAX,
    }
}

/// modified_questions returns the questions about the modified surfaces of spaces in the order that the window asks them, up to and
/// with the question about kept, and whether the operation proceeds: the tabs of the shown space, then its section surfaces by
/// sidebar, then the tabs of the other spaces in their order. saves maps each plugin that declares surface.save to its command; kept
/// is the surface whose question is answered with 닫지 않기, or None when no question is.
pub fn modified_questions(
    spaces: &[SettleSpace],
    saves: &BTreeMap<String, String>,
    modified: &[String],
    kept: Option<&str>,
) -> ModifiedSettled {
    let changed: HashSet<&str> = modified.iter().map(String::as_str).collect();
    let mut questions = Vec::new();
    let tabs = |space: &SettleSpace, questions: &mut Vec<ModifiedQuestion>| {
        for card in &space.cards {
            for tab in card
                .tabs
                .iter()
                .filter(|tab| changed.contains(tab.id.as_str()))
            {
                let (save, unsaved) = offer(saves, &tab.plugin, "tab");
                questions.push(ModifiedQuestion::Tab {
                    surface: tab.id.clone(),
                    space: space.id.clone(),
                    card: card.id.clone(),
                    save,
                    unsaved,
                });
            }
        }
    };
    let shown = spaces.iter().position(|space| space.shown);
    if let Some(index) = shown {
        let space = &spaces[index];
        tabs(space, &mut questions);
        let mut sidebars: Vec<&SettleSidebar> = space.sidebars.iter().collect();
        sidebars.sort_by_key(|sidebar| sidebar_order(&space.cards, &sidebar.id));
        for sidebar in sidebars {
            for section in sidebar
                .sections
                .iter()
                .filter(|section| changed.contains(section.surface.as_str()))
            {
                let (save, unsaved) = offer(saves, &section.plugin, "section");
                questions.push(ModifiedQuestion::Section {
                    surface: section.surface.clone(),
                    space: space.id.clone(),
                    sidebar: sidebar.id.clone(),
                    save,
                    unsaved,
                });
            }
        }
    }
    for (index, space) in spaces.iter().enumerate() {
        if Some(index) != shown {
            tabs(space, &mut questions);
        }
    }
    match kept.and_then(|kept| {
        questions
            .iter()
            .position(|question| question.surface() == kept)
    }) {
        Some(stop) => {
            questions.truncate(stop + 1);
            ModifiedSettled {
                questions,
                settled: false,
            }
        }
        None => ModifiedSettled {
            questions,
            settled: true,
        },
    }
}
