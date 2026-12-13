//! The shell is the view of a window of the workbench: it holds the binder of the window and the model of what the window shows, runs
//! the declared commands that the elements of the window run, and composes the screens of the window from the components of the
//! component set into its root element ([gpuikit workbench](../../../docs/spec/hosts.md#gpuikit-workbench)): the window root with the
//! chrome bar, the project home or the work area with the space row and the plane of the shown space, the settings tab, the status
//! bar, and over them the error toasts, the notice center and the debug view.

use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap, HashSet, VecDeque},
    ffi::OsStr,
    path::Path,
    rc::Rc,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use gpui_kit::{
    App, Bounds, Context, FocusHandle, Global, IntoElement, Keystroke, Pixels, Point, Render,
    ScrollHandle, SharedString, Size, Task, WeakEntity, Window, px,
};
use jiff::Timestamp;
use serde_json::{Map, Value, json};
use soksak_host::log_policy::LogPolicy;
use soksak_sok::PLUGIN_CATEGORIES;

use crate::{
    accounts::{self, AccountOperation},
    activity::Activities,
    app_update::{AppUpdates, Candidate, Operation, Plugins},
    binder::{Binder, Press, Text},
    card_badge::CardBadge,
    card_commands::{self, Picker, Unsaved},
    cards,
    chrome::{self, chrome_bar},
    commands::{self, Checked, CheckedCommand, ModelCommand, Runner, ShellCommand},
    components::{
        Drawn, FontStack, FrameLook, Look, Palette, fill, nothing, part_focus_handle,
        read_font_families,
    },
    components_binder::{Above, Behind, Root},
    components_cards::{StageDrag, TabMenu},
    components_chrome::{WindowRoot, chrome_height},
    components_controls::FieldState,
    components_settings::PaneScroll,
    components_spec_kinds::generated_spec_kinds,
    components_work::settings_tab_host,
    contributions, debug, debug_timeline,
    declarations::declarations,
    events, exposure_list, focus,
    group_choices::{self, Asked},
    home_folders::HomeFolders,
    home_page,
    host_calls::Calls,
    keyboard::Keyboard,
    layout::{
        card_data,
        spaces::{new_space_layout, space_tab_ids},
        tree::is_place,
    },
    modified_tabs::{Settle, Unsettled},
    notices::{self, Clock, NoticePlace, Notices, system_clock},
    owned_sessions,
    placement::{self, Held, SurfaceKind},
    plane_verify::{self, Verifying},
    plugin_apply::{self, PluginsApply, Restart},
    plugin_counts::PluginCounts,
    plugin_processes::PluginProcesses,
    plugin_state::{self, Accepted, Left, Loaded, Release, StateRead},
    plugins::LoadedPlugin,
    pointer::PointerSequence,
    program_state::ProgramState,
    project_data::{self, Request as DataRequest},
    projects::{
        self, Added, Before, NEW_FOLDER_NAME, NewProject, Opened, Opening, Random, add_through,
        issue_id, open_through, project_color, remove_through, repository_name, system_random,
    },
    registry::{self, Changed, Refusal, Statuses},
    rename::Committed,
    requests, roles, screens,
    secrets::{self, Secrets},
    session_recovery, settings_plugins,
    settings_plugins::{PluginPage, PluginSetting},
    settings_sets, settings_tab_state, settings_tab_view, settings_values,
    shortcuts::window_rows,
    regions::{account_region_state, accounts_region},
    spec_host::{SpecHost, SpecInput, SpecLayer, SpecPush, spec_layer_part, spec_root},
    spec_surface::{SpecDispatcher, SpecPress, SpecReply},
    status_watches::{self, Owner, StatusWatch, StatusWatches},
    surfaces::SurfaceSlots,
    tab_sessions::{self, TabSessions},
    tab_state, text_size,
    top_layer::Part,
    view_calls::{self, Call, Incoming, Native, Registration, Route},
    view_commands, view_exposure, view_host_calls,
    view_regions::{self, ViewRegions},
    view_runtime,
    view_sidecars::{self, ViewSidecars},
    window_ready, window_snapshot,
};

/// Project is a project of the workspace as the window shows it: its identity, title and folder, whether it is pinned, its stored
/// record with its spaces, the active space and the layout of each space, and the settings that the project overrides
/// ([persistence](../../../docs/spec/projects.md#persistence)).
#[derive(Clone, Debug, PartialEq)]
pub struct Project {
    pub id: String,
    pub title: String,
    pub root: String,
    pub pinned: bool,
    pub record: Value,
    /// settings holds the explicit project overrides of the settings, the members of `.soksak/settings.json` of the project.
    pub settings: Map<String, Value>,
}

impl Project {
    /// active_space returns the active space of the project, the first space when the record names none.
    pub fn active_space(&self) -> Option<&Value> {
        let spaces = self.record.get("spaces")?.as_array()?;
        let active = self.record.get("activeSpaceId").and_then(Value::as_str);
        spaces
            .iter()
            .find(|space| space.get("id").and_then(Value::as_str) == active)
            .or_else(|| spaces.first())
    }
}

/// SettingsTab is the settings tab of the window: whether it is open, whether it stands in front of the work, the page that it
/// shows ([opening and closing](../../../docs/spec/settings.md#opening-and-closing)) and the scope that `core.settings-tab.scope`
/// chose, `common` or `project`, which the tab shows while a project is selected ([page head](../../../docs/spec/settings.md#page-head)).
/// While the tab shows a plugin page, page is `plugin`, plugin names the plugin and back the page that the back link returns to,
/// `installed` or `browse` ([page head](../../../docs/spec/settings.md#page-head)). filter is the filter of Installed: `all`, `active`,
/// `disabled`, `updates` or `problems` ([installed](../../../docs/spec/settings.md#installed)).
#[derive(Clone, Debug, PartialEq)]
pub struct SettingsTab {
    pub open: bool,
    pub front: bool,
    pub page: String,
    pub scope: String,
    pub plugin: Option<String>,
    pub back: String,
    pub filter: String,
    /// editing is the set whose editor the set list shows, or None
    /// ([set editor](../../../docs/spec/settings.md#set-editor)).
    pub editing: Option<String>,
    /// confirm is the open confirmation of a removal, or None; the settings tab has at most one
    /// ([status](../../../docs/spec/settings.md#status)).
    pub confirm: Option<Confirm>,
    /// find is the text of the menu search as typed; a text that is not blank shows the search result
    /// ([search](../../../docs/spec/settings.md#search)).
    pub find: String,
    /// query is the text of the installed-plugin search that `core.settings-tab.search` keeps
    /// ([installed](../../../docs/spec/settings.md#installed)).
    pub query: String,
    /// browse is the state of Browse that `core.settings-tab.browse` keeps ([browse](../../../docs/spec/settings.md#browse)).
    pub browse: settings_tab_state::Browse,
    /// undo is the undo toast of the last change that the tab made, or None
    /// ([saving and undo](../../../docs/spec/settings.md#saving-and-undo)).
    pub undo: Option<settings_tab_state::Undo>,
}

/// Confirm is the open confirmation of the settings tab, the status `confirm` `{kind, id}`: the set whose row shows the confirmation
/// of its removal ([set editor](../../../docs/spec/settings.md#set-editor)), or the plugin whose page shows the confirmation of its
/// removal ([plugin page](../../../docs/spec/settings.md#plugin-page)).
#[derive(Clone, Debug, PartialEq)]
pub enum Confirm {
    Set(String),
    Plugin(String),
}

/// InstalledPlugin is an installed plugin of the menu of the settings tab: its id, its name and whether it is enabled.
#[derive(Clone, Debug, PartialEq)]
pub struct InstalledPlugin {
    pub id: String,
    pub name: String,
    pub enabled: bool,
}

/// Failure is an error that the window shows as a toast: its identity, the place where it happened, its text and the id of its error
/// notice in the notice center ([notices](../../../docs/spec/notifications.md#notices)).
#[derive(Clone, Debug, PartialEq)]
pub struct Failure {
    pub id: u64,
    pub place: String,
    pub text: String,
    pub notice: String,
}

/// ShownPlaceholder is the placeholder that a drawn card shows for its active tab: the tab id, its plugin, the reason and the line
/// of the reason ([plugins that are not loaded](../../../docs/spec/plugins.md#plugins-that-are-not-loaded)).
struct ShownPlaceholder {
    surface: String,
    plugin: String,
    reason: &'static str,
    line: String,
}

/// SettingChange is a change of settings that its checks accepted: the project whose overrides it writes, or None for the common
/// settings, the patch of each changed key with its value in the form of the setting, and the keys whose project values it removes.
#[derive(Clone, Debug, PartialEq)]
pub struct SettingChange {
    pub project: Option<String>,
    pub patch: Map<String, Value>,
    pub remove: Vec<String>,
    /// quiet is true for the change of `core.settings-tab.undo`, which shows no undo toast of its own
    /// ([saving and undo](../../../docs/spec/settings.md#saving-and-undo)).
    pub quiet: bool,
}

impl SettingChange {
    /// request returns the argument of the host call `workspace` that stores the change in one write: the operation `settings` with
    /// the patch, the project id for a project override, and the keys to remove for a reset of project values.
    pub fn request(&self) -> Value {
        let mut request = json!({"kind": "settings", "patch": self.patch});
        if let Some(project) = &self.project {
            request["id"] = json!(project);
        }
        if !self.remove.is_empty() {
            request["remove"] = json!(self.remove);
        }
        request
    }
}

/// Applied is the look that the settings give a window: the applied theme, the applied mode, `dark`, `light` or `system`, its
/// palette mode, `dark` or `light`, the text size, the factor of the text and of the frame chrome
/// ([theme](../../../docs/spec/settings.md#theme)), and the shape settings: the gap between two cards, the radius of a card, the
/// font id of the text of the window and the base text size ([values](../../../docs/spec/settings.md#values)).
#[derive(Clone, Debug, PartialEq)]
pub struct Applied {
    pub theme: String,
    pub mode: String,
    pub scheme: String,
    pub text_size: f32,
    pub gap: f32,
    pub radius: f32,
    pub font: String,
    pub size: f32,
}

impl Applied {
    /// palette returns the colors of the applied theme in its palette mode with the border width of the theme and the radius
    /// setting as the radius of a card (`--r`).
    pub fn palette(&self) -> Result<Palette, String> {
        let palette = Palette::declared(&self.theme, &self.scheme)?;
        Ok(Palette {
            r: px(self.radius),
            gap: px(self.gap),
            font: declarations().font_id(&self.font)?,
            ..palette
        })
    }

    /// half_gap returns half the gap between two cards (`--half-gap`): half the gap setting, or at a gap of 0, where the cards share
    /// one line, half the border width of the applied theme.
    pub fn half_gap(&self) -> Result<f32, String> {
        Ok(f32::from(self.palette()?.half_gap()))
    }

    /// stage_inset returns the inset of the stage drawn with palette, the palette of this look: the distance from the outer edge of
    /// the stage to the plane on each side, the border of the stage included, which is the gap setting, or at a gap of 0, where the
    /// stage has no margin, the border width of the theme ([values](../../../docs/spec/settings.md#values)).
    pub fn stage_inset(&self, palette: &Palette) -> f32 {
        crate::components_cards::PlaneGutter::inset(self.gap, palette)
    }

    /// stage_pad returns the margin between the plane and the border of the stage drawn with palette, into which a rule outside every
    /// group card goes on: half the gap, and 0 at a gap of 0, where the stage has no margin
    /// ([values](../../../docs/spec/settings.md#values)).
    pub fn stage_pad(&self, palette: &Palette) -> f32 {
        match self.gap == 0. {
            true => 0.,
            false => f32::from(palette.half_gap()),
        }
    }

    /// page_theme returns the theme that the views of the window read, `{scheme, tokens}`, as the page workbench sends it with
    /// `setTheme`: the scheme and the value of each theme token of `themeTokens`, as `tokensOf` of the page workbench computes it
    /// from the theme, the scheme and the shape and font settings ([theme tokens](../../../docs/spec/settings.md#theme-tokens)). A
    /// name of `themeTokens` that the theme gives no value is refused by name.
    pub fn page_theme(&self) -> Result<Value, String> {
        let declarations = declarations();
        let stack = |id: &str| declarations.font_stack(id).to_string();
        let chrome_stack = |name: &str| stack(declarations.token(name));
        let rail = declarations.theme_color(&self.theme, &self.scheme, "rail")?;
        let preview = match self.font.starts_with("mono-") {
            true => self.font.as_str(),
            false => "mono-system",
        };
        let mut tokens = Map::new();
        for name in declarations.theme_tokens() {
            let value = match name.as_str() {
                "--acc-fg" => crate::components::accent_foreground_hex(rail).to_string(),
                "--r" => format!("{}px", self.radius),
                "--half-gap" => format!("{}px", self.half_gap()?),
                "--bw" => declarations
                    .theme_shape_value(&self.theme, "bw")?
                    .as_str()
                    .ok_or_else(|| {
                        format!("workbench.json: theme {} shape bw is no text", self.theme)
                    })?
                    .to_string(),
                "--size" => format!("{}px", self.size),
                "--font" => stack(&self.font),
                "--font-mono" => stack("mono-system"),
                "--set-preview-font" => stack(preview),
                "--order-badge-font-stack" => chrome_stack("order-badge-font"),
                "--sidebar-head-font-stack" => chrome_stack("sidebar-head-font"),
                "--sidebar-section-font-stack" => chrome_stack("sidebar-section-font"),
                "--bar-tab-font-stack" => chrome_stack("bar-tab-font"),
                "--card-tab-font-stack" => chrome_stack("card-tab-font"),
                color => match color.strip_prefix("--") {
                    Some(color) => declarations
                        .theme_text(&self.theme, &self.scheme, color)
                        .map_err(|error| format!("the theme token {name}: {error}"))?
                        .to_string(),
                    None => return Err(format!("the theme token {name} does not start with --")),
                },
            };
            tokens.insert(name.clone(), Value::String(value));
        }
        Ok(json!({"scheme": self.scheme, "tokens": tokens}))
    }

    /// font_stack returns the font stack of the font setting, the font of the text of the window (`--font`).
    pub fn font_stack(&self) -> FontStack {
        FontStack::declared(declarations().font_stack(&self.font))
    }

    /// frame returns the look of the frame chrome: the palette, the size setting as the base text size and the text size as the
    /// frame factor, which scales every length and text of the frame chrome once
    /// ([rendering](../../../docs/spec/text-size.md#rendering)).
    pub fn frame(&self) -> Result<FrameLook, String> {
        Ok(FrameLook {
            palette: self.palette()?,
            size: self.size,
            frame: self.text_size,
        })
    }

    /// content returns the look of the content: the palette and the size setting scaled by the text size, which scales every card.
    pub fn content(&self) -> Result<Look, String> {
        Ok(Look {
            palette: self.palette()?,
            size: self.size * self.text_size,
        })
    }

    /// page returns the look of the settings tab and of the project home: the palette and the size setting at no text size factor,
    /// because the two are in no card and are no frame chrome ([rendering](../../../docs/spec/text-size.md#rendering)).
    pub fn page(&self) -> Result<Look, String> {
        Ok(Look {
            palette: self.palette()?,
            size: self.size,
        })
    }
}

/// Model is what a window of the workbench shows: the appearance of the system, the stored common settings, the projects of the
/// workspace, the projects that the window holds as project tabs, the shown project, whether the project home is in front, the query
/// of the project home search, its selected row and the clone that it runs, the settings tab, the notice center, the debug view and
/// the errors that the window shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    /// window is the name of the window, its identifier in `windows.list`, which the errors of the layout operations name.
    pub window: String,
    /// appearance is the appearance of the system, `dark` or `light`, that the host reported, from which the mode `system` takes its
    /// palette; None until the host answers the read of the shell or publishes a change.
    pub appearance: Option<String>,
    /// app is the application update of the window: the candidate that the host read, the plugins that judge it and the operation
    /// of `core.app.update` ([application update](../../../docs/spec/installation.md#application-update)).
    pub app: AppUpdates,
    /// controls_width is x + w of the window buttons that the host answered, as the first row leaves that width to them
    /// ([window buttons](../../../docs/spec/hosts.md#window-buttons)). An answer without buttons keeps the last width.
    pub controls_width: f32,
    /// common holds the stored common settings, the members of `settings.json`; a key that it does not hold takes its declared
    /// default.
    pub common: Map<String, Value>,
    pub projects: Vec<Project>,
    pub open: Vec<String>,
    pub shown: Option<String>,
    pub browsing: bool,
    /// query is the text of the project home search, which filters the rows of the home.
    pub query: String,
    /// selected is the project id of the selected row of the project home, or None for its first row; a selected project that the
    /// home does not show leaves the first row selected ([project home](../../../docs/spec/projects.md#project-home)).
    pub selected: Option<String>,
    /// confirming is the project id of the row of the project home that shows its removal confirm state, or None
    /// ([project home](../../../docs/spec/projects.md#project-home)).
    pub confirming: Option<String>,
    /// cloning is None while the project home runs no clone, and else the last output line of git that the host sent for the clone,
    /// None before the first line ([project folder](../../../docs/spec/projects.md#project-folder)).
    pub cloning: Option<Option<String>>,
    /// folders holds the folder checks of the rows of the project home.
    pub folders: HomeFolders,
    /// plugin_state is the last read of the plugin state through `pluginsState` and `sidecarsOutdated`, None before the first read
    /// answers ([plugin state and commands](../../../docs/spec/installation.md#plugin-state-and-commands)).
    pub plugin_state: Option<Result<StateRead, String>>,
    /// releases holds the release of each plugin that the window loaded by its id, as the installed plugins document lists it.
    pub releases: BTreeMap<String, Release>,
    /// contributions holds the contributed items of the installed and enabled plugins, resolved when the window was built
    /// ([extension points](../../../docs/spec/plugins.md#extension-points)).
    pub contributions: Vec<Value>,
    /// points holds the extension points that each installed and enabled plugin declares in `extends`, by its id
    /// ([extension points](../../../docs/spec/plugins.md#extension-points)).
    pub points: BTreeMap<String, Vec<String>>,
    /// plugin_operation is the latest plugin operation that a command of the window ran, None before the first one.
    pub plugin_operation: Option<plugin_state::Operation>,
    /// left holds each plugin of the installed plugins document that the window left out by its id
    /// ([plugins that are not loaded](../../../docs/spec/plugins.md#plugins-that-are-not-loaded)).
    pub left: BTreeMap<String, Left>,
    /// plugins_apply is the state of the apply of a plugin change to the window
    /// ([applying a change](../../../docs/spec/installation.md#applying-a-change)).
    pub plugins_apply: PluginsApply,
    /// projects_read is whether the window took its first workspace snapshot: the apply of a plugin change saves the projects, so
    /// the window follows `plugins-changed` only after it.
    pub projects_read: bool,
    /// tab_states_reconciled is whether the window reconciled its tab state store with the layouts of the workspace, which it does
    /// once ([persistence](../../../docs/spec/projects.md#persistence)).
    pub tab_states_reconciled: bool,
    pub settings: SettingsTab,
    /// notices is the notice center of the window ([notice center](../../../docs/spec/notifications.md#notice-center)).
    pub notices: Notices,
    /// clock is the source of the time of the window, which dates the notices.
    pub clock: Clock,
    pub debug: debug::DebugView,
    pub failures: Vec<Failure>,
    /// grid is the `workspace.grid` of the environment declaration, from which a new space takes its layout
    /// ([environment.json](../../../docs/spec/plugins.md#environmentjson)).
    pub grid: Value,
    /// focus is the `workspace.focus` of the environment declaration, the card focused in a new space.
    pub focus: Value,
    /// plugins are the plugins that the window loaded.
    pub plugins: Vec<LoadedPlugin>,
    /// plugin_settings are the settings that the loaded plugins declare
    /// ([settings declarations](../../../docs/spec/plugins.md#settings-declarations)).
    pub plugin_settings: Vec<PluginSetting>,
    /// plugin_pages are the plugin pages of the settings tab of the loaded plugins
    /// ([plugin page](../../../docs/spec/settings.md#plugin-page)).
    pub plugin_pages: Vec<PluginPage>,
    /// secrets holds the stored state of the secret settings that the window found
    /// ([secret settings](../../../docs/spec/settings.md#secret-settings)).
    pub secrets: Secrets,
    /// defaults holds the defaults of the settings that the window declares beside `workbench.json`: `sets` and `links` from the
    /// sidebars of the environment declaration or of the loaded plugins, each plugin setting, and the orders of the sidebars of each
    /// loaded plugin, `<plugin id>.win.order` and, for a plugin with a surface, `<plugin id>.card.order`, which start as the declared
    /// `sidebarOrder` ([plugin page](../../../docs/spec/settings.md#plugin-page)).
    pub defaults: Map<String, Value>,
    /// overlays_open holds by tab id the names of the tab overlays that a show opened on the tab, in the order of their first show;
    /// a hide keeps an overlay open ([tab overlays](../../../docs/spec/plugins.md#tab-overlays)).
    pub(crate) overlays_open: HashMap<String, Vec<String>>,
    /// tab_states is the tab state store of the window, which every writer of tab state, overlay state, marks and labels changes
    /// and the shell writes ([tab state](crate::tab_state)).
    pub tab_states: crate::tab_state::TabStates,
    /// tab_files holds the operations of the folders of the tab files that the shell sends to the host
    /// ([tab files](crate::tab_files)).
    pub tab_files: crate::tab_files::TabFiles,
    /// stopped_views holds by surface id the reason of each view surface in the failed state, whose view stopped
    /// ([view stopped](crate::view_stopped)).
    pub(crate) stopped_views: BTreeMap<String, String>,
    /// memory is the state of the memory saver of the window ([memory saver](crate::memory_saver)).
    pub(crate) memory: crate::memory_saver::MemorySaver,
    /// programs holds the program state of each tab that has one, by tab id
    /// ([program state](../../../docs/spec/program-state.md)).
    pub(crate) programs: HashMap<String, ProgramState>,
    /// background_programs holds the program state of each tab that the event `program.state` of its background session gave, by
    /// tab id ([background sessions](../../../docs/spec/program-state.md#background-sessions)).
    pub(crate) background_programs: HashMap<String, ProgramState>,
    /// activities holds the values of the statuses of the tabs that declare activity, the activities of their background sessions,
    /// the record of the project activities that the host sent and the published activities of the projects of the window
    /// ([activity](../../../docs/spec/activity.md)).
    pub(crate) activities: Activities,
    /// fullscreen is the content card or the group card of the shown space that the window presents across the plane, or None
    /// ([card fullscreen](../../../docs/spec/example-model.md#card-fullscreen),
    /// [card commands on a group card](../../../docs/spec/groups.md#card-commands-on-a-group-card)).
    pub fullscreen: Option<String>,
    /// badges holds the badge that the owner of a group put on the head of each member card; the window stores none
    /// ([owned groups](../../../docs/spec/groups.md#owned-groups)).
    pub(crate) badges: HashMap<String, CardBadge>,
    /// operated holds by content card the side of each axis, `width` and `height`, that a command of the card sidebars operated
    /// last, which opens when only one side of the axis fits ([example model](../../../docs/spec/example-model.md#example-model)).
    pub(crate) operated: HashMap<String, Map<String, Value>>,
    /// plugin_data holds the plugin keys of the workspace snapshot by plugin id, or the error with which the host refused
    /// `plugin-data.json` ([plugin data](../../../docs/spec/plugins.md#plugin-data)).
    pub plugin_data: Result<Map<String, Value>, String>,
    /// snapshot_errors are the errors of the last workspace snapshot, which the window showed once.
    pub snapshot_errors: Vec<String>,
    /// accounts holds the shown state of the accounts of the plugins and the running logins
    /// ([accounts](../../../docs/spec/plugins.md#accounts)).
    pub accounts: accounts::Accounts,
    /// sessions holds the owned sessions of the window and the sidecars of the plugins that declare them
    /// ([owned sessions](../../../docs/spec/plugins.md#owned-sessions)).
    pub sessions: owned_sessions::Sessions,
    /// roles holds the role status `{seq, roles}` that the host answered last, or the error of its read, and None before the first
    /// answer ([role status](../../../docs/spec/agent-roles.md#role-status)).
    pub roles: Option<Result<Value, String>>,
    /// tab_roles holds the role status `{role, generation, state, seq, fingerprint, path}` of each tab that the host answered last,
    /// by tab, the status `core.tab.role` of its surface ([tab role state](../../../docs/spec/agent-roles.md#tab-role-state)).
    pub tab_roles: HashMap<String, Value>,
    /// roles_reading holds the tabs whose stored role the window reads now.
    pub roles_reading: HashSet<String>,
    /// setup holds the setup parts of the agents of the machine that the host answered last and the kinds of the setup operation
    /// that runs ([agents](../../../docs/spec/settings.md#agents)).
    pub setup: crate::setup::Setup,
    /// packages holds the package of each loaded plugin by its id, which the `dependencies` of a plugin name
    /// ([plugin.json](../../../docs/spec/plugins.md#pluginjson)).
    pub packages: BTreeMap<String, String>,
    /// plugin_folders holds the folder of the release of each loaded plugin by its id, under which the spec of a spec surface of the
    /// plugin lies ([plugin UI](../../../docs/spec/plugin-ui.md#declaration)).
    pub plugin_folders: BTreeMap<String, String>,
    /// spec_surfaces holds each spec surface that the window mounts by its id: its plugin, and None once its spec mounted or the
    /// error that its mount ended with, which `core.surfaces` shows as the status of the surface ([spec_host](crate::spec_host)).
    pub spec_surfaces: BTreeMap<String, (String, Option<String>)>,
    /// spec_elements holds the element names of each mounted spec surface by its id, which core registers from the drawn tree of the
    /// surface, so the window answers their requests itself and forwards them to no view
    /// ([plugin UI](../../../docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface)).
    pub spec_elements: BTreeMap<String, Vec<String>>,
    /// spec_load is the value of `core.ui.load`, read after the spec surfaces applied the messages of a frame, so it changes at most
    /// once per frame ([load](../../../docs/spec/plugin-ui.md#load)).
    pub spec_load: Value,
    /// spec_layouts holds the placement of each drawn spec surface by its id, which `core.ui.layout` reports
    /// ([the recorded placement](../../../docs/spec/spec-layout.md#the-recorded-placement)).
    pub spec_layouts: BTreeMap<String, crate::components_spec_place::SpecRects>,
    /// answers holds the answer of a command that calls the host, by command, until its request answers with it.
    pub answers: HashMap<String, Value>,
    /// settings_saving counts the settings writes that the window started and the host has not answered, which `core.settings`
    /// reports as `saving`.
    pub settings_saving: usize,
    /// request_places holds, by command, the place of the errors of a command that shows its errors at a place other than its name,
    /// such as `secret <plugin>.<key>`, until its request answers with the error of that place.
    pub request_places: HashMap<String, String>,
    /// request_errors holds, by command, the error that the request of a command answers when the window shows that error at
    /// another place than its error display, such as the error of a tab, or shows it nowhere, until its request answers with it; it
    /// comes before the answer and the failures of the command.
    pub request_errors: HashMap<String, String>,
    /// view_replies holds the answers of the view calls that the store answered, which the shell sends after the next frame.
    pub view_replies: Vec<(Call, Result<Value, Refusal>)>,
    /// data_stored holds the project, the plugin and the key of each write of the project data that the store accepted, whose event
    /// `data` the shell sends to the views that follow the project data of that plugin for that project.
    pub data_stored: Vec<(String, String, String)>,
    /// data_held holds each write of the project data that the store has not answered yet, in the order of the writes; a read of the
    /// store that such a write outran keeps the write in the record of its project.
    pub data_held: Vec<project_data::Write>,
    /// registrations holds the entries that the views of the window registered and the host took, in the order of their registration
    /// ([relay](../../../docs/spec/exposure.md#relay)).
    pub registrations: Vec<Registration>,
    /// served holds the statuses that a service registered on a spec surface of its plugin, as (spec surface, service, name): the
    /// requests of such a status go to the service, and the end of the service ends them
    /// ([plugin UI](../../../docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface)).
    pub served: Vec<(String, String, String)>,
    /// pressed is the place that the pointer pressed last, which is the text size scope, or None until a press
    /// ([scope](../../../docs/spec/text-size.md#scope)).
    pub pressed: Option<text_size::Pressed>,
    /// picker is the open selection layer of the window, or None ([card tools](../../../docs/spec/example-model.md#card-tools)).
    pub picker: Option<Picker>,
    /// surface_pick is the surface and the command of the item of a surface context menu that a pick chose, which the shell runs on
    /// that surface after the pick ([plugin.json](../../../docs/spec/plugins.md#pluginjson)).
    pub surface_pick: Option<(String, String)>,
    /// last_drop is the status `core.drop`, the files last dropped on the window: `{urls, x, y, surface, command, error}`, or None
    /// before the first drop ([input over native views](../../../docs/spec/native-surfaces.md#input-over-native-views)).
    pub last_drop: Option<Value>,
    /// group_requests holds the answers of the requests of `core.group.create` by space while the window is open
    /// ([idempotency](../../../docs/spec/groups.md#idempotency)).
    pub(crate) group_requests: card_commands::GroupRequests,
    /// dissolved holds the ids of the group cards that `core.group.dissolve` dissolved while the window is open, which answer again
    /// ([idempotency](../../../docs/spec/groups.md#idempotency)).
    pub(crate) dissolved: HashSet<String>,
    /// closed_tabs holds the ids of the tabs that the window closed while it is open, which no new tab takes
    /// ([acting on a layout](../../../docs/spec/cli.md#acting-on-a-layout)).
    pub(crate) closed_tabs: HashSet<String>,
    /// modified holds the ids of the tabs whose surfaces reported changes that are not saved, which the layout does not store
    /// ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
    pub(crate) modified: HashSet<String>,
    /// settled is the tab whose question of a removal the last pick answered with Close without saving, which the removal takes before
    /// its next question ([modified tabs](crate::modified_tabs)).
    pub(crate) settled: Option<String>,
    /// responder is the first responder of the window that the last event `window-responder` gave, `{owner, surface, document}`,
    /// or None before the first one ([keyboard focus](../../../docs/spec/exposure.md#keyboard-focus)).
    pub responder: Option<Value>,
    /// view_focus holds, for each surface, the generation of its view and the focused exposed element that the view last reported
    /// with `tab.focus`, `{name, index}` or null ([keyboard focus](../../../docs/spec/exposure.md#keyboard-focus)).
    pub view_focus: HashMap<String, (u64, Value)>,
    /// processes holds the open commands of the views, the losses of each plugin and the responsiveness of each view
    /// ([plugin processes](crate::plugin_processes)).
    pub processes: PluginProcesses,
    /// pointer holds the last pointer sequence of the window, the value of `core.pointer` ([pointer](crate::pointer)).
    pub pointer: PointerSequence,
    /// tab_errors holds the error of each tab that has one ([tab errors](crate::tab_errors)).
    pub tab_errors: HashMap<String, crate::tab_errors::TabError>,
    /// system_notices is the state of the notification center for the window ([system notices](crate::system_notices)).
    pub system_notices: crate::system_notices::SystemNotices,
    /// closing is the step that the close of the window waits for, which `core.window.close` reports, or None while no close is
    /// pending ([workbench statuses](../../../docs/spec/exposure.md#workbench-statuses)).
    pub closing: Option<&'static str>,
    /// directories holds the working directory that the surface of each tab reported, by tab id, which the layout does not store
    /// ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
    pub(crate) directories: HashMap<String, String>,
    /// labels holds the title that the view of each tab reported with `tab.title`, by tab id, which the tab shows in place of its
    /// name and the layout does not store ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
    pub(crate) labels: HashMap<String, String>,
    /// footers holds the footer text that the view of each tab reported with `tab.footer`, by tab id, which the content footer of the
    /// card of the tab shows while the tab is active; it is not saved with the layout ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
    pub(crate) footers: HashMap<String, String>,
    /// dialog is the open dialog of the window, None while it shows none ([dialogs](../../../docs/spec/plugins.md#dialogs)).
    pub(crate) dialog: Option<crate::dialogs::Dialog>,
    /// modals holds the modals of the window, the shown one first and then the waiting ones in the order of their opens
    /// ([presentations](../../../docs/spec/plugins.md#presentations)).
    pub(crate) modals: Vec<crate::modals::Modal>,
    /// modal_count counts the modals that the window opened, which number their surface ids.
    pub(crate) modal_count: u64,
    /// ended_modals holds the surface ids of the modals of the window that ended, which a close answers again.
    pub(crate) ended_modals: HashSet<String>,
    /// layer_order is the order of the layers of the window by the id of their tab, `(turn, raise)`: state of the window and not of the
    /// stored layout ([surface host container](../../../docs/spec/native-surfaces.md#surface-host-container)).
    pub(crate) layer_order: HashMap<String, (u64, u64)>,
    /// layer_turns is the last number that a place, a first raise check or a raise of a layer of the window took.
    pub(crate) layer_turns: u64,
    /// renaming is the rename of a project tab, a space tab or a group name in progress, or None
    /// ([headers](../../../docs/spec/groups.md#headers)).
    pub renaming: Option<crate::rename::Renaming>,
    /// dragging is the drag of a group header in progress, or None
    /// ([moving and dropping](../../../docs/spec/groups.md#moving-and-dropping)).
    pub dragging: Option<crate::plane_drag::GroupDragging>,
    /// divider_dragging is the drag of a divider in progress, or None ([drawing](../../../docs/spec/groups.md#drawing)).
    pub divider_dragging: Option<crate::plane_drag::DividerDragging>,
    /// layer_drag is the drag of the chip of the head of a layer, or None ([layers](../../../docs/spec/plugins.md#layers)).
    pub layer_drag: Option<crate::layers::LayerDrag>,
    /// diagnostics is what the window told the host of the diagnostic settings
    /// ([logging policy](../../../docs/spec/logging.md#policy)).
    pub diagnostics: crate::diagnostics::Diagnostics,
    /// window_sidebars holds the last arrangement of the window sidebars that the layout refused
    /// ([fixed placement and persistence](../../../docs/spec/external-sidebars.md#fixed-placement-and-persistence)).
    pub window_sidebars: crate::window_sidebars::WindowSidebars,
    /// toast_list is whether the line form of the toasts shows the list of its other toasts
    /// ([toasts](../../../docs/spec/notifications.md#toasts)).
    pub toast_list: bool,
    /// toast_deadlines holds the deadline of each toast that closes by itself and the toasts that the pointer holds
    /// ([toasts](../../../docs/spec/notifications.md#toasts)).
    pub toast_deadlines: crate::toasts::Deadlines,
    /// random is the source of the random bytes of new ids: the random source of the system, or the source that a test gives.
    pub random: Random,
    /// start identifies this build of the workbench and started_at is its start time in milliseconds since the epoch, which
    /// `core.window.workbench` reports ([workbench statuses](../../../docs/spec/exposure.md#workbench-statuses)).
    pub start: String,
    pub started_at: u64,
    /// window_view is what the window of the last frame showed: its backing scale, its content size in points, whether it is
    /// visible, and whether it presented a frame.
    pub window_view: crate::workbench_statuses::WindowView,
    /// events holds the events of the workbench that the window has not sent to the writer of the host
    /// ([writers](../../../docs/spec/logging.md#writers)).
    pub events: Vec<crate::events::Event>,
    pub(crate) next_failure: u64,
    /// shown_last holds, by origin, the place and the text of the last occurrence that the origin showed, so a show of the same text
    /// is a redraw of that occurrence ([notices](../../../docs/spec/notifications.md#notices)).
    shown_last: HashMap<String, (String, String)>,
    /// missing_sidebars holds the missing-plugin warnings and errors that each sidebar shows ([crate::sidebar_missing]).
    pub missing_sidebars: crate::sidebar_missing::Missing,
}

impl Model {
    /// accepted returns the declared model of the window named window of the environment declaration environment that loaded the
    /// plugins that accepted starts, with their releases, the sidecars of their sessions and the plugins that it left out, and shows
    /// each error of accepted through the error display path ([serving installed plugins](../../../docs/spec/installation.md#serving-installed-plugins)).
    pub fn accepted(window: &str, environment: &Value, accepted: Accepted) -> Result<Self, String> {
        let manifests: Vec<Value> = accepted
            .entries
            .iter()
            .map(|entry| entry["manifest"].clone())
            .collect();
        let mut model = Self::declared(window, environment, &manifests)?;
        model.sessions.plugins = owned_sessions::session_plugins(&accepted.entries);
        model.packages = accepted
            .entries
            .iter()
            .filter_map(|entry| {
                Some((
                    entry["manifest"]["id"].as_str()?.to_string(),
                    entry["package"].as_str()?.to_string(),
                ))
            })
            .collect();
        model.plugin_folders = accepted
            .entries
            .iter()
            .filter_map(|entry| {
                Some((
                    entry["manifest"]["id"].as_str()?.to_string(),
                    entry["folder"].as_str()?.to_string(),
                ))
            })
            .collect();
        model.releases = accepted.releases;
        model.left = accepted.left;
        for (place, text) in accepted.errors {
            model.fail(&place, text);
        }
        model.contribute(&accepted.entries)?;
        Ok(model)
    }

    /// declared returns the model of the window named window without projects of the environment declaration environment that
    /// loaded the plugins of the plugin.json manifests, at the default settings, with the settings tab on its first page. The
    /// defaults are those of `workbench.json`, the sets and links of the sidebars of the environment or of the plugins, and the
    /// settings that the plugins declare with the values of the environment. An empty window name, an environment without the
    /// object `workspace.grid`, sidebars that their check refuses, plugin settings that their reading refuses and a plugin setting
    /// whose key a setting already has fail. A plugin value of the environment that names no loaded plugin of its category does not
    /// fail: the window marks its setting missing and shows its load error
    /// ([plugin categories](../../../docs/spec/plugins.md#plugin-categories)).
    pub fn declared(
        window: &str,
        environment: &Value,
        manifests: &[Value],
    ) -> Result<Self, String> {
        if window.is_empty() {
            return Err("the model names no window".to_string());
        }
        let grid = environment["workspace"]["grid"].clone();
        if !grid.is_object() {
            return Err(format!(
                "environment.json: workspace.grid is {grid}, not an object"
            ));
        }
        let plugins = manifests
            .iter()
            .map(LoadedPlugin::read)
            .collect::<Result<Vec<_>, _>>()?;
        let (sets, links) = settings_sets::defaults(environment, manifests, &plugins)?;
        let plugin_settings = settings_plugins::declared(environment, manifests, &plugins)?;
        let plugin_pages = settings_plugins::plugin_pages(manifests, &plugins);
        let mut defaults =
            Map::from_iter([("sets".to_string(), sets), ("links".to_string(), links)]);
        let order = Value::from(settings_plugins::sides().to_vec());
        for plugin in &plugins {
            let mut keys = vec![(format!("{}.win.order", plugin.id), order.clone())];
            if plugin.surface {
                keys.push((format!("{}.card.order", plugin.id), order.clone()));
            }
            for (key, default) in keys.into_iter().chain(
                plugin_settings
                    .iter()
                    .filter(|setting| setting.key.starts_with(&format!("{}.", plugin.id)))
                    .map(|setting| (setting.key.clone(), setting.default.clone())),
            ) {
                if declarations().is_setting(&key) || defaults.contains_key(&key) {
                    return Err(format!("duplicate setting: {key}"));
                }
                defaults.insert(key, default);
            }
        }
        let page = declarations()
            .settings_menu()
            .first()
            .and_then(|group| group["pages"][0].as_str())
            .ok_or("workbench.json: the settings menu names no first page")?;
        let mut model = Self {
            window: window.to_string(),
            appearance: None,
            app: AppUpdates::default(),
            controls_width: 0.,
            common: Map::new(),
            projects: Vec::new(),
            open: Vec::new(),
            shown: None,
            browsing: false,
            query: String::new(),
            selected: None,
            confirming: None,
            cloning: None,
            folders: HomeFolders::default(),
            plugin_state: None,
            releases: BTreeMap::new(),
            contributions: Vec::new(),
            points: BTreeMap::new(),
            plugin_operation: None,
            left: BTreeMap::new(),
            plugins_apply: PluginsApply::default(),
            projects_read: false,
            tab_states_reconciled: false,
            settings: SettingsTab {
                open: false,
                front: false,
                page: page.to_string(),
                scope: "common".to_string(),
                plugin: None,
                back: "installed".to_string(),
                filter: "all".to_string(),
                editing: None,
                confirm: None,
                find: String::new(),
                query: String::new(),
                browse: settings_tab_state::Browse::default(),
                undo: None,
            },
            // A random prefix of the notice ids keeps the ids of this window apart from those that notices.json keeps.
            notices: Notices::new(issue_id("ntc-", &|_| false, Random(system_random))?),
            clock: Clock(system_clock),
            debug: debug::DebugView::default(),
            failures: Vec::new(),
            grid,
            focus: environment["workspace"]["focus"].clone(),
            plugins,
            plugin_settings,
            plugin_pages,
            secrets: Secrets::default(),
            setup: crate::setup::Setup::default(),
            defaults,
            overlays_open: HashMap::new(),
            tab_states: crate::tab_state::TabStates::default(),
            tab_files: crate::tab_files::TabFiles::default(),
            stopped_views: BTreeMap::new(),
            memory: crate::memory_saver::MemorySaver::default(),
            programs: HashMap::new(),
            background_programs: HashMap::new(),
            activities: Activities::default(),
            fullscreen: None,
            badges: HashMap::new(),
            operated: HashMap::new(),
            plugin_data: Ok(Map::new()),
            snapshot_errors: Vec::new(),
            accounts: Default::default(),
            sessions: Default::default(),
            roles: None,
            tab_roles: HashMap::new(),
            roles_reading: HashSet::new(),
            packages: BTreeMap::new(),
            plugin_folders: BTreeMap::new(),
            spec_surfaces: BTreeMap::new(),
            spec_elements: BTreeMap::new(),
            spec_load: json!({"plugins": []}),
            spec_layouts: BTreeMap::new(),
            answers: HashMap::new(),
            settings_saving: 0,
            request_places: HashMap::new(),
            request_errors: HashMap::new(),
            view_replies: Vec::new(),
            data_stored: Vec::new(),
            data_held: Vec::new(),
            registrations: Vec::new(),
            served: Vec::new(),
            pressed: None,
            picker: None,
            surface_pick: None,
            last_drop: None,
            group_requests: Default::default(),
            dissolved: HashSet::new(),
            closed_tabs: HashSet::new(),
            modified: HashSet::new(),
            settled: None,
            responder: None,
            view_focus: HashMap::new(),
            processes: PluginProcesses::default(),
            pointer: PointerSequence::default(),
            tab_errors: HashMap::new(),
            system_notices: crate::system_notices::SystemNotices::default(),
            closing: None,
            directories: HashMap::new(),
            labels: HashMap::new(),
            footers: HashMap::new(),
            dialog: None,
            start: String::new(),
            started_at: 0,
            window_view: crate::workbench_statuses::WindowView::default(),
            modals: Vec::new(),
            modal_count: 0,
            ended_modals: HashSet::new(),
            layer_order: HashMap::new(),
            layer_turns: 0,
            renaming: None,
            dragging: None,
            divider_dragging: None,
            layer_drag: None,
            diagnostics: crate::diagnostics::Diagnostics::default(),
            window_sidebars: crate::window_sidebars::WindowSidebars::default(),
            toast_list: false,
            toast_deadlines: Default::default(),
            random: Random(system_random),
            events: Vec::new(),
            next_failure: 0,
            shown_last: HashMap::new(),
            missing_sidebars: Default::default(),
        };
        model.show_missing();
        model.show_rule_errors();
        Ok(model)
    }

    /// new_project returns the record of a folder that the project home adds as a project, before the folder is known: a project
    /// id and a space id that no project holds, the first color that no project uses, and the layout of a new space from the grid
    /// of the environment, whose tab ids no project holds and no tab that the window closed held
    /// ([project folder](../../../docs/spec/projects.md#project-folder)).
    pub fn new_project(&self) -> Result<NewProject, String> {
        let id = issue_id("prj-", &|id| self.project(id).is_some(), self.random)?;
        let (space, layout) = self.new_space()?;
        let colors = self
            .projects
            .iter()
            .filter_map(|project| project.record["color"].as_str());
        Ok(NewProject {
            id,
            space,
            color: project_color(colors).to_string(),
            layout,
        })
    }

    /// new_space returns the id and the layout of a new space: a space id that no project holds, and the layout of a new space from
    /// the grid of the environment, whose tab ids no project holds and no tab that the window closed held
    /// ([project folder](../../../docs/spec/projects.md#project-folder)).
    fn new_space(&self) -> Result<(String, Value), String> {
        let mut tabs = Vec::new();
        let mut spaces = Vec::new();
        for project in &self.projects {
            // silent: a project whose stored layout the window cannot read shows that error on its row, and it holds no tab that
            // the window opens, so its layout keeps no tab id from a new tab and does not stop the add of another folder.
            if let Ok(ids) = space_tab_ids(&project.record) {
                tabs.extend(ids);
            }
            spaces.extend(
                project.record["spaces"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|space| space["id"].as_str().map(str::to_string)),
            );
        }
        let space = issue_id(
            "spc-",
            &|id| spaces.iter().any(|known| known == id),
            self.random,
        )?;
        let layout = new_space_layout(
            &self.grid,
            &self.focus,
            &self.applied("sidebarWidth").0,
            &mut || {
                let tab = issue_id(
                    "tab-",
                    &|id| tabs.iter().any(|known| known == id) || self.closed_tabs.contains(id),
                    self.random,
                )?;
                tabs.push(tab.clone());
                Ok(tab)
            },
        )?;
        Ok((space, layout))
    }

    /// take_added puts the answer of an add into the model: nothing for an add that the person cancelled, and else the stored
    /// project, which a project of the window with its id takes the settings of, and its open as take_opened puts it.
    pub fn take_added(&mut self, added: Result<Option<Added>, String>) -> Result<(), String> {
        let Some(Added { project, opened }) = added? else {
            return Ok(());
        };
        let id = project.id.clone();
        match self.projects.iter_mut().find(|known| known.id == id) {
            Some(known) => known.settings = project.settings,
            None => self.projects.push(project),
        }
        self.take_opened(&id, opened?)
    }

    /// keep_controls stores x + w of the host's window-button area; a zero-width answer keeps the previous width
    /// ([window buttons](../../../docs/spec/hosts.md#window-buttons)).
    fn keep_controls(&mut self, controls: &Value) -> Result<(), String> {
        let x = controls.get("x").and_then(Value::as_f64).ok_or_else(|| {
            format!("window controls answer {controls}, which has no x coordinate")
        })?;
        let width = controls
            .get("w")
            .and_then(Value::as_f64)
            .ok_or_else(|| format!("window controls answer {controls}, which has no width"))?;
        if width > 0.0 {
            self.controls_width = (x + width) as f32;
        }
        Ok(())
    }

    /// separate tells whether an open asks the host for a separate window: the opening mode `windows`
    /// ([settings](../../../docs/spec/projects.md#settings)).
    pub fn separate(&self) -> bool {
        self.applied("projectOpening").0 == "windows"
    }

    /// before returns what an open does with the project that the window shows: it stores the geometry of that project, and in
    /// the opening mode `replace` it releases it ([project opening](../../../docs/spec/projects.md#project-opening),
    /// [settings](../../../docs/spec/projects.md#settings)). The project home shows no project, so an open from it does neither.
    pub fn before(&self) -> Before {
        let Some(shown) = self.shown.as_ref().filter(|_| !self.browsing) else {
            return Before::default();
        };
        let geometry = self
            .project(shown)
            .and_then(|project| project.record.get("geometry"))
            .cloned();
        Before {
            kept: Some((shown.clone(), geometry)),
            replaced: (self.applied("projectOpening").0 == "replace").then(|| shown.clone()),
        }
    }

    /// project returns the project id.
    pub fn project(&self, id: &str) -> Option<&Project> {
        self.projects.iter().find(|project| project.id == id)
    }

    /// matching returns the projects of the workspace that the query of the project home matches, each project whose name or path
    /// holds the query without its surrounding spaces, in any letter case, in the order of the rows: the pinned projects first, then
    /// the others, each group by its last-opened time, newest first ([project home](../../../docs/spec/projects.md#project-home)).
    pub fn matching(&self) -> Vec<&Project> {
        let query = self.query.trim().to_lowercase();
        let mut matching: Vec<&Project> = self
            .projects
            .iter()
            .filter(|project| {
                format!("{} {}", project.title, project.root)
                    .to_lowercase()
                    .contains(&query)
            })
            .collect();
        // default: a project that was never opened has no lastOpened in its record, and sorts as the oldest.
        let opened = |project: &Project| project.record["lastOpened"].as_f64().unwrap_or(0.);
        matching.sort_by(|one, other| {
            other
                .pinned
                .cmp(&one.pinned)
                .then(opened(other).total_cmp(&opened(one)))
        });
        matching
    }

    /// selected_row returns the selected row of the project home: the project of `selected` while the home shows its row, and else
    /// the first row, or None while the home shows no row ([project home](../../../docs/spec/projects.md#project-home)).
    pub fn selected_row(&self) -> Option<&Project> {
        let rows = self.matching();
        rows.iter()
            .find(|project| self.selected.as_deref() == Some(project.id.as_str()))
            .or(rows.first())
            .copied()
    }

    /// clone_progress returns the progress line that the project home shows: the last output line of git while a clone runs and
    /// a line arrived, and else None ([project folder](../../../docs/spec/projects.md#project-folder)).
    pub fn clone_progress(&self) -> Option<&str> {
        self.cloning.as_ref().and_then(Option::as_deref)
    }

    /// take_clone_line takes the output line of git that the host published with the event `project-clone {line}` while the clone
    /// of the project home runs. A line while no clone runs and a value of another form fail with that value.
    pub fn take_clone_line(&mut self, published: &Value) -> Result<(), String> {
        let line = match (published["line"].as_str(), published.as_object()) {
            (Some(line), Some(members)) if members.len() == 1 => line,
            _ => {
                return Err(format!(
                    "project-clone: the event is not {{line}}: {published}"
                ));
            }
        };
        let cloning = self.cloning.as_mut().ok_or_else(|| {
            format!("project-clone: the line {line:?} arrived while no clone runs")
        })?;
        *cloning = Some(line.to_string());
        Ok(())
    }

    /// applied returns the applied value of the setting key and the scope that it comes from: the value of the shown project while
    /// the project home is not in front and the project overrides the key, with the scope `project`, else the stored common value or
    /// the declared default, with the scope `common`, as the project home applies only the common settings and the settings tab of a
    /// project window has the project of its window ([scope of a control](../../../docs/spec/settings.md#scope-of-a-control),
    /// [opening and closing](../../../docs/spec/settings.md#opening-and-closing)). A plugin setting whose value names no loaded
    /// plugin of its category is missing and has no value ([plugin categories](../../../docs/spec/plugins.md#plugin-categories)).
    pub fn applied(&self, key: &str) -> (Value, &'static str) {
        let (value, scope) = self.stored(key);
        let setting = self
            .plugin_settings
            .iter()
            .find(|setting| setting.key == key);
        match setting {
            Some(setting) if setting.check_choice(&value, &self.plugins).is_err() => {
                (Value::Null, scope)
            }
            _ => (value, scope),
        }
    }

    /// missing returns each plugin setting whose value, stored or of the environment declaration, names no loaded plugin of its
    /// category, with its load error `<key>: plugin <value> is not a <category> plugin`, in the order of the declarations. The value
    /// is kept, and the setting has no applied value ([plugin categories](../../../docs/spec/plugins.md#plugin-categories)).
    pub fn missing(&self) -> impl Iterator<Item = (&str, String)> {
        self.plugin_settings.iter().filter_map(|setting| {
            let (value, _) = self.stored(&setting.key);
            setting
                .check_choice(&value, &self.plugins)
                .err()
                .map(|error| (setting.key.as_str(), error))
        })
    }

    /// show_missing shows the load error of each missing plugin setting once, at the place `settings <key>`, and withdraws the error
    /// of a plugin setting that is no longer missing.
    fn show_missing(&mut self) {
        let missing: Vec<(String, String)> = self
            .missing()
            .map(|(key, error)| (format!("settings {key}"), error))
            .collect();
        let places: Vec<String> = self
            .plugin_settings
            .iter()
            .map(|setting| format!("settings {}", setting.key))
            .collect();
        self.withdraw(|failure| {
            places.contains(&failure.place)
                && !missing.iter().any(|(place, _)| *place == failure.place)
        });
        for (place, error) in missing {
            if !self.failures.iter().any(|failure| failure.place == place) {
                self.fail(&place, error);
            }
        }
    }

    /// stored returns the value of the setting key before the check of a plugin value and the scope that it comes from: the value
    /// of the shown project while the project home is not in front and the project overrides the key, with the scope `project`,
    /// else the stored common value or the declared default, with the scope `common`.
    fn stored(&self, key: &str) -> (Value, &'static str) {
        let overridden = self
            .settings_project()
            .and_then(|project| project.settings.get(key));
        match overridden {
            Some(value) => (value.clone(), "project"),
            None => (
                self.common
                    .get(key)
                    // default: a key that the common settings do not store takes its declared default.
                    .unwrap_or_else(|| self.default(key))
                    .clone(),
                "common",
            ),
        }
    }

    /// settings_project returns the selected project, whose settings the window shows: the shown project while the project home is not
    /// in front ([page head](../../../docs/spec/settings.md#page-head)).
    pub fn settings_project(&self) -> Option<&Project> {
        self.opened().filter(|_| !self.browsing)
    }

    /// plugin_counts returns the counts of the installed plugins of the last read of the plugin state, None before the first read.
    pub fn plugin_counts(&self) -> Option<Result<PluginCounts, String>> {
        self.plugin_state
            .as_ref()
            .map(|read| read.as_ref().map(StateRead::counts).map_err(Clone::clone))
    }

    /// placeholder returns the placeholder of a tab of plugin, which the window did not load
    /// ([plugins that are not loaded](../../../docs/spec/plugins.md#plugins-that-are-not-loaded)).
    pub fn placeholder(&self, plugin: &str) -> plugin_state::Placeholder {
        plugin_state::placeholder(self.plugin_state.as_ref(), &self.left, plugin)
    }

    /// stored_params_problem returns the line of the placeholder `params` of the stored tab of a loaded plugin with a surface whose
    /// params do not match its `surface.params`, or None when they match: the plugin, the version that the window loaded and the
    /// refusal of the tab params check ([plugin.json](../../../docs/spec/plugins.md#pluginjson)).
    pub fn stored_params_problem(&self, tab: &Value) -> Option<String> {
        let plugin = self
            .plugins
            .iter()
            .find(|plugin| plugin.surface && tab["plugin"].as_str() == Some(plugin.id.as_str()))?;
        let refusal = plugin.tab_params(tab.get("params")).err()?;
        let named = match self.releases.get(&plugin.id) {
            Some(release) => format!("{} {}", plugin.id, release.version),
            // default: a plugin that the window holds without a release, as a model declared without its starts holds it, names no
            // version.
            None => plugin.id.clone(),
        };
        Some(format!(
            "{named} 탭의 인자가 선언과 맞지 않습니다: {refusal}"
        ))
    }

    /// shown_placeholders returns the placeholder of the active tab of each content card that the layout of the shown space shows, in
    /// workbench order: a tab of a plugin that the window did not load with the reason of [Model::placeholder], and a tab of a loaded
    /// plugin whose stored params do not match with the reason `params`. The cards are read from the layout that the window holds and
    /// not from a drawn frame, so a window lists them before its first frame. The project home and the settings tab draw none; None
    /// tells that the window cannot tell, because the layout does not read
    /// ([plugins that are not loaded](../../../docs/spec/plugins.md#plugins-that-are-not-loaded),
    /// [plugin processes](../../../docs/spec/exposure.md#plugin-processes)).
    fn shown_placeholders(&self) -> Option<Vec<ShownPlaceholder>> {
        if self.screen() != Screen::Work {
            return Some(Vec::new());
        }
        let Some(space) = self.opened().and_then(|project| project.active_space()) else {
            return Some(Vec::new());
        };
        // Which cards a layout shows does not depend on their rectangles, so the tree is read on a nominal plane with no gap, which
        // no card minimum folds.
        // silent: the reader of the project refused a space whose state does not read and showed that error, so the layout holds no
        // card to tell.
        let nominal = Size {
            width: px(100_000.),
            height: px(100_000.),
        };
        // silent: a space whose state does not read has no card to tell, as its error shows.
        let tree = cards::layout_tree(&space["layout"], 0., nominal).ok()?;
        let fullscreen = self.shown_fullscreen(&tree);
        let ids = match fullscreen.as_deref() {
            Some(id) => tree.content_inside(id),
            None => tree.cards(),
        };
        let mut shown = Vec::new();
        for id in ids {
            if tree.is_group(&id) || is_place(&id) {
                continue;
            }
            let Some(tab) = tree
                .grid()
                .card(&id)
                .and_then(|cell| cell.data.as_ref())
                .and_then(card_data::active_tab)
            else {
                continue;
            };
            let (Some(surface), Some(plugin)) = (tab["id"].as_str(), tab["plugin"].as_str()) else {
                continue;
            };
            let (reason, line) = match self.stored_params_problem(&tab) {
                Some(problem) => ("params", problem),
                None if self.plugins.iter().any(|loaded| loaded.id == plugin) => continue,
                None => {
                    let state = self.placeholder(plugin);
                    (state.reason, state.line)
                }
            };
            shown.push(ShownPlaceholder {
                surface: surface.to_string(),
                plugin: plugin.to_string(),
                reason,
                line,
            });
        }
        Some(shown)
    }

    /// placeholder_rows returns the rows of `core.surfaces` of the placeholders that the layout of the shown space shows, in the order
    /// of the cards: `{surface, plugin, visible, placeholder, composition, kind, sidebar}` with the reason of each, before the first
    /// frame too ([plugin processes](../../../docs/spec/exposure.md#plugin-processes)).
    pub fn placeholder_rows(&self) -> Vec<Value> {
        self.shown_placeholders()
            // default: a window whose layout does not read lists no placeholder.
            .unwrap_or_default()
            .into_iter()
            .map(|shown| {
                json!({"surface": shown.surface, "plugin": shown.plugin, "visible": true, "placeholder": shown.reason,
                    "composition": null, "kind": "tab", "sidebar": null})
            })
            .collect()
    }

    /// placeholder_errors returns the place `surface <tab id> placeholder` and the line of each placeholder of the reasons `unread`
    /// and `params` that the layout of the shown space shows, or None when the window cannot tell (shown_placeholders).
    fn placeholder_errors(&self) -> Option<Vec<(String, String)>> {
        let shown = self.shown_placeholders()?;
        Some(
            shown
                .into_iter()
                .filter(|shown| matches!(shown.reason, "unread" | "params"))
                .map(|shown| (format!("surface {} placeholder", shown.surface), shown.line))
                .collect(),
        )
    }

    /// show_placeholder_errors shows the line of each placeholder of the reasons `unread` and `params` that the plane of the size plane
    /// draws once at its place, and withdraws the error of a placeholder that it no longer draws: the state was read again, the params
    /// match, the card selects another tab or the tab left. It returns whether the shown errors changed
    /// ([plugins that are not loaded](../../../docs/spec/plugins.md#plugins-that-are-not-loaded)).
    pub fn show_placeholder_errors(&mut self) -> bool {
        let Some(errors) = self.placeholder_errors() else {
            return false;
        };
        let placeholder =
            |place: &str| place.starts_with("surface ") && place.ends_with(" placeholder");
        let gone = |failure: &Failure| {
            placeholder(&failure.place)
                && !errors
                    .iter()
                    .any(|(place, line)| *place == failure.place && *line == failure.text)
        };
        let changed = self.failures.iter().any(|failure| gone(failure));
        self.withdraw(gone);
        let mut shown = changed;
        for (place, line) in errors {
            if !self.failures.iter().any(|failure| failure.place == place) {
                self.fail(&place, line);
                shown = true;
            }
        }
        shown
    }

    /// plugin_categories returns the value of the status `core.plugin-categories`: the loaded plugins of each plugin category of
    /// core, `{category: [{id, name}]}`, in the order of their ids, and an empty list for a category that no plugin serves
    /// ([plugin categories](../../../docs/spec/plugins.md#plugin-categories)).
    pub fn plugin_categories(&self) -> Value {
        let mut plugins: Vec<&LoadedPlugin> = self.plugins.iter().collect();
        plugins.sort_by(|a, b| a.id.cmp(&b.id));
        let status: Map<String, Value> = PLUGIN_CATEGORIES
            .iter()
            .map(|category| {
                let serving: Vec<Value> = plugins
                    .iter()
                    .filter(|plugin| plugin.categories.contains(category))
                    .map(|plugin| json!({"id": plugin.id, "name": plugin.name}))
                    .collect();
                (category.clone(), Value::Array(serving))
            })
            .collect();
        Value::Object(status)
    }

    /// plugins_status returns the value of the status `core.plugins`.
    pub fn plugins_status(&self) -> Result<Value, String> {
        plugin_state::status(
            self.plugin_state.as_ref(),
            &Loaded {
                plugins: &self.plugins,
                releases: &self.releases,
                left: &self.left,
            },
            self.plugin_operation.as_ref(),
        )
    }

    /// contribute resolves the contributions of the accepted entries `{id, package, version, folder, manifest}` of the plugins that
    /// the window loads. Each invalid contribution shows its line at its place through the error display
    /// ([plugin page](../../../docs/spec/settings.md#plugin-page)).
    fn contribute(&mut self, entries: &[Value]) -> Result<(), String> {
        self.contributions = contributions::resolve(entries)?;
        self.points = entries
            .iter()
            .filter_map(|entry| {
                let id = entry["id"].as_str()?;
                let points = entry["manifest"]["extends"].as_object()?;
                Some((id.to_string(), points.keys().cloned().collect()))
            })
            .collect();
        let invalid: Vec<(String, String)> = self
            .contributions
            .iter()
            .filter(|item| item["state"] == "invalid")
            .map(|item| (contributions::place(item), contributions::line(item)))
            .collect();
        for (place, text) in invalid {
            self.fail(&place, text);
        }
        Ok(())
    }

    /// installed_plugins returns the installed plugins in id order, those that the last read of `pluginsState` lists and those that
    /// the window loaded, each with the name of its loaded manifest or else its id, and whether it is enabled: as the read states, and
    /// enabled for a loaded plugin that the read does not list ([menu](../../../docs/spec/settings.md#menu)).
    pub fn installed_plugins(&self) -> Vec<InstalledPlugin> {
        let listed = match self.plugin_counts() {
            Some(Ok(counts)) => counts.plugins,
            // default: before the plugin state is read, and when the read failed, the window knows only the plugins it loaded; the
            // failed read is shown through the error display path.
            _ => Default::default(),
        };
        let mut ids: Vec<&str> = listed
            .keys()
            .map(String::as_str)
            .chain(self.plugins.iter().map(|plugin| plugin.id.as_str()))
            .collect();
        ids.sort_unstable();
        ids.dedup();
        ids.into_iter()
            .map(|id| InstalledPlugin {
                id: id.to_string(),
                name: self
                    .plugins
                    .iter()
                    .find(|plugin| plugin.id == id)
                    .map_or_else(|| id.to_string(), |plugin| plugin.name.clone()),
                // default: a plugin that the list does not name is enabled.
                enabled: listed.get(id).copied().unwrap_or(true),
            })
            .collect()
    }

    /// settings_scope returns the scope that the settings tab shows: `project` while the tab chose the project scope and a project is
    /// selected, and `common` otherwise ([page head](../../../docs/spec/settings.md#page-head)).
    pub fn settings_scope(&self) -> &'static str {
        match (self.settings.scope.as_str(), self.settings_project()) {
            ("project", Some(_)) => "project",
            _ => "common",
        }
    }

    /// shown_setting returns the value of the setting key that the settings tab shows in its scope: in the common scope the stored
    /// common value, and in the project scope the value of the project where it overrides the key and the common value otherwise; a
    /// key that neither stores takes the default of the window ([scope of a
    /// control](../../../docs/spec/settings.md#scope-of-a-control)).
    pub fn shown_setting(&self, key: &str) -> Value {
        match self.settings_scope() {
            "project" => self.stored(key).0,
            _ => self
                .common
                .get(key)
                // default: a key that the common settings do not store takes its declared default.
                .unwrap_or_else(|| self.default(key))
                .clone(),
        }
    }

    /// default returns the default of the setting key: the default that the window declares, or the default of `workbench.json`.
    pub fn default(&self, key: &str) -> &Value {
        self.defaults
            .get(key)
            // default: a key without a default of the environment takes the declared default.
            .unwrap_or_else(|| declarations().default(key))
    }

    /// effective returns the value of the setting key that the window applies after change: the common value or the default of a key
    /// whose project value change removes, the value of change for its key in its scope, and else the applied value; a project override
    /// of the key outranks a change of the common value.
    fn effective(&self, change: &SettingChange, key: &str) -> Value {
        if change.remove.iter().any(|removed| removed == key) {
            return self
                .common
                .get(key)
                // default: a key that the common settings do not store takes its declared default.
                .unwrap_or_else(|| self.default(key))
                .clone();
        }
        match (&change.project, change.patch.get(key)) {
            (Some(_), Some(value)) => value.clone(),
            (None, Some(value)) => match self.applied(key) {
                (overridden, "project") => overridden,
                _ => value.clone(),
            },
            (_, None) => self.applied(key).0,
        }
    }

    /// look returns the look that the applied settings `theme`, `mode`, `textSize`, `gap`, `radius`, `font` and `size` give the window, or None while the applied mode
    /// is `system` and the host has not reported the appearance of the system, whose palette that mode takes
    /// ([theme](../../../docs/spec/settings.md#theme)). An applied value of another form fails with its key and value.
    pub fn look(&self) -> Result<Option<Applied>, String> {
        let text = |key: &str| {
            let (value, _) = self.applied(key);
            value
                .as_str()
                .map(str::to_string)
                .ok_or_else(|| format!("the applied setting {key} is {value}, not a text"))
        };
        let theme = text("theme")?;
        let mode = text("mode")?;
        let scheme = match mode.as_str() {
            "system" => match &self.appearance {
                Some(appearance) => appearance.clone(),
                None => return Ok(None),
            },
            mode @ ("dark" | "light") => mode.to_string(),
            mode => {
                return Err(format!(
                    "the applied setting mode is the unknown mode {mode}"
                ));
            }
        };
        let number = |key: &str| {
            let (value, _) = self.applied(key);
            value
                .as_f64()
                .map(|number| number as f32)
                .ok_or_else(|| format!("the applied setting {key} is {value}, not a number"))
        };
        Ok(Some(Applied {
            theme,
            mode,
            scheme,
            text_size: number("textSize")?,
            gap: number("gap")?,
            radius: number("radius")?,
            font: text("font")?,
            size: number("size")?,
        }))
    }

    /// drawn_look returns the look that a frame draws: the applied look, or, when a stored setting gives no look that draws (a text
    /// that is no text, an unknown mode or theme), the look of the declared defaults in the dark scheme, whose error is queued once,
    /// so a bad stored setting never stops a frame. None while the system appearance of the mode system is not known yet.
    pub fn drawn_look(&self) -> Option<Applied> {
        let error = match self.look() {
            Ok(Some(applied)) => match applied.palette() {
                Ok(_) => return Some(applied),
                Err(error) => error,
            },
            Ok(None) => return None,
            Err(error) => error,
        };
        crate::components::draw_error(format!("the applied look: {error}"));
        Some(default_look())
    }

    /// take_appearance takes the appearance of the system that the host reports as `{mode}`, `dark` or `light`, and refuses a value of
    /// another form with that value.
    pub fn take_appearance(&mut self, reported: &Value) -> Result<(), String> {
        match reported["mode"].as_str() {
            Some(mode @ ("dark" | "light"))
                if reported
                    .as_object()
                    .is_some_and(|members| members.len() == 1) =>
            {
                self.appearance = Some(mode.to_string());
                Ok(())
            }
            _ => Err(format!(
                "the system appearance is not dark or light: {reported}"
            )),
        }
    }

    /// opened returns the project that the window shows, which the work area draws while the project home is not in front.
    pub fn opened(&self) -> Option<&Project> {
        self.shown.as_deref().and_then(|id| self.project(id))
    }

    /// layout_write returns the argument of the host call `workspace` that stores the layout of the shown project: the operation
    /// `patch` with its spaces, its active space and its space counter, as the page writes the layout of a project, or None while
    /// the window shows no project ([persistence](../../../docs/spec/projects.md#persistence)).
    pub fn layout_write(&self) -> Option<Value> {
        self.opened().map(|project| {
            let record = &project.record;
            json!({"kind": "patch", "id": project.id, "patch": {
                // The tab of each layer stays in its home card with its mark ([layers](crate::layers)).
                "spaces": record["spaces"],
                "activeSpaceId": record["activeSpaceId"],
                "named": record["named"],
            }})
        })
    }

    /// screen returns the screen in front: the settings tab, the project home, or the work area of the shown project.
    pub fn screen(&self) -> Screen {
        if self.settings.open && self.settings.front {
            Screen::Settings
        } else if self.browsing || self.opened().is_none() {
            Screen::Home
        } else {
            Screen::Work
        }
    }

    /// sidebar_toggle returns the change of `core.sidebar.toggle {side}`: the negated applied value of the side, written to the scope
    /// of that value, as the switch of the side writes it. The project home has no window sidebars, so the command fails there
    /// ([window tools](../../../docs/spec/external-sidebars.md#window-tools)).
    pub fn sidebar_toggle(&self, params: &Value) -> Result<SettingChange, String> {
        if self.browsing || self.opened().is_none() {
            return Err("the work screen is not shown".to_string());
        }
        let side = params["side"]
            .as_str()
            .ok_or_else(|| "core.sidebar.toggle: the parameter side is no text".to_string())?;
        let (value, scope) = self.applied(side);
        let on = value.as_bool().ok_or_else(|| {
            format!("the applied setting {side} of the {scope} scope is no boolean: {value}")
        })?;
        self.setting_change(&json!({"key": side, "value": !on, "scope": scope}))
    }

    /// setting_change checks the parameters of `core.settings.change {key, value, scope}` and returns the change that they ask for,
    /// which changes nothing yet: the scope is `common` when params name none, and `project` writes an override of the project that
    /// the window shows. The value is the value of the setting, or the text of a control, which becomes the boolean or the number
    /// that the setting declares; an unknown key, a global key in the project scope and a value of another form fail
    /// ([values](../../../docs/spec/settings.md#values)).
    pub fn setting_change(&self, params: &Value) -> Result<SettingChange, String> {
        const COMMAND: &str = "core.settings.change";
        let key = params["key"]
            .as_str()
            .ok_or_else(|| format!("{COMMAND}: the parameter key is no text"))?;
        let value = params
            .get("value")
            .ok_or_else(|| format!("{COMMAND}: the parameter value is missing"))?;
        self.patch_change(
            COMMAND,
            &Map::from_iter([(key.to_string(), value.clone())]),
            params,
        )
    }

    /// set_change checks the parameters of `core.settings.set {patch, scope}` and returns the change of every key of patch in one
    /// write, which changes nothing yet; each key and value passes the checks of setting_change, and an empty patch fails.
    pub fn set_change(&self, params: &Value) -> Result<SettingChange, String> {
        const COMMAND: &str = "core.settings.set";
        let patch = params["patch"]
            .as_object()
            .ok_or_else(|| format!("{COMMAND}: the parameter patch is no object"))?;
        if patch.is_empty() {
            return Err(format!("{COMMAND}: the patch names no setting"));
        }
        self.patch_change(COMMAND, patch, params)
    }

    /// patch_change returns the change of command that writes each key of patch with its value in the scope that params name, as
    /// setting_change checks one key; the sets and the links are checked together once, after every key of the patch.
    pub(crate) fn patch_change(
        &self,
        command: &str,
        patch: &Map<String, Value>,
        params: &Value,
    ) -> Result<SettingChange, String> {
        let project = self.scope_project(command, params)?;
        let mut checked = Map::new();
        for (key, value) in patch {
            checked.insert(key.clone(), self.checked_value(key, value, &project)?);
        }
        let change = SettingChange {
            project,
            patch: checked,
            remove: Vec::new(),
            quiet: false,
        };
        // The sets and the links are checked together, after the change, against the loaded plugins
        // ([stored sets and links](../../../docs/spec/settings.md#stored-sets-and-links)).
        if change.patch.contains_key("sets") || change.patch.contains_key("links") {
            settings_sets::check(
                &self.effective(&change, "sets"),
                &self.effective(&change, "links"),
                &self.plugins,
            )?;
        }
        Ok(change)
    }

    /// checked_value returns value of the setting key in the form of the setting for a change of the scope of project: an unknown key,
    /// a global key in the project scope and a value of another form fail.
    fn checked_value(
        &self,
        key: &str,
        value: &Value,
        project: &Option<String>,
    ) -> Result<Value, String> {
        if !declarations().is_setting(key) && !self.defaults.contains_key(key) {
            return Err(format!("Unknown setting: {key}"));
        }
        if project.is_some() && declarations().is_global(key) {
            return Err(format!("{key} is global"));
        }
        let plugin_setting = self
            .plugin_settings
            .iter()
            .find(|setting| setting.key == key);
        let value = match plugin_setting {
            Some(setting) => {
                let value = setting.control_value(value);
                setting.check(&value)?;
                setting.check_choice(&value, &self.plugins)?;
                value
            }
            // The orders of the sidebars of a plugin are orders of the window sides, as sidebarOrder.
            None if key.ends_with(".win.order") || key.ends_with(".card.order") => {
                settings_values::check_order(key, value, settings_plugins::sides())?;
                value.clone()
            }
            None => {
                let value = settings_values::control_value(key, value);
                settings_values::check(key, &value)?;
                value
            }
        };
        Ok(value)
    }

    /// scope_project returns the project whose overrides the parameter `scope` of command names: None for the common scope, which
    /// params without a scope name, and the project that the window shows for `project`. Another scope, and `project` while the window
    /// shows no project, fail.
    pub(crate) fn scope_project(
        &self,
        command: &str,
        params: &Value,
    ) -> Result<Option<String>, String> {
        match params.get("scope") {
            None => Ok(None),
            Some(scope) if scope == "common" => Ok(None),
            Some(scope) if scope == "project" => Ok(Some(
                self.opened()
                    .ok_or_else(|| format!("{command}: the window shows no project"))?
                    .id
                    .clone(),
            )),
            // The declared schema of each command with a scope takes only common and project, and a caller of the window passes
            // the scope of a stored value, which is one of them, so this error reports a caller that differs from both.
            Some(scope) => Err(format!(
                "{command}: the scope {scope} is not common or project"
            )),
        }
    }

    /// theme_change checks the parameters of `core.settings.theme {name, mode, scope}` and returns the change that they ask for, which
    /// changes nothing yet: the theme, the mode and the values of `gap`, `radius`, `font` and `size` that the shape of the theme
    /// declares, in the scope of setting_change. Without a mode the change keeps the stored mode of the scope, the common value or the
    /// default in the common scope. A theme that the catalog does not declare fails with `unknown theme: <name>`, and a mode that is no
    /// choice of `mode` with `unknown mode: <mode>`, as the page refuses them ([values](../../../docs/spec/settings.md#values)).
    pub fn theme_change(&self, params: &Value) -> Result<SettingChange, String> {
        const COMMAND: &str = "core.settings.theme";
        let name = params["name"]
            .as_str()
            .ok_or_else(|| format!("{COMMAND}: the parameter name is no text"))?;
        let project = self.scope_project(COMMAND, params)?;
        let mode = match (params.get("mode"), &project) {
            (Some(mode), _) => mode.clone(),
            (None, Some(_)) => self.applied("mode").0,
            (None, None) => self
                .common
                .get("mode")
                // default: a mode that the common settings do not store takes its declared default.
                .unwrap_or_else(|| self.default("mode"))
                .clone(),
        };
        let mode = mode
            .as_str()
            .filter(|text| {
                declarations()
                    .setting_choices("mode")
                    .is_some_and(|choices| choices.iter().any(|choice| choice == text))
            })
            .ok_or_else(|| {
                format!(
                    "unknown mode: {}",
                    // default: the error names a mode that is no text by its JSON text.
                    mode.as_str().unwrap_or(&mode.to_string())
                )
            })?
            .to_string();
        let theme = declarations()
            .setting_choices("theme")
            .and_then(|themes| themes.into_iter().find(|theme| theme == name))
            .ok_or_else(|| format!("unknown theme: {name}"))?;
        let mut patch = declarations().theme_shape_settings(name)?;
        patch.insert("theme".to_string(), theme);
        patch.insert("mode".to_string(), Value::from(mode));
        Ok(SettingChange {
            project,
            patch,
            remove: Vec::new(),
            quiet: false,
        })
    }

    /// debug_on returns whether the diagnostic switch is on: the common value of `diagnostics.performance` is true and the common
    /// value of `diagnostics.log` holds every class of the log policy at `trace`
    /// ([diagnostic switch](../../../docs/spec/settings.md#diagnostic-switch)).
    pub fn debug_on(&self) -> bool {
        // default: a key that the common settings do not store takes its declared default.
        let common = |key: &str| self.common.get(key).unwrap_or_else(|| self.default(key));
        common("diagnostics.performance") == &Value::Bool(true)
            && LogPolicy::default()
                .classes()
                .keys()
                .all(|class| common("diagnostics.log")[class.as_str()] == "trace")
    }

    /// debug_change checks the parameters of `core.settings.debug {on}` and returns the change that they ask for, which changes
    /// nothing yet: on sets `diagnostics.performance` to true and every class of `diagnostics.log` to `trace`, and off sets
    /// `diagnostics.performance` to false and `diagnostics.log` to `{}`, both in the common settings, as both settings are global
    /// ([diagnostic switch](../../../docs/spec/settings.md#diagnostic-switch)).
    pub fn debug_change(&self, params: &Value) -> Result<SettingChange, String> {
        let on = params["on"]
            .as_bool()
            .ok_or("core.settings.debug: the parameter on is no boolean")?;
        let log: Map<String, Value> = match on {
            true => LogPolicy::default()
                .classes()
                .into_iter()
                .map(|(class, _)| (class, json!("trace")))
                .collect(),
            false => Map::new(),
        };
        Ok(SettingChange {
            project: None,
            patch: Map::from_iter([
                ("diagnostics.performance".to_string(), json!(on)),
                ("diagnostics.log".to_string(), Value::Object(log)),
            ]),
            remove: Vec::new(),
            quiet: false,
        })
    }

    /// reset_change checks the parameters of `core.settings.reset {keys, scope}` and returns the change that they ask for, which
    /// changes nothing yet: the removal of the project value of each key of `keys` from the project that the window shows. The scope
    /// is `project`, the only scope that holds an override. A missing parameter, a scope other than `project`, an empty list, a key
    /// that no setting declares, a global key and a key that the list names twice fail with the texts of the page, and so do the sets
    /// and the links that the removal leaves invalid ([reset of project values](../../../docs/spec/settings.md#reset-of-project-values)).
    pub fn reset_change(&self, params: &Value) -> Result<SettingChange, String> {
        const COMMAND: &str = "core.settings.reset";
        for parameter in ["keys", "scope"] {
            if params.get(parameter).is_none() {
                return Err(format!(
                    "command {COMMAND}: parameter {parameter} is required"
                ));
            }
        }
        let keys = params["keys"]
            .as_array()
            .filter(|keys| keys.iter().all(Value::is_string))
            .filter(|_| params["scope"] == "project")
            .ok_or_else(|| format!("invalid params for {COMMAND}"))?;
        if keys.is_empty() {
            return Err(format!("{COMMAND} needs at least one key"));
        }
        let project = self.scope_project(COMMAND, params)?;
        let mut remove: Vec<String> = Vec::new();
        for key in keys.iter().filter_map(Value::as_str) {
            if !declarations().is_setting(key) && !self.defaults.contains_key(key) {
                return Err(format!("Unknown setting: {key}"));
            }
            if declarations().is_global(key) {
                return Err(format!("{key} is global"));
            }
            if remove.iter().any(|removed| removed == key) {
                return Err(format!("{COMMAND} names {key} twice"));
            }
            remove.push(key.to_string());
        }
        let change = SettingChange {
            project,
            patch: Map::new(),
            remove,
            quiet: false,
        };
        // The sets and the links that remain after the removal are checked together against the loaded plugins, as a change checks
        // them ([stored sets and links](../../../docs/spec/settings.md#stored-sets-and-links)).
        if change
            .remove
            .iter()
            .any(|key| key == "sets" || key == "links")
        {
            settings_sets::check(
                &self.effective(&change, "sets"),
                &self.effective(&change, "links"),
                &self.plugins,
            )?;
        }
        Ok(change)
    }

    /// apply_setting puts change, which the host stored, into the common settings or into the overrides of its project.
    pub fn apply_setting(&mut self, change: SettingChange) -> Result<(), String> {
        // A change that a command of the settings tab made while the tab is in front shows the undo toast of its old value
        // ([saving and undo](../../../docs/spec/settings.md#saving-and-undo)).
        let before = self.shown_before(&change);
        let settings = match &change.project {
            None => &mut self.common,
            Some(id) => {
                &mut self
                    .projects
                    .iter_mut()
                    .find(|project| &project.id == id)
                    .ok_or_else(|| format!("core.settings.change: no project {id}"))?
                    .settings
            }
        };
        settings.extend(change.patch);
        for key in &change.remove {
            settings.remove(key);
        }
        self.show_missing();
        self.show_rule_errors();
        if let Some(before) = before {
            self.show_undo(before);
        }
        Ok(())
    }

    /// opening returns the open of the project that the parameters of command name: `core.project.activate {id}` and
    /// `core.home.open {project}`, which without a project opens the selected row of the project home
    /// ([project home](../../../docs/spec/projects.md#project-home)). The open asks for a separate window in the opening mode
    /// `windows` ([settings](../../../docs/spec/projects.md#settings)).
    pub fn opening(&self, params: &Value, command: &str) -> Result<Opening, String> {
        let key = if command == "core.home.open" {
            "project"
        } else {
            "id"
        };
        let id = match params.get(key) {
            Some(id) => id
                .as_str()
                .ok_or_else(|| format!("{command}: the parameter {key} is no text"))?
                .to_string(),
            None if command == "core.home.open" => self
                .selected_row()
                .map(|project| project.id.clone())
                .ok_or_else(|| format!("{command}: no project row is selected"))?,
            None => return Err(format!("{command}: the parameter {key} is missing")),
        };
        let project = self
            .project(&id)
            .ok_or_else(|| format!("{command}: no project {id}"))?;
        // A project whose folder the host cannot read does not open, and the open fails with the message of the host.
        if let Some(message) = self.folder_error(&project.root) {
            return Err(message.to_string());
        }
        Opening::of(project, self.separate()).map(|opening| opening.after(&self.before()))
    }

    /// take_opened puts the open opened of the project id into the model: a project that this window owns becomes its shown project
    /// in front of the project home and the settings tab, and the stored open time becomes its last-opened time. A failed write of
    /// that time fails after the project is shown.
    pub fn take_opened(&mut self, id: &str, opened: Opened) -> Result<(), String> {
        if let Some((kept, geometry)) = &opened.kept
            && let Some(project) = self.projects.iter_mut().find(|project| project.id == *kept)
        {
            project.record["geometry"] = geometry.clone();
        }
        if let Some(released) = &opened.released {
            self.open.retain(|open| open != released);
        }
        let project = self
            .projects
            .iter_mut()
            .find(|project| project.id == id)
            .ok_or_else(|| format!("no project {id}"))?;
        if opened.stamped.is_ok() {
            project.record["lastOpened"] = json!(opened.at);
        }
        if opened.local {
            if !self.open.iter().any(|open| open == id) {
                self.open.push(id.to_string());
                // A window that opens a project shows its stored layers closed ([layers](crate::layers)).
                self.open_layers(id);
            }
            self.shown = Some(id.to_string());
            self.browsing = false;
            self.settings.front = false;
        }
        opened.stamped
    }

    /// confirm runs `core.home.confirm {project, answer}` on the project home: ask puts the row of the project into its removal
    /// confirm state, no ends that state and restores the row, and yes ends it and returns the project, which the removal of
    /// `core.home.remove` then removes. An answer without a project names the selected row. An answer other than ask, no and yes, a
    /// project that the workspace does not hold and a home without a row are refused
    /// ([project home](../../../docs/spec/projects.md#project-home)).
    pub fn confirm(&mut self, params: &Value) -> Result<Option<String>, String> {
        const COMMAND: &str = "core.home.confirm";
        let id = match params.get("project") {
            Some(id) => id
                .as_str()
                .ok_or_else(|| format!("{COMMAND}: the parameter project is no text"))?
                .to_string(),
            None => self
                .selected_row()
                .map(|project| project.id.clone())
                .ok_or_else(|| format!("{COMMAND}: no project row is selected"))?,
        };
        if self.project(&id).is_none() {
            return Err(format!("{COMMAND}: no project {id}"));
        }
        match params["answer"].as_str() {
            Some("ask") => {
                self.confirming = Some(id);
                Ok(None)
            }
            Some("no") => {
                self.confirming = None;
                Ok(None)
            }
            Some("yes") => {
                self.confirming = None;
                Ok(Some(id))
            }
            _ => Err(format!(
                "{COMMAND}: the answer {} is not ask, no or yes",
                params["answer"]
            )),
        }
    }

    /// pin returns the project of `core.home.pin {project}` and the pin that the press stores for it: an unpinned project is pinned
    /// and a pinned one unpinned. A parameter project that is no text and a project that the workspace does not hold are refused
    /// ([project home](../../../docs/spec/projects.md#project-home)).
    pub fn pin(&self, params: &Value) -> Result<(String, bool), String> {
        const COMMAND: &str = "core.home.pin";
        let id = params["project"]
            .as_str()
            .ok_or_else(|| format!("{COMMAND}: the parameter project is no text"))?;
        let project = self
            .project(id)
            .ok_or_else(|| format!("{COMMAND}: no project {id}"))?;
        Ok((project.id.clone(), !project.pinned))
    }

    /// take_move moves the project id by delta in the saved order of the model, as the host moved it; a project that the model does
    /// not hold and a move past either end move nothing.
    pub fn take_move(&mut self, id: &str, delta: i64) {
        let Some(at) = self.projects.iter().position(|project| project.id == id) else {
            return;
        };
        let to = at as i64 + delta;
        if to < 0 || to >= self.projects.len() as i64 {
            return;
        }
        let project = self.projects.remove(at);
        self.projects.insert(to as usize, project);
    }

    /// take_pin puts the pin pinned, which the host stored for the project id, into the model.
    pub fn take_pin(&mut self, id: &str, pinned: bool) -> Result<(), String> {
        let project = self
            .projects
            .iter_mut()
            .find(|project| project.id == id)
            .ok_or_else(|| format!("no project {id}"))?;
        project.pinned = pinned;
        project.record["pinned"] = json!(pinned);
        Ok(())
    }

    /// space_closing returns the shown project whose space id `core.space.close` closes, or None for its only space, which does not
    /// close. A window that shows no project and a space that the shown project does not hold fail.
    pub fn space_closing(&self, id: &str) -> Result<Option<String>, String> {
        let project = self
            .opened()
            .ok_or("core.space.close: the window shows no project")?;
        let closing = crate::layout::spaces::closing_space(&project.record, id)?;
        Ok(closing.map(|_| project.id.clone()))
    }

    /// close_space closes the space id of the shown project project, whose modified tabs were answered: the next space becomes
    /// active when id was the active space, and the tabs of the closed space leave the window with their overlays and their
    /// modified state. It answers whether the space closed; the only space does not close.
    pub fn close_space(&mut self, project: &str, id: &str) -> Result<bool, String> {
        if self.shown.as_deref() != Some(project) {
            return Err(format!(
                "core.space.close: the window no longer shows the project {project}"
            ));
        }
        let record = &mut self
            .projects
            .iter_mut()
            .find(|known| known.id == project)
            .ok_or_else(|| format!("core.space.close: no project {project}"))?
            .record;
        let Some(removed) = crate::layout::spaces::remove_space(record, id)? else {
            return Ok(false);
        };
        // silent: the space held its layout until now, and a layout that holds no readable tab leaves no tab of the window.
        if let Ok(tabs) = space_tab_ids(&json!({"spaces": [removed]})) {
            for tab in tabs {
                self.overlays_open.remove(&tab);
                self.modified.remove(&tab);
                self.tab_errors.remove(&tab);
                self.forget_tab_texts(&tab);
            }
        }
        self.fullscreen = None;
        self.picker = None;
        Ok(true)
    }

    /// drop_project takes the project id, which the host removed from the registry, out of the window: its row, its project tab,
    /// the overlays that a show opened on its tabs, the program states of its tabs with the errors of their values, and the confirm
    /// state and the selection of its row. A window that showed the project shows the project home until it shows another project
    /// ([settings](../../../docs/spec/projects.md#settings)). The tabs of its layouts left every layout, so a retain is due.
    pub fn drop_project(&mut self, id: &str) {
        if let Some(project) = self.project(id) {
            // silent: a project whose stored layout the window cannot read was never shown, so no show opened an overlay on its
            // tabs.
            if let Ok(tabs) = space_tab_ids(&project.record) {
                for tab in tabs {
                    self.overlays_open.remove(&tab);
                    self.modified.remove(&tab);
                    self.directories.remove(&tab);
                    self.tab_errors.remove(&tab);
                    self.forget_tab_texts(&tab);
                }
            }
        }
        let held: Vec<String> = self
            .projects
            .iter()
            .map(|project| project.id.clone())
            .collect();
        self.projects.retain(|project| project.id != id);
        self.leave_projects(&held);
        self.open.retain(|open| open != id);
        for held in [&mut self.confirming, &mut self.selected] {
            if held.as_deref() == Some(id) {
                *held = None;
            }
        }
        if self.shown.as_deref() == Some(id) {
            self.shown = None;
            self.browsing = true;
        }
        self.forget_left_programs();
    }

    /// fail adds the error text of place to the errors that the window shows and queues its record, `error: <place>: <text>` in the
    /// application log ([error presentation](../../../docs/spec/exposure.md#error-presentation)).
    /// A show of the text that the place showed last while that error still shows is a redraw of its own occurrence, which writes no
    /// record and changes no notice, so a redraw that the change of a notice starts ends after one pass
    /// ([notices](../../../docs/spec/notifications.md#notices)).
    pub fn fail(&mut self, place: &str, text: String) {
        self.fail_from(place, place, text);
    }

    /// fail_from fails as fail does for the origin origin of place, one of several origins that show their errors at one place, such
    /// as the refusal of the origin of each tab beside the failure of the placement at `surface placement`.
    pub(crate) fn fail_from(&mut self, place: &str, origin: &str, text: String) {
        if self.redraws(origin, &text) {
            return;
        }
        self.record_error(place, &text);
        self.show_failure_from(place, origin, text);
    }

    /// redraws returns whether text is the text that origin showed last and has not withdrawn; a close of its toast leaves a redraw
    /// closed ([notices](../../../docs/spec/notifications.md#notices)).
    fn redraws(&self, origin: &str, text: &str) -> bool {
        self.shown_last
            .get(origin)
            .is_some_and(|(_, last)| last == text)
    }

    /// withdraw_place removes the errors of place, whose origins recovered, so their next occurrences show again.
    pub(crate) fn withdraw_place(&mut self, place: &str) {
        self.failures.retain(|failure| failure.place != place);
        self.recovered(place);
    }

    /// recovered tells that the operation of place succeeded and keeps its shown errors, so the next error of each of its origins is
    /// a new occurrence and no redraw.
    pub(crate) fn recovered(&mut self, place: &str) {
        self.shown_last.retain(|_, (shown, _)| shown != place);
    }

    /// app_update_failed shows the failure of a step of `core.app.update` as the error of the core update row of Installed, `<version>
    /// `<version> <update-failed label>: <error>` at the place `settings core app`, which the status `core.settings-tab` lists in `errors`, as
    /// mygo shows it ([plugins](../../../docs/spec/settings.md#plugins)).
    pub(crate) fn app_update_failed(&mut self, stepped: Result<(), String>) {
        if let Err(error) = stepped {
            // default: a failed step names the version of its operation, which the update set before its first step.
            let version = self
                .app
                .operation
                .as_ref()
                .map_or_else(String::new, |operation| operation.version.clone());
            self.fail(
                APP_UPDATE_PLACE,
                format!("{version} 업데이트하지 못했습니다: {error}"),
            );
        }
    }

    /// show_held_errors shows the error of each operation that the host holds at the place `settings plugin <id>`, which the status
    /// `core.settings-tab` lists in `errors`, keeps an error that shows already, and withdraws the error of a plugin whose operation the
    /// host no longer holds ([plugins](../../../docs/spec/settings.md#plugins)).
    pub(crate) fn show_held_errors(&mut self) {
        let held: Vec<(String, String)> = match &self.plugin_state {
            Some(Ok(read)) => read
                .held
                .iter()
                .filter_map(|entry| {
                    Some((
                        format!("{HELD_PLACE}{}", entry["plugin"].as_str()?),
                        entry["error"].as_str()?.to_string(),
                    ))
                })
                .collect(),
            _ => Vec::new(),
        };
        self.withdraw(|failure| {
            failure.place.starts_with(HELD_PLACE)
                && !held
                    .iter()
                    .any(|(place, text)| *place == failure.place && *text == failure.text)
        });
        for (place, text) in held {
            if !self
                .failures
                .iter()
                .any(|failure| failure.place == place && failure.text == text)
            {
                self.fail(&place, text);
            }
        }
    }

    /// show_failure adds the error text of place to the errors that the window shows without a record: a failure of the event writer
    /// cannot leave through the writer.
    pub(crate) fn show_failure(&mut self, place: &str, text: String) {
        self.show_failure_from(place, place, text);
    }

    /// show_failure_from shows the error text of the origin origin of place without a record, as show_failure does.
    fn show_failure_from(&mut self, place: &str, origin: &str, text: String) {
        if self.redraws(origin, &text) {
            return;
        }
        self.shown_last
            .insert(origin.to_string(), (place.to_string(), text.clone()));
        self.next_failure += 1;
        let notice = self.note_error(&text);
        // An error that shows again keeps its toast, or the lack of one; a new showing takes a toast unless the center is open
        // ([toasts](../../../docs/spec/notifications.md#toasts)).
        let new = !self.failures.iter().any(|failure| failure.notice == notice);
        if new && !self.wants_toast("error", None) {
            self.notices.untoasted.insert(notice.clone());
        }
        self.start_timer(&notice);
        self.failures.push(Failure {
            id: self.next_failure,
            place: place.to_string(),
            text,
            notice,
        });
    }

    /// withdraw removes the errors that gone names from the toasts and marks their center entries read, as a pending or recovered
    /// state withdraws the notices that it owns ([places](../../../docs/spec/notifications.md#places)).
    pub(crate) fn withdraw(&mut self, gone: impl Fn(&Failure) -> bool) {
        let withdrawn: Vec<String> = self
            .failures
            .iter()
            .filter(|failure| gone(failure))
            .map(|failure| failure.notice.clone())
            .collect();
        if withdrawn.is_empty() {
            return;
        }
        let places: Vec<String> = self
            .failures
            .iter()
            .filter(|failure| gone(failure))
            .map(|failure| failure.place.clone())
            .collect();
        self.failures.retain(|failure| !gone(failure));
        for place in places {
            if !self.failures.iter().any(|failure| failure.place == place) {
                self.recovered(&place);
            }
        }
        // A notice that another error of the window still shows stays shown and unread; it is withdrawn with its last error.
        let failures = &self.failures;
        let withdrawn: Vec<String> = withdrawn
            .into_iter()
            .filter(|id| !failures.iter().any(|failure| &failure.notice == id))
            .collect();
        self.notices
            .mark_read(|entry| withdrawn.contains(&entry.id));
        self.forget_timers();
    }

    /// run runs the command command of the model with its parameters params and returns its answer, null for a command whose result
    /// is null. A parameter that the command needs and params lacks fails with the parameter.
    pub fn run(&mut self, command: ModelCommand, params: &Value) -> Result<Value, String> {
        let name = command.name();
        let text = |key: &str| {
            params[key]
                .as_str()
                .map(str::to_string)
                .ok_or_else(|| format!("{name}: the parameter {key} is no text"))
        };
        // The selection layer stands over the plane of the shown space, so a command that shows another screen or another space
        // closes it, and the other space shows its arrangement ([card fullscreen](../../../docs/spec/example-model.md#card-fullscreen)).
        if matches!(
            command,
            ModelCommand::ProjectsBrowse
                | ModelCommand::HomeShow
                | ModelCommand::SpaceActivate
                | ModelCommand::SpaceAdd
                | ModelCommand::SettingsOpen
        ) {
            self.picker = None;
        }
        match command {
            ModelCommand::ProjectsBrowse | ModelCommand::HomeShow => {
                self.browsing = true;
                self.settings.front = false;
                // The first row is selected when the home is shown.
                self.selected = None;
            }
            ModelCommand::HomeSearch => {
                let query = text("query")?;
                // A changed query selects the first row that it shows, as the list autocomplete with automatic selection of the
                // WAI-ARIA combobox pattern selects its first suggestion; the same query keeps the selected row.
                if query != self.query {
                    self.selected = None;
                }
                self.query = query;
            }
            ModelCommand::HomeSelect => {
                let step = match params["step"].as_i64() {
                    Some(step @ (-1 | 1)) => step,
                    _ => {
                        return Err(format!(
                            "{name}: the step {} is not -1 or 1",
                            params["step"]
                        ));
                    }
                };
                let rows = self.matching();
                let at = self
                    .selected_row()
                    .and_then(|selected| rows.iter().position(|project| project.id == selected.id));
                // A home that shows no row has no row to select.
                if let Some(at) = at {
                    let count = rows.len() as i64;
                    let next = (at as i64 + step + count) % count;
                    self.selected = Some(rows[next as usize].id.clone());
                }
            }
            ModelCommand::HomeBack => {
                if self.opened().is_none() {
                    return Err(format!("{name}: the window shows no project"));
                }
                self.browsing = false;
                self.settings.front = false;
            }
            ModelCommand::SpaceActivate => {
                let id = text("id")?;
                let project = self
                    .shown
                    .as_deref()
                    .and_then(|shown| self.projects.iter_mut().find(|project| project.id == shown))
                    .ok_or_else(|| format!("{name}: the window shows no project"))?;
                crate::layout::spaces::space_in(&project.record, &id)?;
                project.record["activeSpaceId"] = json!(id);
                self.fullscreen = None;
            }
            // A new space takes the layout of a new space and the next number of the space counter of the project, and shows
            // ([persistence](../../../docs/spec/projects.md#persistence)).
            ModelCommand::SpaceAdd => {
                let shown = self
                    .opened()
                    .map(|project| project.id.clone())
                    .ok_or_else(|| format!("{name}: the window shows no project"))?;
                let (id, layout) = self.new_space()?;
                let project = self
                    .projects
                    .iter_mut()
                    .find(|project| project.id == shown)
                    .ok_or_else(|| format!("{name}: no project {shown}"))?;
                let space = crate::layout::spaces::append_space(&mut project.record, &id, layout);
                self.fullscreen = None;
                return Ok(json!({"id": space["id"], "title": space["title"]}));
            }
            ModelCommand::TabSelect => {
                let id = text("tab")?;
                let project = self
                    .shown
                    .as_deref()
                    .and_then(|shown| self.projects.iter_mut().find(|project| project.id == shown))
                    .ok_or_else(|| format!("{name}: the window shows no project"))?;
                if !select_tab(&mut project.record, &id) {
                    return Err(format!("{name}: no tab {id} in the shown project"));
                }
            }
            // A dialog refuses the settings tab, as it refuses every modal of the workbench.
            ModelCommand::SettingsOpen => {
                self.refuse_modal()?;
                self.settings.open = true;
                self.settings.front = true;
            }
            // core.plugins.browse opens the settings tab on Installed, and core.plugins.show-updates on Installed with the filter updates
            // ([plugin state and commands](../../../docs/spec/installation.md#plugin-state-and-commands)).
            ModelCommand::PluginsBrowse | ModelCommand::PluginsShowUpdates => {
                self.refuse_modal()?;
                self.picker = None;
                self.settings.open = true;
                self.settings.front = true;
                self.settings.page = "installed".to_string();
                self.settings.plugin = None;
                if command == ModelCommand::PluginsShowUpdates {
                    self.settings.filter = "updates".to_string();
                }
            }
            ModelCommand::SettingsClose => {
                self.settings.open = false;
                self.settings.front = false;
            }
            // The command takes an optional group of the page and brings the settings tab to the front, also when the tab is
            // closed, as core.settings.open does, so the settings button of the notice center can run it
            // ([menu](../../../docs/spec/settings.md#menu)).
            ModelCommand::SettingsTabNav => {
                let page = text("page")?;
                let declared = declarations()
                    .settings_pages()
                    .iter()
                    .find(|declared| declared["id"] == page)
                    .ok_or_else(|| format!("{name}: no settings page {page}"))?;
                match &params["group"] {
                    Value::Null => {}
                    Value::String(group) => {
                        let known = declared["sections"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .any(|section| section["id"] == *group);
                        if !known {
                            return Err(format!(
                                "{name}: no group {group} on the settings page {page}"
                            ));
                        }
                    }
                    other => {
                        return Err(format!(
                            "{name}: the parameter group is {other}, not a text"
                        ));
                    }
                }
                self.settings.open = true;
                self.settings.front = true;
                self.settings.page = page;
                self.settings.plugin = None;
                self.clear_new_ids();
            }
            // A plugin page is opened from Browse with the back link to Browse, and from every other page with the back link to
            // Installed; a null plugin returns to Installed. Every plugin of the plugin state has a page, an installed one and a catalog
            // plugin that is not installed ([menu](../../../docs/spec/settings.md#menu)).
            ModelCommand::SettingsTabPlugin => match &params["plugin"] {
                Value::Null => {
                    self.settings.page = "installed".to_string();
                    self.settings.plugin = None;
                    self.clear_new_ids();
                }
                Value::String(plugin) => {
                    let catalog = self.plugins_status()?["plugins"]
                        .as_array()
                        .is_some_and(|rows| rows.iter().any(|row| row["id"] == *plugin));
                    if !catalog
                        && !self
                            .installed_plugins()
                            .iter()
                            .any(|installed| installed.id == *plugin)
                    {
                        return Err(format!("plugin {plugin} is not listed"));
                    }
                    if self.settings.page != "plugin" {
                        self.settings.back = match self.settings.page.as_str() {
                            "browse" => "browse",
                            _ => "installed",
                        }
                        .to_string();
                    }
                    self.settings.page = "plugin".to_string();
                    self.settings.plugin = Some(plugin.clone());
                    self.clear_new_ids();
                }
                plugin => {
                    return Err(format!("{name}: the plugin {plugin} is not a text or null"));
                }
            },
            ModelCommand::SettingsTabBack => {
                if self.settings.plugin.is_none() {
                    return Err(format!("{name}: the settings tab shows no plugin page"));
                }
                self.settings.page = self.settings.back.clone();
                self.settings.plugin = None;
                self.clear_new_ids();
            }
            // The project scope exists only while a project is selected; every workbench refuses it with one text
            // ([page head](../../../docs/spec/settings.md#page-head)).
            ModelCommand::SettingsTabScope => {
                let scope = text("scope")?;
                match scope.as_str() {
                    "common" => {}
                    "project" if self.settings_project().is_some() => {}
                    "project" => return Err("no project is selected".to_string()),
                    _ => {
                        return Err(format!(
                            "{name}: the scope {scope} is not common or project"
                        ));
                    }
                }
                self.settings.scope = scope;
                // The rules judge the values of the shown scope.
                self.show_rule_errors();
            }
            ModelCommand::SettingsTabEdit => self.edit_set(params)?,
            ModelCommand::SettingsTabFind => self.settings.find = text("query")?,
            ModelCommand::SettingsTabFilter => self.filter_installed(params)?,
            ModelCommand::SettingsTabSearch => self.settings_search(params)?,
            ModelCommand::SettingsTabBrowse => self.settings_browse(params)?,
            ModelCommand::NoticesToggle => match self.notices.open {
                true => self.notices.open = false,
                false => self.open_center(),
            },
            ModelCommand::NoticesClose => self.close_notice(&text("id")?)?,
            ModelCommand::DebugClose => self.debug_close(),
            ModelCommand::DebugList => self.debug_list()?,
            ModelCommand::TabOverlay => return self.tab_overlay(params),
            ModelCommand::ToastsList => return self.toasts_list(params),
        }
        Ok(Value::Null)
    }
}

/// AccountRead is the answer of the host calls of an account command: the state that a status run read for an account of a plugin,
/// or its failure, None when no status run follows the command, or the failure of the command.
type AccountRead = Result<Option<(String, String, accounts::Read)>, String>;

/// AccountReads is the answer of the status runs of the accounts of a plugin: the state or the failure of each account, or the
/// failure of the read.
type AccountReads = Result<Vec<(String, String, accounts::Read)>, String>;

/// take_account keeps the state that the host calls of an account command read, and fails with the failure of the command.
fn take_account(model: &mut Model, answer: AccountRead) -> Result<(), String> {
    if let Some((plugin, id, read)) = answer? {
        model.take_read(&plugin, &id, read);
    }
    Ok(())
}

/// press_key returns the handler of a key that reaches the root of the window, which runs the command of the first workbench row
/// of the key whose condition holds and reports whether a row took the key (`shortcuts`).
fn press_key(draw: &Draw) -> impl Fn(&Keystroke, bool, &mut Window, &mut App) -> bool + 'static {
    let shell = draw.shell.clone();
    move |pressed, typing, _, cx| {
        let os = cx.platform_info().os;
        let rows = window_rows(&|key| {
            Keystroke::parse_with_os(key, os)
                .map_err(|error| format!("the keystroke {key}: {error}"))
        });
        let ran = shell.update(cx, |shell, cx| {
            let Some(row) = shell.model.key_row(rows, pressed, typing) else {
                return false;
            };
            shell.perform(&row.command, &row.params, cx);
            cx.notify();
            true
        });
        // default: shell_gone reports the gone shell, and the key is not taken.
        ran.unwrap_or_else(|error| {
            shell_gone(format!("the shell of the drawn window is gone: {error}"));
            false
        })
    }
}

/// press_frame returns the handler of a press on the window: it records the press in the pointer sequence of `core.pointer`
/// ([pointer](crate::pointer)), and makes the frame the text size scope when the pointer goes down outside the plane that the last
/// frame drew; a press inside the plane leaves the scope to the card that takes it, or as it is
/// ([scope](../../../docs/spec/text-size.md#scope)).
fn press_frame(draw: &Draw) -> impl Fn(Point<Pixels>, &mut Window, &mut App) + 'static {
    let (shell, binder) = (draw.shell.clone(), draw.binder.clone());
    move |at, _, cx| {
        let tree = binder.tree();
        let in_plane = cards::drawn_plane(&binder).is_some_and(|plane| plane.contains(&at));
        let ran = shell.update(cx, |shell, cx| {
            shell.model.pointer.down(&tree, at);
            if !in_plane {
                shell.model.press_frame();
            }
            cx.notify();
        });
        if let Err(error) = ran {
            shell_gone(format!("the shell of the drawn window is gone: {error}"));
        }
    }
}

/// release_pointer returns the handler of the release of any button on the window, which records the release in the pointer
/// sequence of `core.pointer` over the element tree of the last frame ([pointer](crate::pointer)).
fn release_pointer(draw: &Draw) -> impl Fn(Point<Pixels>, bool, &mut Window, &mut App) + 'static {
    let (shell, binder) = (draw.shell.clone(), draw.binder.clone());
    move |at, primary, _, cx| {
        let tree = binder.tree();
        let ran = shell.update(cx, |shell, cx| {
            shell.model.pointer.up(&tree, at, primary);
            cx.notify();
        });
        if let Err(error) = ran {
            shell_gone(format!("the shell of the drawn window is gone: {error}"));
        }
    }
}

/// release_frame returns the handler of the release of a left press on the window, which asks the shell for the decided keyboard
/// call after the handlers of the release ran, in the turn that follows its dispatch
/// ([keyboard of a surface](../../../docs/spec/native-surfaces.md#keyboard-of-a-surface)).
fn release_frame(draw: &Draw) -> impl Fn(&mut Window, &mut App) + 'static {
    let shell = draw.shell.clone();
    move |_, cx| {
        let shell = shell.clone();
        cx.defer(move |cx| {
            shell
                .update(cx, |shell, cx| shell.decide_keyboard(cx))
                // default: an update fails only for a shell that ended, whose window closed after the release, and a closed window
                // takes no keyboard.
                .unwrap_or_default();
        });
    }
}

/// select_tab makes the tab id the active tab of the card of the active space of record that holds it and focuses that card, as
/// `core.tab.select` activates a tab and focuses its card, and returns whether a card holds it.
fn select_tab(record: &mut Value, id: &str) -> bool {
    let active = record["activeSpaceId"].clone();
    let Some(spaces) = record.get_mut("spaces").and_then(Value::as_array_mut) else {
        return false;
    };
    let Some(space) = spaces.iter_mut().find(|space| space["id"] == active) else {
        return false;
    };
    let Some(card) = select_in(&mut space["layout"]["state"]["root"], id) else {
        return false;
    };
    space["layout"]["focusedId"] = card;
    true
}

/// select_in makes the tab id the active tab of the card under node that holds it, and returns the id of that card.
fn select_in(node: &mut Value, id: &str) -> Option<Value> {
    if let Some(data) = node.get_mut("data")
        && data["tabs"]
            .as_array()
            .is_some_and(|tabs| tabs.iter().any(|tab| tab["id"] == id))
    {
        data["activeId"] = json!(id);
        return Some(node["card"].clone());
    }
    if let Some(inner) = node.get_mut("inner") {
        return select_in(inner, id);
    }
    node.get_mut("kids")
        .and_then(Value::as_array_mut)
        .and_then(|kids| {
            kids.iter_mut()
                .find_map(|kid| select_in(&mut kid["node"], id))
        })
}

/// Screen is the screen of a window in front.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Home,
    Work,
    Settings,
}

/// Fields are the text fields of a window, whose states the shell keeps across frames.
pub struct Fields {
    pub home_search: FieldState,
    pub settings_find: FieldState,
    /// plugin_query is the search field of Installed and browse_query the search field of Browse
    /// ([installed](../../../docs/spec/settings.md#installed), [browse](../../../docs/spec/settings.md#browse)).
    pub plugin_query: FieldState,
    pub browse_query: FieldState,
    /// settings_numbers holds the value field of each Number and Slider item of the settings pages that the tab showed, by its key.
    pub settings_numbers: HashMap<String, FieldState>,
    /// settings_texts holds the field of each Text item of the settings pages that the tab showed, by its key.
    pub settings_texts: HashMap<String, FieldState>,
    /// settings_searches holds the field of each Search item of the plugin pages that the tab showed, by its command.
    pub settings_searches: HashMap<String, FieldState>,
    /// settings_secrets holds the masked field of each secret Text item of the settings pages that the tab showed, by its key.
    pub settings_secrets: HashMap<String, FieldState>,
    /// set_title is the name field of the editor of the edited set ([set editor](../../../docs/spec/settings.md#set-editor)).
    pub set_title: FieldState,
    pub rename: FieldState,
    pub settings_scroll: PaneScroll,
    pub debug_scroll: ScrollHandle,
    /// toast_scroll keeps the offset of the toast stack, which starts at the newest toast (ToastStack).
    pub toast_scroll: ScrollHandle,
    /// notice_scroll keeps the offset of the notice center, which its shown entry scrolls into view (NoticePanel, NoticeEntry).
    pub notice_scroll: ScrollHandle,
    /// debug_filter holds the text fields of the filter of the debug timeline, in the order of FIELDS.
    pub debug_filter: Vec<FieldState>,
}

/// top_parts returns the parts of the top layer of the window of draw in a window of viewport, each recording its bounds into
/// surfaces as an item of the top layer, with the focus handles of the shown toasts in toast_focus: the shown spec layers with their
/// drawn trees (spec), lowest raise first, and the selection layer under anchor
/// on the work screen unless a dialog surface covers the workbench (covered), the error toasts above a dialog surface, the notice
/// center and the debug panel, back to front ([top layer](crate::top_layer)). The top layer keeps the stacking order of the window, so
/// a covered selection layer stays in the base layer ([picker_part]).
#[allow(clippy::too_many_arguments)]
fn top_parts(
    draw: &Draw,
    surfaces: &Rc<SurfaceSlots>,
    toast_focus: &HashMap<String, FocusHandle>,
    covered: bool,
    anchor: Option<Bounds<Pixels>>,
    viewport: Size<Pixels>,
    spec: Vec<(SpecLayer, Drawn)>,
    window: &mut Window,
    cx: &mut App,
) -> Vec<impl IntoElement + use<>> {
    let model = draw.model;
    let (width, height) = (viewport.width, viewport.height);
    let top = chrome_height(&draw.frame);
    let bar = chrome::status_bar_height(draw);
    let mut parts = Vec::new();
    if Part::SpecLayers.lies_in_the_layer(covered) {
        parts.extend(
            spec.into_iter().map(|(layer, tree)| {
                spec_layer_part(&layer, tree, Some(surfaces)).into_any_element()
            }),
        );
    }
    if Part::LayerDrop.lies_in_the_layer(covered)
        && let Some(drop) = model.layer_drop_drawing()
    {
        let (target, ghost) = layer_drop_parts(draw, surfaces, drop);
        parts.extend(target.map(IntoElement::into_any_element));
        parts.push(ghost.into_any_element());
    }
    if Part::Picker.lies_in_the_layer(covered)
        && let Some(layer) = picker_part(draw, anchor, Some(surfaces))
    {
        parts.push(layer.into_any_element());
    }
    if !model.toasts().is_empty() {
        parts.push(
            Above::new(
                draw.binder.clone(),
                screens::error_toasts(draw, toast_focus, width, height - bar, height),
            )
            .into_any_element(),
        );
    }
    if model.notices.open {
        parts.push(screens::notice_center(draw, top, height - top).into_any_element());
    }
    if model.debug.open {
        parts.push(screens::debug(draw, window, cx).into_any_element());
    }
    parts
}

/// LAYER_DROP_LABEL is the label of the drop target of a chip drag, which canvas 9 of Main.dc.html writes.
const LAYER_DROP_LABEL: &str = "여기에 놓으면 이 카드의 탭";

/// layer_drop_parts returns the drop target of the drag of the chip of a layer over the card under the point, with its label, or None
/// while no card is under it, and the chip ghost at the point, as canvas 9 of Main.dc.html draws them: objects of the top layer of the
/// slots surfaces that take no input, so the drag goes on over them ([layers](../../../docs/spec/plugins.md#layers), F1982-3).
fn layer_drop_parts(
    draw: &Draw,
    surfaces: &Rc<SurfaceSlots>,
    drop: crate::layers::LayerDropDrawing,
) -> (Option<impl IntoElement + use<>>, impl IntoElement + use<>) {
    let target = drop.target.map(|target| {
        crate::components_cards::LayerDropTarget::new(
            draw.binder,
            "core.layer.drop",
            LAYER_DROP_LABEL,
            px(target.x as f32),
            px(target.y as f32),
            px(target.w as f32),
            px(target.h as f32),
            draw.frame,
        )
        .part(crate::components_cards::PlaneDropLabel::new(
            LAYER_DROP_LABEL,
            draw.frame,
        ))
        .top(Some(surfaces), "layer drop")
    });
    let (x, y) = drop.point;
    let ghost = crate::components_cards::LayerChipGhost::new(
        draw.binder,
        "core.layer.ghost",
        drop.title.clone(),
        drop.title,
        "settings-grip",
        px(x as f32),
        px(y as f32),
        true,
        draw.frame,
    )
    .top(Some(surfaces), "layer ghost");
    (target, ghost)
}

/// picker_part returns the open selection layer of the work screen of draw under anchor, or None; its panel
/// is an object of the top layer of the slots top, or of none in the base layer.
fn picker_part(
    draw: &Draw,
    anchor: Option<Bounds<Pixels>>,
    top: Option<&Rc<SurfaceSlots>>,
) -> Option<impl IntoElement + use<>> {
    let model = draw.model;
    match (model.screen(), model.opened()) {
        (Screen::Work, Some(_)) => {
            card_commands::layer(draw, anchor, top).map(IntoElement::into_any_element)
        }
        _ => None,
    }
}

/// Draw is what the pages of a frame draw with: the binder of the window, the model, the look that the applied settings give, the
/// looks of the frame and chrome and of the content at the applied theme, and the shell whose commands the elements run.
pub struct Draw<'a> {
    pub binder: &'a Rc<Binder>,
    /// surfaces holds the slots that the native view elements of the window record.
    pub surfaces: &'a Rc<SurfaceSlots>,
    pub model: &'a Model,
    /// applied is the look that the applied settings give the window.
    pub applied: &'a Applied,
    pub fields: &'a Fields,
    pub frame: FrameLook,
    pub look: Look,
    pub shell: WeakEntity<Shell>,
    /// spec holds the drawn tree of each mounted spec surface of the frame by its id, which the seat of the surface takes once
    /// ([spec_host](crate::spec_host)).
    pub spec: &'a RefCell<BTreeMap<String, Drawn>>,
    /// line_focus holds the focus handle of each shown status line by the id of its notice, which the element of the line tracks.
    pub line_focus: &'a HashMap<String, FocusHandle>,
    /// status_folds holds the fold buttons that the status bar draws, which the bar writes as it measures its buttons.
    pub status_folds: &'a RefCell<Vec<crate::layer_overflow_draw::DrawnFold>>,
    /// reduce_motion is the reduced motion of the window: the override of the window, else the platform value
    /// ([components::reduce_motion](crate::components::reduce_motion)).
    pub reduce_motion: bool,
}

/// running returns the handler that runs the declared command command with params on shell and draws the window again; an error of
/// the command shows as a toast of the window.
fn running(shell: WeakEntity<Shell>, command: &str, params: Value) -> Press {
    let name = command.to_string();
    Rc::new(move |_, cx: &mut App| {
        let ran = shell.update(cx, |shell, cx| {
            shell.perform(&name, &params, cx);
            cx.notify();
        });
        if let Err(error) = ran {
            shell_gone(format!(
                "{name}: the shell of a drawn element is gone: {error}"
            ));
        }
    })
}

impl Draw<'_> {
    /// seat returns the body of the surface id: the drawn tree of a spec surface, which has no view, or the native view element of
    /// any other surface.
    pub fn seat(&self, id: &str) -> Drawn {
        match self.spec.borrow_mut().remove(id) {
            Some(tree) => tree,
            None => Drawn::of(crate::components_cards::NativeView::new(
                self.surfaces.clone(),
                id.to_string(),
            )),
        }
    }

    /// line_hold returns the hold of the status line of the shown notice id, which a line holder part takes: it reports the pointer on
    /// the line to the shell and keeps the focus handle of the line, so the timer of the notice stands while the pointer is on the line
    /// or the keyboard focus is in it, as a toast holds ([places](../../../docs/spec/notifications.md#places)). A press on the line
    /// outside its controls moves no keyboard focus into it (Hold::on), as on the page, where the line takes no focus.
    pub fn line_hold(&self, id: &str) -> crate::components::Hold {
        let (shell, owned) = (self.shell.clone(), id.to_string());
        crate::components::Hold::new(
            SharedString::from(format!("line/{id}")),
            move |hovered: &bool, _: &mut Window, cx: &mut App| {
                shell
                    .update(cx, |shell, cx| shell.point_line(&owned, *hovered, cx))
                    // default: an update fails only for a shell that ended, whose window closed with its lines.
                    .unwrap_or_default();
            },
            self.line_focus.get(id),
        )
    }

    /// press returns the handler that runs the declared command command with params on the shell and draws the window again; an
    /// error of the command shows as a toast of the window. The binder keeps the command and the params of the handler, which the
    /// element that the handler presses records.
    pub fn press(&self, command: &str, params: Value) -> Press {
        let press = running(self.shell.clone(), command, params.clone());
        self.binder
            .command_press(&press, command.to_string(), params);
        press
    }

    /// tab_menu returns the handler that a right click on the tab button of tab runs at its point in the window: `core.tab.menu` with
    /// that point when the menu of the tab has an item, as the page and mygo open it; a tab that can never be unloaded has no item, and
    /// its right click runs nothing ([tab memory](../../../docs/spec/exposure.md#tab-memory)).
    pub fn tab_menu(&self, tab: &str) -> TabMenu {
        let (shell, tab) = (self.shell.clone(), tab.to_string());
        TabMenu::new(move |at: Point<Pixels>, _: &mut Window, cx: &mut App| {
            let ran = shell.update(cx, |shell, cx| {
                let items = shell.model.memory_reasons(&tab).is_ok_and(|reasons| {
                    !reasons
                        .iter()
                        .any(|reason| crate::memory_saver::NEVER.contains(reason))
                });
                if items {
                    let params = json!({"tab": tab, "x": f32::from(at.x), "y": f32::from(at.y)});
                    shell.perform("core.tab.menu", &params, cx);
                    cx.notify();
                }
            });
            if let Err(error) = ran {
                shell_gone(format!(
                    "core.tab.menu: the shell of a drawn element is gone: {error}"
                ));
            }
        })
    }

    /// header_hold returns the handler that starts the drag of the name of a group card with the drag command that the drag carries
    /// ([moving and dropping](../../../docs/spec/groups.md#moving-and-dropping)).
    pub fn header_hold(&self) -> crate::plane_drag::HeaderHold {
        let shell = self.shell.clone();
        Rc::new(move |drag, _, cx: &mut App| {
            let ran = shell.update(cx, |shell, cx| {
                shell.model.drag_begin(drag.command.clone());
                cx.notify();
            });
            if let Err(error) = ran {
                shell_gone(format!(
                    "core.drag: the shell of a drawn element is gone: {error}"
                ));
            }
        })
    }

    /// tab_hold returns the handler that starts the drag of a tab with the drag command that the drag carries, from the point of the
    /// press in the window ([moving and dropping](../../../docs/spec/groups.md#moving-and-dropping)).
    pub fn tab_hold(&self) -> crate::plane_drag::TabHold {
        let shell = self.shell.clone();
        Rc::new(move |drag, at, _, cx: &mut App| {
            let ran = shell.update(cx, |shell, cx| shell.tab_hold(drag, at, cx));
            if let Err(error) = ran {
                shell_gone(format!(
                    "core.drag: the shell of a drawn element is gone: {error}"
                ));
            }
        })
    }

    /// divider_hold returns the handler that starts the drag of a divider ([drawing](../../../docs/spec/groups.md#drawing)).
    pub fn divider_hold(&self) -> crate::plane_drag::DividerHold {
        let shell = self.shell.clone();
        Rc::new(move |drag, from, _, cx: &mut App| {
            let ran = shell.update(cx, |shell, cx| shell.divider_hold(drag, from, cx));
            if let Err(error) = ran {
                shell_gone(format!(
                    "core.divider: the shell of a drawn element is gone: {error}"
                ));
            }
        })
    }

    /// stage_drag returns the handlers of the drag of a group header and of a divider over the stage whose plane stands at inset.
    pub fn stage_drag(&self, inset: Pixels) -> StageDrag {
        let (moving, released, along) =
            (self.shell.clone(), self.shell.clone(), self.shell.clone());
        StageDrag {
            inset,
            along: Rc::new(move |at, _, cx: &mut App| {
                let ran = along.update(cx, |shell, cx| shell.divider_to(at, cx));
                if let Err(error) = ran {
                    shell_gone(format!(
                        "core.divider: the shell of a drawn element is gone: {error}"
                    ));
                }
            }),
            to: Rc::new(move |x, y, _, cx: &mut App| {
                let ran = moving.update(cx, |shell, cx| shell.drag_to(x, y, cx));
                if let Err(error) = ran {
                    shell_gone(format!(
                        "core.drag: the shell of a drawn element is gone: {error}"
                    ));
                }
            }),
            release: Rc::new(move |dropped, _, cx: &mut App| {
                let ran = released.update(cx, |shell, cx| shell.drag_release(dropped, cx));
                if let Err(error) = ran {
                    shell_gone(format!(
                        "core.drag: the shell of a drawn element is gone: {error}"
                    ));
                }
            }),
        }
    }

    /// entry returns the handler that runs the declared command command with params and the text that it gets as the member field on
    /// the shell and draws the window again; an error of the command shows as a toast of the window.
    pub fn entry(&self, command: &'static str, params: Value, field: &'static str) -> Text {
        let shell = self.shell.clone();
        Rc::new(move |text: SharedString, _, cx: &mut App| {
            let mut params = params.clone();
            params[field] = json!(text.as_ref());
            let ran = shell.update(cx, |shell, cx| {
                shell.perform(command, &params, cx);
                cx.notify();
            });
            if let Err(error) = ran {
                shell_gone(format!(
                    "{command}: the shell of a drawn element is gone: {error}"
                ));
            }
        })
    }

    /// query returns the handler that runs command, a command of a plugin, with the text that it gets as `{query}` on the shell and
    /// draws the window again; an error of the command shows as a toast of the window.
    pub fn query(&self, command: String) -> Text {
        let shell = self.shell.clone();
        Rc::new(move |text: SharedString, _, cx: &mut App| {
            let params = json!({"query": text.as_ref()});
            let ran = shell.update(cx, |shell, cx| {
                shell.perform(&command, &params, cx);
                cx.notify();
            });
            if let Err(error) = ran {
                shell_gone(format!(
                    "{command}: the shell of a drawn element is gone: {error}"
                ));
            }
        })
    }

    /// amount returns the handler that runs the declared command command with params and the size that it gets as the member field
    /// on the shell and draws the window again; an error of the command shows as a toast of the window.
    pub fn amount(
        &self,
        command: &'static str,
        params: Value,
        field: &'static str,
    ) -> crate::binder::Amount {
        let shell = self.shell.clone();
        Rc::new(move |amount: f64, _, cx: &mut App| {
            let mut params = params.clone();
            params[field] = json!(amount);
            let ran = shell.update(cx, |shell, cx| {
                shell.perform(command, &params, cx);
                cx.notify();
            });
            if let Err(error) = ran {
                shell_gone(format!(
                    "{command}: the shell of a drawn element is gone: {error}"
                ));
            }
        })
    }

    /// press_card returns the handler that makes the card id the text size scope when the pointer goes down on it
    /// ([scope](../../../docs/spec/text-size.md#scope)).
    pub fn press_card(&self, id: &str) -> Press {
        let (shell, id) = (self.shell.clone(), id.to_string());
        Rc::new(move |_, cx: &mut App| {
            let ran = shell.update(cx, |shell, cx| {
                shell.model.press_card(&id);
                cx.notify();
            });
            if let Err(error) = ran {
                shell_gone(format!(
                    "card {id}: the shell of a drawn card is gone: {error}"
                ));
            }
        })
    }

    /// input returns the handler that runs the declared command command with the text that it gets as the parameter param on the
    /// shell and draws the window again; an error of the command shows as a toast of the window.
    pub fn input(&self, command: &'static str, param: &'static str) -> Text {
        self.entry(command, json!({}), param)
    }

    /// rename_commit returns the handler of Enter and of the loss of the focus of the rename field: it runs `core.rename.commit` while a
    /// rename is in progress, so the loss of the focus that follows a commit by Enter saves nothing twice.
    pub fn rename_commit(&self) -> Press {
        let shell = self.shell.clone();
        Rc::new(move |_, cx: &mut App| {
            let ran = shell.update(cx, |shell, cx| {
                if shell.model.renaming.is_some() {
                    shell.perform("core.rename.commit", &json!({}), cx);
                    cx.notify();
                }
            });
            if let Err(error) = ran {
                shell_gone(format!(
                    "core.rename.commit: the shell of a drawn element is gone: {error}"
                ));
            }
        })
    }

    /// palette returns the colors of the applied theme.
    pub fn palette(&self) -> Palette {
        self.frame.palette
    }
}

/// Removed is the answer of a removal that the host carried out: the removed project id and, for a window that showed it, the open
/// of the next project that the window holds, with that project id.
type Removed = (String, Option<Result<(String, Opened), String>>);

/// Settling is a running settle of the modified tabs of an operation ([Shell::settle_modified]): the tabs that it still asks about,
/// the question that it asks, its step and what runs when it ends.
struct Settling {
    queue: VecDeque<Unsettled>,
    then: Unsaved,
    step: SettleStep,
    done: SettleDone,
}

/// SettleDone is what runs when a settle ends, with whether every tab was answered so that the operation proceeds.
type SettleDone = Box<dyn FnOnce(&mut Shell, bool, &mut Context<Shell>)>;

/// HELD is the order of the operations that hold the answers of the requests that run while they wait for the questions of
/// modified tabs ([Shell::hold]).
const HELD: &str = "held";

/// DATA_FILE_ORDER is the order of the data file calls of the views, which reach the host in the order of the calls
/// ([data files](../../../docs/spec/native-surfaces.md#data-files)).
const DATA_FILE_ORDER: &str = "data-file";

/// NOTIFICATIONS is the order of the calls of the notification center, so its posts and removals keep the order of the frames.
const NOTIFICATIONS: &str = "notifications";

/// APP_UPDATE_PLACE is the place of the error of a failed `core.app.update`.
pub const APP_UPDATE_PLACE: &str = "settings core app";

/// HELD_PLACE starts the place of the error of an operation that the host holds, `settings plugin <id>`.
pub const HELD_PLACE: &str = "settings plugin ";

/// ViewDone is what takes the answer of a request of a command of a view ([view commands](crate::view_commands)).
type ViewDone = Box<dyn FnOnce(&mut Shell, Result<Value, Refusal>, &mut Context<Shell>)>;

/// SettleStep is what a settle waits for: the open of the project of its next tab, the frame that draws the space of the tab, or
/// the answer to the question of the tab.
#[derive(Clone)]
enum SettleStep {
    Opening,
    Showing(Unsettled),
    Asked(Unsettled),
}

/// Shell is the root view of a window of the workbench.
pub struct Shell {
    binder: Rc<Binder>,
    /// caller is the caller of the command that runs now, `{kind: "core"}` outside a request of a view or of the endpoint, which
    /// `core.layout.apply` with owner records ([the caller of a command](../../../docs/spec/exposure.md#the-caller-of-a-command)).
    caller: Value,
    /// surfaces holds the slots that the native view elements of the window record in each frame and the lines of its last placement
    /// ([native views](../../../docs/spec/hosts.md#native-views)).
    surfaces: Rc<SurfaceSlots>,
    /// layer is the binder of the top layer of the window once the host opened it, whose view draws the parts of the top layer
    /// from then on ([top layer](crate::top_layer)).
    layer: Option<Rc<Binder>>,
    /// held is what the host holds from the placements of the window that it took ([native views](../../../docs/spec/hosts.md#native-views)).
    held: Held,
    /// placing is whether a placement or a `setTheme` call runs; the lines that frames leave meanwhile wait for its answer.
    placing: bool,
    /// background_told is whether the host was told last that the debug view is open, with `setDialogBackground`.
    background_told: bool,
    /// theme is the theme `{scheme, tokens}` that the host holds from the last answered `setTheme`, None before the first answer
    /// ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)).
    theme: Option<Value>,
    /// theme_failed is the theme whose `setTheme` the host refused last, which is not held: a change of the theme sends at once, and
    /// the refused theme goes again before the next placement.
    theme_failed: Option<Value>,
    /// theme_error is the error of the theme that the window could not compute, which the window shows once.
    theme_error: Option<String>,
    /// run is the end of the drag of a group header, the run of the window, which waits for the presentation of its settled placement
    /// ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)).
    run: Run,
    /// services_failed is whether the last placement of the services alone failed, after which the services wait for the next frame
    /// that draws other lines.
    services_failed: bool,
    /// last_placement is the end of the last placement that ended, Ok before the first one.
    last_placement: Result<(), String>,
    /// verifying holds what the verification of the plane reads from the placements of the window ([plane_verify]).
    verifying: Verifying,
    /// placement_waits holds the requests `workbench.placement.last` that wait for the end of the running placement.
    placement_waits: Vec<u64>,
    /// placement_ends holds the ends of the requests `core.tab.unload` that wait for the end of the running placement, which takes
    /// the surface of their tab.
    placement_ends: Vec<futures::channel::oneshot::Sender<()>>,
    /// keyboard is the state of the keyboard calls of the window ([keyboard](crate::keyboard)).
    keyboard: Keyboard,
    model: Model,
    fields: Fields,
    calls: Calls,
    /// orders holds the last host call of each order whose calls run one after another, such as the writes of the settings, which
    /// store in the order of their changes.
    orders: HashMap<&'static str, Task<()>>,
    /// tab_state_delay holds the delay before the next write of the tab state store while a changed entry waits for it
    /// ([store_tab_states](Shell::store_tab_states)).
    tab_state_delay: Option<Task<()>>,
    /// toast_expiry holds the timer of the first deadline of a toast that runs, with the instant it ends
    /// ([drive_toasts](Shell::drive_toasts)).
    toast_expiry: Option<(Instant, Task<()>)>,
    /// toast_pointer holds the ids of the shown toasts under the pointer, apart from their hold: a toast is held while the pointer is
    /// on it or the keyboard focus is in it ([hold_toasts](Shell::hold_toasts)).
    toast_pointer: Vec<String>,
    /// toast_focus holds the focus handle of each shown toast by its id, which the element of the toast tracks, so the focus of its
    /// close control or of its action is in it.
    toast_focus: HashMap<String, FocusHandle>,
    /// line_pointer holds the ids of the notices whose status line is under the pointer, and line_focus the focus handle of each
    /// shown status line by the id of its notice ([hold_toasts](Shell::hold_toasts)).
    line_pointer: Vec<String>,
    line_focus: HashMap<String, FocusHandle>,
    /// status_folds holds the fold buttons that the status bar drew last, each with the tabs that it folds, which
    /// `core.layers.folded` lists ([layers](../../../docs/spec/plugins.md#layers), Status bar overflow drawing).
    status_folds: RefCell<Vec<crate::layer_overflow_draw::DrawnFold>>,
    /// logins holds the task of each running login of an account by its run, which runs beside the ordered calls until its program
    /// exits or a cancel ends it.
    logins: HashMap<u64, Task<()>>,
    /// accounts_shown holds the plugins whose accounts the last frame showed, on the agents page or a plugin page, whose appearance
    /// reads the state of their accounts.
    accounts_shown: Vec<String>,
    /// setup_shown is whether the last frame showed the SetupStatus group of the agents page, whose appearance reads the setup parts
    /// and while which `window-active` and `setup-changed` read them again ([agents](../../../docs/spec/settings.md#agents)).
    setup_shown: bool,
    /// behind_read holds the requests `status.get core.settings-tab` that came while the settings tab stands behind the shown screen,
    /// which the window answers after the next frame, as it lays out the page of the tab then
    /// ([status](../../../docs/spec/settings.md#status)).
    behind_read: Vec<u64>,
    /// statuses holds the watched statuses of the window.
    statuses: Statuses,
    /// changes holds the arguments of the host call `exposureChanged` for the values of the watches of the host that the statuses gave
    /// and the shell has not sent yet: the statuses give a value while the shell runs, so the shell sends it after.
    changes: Rc<RefCell<Vec<Value>>>,
    /// replies holds the answers of the requests `command.run` and of the core commands that views call, which the shell sends after
    /// the next frame that the window draws, each with the request or the view call that it answers.
    replies: Vec<(Asker, Result<Value, Refusal>)>,
    /// command_runs holds the name and the start of each request `command.run` by its id until its reply, which records
    /// `workbench.command` ([entrances](../../../docs/spec/logging.md#entrances)).
    command_runs: HashMap<u64, (String, std::time::Instant)>,
    /// applied holds the requests of `core.plugins.apply` that wait for the running apply.
    applied: Vec<Asker>,
    /// starting is the project of the address of the window while the start of the workbench opens it.
    starting: Option<String>,
    /// restart starts the workbench of the window again, None until the application connects it.
    restart: Option<Restart>,
    /// restart_due is whether the window starts its workbench again after it sent its replies.
    restart_due: bool,
    /// data_watches holds the surface and the generation of each view that follows project data with `runtime.data.on`, and the
    /// dependency whose project data it follows, None for the project data of its own plugin.
    data_watches: HashSet<(String, u64, Option<String>)>,
    /// spec_data_watches holds the service, its generation, the spec surface and the followed dependency (None for its own plugin) of
    /// each `runtime.data.on {surface}` of a service
    /// ([plugin UI](../../../docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface)).
    spec_data_watches: HashSet<(String, u64, String, Option<String>)>,
    /// request_watches holds the surface and the generation of each view that subscribed to the requests of the exposure with
    /// `runtime.native.on {name: "exposure-request"}`.
    request_watches: HashSet<(String, u64)>,
    /// choice_watches holds the surface and the generation of each view that subscribed to the choices of the groups that its tab owns
    /// with `runtime.native.on {name: "group-choice"}` ([owned groups](../../../docs/spec/groups.md#owned-groups)).
    choice_watches: HashSet<(String, u64)>,
    /// status_watches holds the status watches of the views, the statuses of surfaces that the window follows for them and those that
    /// a client of the exposure watches through the window ([status watches](crate::status_watches)).
    status_watches: StatusWatches,
    /// status_follows holds, by surface, the last forward of `status.watch` or `status.unwatch` that the window sent to the view of
    /// the surface for the status watches of the views, so the forwards to one view arrive in the order that the window sent them.
    status_follows: HashMap<String, Task<()>>,
    /// activity_follows holds, as the tab and the status name, each status that declares activity and that the window follows on
    /// the surface of a tab ([activity of a tab](../../../docs/spec/activity.md#activity-of-a-tab)).
    activity_follows: std::collections::BTreeSet<(String, String)>,
    /// view_scales holds the text scale that each view read last and whether it follows its changes
    /// ([rendering](../../../docs/spec/text-size.md#rendering)).
    view_scales: text_size::ViewScales,
    /// view_follows holds the views that follow the settings of their plugin or the log levels
    /// ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)).
    view_follows: view_runtime::Follows,
    /// program_runs holds the surface and the id of each view call `runtime.program.run` whose host call `programRun` has not
    /// answered, whose cancel the window passes to the host call `programCancel`
    /// ([program runs](../../../docs/spec/native-surfaces.md#program-runs)).
    program_runs: HashSet<(String, u64)>,
    /// view_sidecars holds the routes of the sidecar messages, the follows of the sidecar failures and the screen watches of the
    /// views ([view sidecars](crate::view_sidecars)).
    view_sidecars: ViewSidecars,
    /// view_regions holds the composition revision of the window, the region record of the document regions of the views and the
    /// region events that the views subscribed to ([view regions](crate::view_regions)).
    view_regions: ViewRegions,
    /// tab_sessions holds the stored session history of the document regions of the tabs, the history of the last document state of
    /// each region and the tabs whose session waits for its write ([tab sessions](crate::tab_sessions)).
    tab_sessions: TabSessions,
    /// session_delay holds the delay before the next write of the tab sessions while a navigation commit waits for it.
    session_delay: Option<Task<()>>,
    /// memory_timer holds the one timer of the memory saver, armed for the earliest delay deadline memory_armed, because elapsed time
    /// has no event source; memory_deferred tells that a step of the memory saver waits for the end of the current update
    /// ([memory saver](../../../docs/spec/plugins.md#memory-saver)).
    memory_timer: Option<Task<()>>,
    memory_armed: Option<std::time::Instant>,
    memory_deferred: bool,
    /// view_requests holds each request of a command of a view that waits for the reply of the view, by the surface and the id of
    /// the request, with the generation of the view document and the function that takes the answer ([view
    /// commands](crate::view_commands)).
    view_requests: HashMap<(String, u64), (u64, ViewDone)>,
    /// view_request_id is the id of the last request of a command of a view that the window delivered.
    view_request_id: u64,
    /// start is the identity of this start of the workbench of the window, a UUID that the shell draws once, which the replies to
    /// the views carry as the page identity of a main page ([event](../../../docs/spec/logging.md#event)).
    start: String,
    /// plane is the size of the plane that the last frame that drew the work area gave it, which the plane keeps while the settings
    /// tab or the project home stands in front of it; None before the window drew the work area.
    plane: Option<Size<Pixels>>,
    /// drawn is the screen that the last frame drew, None before the first frame: the search field of the project home takes the
    /// focus in the frame that draws the home after another screen or as the first screen.
    drawn: Option<Screen>,
    /// layer_held is the focus that the window held when the menu layer opened, None while no layer is open: the element that held
    /// the keyboard, or None for no element.
    layer_held: Option<Option<FocusHandle>>,
    /// rename_seeded is whether the rename field holds the name of the rename in progress, which it takes in the first frame of the
    /// rename.
    rename_seeded: bool,
    /// search_focus is whether the search field of the project home takes the keyboard in the next frame, which
    /// `core.home.search.focus` and `core.home.import` ask for.
    search_focus: bool,
    /// find_focus is whether the find field of the settings tab takes the keyboard in the next frame, which
    /// `core.settings-tab.find.focus` asks for.
    find_focus: bool,
    /// spec holds the mounted spec surfaces of the window ([spec_host](crate::spec_host)).
    spec: SpecHost,
    /// spec_services holds the view of the service of each plugin that subscribed with `ui.on`, its surface and its generation,
    /// which the events `ui.mounted`, `ui.unmounted` and `ui.rows` go to.
    spec_services: HashMap<String, (String, u64)>,
    /// spec_answers holds the answers of the messages of the services that the frames of the spec surfaces gave, which the window
    /// sends after the frame.
    spec_answers: Rc<RefCell<Vec<(Call, Result<Value, Refusal>)>>>,
    /// spec_gaps holds the kinds that no generated component draws, which the dispatcher reports and the window shows once.
    spec_gaps: Rc<RefCell<Vec<String>>>,
    /// element_focus is the focus handle of the element that takes the keyboard in the next frame, which `core.focus.set` asks
    /// for ([keyboard focus](../../../docs/spec/exposure.md#keyboard-focus)).
    element_focus: Option<FocusHandle>,
    /// folder_checks are the host calls `projectFolder` of the latest round of the folder checks of the project home.
    folder_checks: Vec<Task<()>>,
    /// root_focus is the focus of the root of the window, which holds the keyboard while no element holds it, so the keys of the
    /// window reach it.
    root_focus: FocusHandle,
    /// settling is the settle of the modified tabs of an operation that asks, or None.
    settling: Option<Settling>,
}

/// KeysBound marks an application whose keymap holds the key bindings of the workbench, which the first shell adds: a key binding
/// belongs to the application, and a second copy of a binding would be one more binding of the same key.
struct KeysBound;

impl Global for KeysBound {}

impl Shell {
    /// new returns the shell of a window that shows model, whose elements record into binder and whose commands call the host through
    /// calls. It reads the font families of the text system on the thread of the window, from which the components choose the family
    /// of each font stack when they draw, and reads the appearance of the system through the host call `appearance`, as the page
    /// reads it when its settings connect; an appearance that the host published before the answer is newer and stays
    /// ([theme](../../../docs/spec/settings.md#theme)). The first shell of the application adds the key bindings of the workbench to
    /// the keymap of the application.
    pub fn new(
        binder: Rc<Binder>,
        model: Model,
        calls: Calls,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        read_font_families(cx);
        // A part that holds its command makes its press through the binder when it draws.
        let shell = cx.entity().downgrade();
        binder.run_commands(Rc::new(move |command, params| {
            running(shell.clone(), command, params.clone())
        }));
        if !cx.has_global::<KeysBound>() {
            let bindings = home_page::key_bindings(cx);
            cx.bind_keys(bindings);
            cx.set_global(KeysBound);
        }
        let surfaces: Rc<SurfaceSlots> = Rc::default();
        let mut shell = Self {
            binder,
            caller: json!({"kind": "core"}),
            verifying: Verifying::new(surfaces.clone()),
            surfaces,
            layer: None,
            held: Held::default(),
            placing: false,
            background_told: false,
            theme: None,
            theme_failed: None,
            theme_error: None,
            run: Run::Idle,
            services_failed: false,
            last_placement: Ok(()),
            placement_waits: Vec::new(),
            placement_ends: Vec::new(),
            keyboard: Keyboard::default(),
            model,
            calls,
            orders: HashMap::new(),
            tab_state_delay: None,
            toast_expiry: None,
            toast_pointer: Vec::new(),
            toast_focus: HashMap::new(),
            line_pointer: Vec::new(),
            line_focus: HashMap::new(),
            status_folds: RefCell::new(Vec::new()),
            logins: HashMap::new(),
            accounts_shown: Vec::new(),
            setup_shown: false,
            behind_read: Vec::new(),
            statuses: Statuses::default(),
            changes: Rc::default(),
            replies: Vec::new(),
            command_runs: HashMap::new(),
            applied: Vec::new(),
            starting: None,
            restart: None,
            restart_due: false,
            data_watches: HashSet::new(),
            spec: SpecHost::default(),
            spec_services: HashMap::new(),
            spec_answers: Rc::default(),
            spec_gaps: Rc::default(),
            spec_data_watches: HashSet::new(),
            request_watches: HashSet::new(),
            choice_watches: HashSet::new(),
            status_watches: StatusWatches::default(),
            status_follows: HashMap::new(),
            activity_follows: std::collections::BTreeSet::new(),
            view_scales: text_size::ViewScales::default(),
            view_follows: view_runtime::Follows::default(),
            program_runs: HashSet::new(),
            view_sidecars: ViewSidecars::default(),
            view_regions: ViewRegions::default(),
            tab_sessions: TabSessions::default(),
            session_delay: None,
            memory_timer: None,
            memory_armed: None,
            memory_deferred: false,
            view_requests: HashMap::new(),
            view_request_id: 0,
            start: uuid::Uuid::new_v4().to_string(),
            plane: None,
            drawn: None,
            layer_held: None,
            rename_seeded: false,
            search_focus: false,
            find_focus: false,
            element_focus: None,
            folder_checks: Vec::new(),
            root_focus: cx.focus_handle(),
            settling: None,
            fields: Fields {
                home_search: FieldState::new(window, cx),
                settings_find: FieldState::new(window, cx),
                plugin_query: FieldState::with_placeholder(window, cx, "설치된 플러그인 찾기"),
                browse_query: FieldState::with_placeholder(
                    window,
                    cx,
                    "이름, 기능, 만든 이로 찾기",
                ),
                settings_numbers: HashMap::new(),
                settings_texts: HashMap::new(),
                settings_searches: HashMap::new(),
                settings_secrets: HashMap::new(),
                set_title: FieldState::new(window, cx),
                rename: FieldState::new(window, cx),
                settings_scroll: PaneScroll::default(),
                debug_scroll: ScrollHandle::new(),
                toast_scroll: ScrollHandle::new(),
                notice_scroll: ScrollHandle::new(),
                debug_filter: debug_timeline::FIELDS
                    .iter()
                    .map(|(_, _, placeholder)| {
                        FieldState::with_placeholder(window, cx, *placeholder)
                    })
                    .collect(),
            },
        };
        shell.model.record_start(std::time::SystemTime::now());
        // A change of the visibility of the window draws a frame, which takes the visibility that `core.window.workbench` reports.
        shell.model.window_view.take(window);
        cx.observe_window_visibility(window, |_, _, _, cx| cx.notify())
            .detach();
        // A start reads the stored layout with the plugins that it loaded, which a plugin change reaches through the new start of the
        // workbench, so a group whose owner it does not hold opens released ([owned groups](../../../docs/spec/groups.md#owned-groups)).
        shell.model.release_groups();
        shell.send_events(cx);
        shell.call_in_order(
            "appearance",
            "appearance",
            |calls| calls("appearance", Value::Null),
            |model, answer| match model.appearance {
                Some(_) => answer.map(drop),
                None => answer.and_then(|reported| model.take_appearance(&reported)),
            },
            cx,
        );
        // The platform value of the reduced motion, which gpui keeps in the app and gpui-base follows; the override of the window comes
        // with each event motion ([components::set_reduce_motion](crate::components::set_reduce_motion)).
        crate::components::apply_system_reduce_motion(cx);
        shell.read_app_update(cx);
        shell.read_notification_state(cx);
        shell.read_plugins(cx);
        shell.read_roles(cx);
        shell.open_tab_states(cx);
        shell.call_in_order(
            "window-controls",
            "window controls",
            |calls| calls("windowControls", Value::Null),
            |model, answer| {
                if let Ok(answer) = answer
                    && let Some(controls) = answer.get("controls")
                {
                    model.keep_controls(controls)?;
                }
                Ok(())
            },
            cx,
        );
        shell
    }

    /// open_tab_states reads the tab state store through `workspace {kind: "tabState"}` when the window starts, in the order of the
    /// store, opens it, and reconciles it once the window holds the projects of the workspace; a store that the window opened before
    /// it started is only reconciled ([persistence](../../../docs/spec/projects.md#persistence)). A store that fails to open shows
    /// its error, and the next view call of the state reads it again ([state_call](Self::state_call)).
    fn open_tab_states(&mut self, cx: &mut Context<Self>) {
        // The folders of the tab files are reconciled by the same rule once the window holds the projects of the workspace.
        self.model.queue_tab_files_reconcile();
        if self.model.tab_states.is_open() {
            self.model.reconcile_tab_states();
            return;
        }
        self.call_in_order(
            tab_state::ORDER,
            "tab state",
            |calls| calls("workspace", json!({"kind": "tabState"})),
            |model, read| {
                if !model.tab_states.is_open() {
                    read.and_then(|document| model.tab_states.open(&document))?;
                }
                model.reconcile_tab_states();
                Ok(())
            },
            cx,
        );
    }

    /// read_workspace reads the workspace snapshot through `workspace {kind: snapshot}`, one read after the other, and the model
    /// takes it. The window reads it when it starts and at each `workspace-changed` of the host
    /// ([persistence](../../../docs/spec/projects.md#persistence)).
    pub fn read_workspace(&mut self, cx: &mut Context<Self>) {
        self.read_in_order(
            "workspace-read",
            "workspace",
            |calls| calls("workspace", json!({"kind": "snapshot"})),
            |model, answer| {
                let changed = answer.and_then(|snapshot| model.take_snapshot(&snapshot))?;
                model.projects_read = true;
                model.reconcile_tab_states();
                model.queue_tab_files_reconcile();
                // The read layouts open with the groups whose owner they do not hold released
                // ([owned groups](../../../docs/spec/groups.md#owned-groups)).
                model.release_groups();
                Ok(changed)
            },
            cx,
        );
    }

    /// plugins_changed follows the event `plugins-changed`: the window reads the plugin state again and starts its workbench again as
    /// [follow_plugins](Self::follow_plugins) decides ([applying a change](../../../docs/spec/installation.md#applying-a-change)).
    pub fn plugins_changed(&mut self, cx: &mut Context<Self>) {
        self.model.plugins_apply.changed = true;
        self.read_plugins(cx);
        self.follow_plugins(cx);
    }

    /// follow_plugins runs after each answer of a host call and after each frame. Once the window read its projects and the plugin
    /// state, it applies the change of the installed plugins when `plugins-changed` arrived, when its first comparison finds the
    /// installed plugins other than the loaded ones, so a change made before the window started applies, and when an apply is due
    /// and the state still differs, once no apply runs ([applying a change](../../../docs/spec/installation.md#applying-a-change)).
    fn follow_plugins(&mut self, cx: &mut Context<Self>) {
        if !self.model.projects_read
            || self.model.plugin_state.is_none()
            || self.model.plugins_apply.running
        {
            return;
        }
        // default: a status that cannot be read shows its error where the window reads it, and no change is applied for it.
        let differs = self
            .model
            .plugins_status()
            .is_ok_and(|status| status["reload"] == true);
        let apply = &mut self.model.plugins_apply;
        let changed = std::mem::take(&mut apply.changed);
        let first = !std::mem::replace(&mut apply.compared, true);
        let due = std::mem::take(&mut apply.due);
        if changed || (differs && (first || due)) {
            self.apply_plugins(None, cx);
        }
    }

    /// apply_plugins applies the change of the installed plugins for the command `core.plugins.apply` or the event `plugins-changed`,
    /// and keeps asker, the request of the command, until the apply answers it. The apply asks about each modified tab of the window
    /// with Apply without saving and Do not apply ([modified tabs](crate::modified_tabs)). An apply while another runs is answered by
    /// the running one and makes one more apply due.
    fn apply_plugins(&mut self, asker: Option<Asker>, cx: &mut Context<Self>) {
        self.applied.extend(asker);
        let apply = &mut self.model.plugins_apply;
        if apply.running {
            apply.due = true;
            return;
        }
        apply.running = true;
        self.settle_asking(
            Settle::Window,
            Unsaved::Apply,
            |shell, settled, cx| shell.applied_settle(settled, cx),
            cx,
        );
    }

    /// applied_settle goes on with the apply after its questions: a kept tab keeps the workbench and answers `{reloaded: false}`, and
    /// once every modified tab is answered the window waits for every host call that it started, its project writes among them,
    /// answers `{reloaded: true}` and then starts the workbench again, after the replies.
    fn applied_settle(&mut self, settled: bool, cx: &mut Context<Self>) {
        match settled {
            false => {
                self.model.plugins_apply.running = false;
                self.answer_applied(false);
                // A due apply reads the state again and runs when it still differs.
                if self.model.plugins_apply.due {
                    self.read_plugins(cx);
                }
            }
            true => {
                let ended = self.orders_ended(cx);
                cx.spawn(async move |shell, cx| {
                    for order in ended {
                        // default: an order whose task the shell dropped ended with the shell, whose update below then fails.
                        let _ = order.await;
                    }
                    shell
                        .update(cx, |shell, cx| {
                            shell.answer_applied(true);
                            shell.restart_due = true;
                            cx.notify();
                        })
                        // default: an update fails only for a shell that ended, whose window closed, and the close of the window
                        // ends the requests on the host.
                        .unwrap_or_default();
                })
                .detach();
            }
        }
        cx.notify();
    }

    /// answer_applied answers each request of `core.plugins.apply` that waits for the apply with `{reloaded}`.
    fn answer_applied(&mut self, reloaded: bool) {
        for asker in std::mem::take(&mut self.applied) {
            self.replies
                .push((asker, Ok(json!({ "reloaded": reloaded }))));
        }
    }

    /// connect_restart connects restart, which starts the workbench of the window again when an apply settles.
    pub fn connect_restart(&mut self, restart: Restart) {
        self.restart = Some(restart);
    }

    /// start_again starts the workbench of the window again through the connected restart, in the order of the replies, so the host
    /// takes them first. A start that fails, or a window without a connected restart, shows its error and ends the apply, which
    /// keeps the workbench.
    fn start_again(&mut self, cx: &mut Context<Self>) {
        let restart = self.restart.clone();
        self.call_in_order(
            requests::ORDER,
            plugin_apply::APPLY,
            move |_| match restart {
                Some(restart) => restart(),
                None => Err("the window has no start of its workbench".to_string()),
            },
            |model, started| {
                if started.is_err() {
                    model.plugins_apply = PluginsApply {
                        compared: true,
                        ..PluginsApply::default()
                    };
                }
                started
            },
            cx,
        );
    }

    /// recover_sessions reads, after the workspace snapshot, the sessions that each persistent sidecar of a plugin with `sessions`
    /// holds with `sidecarSessions` and takes them ([adopt_sessions](Model::adopt_sessions)); the next frame sends the ends and the
    /// retain ([send_recovery](Shell::send_recovery)). A listing that fails shows its error and the other listings are taken
    /// ([owned sessions](../../../docs/spec/persistent-services.md#owned-sessions)).
    pub fn recover_sessions(&mut self, cx: &mut Context<Self>) {
        let sidecars = self.model.session_sidecars();
        self.read_in_order(
            "workspace-read",
            "sidecarSessions",
            move |calls| {
                sidecars
                    .into_iter()
                    .map(|sidecar| {
                        let listed = calls("sidecarSessions", json!({"sidecar": sidecar}));
                        (sidecar, listed)
                    })
                    .collect::<Vec<_>>()
            },
            |model, listings| {
                for (sidecar, listed) in listings {
                    if let Err(error) =
                        listed.and_then(|listed| model.adopt_sessions(&sidecar, &listed))
                    {
                        model.fail(&format!("sidecarSessions {sidecar}"), error);
                    }
                }
                model.sessions.recovery.due = true;
                Ok(true)
            },
            cx,
        );
    }

    /// send_recovery sends what the recovery of the sessions took, once: it starts to receive the messages of the owner of each
    /// adopted session, ends each session that it did not adopt, which publishes `workbench.session.end` with its reason, and then
    /// sends the retain snapshot of every layout with `sidecarsRetain`. A layout that the window cannot read sends no retain and
    /// shows its error, and each failed call shows its error.
    fn send_recovery(&mut self, cx: &mut Context<Self>) {
        if !self.model.sessions.recovery.due {
            return;
        }
        let recovery = std::mem::take(&mut self.model.sessions.recovery);
        let surfaces = self.model.retained_surfaces();
        self.call_in_order(
            "sessions-recovery",
            "sidecarsRetain",
            move |calls| {
                let listened: Vec<_> = recovery
                    .listens
                    .into_iter()
                    .map(|(sidecar, owner)| {
                        let on = calls(
                            "sidecarListen",
                            json!({"sidecar": sidecar, "id": owner, "on": true}),
                        );
                        ((sidecar, owner), on.map(drop))
                    })
                    .collect();
                let ended: Vec<_> = recovery
                    .ends
                    .into_iter()
                    .map(|(end, reason)| {
                        let reply = end.send(calls).reply.map(drop);
                        (end, reason, reply)
                    })
                    .collect();
                let retained = surfaces.and_then(|surfaces| {
                    calls("sidecarsRetain", json!({"surfaces": surfaces})).map(drop)
                });
                (listened, ended, retained)
            },
            |model, (listened, ended, retained)| {
                for (pair, on) in listened {
                    match on {
                        Ok(()) => {
                            model.sessions.listened.insert(pair);
                        }
                        Err(error) => model.fail(&format!("sidecarListen {}", pair.1), error),
                    }
                }
                for (end, reason, reply) in ended {
                    // silent: the recovery queues only ends, so each send ends its session.
                    let owned_sessions::Taken::End { session } = end.taken else {
                        continue;
                    };
                    match reply {
                        Ok(()) => model.recovered_end(&session, &reason),
                        Err(error) => model.fail(&format!("core.session.end {session}"), error),
                    }
                }
                retained
            },
            cx,
        );
    }

    /// read_roles reads the role status through `workspace {kind: rolesStatus}`, one read after the other, and the model takes it as
    /// the status `core.roles`. The window reads it when it starts and at each `workspace-changed`, which the host sends after each
    /// change of `roles.json` ([role status](../../../docs/spec/agent-roles.md#role-status)).
    pub fn read_roles(&mut self, cx: &mut Context<Self>) {
        self.read_in_order(
            "roles",
            "core.roles",
            |calls| calls("workspace", json!({"kind": "rolesStatus"})),
            |model, read| Ok(model.take_roles(read)),
            cx,
        );
    }

    /// hold_order makes the order order wait, after its last call, until ended ends, so a request that started before answers
    /// after it.
    fn hold_order(
        &mut self,
        order: &'static str,
        ended: futures::channel::oneshot::Receiver<()>,
        cx: &mut Context<Self>,
    ) {
        let previous = self.orders.remove(order);
        let task = cx.spawn(async move |_, _| {
            if let Some(previous) = previous {
                previous.await;
            }
            // default: an end that its holder dropped, also with an ended shell, ends the order as a sent end does.
            let _ = ended.await;
        });
        self.orders.insert(order, task);
    }

    /// write_role sends request, the role write `rolePut` with the role role or `roleConfirm`, of command for tab through
    /// `workspace` in the order of the layout writes, and the model takes its answer (`Model::role_written`). hold, when given, ends
    /// when the answer is taken.
    fn write_role(
        &mut self,
        command: &str,
        tab: String,
        request: Value,
        role: Option<String>,
        hold: Option<futures::channel::oneshot::Sender<()>>,
        cx: &mut Context<Self>,
    ) {
        let answered = command.to_string();
        self.call_in_order(
            "layout",
            command,
            move |calls| calls("workspace", request),
            move |model, answer| {
                model.role_written(&answered, &tab, role.as_deref(), answer);
                drop(hold);
                Ok(())
            },
            cx,
        );
    }

    /// open_with_role runs `core.layout.open` with params, whose start parameter role names role
    /// ([start parameters](../../../docs/spec/agent-roles.md#start-parameters)): the window reads the role definitions and refuses
    /// a role that roles.json does not define before the layout changes, opens the tab, and gives a tab that the open added the
    /// role through `rolePut` after the write of its layout, so the open answers once the status of the tab is pending. A failed
    /// role write is the answer of the open, and the added tab stays with the failure as its error. A tab that the open selects
    /// keeps its role, because the parameter applies to the start of a tab. The request answers after the role write.
    fn open_with_role(&mut self, params: &Value, role: String, cx: &mut Context<Self>) {
        const COMMAND: &str = "core.layout.open";
        let (hold, held) = futures::channel::oneshot::channel::<()>();
        self.hold_order("role open", held, cx);
        let (params, caller) = (params.clone(), self.caller.clone());
        self.then_in_order(
            "roles",
            |calls| calls("workspace", json!({"kind": "rolesStatus"})),
            move |shell, read, cx| {
                shell.model.take_roles(read.clone());
                let defined = read.map(|status| {
                    status["roles"]
                        .as_array()
                        .is_some_and(|roles| roles.iter().any(|entry| entry["id"] == role.as_str()))
                });
                let refused = match defined {
                    Ok(true) => None,
                    Ok(false) => Some(format!("unknown agent role {role}")),
                    Err(error) => Some(error),
                };
                if let Some(refused) = refused {
                    shell
                        .model
                        .request_errors
                        .insert(COMMAND.to_string(), refused);
                    cx.notify();
                    return;
                }
                let before: HashSet<String> = shell
                    .model
                    .held_tabs()
                    .iter()
                    .filter_map(|tab| tab["id"].as_str().map(str::to_string))
                    .collect();
                shell.caller = caller;
                let opened = shell.run_checked(COMMAND, Checked::Layout, &params, cx);
                shell.caller = json!({"kind": "core"});
                cx.notify();
                let placed = match opened {
                    Ok(placed) => placed,
                    Err(error) => {
                        shell
                            .model
                            .request_errors
                            .insert(COMMAND.to_string(), error);
                        return;
                    }
                };
                shell
                    .model
                    .answers
                    .insert(COMMAND.to_string(), placed.clone());
                // default: an open answers the tab that it placed.
                let tab = placed["tab"].as_str().unwrap_or_default().to_string();
                if before.contains(&tab) {
                    return;
                }
                let request = json!({"kind": "rolePut", "tab": tab, "role": role.clone()});
                shell.write_role(COMMAND, tab, request, Some(role), Some(hold), cx);
            },
            cx,
        );
    }

    /// read_tab_role starts the read of the stored role of tab through `workspace {kind: role}` when the window holds no role status
    /// of the tab and reads none, in the order of the layout writes, so a read after the write of a role finds it. The window keeps
    /// the answer as the status `core.tab.role` of the surface of the tab, which its watches then receive, and reads the stored
    /// record at the first read of the status, so a tab whose role was stored before a restart shows it
    /// ([tab role state](../../../docs/spec/agent-roles.md#tab-role-state)).
    fn read_tab_role(&mut self, tab: &str, cx: &mut Context<Self>) {
        if self.model.role_unread(tab) {
            self.reread_tab_role(tab, cx);
        }
    }

    /// reread_tab_role reads the stored role of tab through `workspace {kind: role}` in the order of the layout writes.
    fn reread_tab_role(&mut self, tab: &str, cx: &mut Context<Self>) {
        self.model.roles_reading.insert(tab.to_string());
        let (read, request) = (tab.to_string(), json!({"kind": "role", "tab": tab}));
        self.call_in_order(
            "layout",
            roles::TAB_ROLE,
            move |calls| calls("workspace", request),
            move |model, answer| {
                model.role_read(&read, answer);
                Ok(())
            },
            cx,
        );
    }

    /// read_tab_roles reads the stored role of each tab whose role status the window holds and does not read now, after a change of
    /// the stored workspace, because a role change of any window changes it
    /// ([tab role state](../../../docs/spec/agent-roles.md#tab-role-state)).
    pub fn read_tab_roles(&mut self, cx: &mut Context<Self>) {
        let held: Vec<String> = self
            .model
            .tab_roles
            .keys()
            .filter(|tab| !self.model.roles_reading.contains(*tab))
            .cloned()
            .collect();
        for tab in held {
            self.reread_tab_role(&tab, cx);
        }
    }

    /// send_retain sends the retain snapshot of every layout with `sidecarsRetain` when a tab, a space or a project left the layouts,
    /// in the order of the layout writes, after the write that dropped them. It waits while a placement runs, because the views of
    /// the tabs that left send to their sidecars until the placement without them ends and a message after the retain opens a new
    /// session ([closing and recovery](../../../docs/spec/persistent-services.md#closing-and-recovery)); a frame that drew other
    /// lines started its placement before this, in publish. A layout that the window cannot read sends no retain and shows its
    /// error, and a failed retain shows its error.
    fn send_retain(&mut self, cx: &mut Context<Self>) {
        if !self.model.sessions.retain || self.placing {
            return;
        }
        self.model.sessions.retain = false;
        let surfaces = self.model.retained_surfaces();
        self.call_in_order(
            "layout",
            "sidecarsRetain",
            move |calls| {
                surfaces.and_then(|surfaces| {
                    calls("sidecarsRetain", json!({"surfaces": surfaces})).map(drop)
                })
            },
            |_, retained| retained,
            cx,
        );
    }

    /// read_plugins reads the plugin state through `pluginsState` and the outdated sidecars through `sidecarsOutdated`; the reads
    /// answer in the order of their calls, so the last read stands. A read that finds what the window holds draws nothing. A failed
    /// read shows the line that the plugin state could not be read, with `<message>` and an index that could not be read the line that the registry could not be read, with `
    /// <message>`, and each failure of the update at start shows at its place, through the error display path, once for each read
    /// that brings another one ([plugin state and commands](../../../docs/spec/installation.md#plugin-state-and-commands),
    /// [update at start](../../../docs/spec/installation.md#update-at-start)).
    pub fn read_plugins(&mut self, cx: &mut Context<Self>) {
        self.read_in_order(
            "plugins",
            "core.plugins",
            |calls| {
                let state = calls("pluginsState", Value::Null)?;
                let outdated = calls("sidecarsOutdated", Value::Null)?;
                StateRead::read(&state, &outdated)
            },
            |model, read| {
                let read = Some(read);
                if model.plugin_state == read {
                    // A state that the window holds already shows its held errors; the first read of it shows them.
                    model.show_held_errors();
                    return Ok(false);
                }
                let shown = |state: &Option<Result<StateRead, String>>| match state {
                    Some(Ok(read)) => (
                        None,
                        read.index_error().map(str::to_string),
                        read.start_update.clone(),
                    ),
                    Some(Err(error)) => (Some(error.clone()), None, Vec::new()),
                    None => (None, None, Vec::new()),
                };
                let (held_error, held_index, held_failures) = shown(&model.plugin_state);
                let (error, index, failures) = shown(&read);
                model.plugin_state = read;
                if let Some(error) = error.filter(|error| Some(error) != held_error.as_ref()) {
                    model.fail(
                        "core.plugins",
                        format!("플러그인 상태를 읽지 못했습니다: {error}"),
                    );
                }
                if let Some(error) = index.filter(|error| Some(error) != held_index.as_ref()) {
                    model.fail(
                        "core.plugins",
                        format!("레지스트리를 읽지 못했습니다: {error}"),
                    );
                }
                for (place, text) in failures {
                    if !held_failures.contains(&(place.clone(), text.clone())) {
                        model.fail(&place, text);
                    }
                }
                model.show_held_errors();
                // A plugin page of a plugin that is no longer installed returns to Installed, as the removal of the plugin from its page
                // does ([plugin page](../../../docs/spec/settings.md#plugin-page)).
                if let Some(plugin) = model.settings.plugin.clone()
                    && !model
                        .installed_plugins()
                        .iter()
                        .any(|installed| installed.id == plugin)
                {
                    model.settings.page = "installed".to_string();
                    model.settings.plugin = None;
                }
                Ok(true)
            },
            cx,
        );
    }

    /// run_plugin runs the plugin command command, `core.plugins.<action> {plugin, end?}`, through the host call `pluginsRun` with its
    /// action: it records the operation as running before the call and its result after it, refuses an operation while another one
    /// runs, and shows a failure at the place of the command; the host sends `plugins-changed` after a change, which reads the plugin
    /// state again ([plugin commands](../../../docs/spec/settings.md#plugin-commands)).
    fn run_plugin(
        &mut self,
        command: &str,
        params: &Value,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        plugin_state::check_params(command, params)?;
        let action = command.trim_start_matches("core.plugins.");
        // default: check_params requires a text plugin of every command but replace, which names a sidecar and no plugin.
        let plugin = params["plugin"].as_str().unwrap_or_default();
        plugin_state::begin(&mut self.model.plugin_operation, action, plugin)?;
        let mut argument = json!({"action": action, "plugin": plugin});
        if params.get("end").is_some() {
            argument["end"] = json!(true);
        }
        self.call_in_order(
            "plugins",
            command,
            move |calls| calls("pluginsRun", argument),
            |model, answer| plugin_state::end(&mut model.plugin_operation, answer.map(drop)),
            cx,
        );
        Ok(())
    }

    /// update_all runs `core.plugins.update-all`: the operation `update` of `pluginsRun` for each plugin of `updates` of `core.plugins`
    /// in id order, one after the other, with a read of the plugin state after each; the first failure stops the updates after it and
    /// shows at the place of the command. It refuses to start while an operation runs and does nothing without an update
    /// ([plugin state and commands](../../../docs/spec/installation.md#plugin-state-and-commands)).
    fn update_all(&mut self, cx: &mut Context<Self>) -> Result<(), String> {
        if plugin_state::running(self.model.plugin_operation.as_ref()) {
            return Err(plugin_state::RUNNING.to_string());
        }
        let status = self.model.plugins_status()?;
        let ids: Vec<String> = status["updates"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|update| update["id"].as_str().map(str::to_string))
            .collect();
        if let Some(first) = ids.first() {
            plugin_state::begin(&mut self.model.plugin_operation, "update", first)?;
        }
        let failed = Arc::new(AtomicBool::new(false));
        for id in ids {
            let stopped = failed.clone();
            let argument = json!({"action": "update", "plugin": id});
            self.call_in_order(
                "plugins",
                "core.plugins.update-all",
                move |calls| match stopped.load(Ordering::SeqCst) {
                    true => None,
                    false => Some(
                        calls("pluginsRun", argument)
                            .inspect_err(|_| stopped.store(true, Ordering::SeqCst)),
                    ),
                },
                move |model, answer| {
                    let Some(answer) = answer else {
                        return Ok(());
                    };
                    model.plugin_operation = Some(plugin_state::Operation {
                        action: "update".to_string(),
                        plugin: id,
                        state: "running",
                        error: None,
                    });
                    plugin_state::end(&mut model.plugin_operation, answer.map(drop))
                },
                cx,
            );
            self.read_plugins(cx);
        }
        Ok(())
    }

    /// press_surface runs a press on the view of the surface id (`surface-pressed`): a press on a shown layer below another shown layer
    /// raises it, also a press on the overlay of its tab, which holds the seat of the layer
    /// ([surface host container](../../../docs/spec/native-surfaces.md#surface-host-container)).
    pub fn press_surface(&mut self, id: &str, cx: &mut Context<Self>) {
        let tab = self
            .model
            .overlay_parts(id)
            .map_or(id, |(tab, _)| tab)
            .to_string();
        if self.model.raise_layer(&tab) {
            cx.notify();
        }
    }

    /// window_active reads what changes without an event of the host again when the window becomes the key window
    /// (`window-active`): the plugin state and the candidate of the application update, because the registry sends no change event,
    /// and the state of each account that the agents page or a plugin page shows, because a login in a terminal sends none
    /// ([plugin operations](../../../docs/spec/installation.md#plugin-operations-in-the-application), [accounts](../../../docs/spec/plugins.md#accounts)).
    pub fn window_active(&mut self, cx: &mut Context<Self>) {
        self.read_plugins(cx);
        self.read_app_update(cx);
        for plugin in self.accounts_shown.clone() {
            self.read_accounts(&plugin, cx);
        }
        if self.setup_shown {
            self.read_setup(cx);
        }
    }

    /// setup_changed reads the setup parts again after the host changed them (`setup-changed`) while the agents page shows them, as
    /// the page and mygo do ([agents](../../../docs/spec/settings.md#agents)).
    pub fn setup_changed(&mut self, cx: &mut Context<Self>) {
        if self.setup_shown {
            self.read_setup(cx);
        }
    }

    /// read_shown_setup reads the setup parts when the SetupStatus group of the agents page appears; a frame that keeps it shown or
    /// hidden reads nothing, and no timer reads them ([agents](../../../docs/spec/settings.md#agents)).
    fn read_shown_setup(&mut self, cx: &mut Context<Self>) {
        let shown = self.model.setup_shown();
        let appears = shown && !self.setup_shown;
        self.setup_shown = shown;
        if appears {
            self.read_setup(cx);
        }
    }

    /// read_setup reads the setup parts through `setupState` without a request to answer: the parts of the answer replace those of
    /// the window unless a later read or operation started, and a failure shows as `setup: <error>`.
    fn read_setup(&mut self, cx: &mut Context<Self>) {
        let call = self.model.setup.read();
        let (name, argument) = (call.name, call.argument.clone());
        self.call_in_order(
            "setup",
            "core.setup.check",
            move |calls| calls(name, argument),
            move |model, answer| {
                match model.setup.answered(&call, answer) {
                    Ok(_) => model.show_part_errors(),
                    Err(error) => model.fail(crate::setup::PLACE, error),
                }
                Ok(())
            },
            cx,
        );
    }

    /// read_shown_accounts reads the state of the accounts of each plugin that the shown page shows when the agents page or the page
    /// of a plugin that declares accounts appears.
    fn read_shown_accounts(&mut self, cx: &mut Context<Self>) {
        let shown = self.model.shown_account_plugins();
        if shown != self.accounts_shown {
            for plugin in &shown {
                self.read_accounts(plugin, cx);
            }
        }
        self.accounts_shown = shown;
    }

    /// read_accounts reads each account of plugin, one after the other: it runs the `status` program of an account of a kind, and reads
    /// whether the keychain holds the key of an account of a custom provider with `accountKeyGet`, which runs no account program
    /// ([custom providers](../../../docs/spec/plugins.md#custom-providers)). It keeps what each read found or its failure, which the row
    /// of the account shows; reads that change no row draw nothing.
    fn read_accounts(&mut self, plugin: &str, cx: &mut Context<Self>) {
        let store = match self.model.account_store(plugin) {
            Ok(store) => store,
            Err(error) => return self.model.fail(&format!("settings {plugin}"), error),
        };
        let reads: Vec<(String, String, Option<u64>)> = store
            .records
            .iter()
            .map(|record| {
                // default: account records passed the record check, which requires a text id and kind.
                let text = |key: &str| record[key].as_str().unwrap_or_default().to_string();
                let kind = text("kind");
                let run = match store.declared.provider(&kind) {
                    Some(_) => None,
                    None => Some(self.model.next_account_run()),
                };
                (text("id"), kind, run)
            })
            .collect();
        self.read_in_order(
            "accounts",
            &format!("settings {plugin}"),
            move |calls| {
                // The folder of the homes is read only for a status run, which an account of a kind needs.
                let folder = match reads.iter().any(|(_, _, run)| run.is_some()) {
                    true => Some(accounts::homes(calls, &store)?),
                    false => None,
                };
                Ok(reads
                    .into_iter()
                    .map(|(id, kind, run)| {
                        let read = match (run, &folder) {
                            (Some(run), Some(folder)) => accounts::Read::State(
                                accounts::status_of(calls, &store, folder, (&id, &kind, run)),
                            ),
                            _ => {
                                accounts::Read::Key(accounts::key_found(calls, &store.plugin, &id))
                            }
                        };
                        (store.plugin.clone(), id, read)
                    })
                    .collect::<Vec<_>>())
            },
            |model, answer: AccountReads| {
                let mut changed = false;
                for (plugin, id, read) in answer? {
                    changed |= model.take_read(&plugin, &id, read);
                }
                Ok(changed)
            },
            cx,
        );
    }

    /// run_account runs operation, the checked command command of an account list: an add creates or reuses the home in the shared
    /// root, appends the record and reads the state of the account; a removal runs `logout` and removes the record after it exits 0
    /// and keeps the home, which another application may still use; a logout runs
    /// `logout` and reads the state; a login runs `login` beside the ordered calls until it exits, and then reads the state; and a
    /// cancel ends the run of the login, which reads no state. A failure shows at place, and an add answers `{id}` to the request of
    /// command ([accounts](../../../docs/spec/plugins.md#accounts)).
    fn run_account(
        &mut self,
        command: &str,
        place: &str,
        operation: AccountOperation,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let (place, answered) = (place.to_string(), command.to_string());
        let plugin = match &operation {
            AccountOperation::Add { plugin, .. }
            | AccountOperation::Remove { plugin, .. }
            | AccountOperation::KeySet { plugin, .. }
            | AccountOperation::KeyClear { plugin, .. }
            | AccountOperation::Models { plugin, .. }
            | AccountOperation::Login { plugin, .. }
            | AccountOperation::Cancel { plugin, .. }
            | AccountOperation::Logout { plugin, .. } => plugin.clone(),
        };
        let store = self.model.account_store(&plugin)?;
        match operation {
            AccountOperation::Add {
                plugin,
                id,
                kind,
                provider: Some(provider),
                key,
            } => {
                // An account of a custom provider takes the models of its provider and no key in its record; its key goes to the
                // keychain after the record, so a key never stands without its account, and no account program runs for it.
                self.call_in_order(
                    "accounts",
                    &place.clone(),
                    move |calls| {
                        calls(
                            "accountHomeCreate",
                            json!({"plugin": plugin, "id": id, "kind": kind}),
                        )?;
                        accounts::change(calls, &store, |records| {
                            if records.iter().any(|record| record["id"] == id.as_str()) {
                                return Err(accounts::ID_HELD.to_string());
                            }
                            let mut next = records.to_vec();
                            next.push(json!({"id": id, "kind": kind, "models": provider.models}));
                            Ok(Some(next))
                        })?;
                        if let Some(value) = &key {
                            calls(
                                "accountKeySet",
                                json!({"plugin": plugin, "id": id, "value": value}),
                            )?;
                        }
                        let read = accounts::Read::Key(accounts::key_found(calls, &plugin, &id));
                        Ok(Some((plugin, id, read)))
                    },
                    move |model, answer: AccountRead| {
                        if let Ok(Some((plugin, id, _))) = &answer {
                            model.answers.insert(answered, json!({"id": id}));
                            if let Some(fields) = model.accounts.new.get_mut(plugin) {
                                fields.id.clear();
                            }
                        }
                        take_account(model, answer)
                    },
                    cx,
                );
            }
            AccountOperation::Remove {
                plugin,
                id,
                provided: true,
                ..
            } => {
                // An account of a custom provider has no logout: the record goes, the home stays in the shared root, and then the
                // key goes.
                self.call_in_order(
                    "accounts",
                    &place,
                    move |calls| {
                        accounts::change(calls, &store, |records| {
                            let next: Vec<Value> = records
                                .iter()
                                .filter(|record| record["id"] != id.as_str())
                                .cloned()
                                .collect();
                            Ok((next.len() != records.len()).then_some(next))
                        })?;
                        calls("accountKeyDelete", json!({"plugin": plugin, "id": id}))?;
                        Ok((plugin, id))
                    },
                    move |model, removed: Result<(String, String), String>| {
                        let (plugin, id) = removed?;
                        model.forget_account(&plugin, &id);
                        Ok(())
                    },
                    cx,
                );
            }
            AccountOperation::KeySet { plugin, id, value } => {
                self.call_in_order(
                    "accounts",
                    &place,
                    move |calls| {
                        calls(
                            "accountKeySet",
                            json!({"plugin": plugin, "id": id, "value": value}),
                        )?;
                        Ok(Some((plugin, id, accounts::Read::Key(Ok(true)))))
                    },
                    take_account,
                    cx,
                );
            }
            AccountOperation::KeyClear { plugin, id } => {
                self.call_in_order(
                    "accounts",
                    &place,
                    move |calls| {
                        calls("accountKeyDelete", json!({"plugin": plugin, "id": id}))?;
                        Ok(Some((plugin, id, accounts::Read::Key(Ok(false)))))
                    },
                    take_account,
                    cx,
                );
            }
            AccountOperation::Models { id, change, .. } => {
                self.call_in_order(
                    "accounts",
                    &place,
                    move |calls| {
                        accounts::change(calls, &store, |records| {
                            let mut next = records.to_vec();
                            let record = next
                                .iter_mut()
                                .find(|record| record["id"] == id.as_str())
                                .ok_or_else(|| format!("account {id} is not defined"))?;
                            // default: a provider record passed the record check, which requires its models.
                            let models = record["models"].as_array().cloned().unwrap_or_default();
                            // A row that another window removed since the check is refused as the check refuses it.
                            let changed = change.apply(&models).ok_or_else(|| {
                                format!("account {id} has no models row {}", change.row())
                            })?;
                            record["models"] = json!(changed);
                            Ok(Some(next))
                        })
                    },
                    |_, changed: Result<(), String>| changed,
                    cx,
                );
            }
            AccountOperation::Add {
                plugin, id, kind, ..
            } => {
                let run = self.model.next_account_run();
                self.call_in_order(
                    "accounts",
                    &place.clone(),
                    move |calls| {
                        // The host reuses a home of the same kind that another application created, so its login holds
                        // at once, and refuses a home of another kind with that kind.
                        calls(
                            "accountHomeCreate",
                            json!({"plugin": plugin, "id": id, "kind": kind}),
                        )?;
                        accounts::change(calls, &store, |records| {
                            if records.iter().any(|record| record["id"] == id.as_str()) {
                                return Err(accounts::ID_HELD.to_string());
                            }
                            let mut next = records.to_vec();
                            next.push(json!({"id": id, "kind": kind}));
                            Ok(Some(next))
                        })?;
                        let folder = accounts::homes(calls, &store)?;
                        let read = accounts::Read::State(accounts::status_of(
                            calls,
                            &store,
                            &folder,
                            (&id, &kind, run),
                        ));
                        Ok(Some((plugin, id, read)))
                    },
                    move |model, answer: AccountRead| {
                        if let Ok(Some((plugin, id, _))) = &answer {
                            model.answers.insert(answered, json!({"id": id}));
                            // A finished add clears the identifier field of its row New account.
                            if let Some(fields) = model.accounts.new.get_mut(plugin) {
                                fields.id.clear();
                            }
                        }
                        take_account(model, answer)
                    },
                    cx,
                );
            }
            AccountOperation::Logout { plugin, id, kind }
            | AccountOperation::Remove {
                plugin, id, kind, ..
            } => {
                let (logout, status) =
                    (self.model.next_account_run(), self.model.next_account_run());
                let remove = command == "core.accounts.remove";
                self.call_in_order(
                    "accounts",
                    &place,
                    move |calls| {
                        let folder = accounts::homes(calls, &store)?;
                        let home = format!("{folder}/{id}");
                        let program = store.declared.logout.clone();
                        let failed =
                            accounts::run(calls, &store, (&program, logout, &kind, &home))?
                                .map_or(Some("ended without an exit status".to_string()), |reply| {
                                    accounts::exit_reason(&reply)
                                })
                                .map(|reason| format!("account {id}: {program} {reason}"));
                        if let Some(error) = failed {
                            // A logout that fails keeps the record, and the row shows its error until a status run.
                            return match remove {
                                true => Err(error),
                                false => Ok(Some((plugin, id, accounts::Read::State(Err(error))))),
                            };
                        }
                        if !remove {
                            let read = accounts::Read::State(accounts::status_of(
                                calls,
                                &store,
                                &folder,
                                (&id, &kind, status),
                            ));
                            return Ok(Some((plugin, id, read)));
                        }
                        accounts::change(calls, &store, |records| {
                            let next: Vec<Value> = records
                                .iter()
                                .filter(|record| record["id"] != id.as_str())
                                .cloned()
                                .collect();
                            Ok((next.len() != records.len()).then_some(next))
                        })?;
                        Ok(None)
                    },
                    take_account,
                    cx,
                );
            }
            AccountOperation::Login {
                plugin,
                id,
                kind,
                run,
            } => {
                let status = self.model.next_account_run();
                let calls = self.calls.clone();
                let (ran_plugin, ran_id) = (plugin.clone(), id.clone());
                let work = move || -> AccountRead {
                    let folder = accounts::homes(&calls, &store)?;
                    let home = format!("{folder}/{id}");
                    let program = store.declared.login.clone();
                    // A cancelled login has no exit and reads no state.
                    let Some(reply) = accounts::run(&calls, &store, (&program, run, &kind, &home))?
                    else {
                        return Ok(None);
                    };
                    let read = match accounts::exit_reason(&reply) {
                        Some(reason) => Err(format!("account {id}: {program} {reason}")),
                        None => accounts::status_of(&calls, &store, &folder, (&id, &kind, status)),
                    };
                    Ok(Some((plugin, id, accounts::Read::State(read))))
                };
                let task = cx.spawn(async move |shell, cx| {
                    let answer = cx.background_executor().spawn(async move { work() }).await;
                    shell
                        .update(cx, |shell, cx| {
                            shell.logins.remove(&run);
                            shell.model.end_login(&ran_plugin, &ran_id);
                            if let Err(error) = take_account(&mut shell.model, answer) {
                                shell.model.fail(&place, error);
                            }
                            cx.notify();
                        })
                        // default: an update fails only for a shell that ended, whose window closed before the login ended.
                        .unwrap_or_default();
                });
                self.logins.insert(run, task);
            }
            AccountOperation::Cancel { plugin, id, run } => {
                self.call_in_order(
                    "account-cancel",
                    &place,
                    move |calls| {
                        calls("accountRunCancel", json!({"plugin": plugin, "run": run})).map(drop)
                    },
                    move |model, ended| {
                        ended?;
                        model.end_login(&store.plugin, &id);
                        Ok(())
                    },
                    cx,
                );
            }
        }
        Ok(())
    }

    /// record_debug records the value or the error of each status that the window serves, with no surface, through `debugRecord`,
    /// and then lists the files of `logs/` through `debugFiles`; a failed step does not stop the next
    /// ([opening](../../../docs/spec/debug.md#opening)).
    fn record_debug(&mut self, cx: &mut Context<Self>) {
        let (model, binder, plane, held, verifying) = (
            &self.model,
            &self.binder,
            self.plane,
            &self.held,
            &self.verifying,
        );
        let statuses: Vec<Value> = declarations()
            .statuses()
            .into_iter()
            .filter_map(|name| {
                read_status(model, binder, plane, held, verifying, name).map(|read| match read {
                    Ok(value) => json!({"name": name, "surface": null, "result": value}),
                    Err(error) => {
                        json!({"name": name, "surface": null, "error": {"message": error}})
                    }
                })
            })
            .collect();
        self.call_in_order(
            "debug",
            "core.debug.open",
            move |calls| {
                let recorded = calls("debugRecord", json!({"workbench": statuses}))
                    .and_then(|recorded| debug::read_recorded(&recorded));
                let listed = calls("debugFiles", Value::Null).and_then(|files| {
                    let (locale, zone) = debug::system_time()?;
                    debug::read_listed(files, &locale, &zone)
                });
                (recorded, listed)
            },
            |model, (recorded, listed)| {
                model.debug_opened(recorded, listed);
                Ok(())
            },
            cx,
        );
    }

    /// read_app_update reads the candidate of the application update through `appUpdateState` and, for a candidate, the installed
    /// plugins and the index that judge it through `pluginsState`, when the window starts and when it becomes the key window; the
    /// status `core.app` reports a failed read as its error, and a read that finds what the window holds draws nothing
    /// ([application update](../../../docs/spec/installation.md#application-update)).
    fn read_app_update(&mut self, cx: &mut Context<Self>) {
        self.read_in_order(
            "app-update",
            "core.app",
            |calls| {
                let candidate = Candidate::read(&calls("appUpdateState", Value::Null)?)?;
                let plugins = match candidate.available {
                    Some(_) => Some(Plugins::read(&calls("pluginsState", Value::Null)?)?),
                    None => None,
                };
                Ok((candidate, plugins))
            },
            |model, read| Ok(model.app.take(read)),
            cx,
        );
    }

    /// update_app stages the candidate through `appUpdateStage` and applies the staged bundle through `appUpdateApply`, and keeps the
    /// step in the operation of `core.app`: `staging`, `applying`, or `failed` with the error of the failed step, which the window
    /// also shows ([application update](../../../docs/spec/installation.md#application-update)).
    fn update_app(&mut self, cx: &mut Context<Self>) -> Result<(), String> {
        let (version, _) = self.model.app.available()?;
        // A new update withdraws the failure of the last one.
        self.model
            .withdraw(|failure| failure.place == APP_UPDATE_PLACE);
        self.model.app.operation = Some(Operation {
            state: "staging",
            version: version.clone(),
            error: None,
        });
        let staged: Arc<Mutex<Option<String>>> = Arc::default();
        let bundle = staged.clone();
        self.call_in_order(
            "app-update",
            "core.app.update",
            {
                let version = version.clone();
                move |calls| calls("appUpdateStage", json!({ "version": version }))
            },
            move |model, answer| {
                let read = answer.and_then(|answer| {
                    answer["bundle"]
                        .as_str()
                        .map(str::to_string)
                        .ok_or_else(|| {
                            format!("appUpdateStage answered {answer}, which names no bundle")
                        })
                });
                let stepped = model.app.step(read.map(|path| {
                    // default: a lock that a panicking thread poisoned still holds the path; the panic hook records the panic.
                    *bundle.lock().unwrap_or_else(PoisonError::into_inner) = Some(path);
                    "applying"
                }));
                model.app_update_failed(stepped);
                Ok(())
            },
            cx,
        );
        self.call_in_order(
            "app-update",
            "core.app.update",
            move |calls| {
                // default: a lock that a panicking thread poisoned still holds the path; the panic hook records the panic.
                let bundle = staged.lock().unwrap_or_else(PoisonError::into_inner).take();
                bundle.map(|bundle| calls("appUpdateApply", json!({ "bundle": bundle })))
            },
            |model, applied| {
                // A failed stage applies nothing, and its error shows once.
                if let Some(applied) = applied {
                    let stepped = model.app.step(applied.map(|_| "applying"));
                    model.app_update_failed(stepped);
                }
                Ok(())
            },
            cx,
        );
        Ok(())
    }

    /// appearance takes the appearance of the system that the host published with the event `appearance`, `{mode}`, and draws the
    /// window again; a value of another form shows as an error of the window.
    pub fn appearance(&mut self, published: &Value, cx: &mut Context<Self>) {
        if let Err(error) = self.model.take_appearance(published) {
            self.model.fail("appearance", error);
        }
        cx.notify();
    }

    /// clone_line takes the output line of git that the host published with the event `project-clone {line}` while the clone of the
    /// project home runs, and draws the window again; a line while no clone runs and a value of another form show as an error of
    /// the window ([project folder](../../../docs/spec/projects.md#project-folder)).
    pub fn clone_line(&mut self, published: &Value, cx: &mut Context<Self>) {
        if let Err(error) = self.model.take_clone_line(published) {
            self.model.fail("project-clone", error);
        }
        cx.notify();
    }

    /// start_failed shows error, with which the host refused the start of the workbench of the window, as an error of the window, as
    /// a main page shows the failure of its start document ([page start](../../../docs/spec/native-host.md#page-start)).
    pub fn start_failed(&mut self, error: String, cx: &mut Context<Self>) {
        self.model.fail("start", error);
        cx.notify();
    }

    /// surfaces returns the slots that the native view elements of the window record.
    pub fn surfaces(&self) -> &Rc<SurfaceSlots> {
        &self.surfaces
    }

    /// attach_layer leaves the parts of the top layer to the view of the top layer of the window, which the host opened: the
    /// view draws them with a binder of its own, whose elements follow those of the window in its tree, and its frames record the
    /// items of the top layer ([top layer](crate::top_layer)).
    /// It returns that binder, which names the view in [detach_layer](Self::detach_layer).
    pub fn attach_layer(&mut self, cx: &mut Context<Self>) -> Rc<Binder> {
        let layer = Rc::new(Binder::default());
        self.binder.set_layer(Some(layer.clone()));
        self.surfaces.set_layered(true);
        self.layer = Some(layer.clone());
        cx.notify();
        layer
    }

    /// detach_layer takes the parts of the top layer back to the window of the shell when the view of the layer that draws with
    /// layer ended, as the host ends its window while the layer draws nothing, so a part that opens later is drawn and reaches the
    /// host, which opens the next window of the layer ([life](../../../docs/spec/native-surfaces.md#top-layer)). A view that ended
    /// after the next view attached changes nothing.
    pub fn detach_layer(&mut self, layer: &Rc<Binder>, cx: &mut Context<Self>) {
        if !self
            .layer
            .as_ref()
            .is_some_and(|held| Rc::ptr_eq(held, layer))
        {
            return;
        }
        self.binder.set_layer(None);
        self.surfaces.set_layered(false);
        self.layer = None;
        cx.notify();
    }

    /// draw_top draws the parts of the top layer of the window for the view of its top layer, in the size of the last frame of
    /// the window; the root of the layer begins the items of each frame of the layer and draws the window again when they change.
    pub fn draw_top(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let Some(binder) = self.layer.clone() else {
            return nothing().into_any_element();
        };
        let shell = cx.entity().entity_id();
        let root = Root::new(binder.clone()).layer(
            self.surfaces.clone(),
            Rc::new(move |cx: &mut App| cx.notify(shell)),
        );
        let Some(applied) = self.model.drawn_look() else {
            return root.into_any_element();
        };
        // invariant: drawn_look returns a look whose palette reads, and frame and content read only that palette.
        let frame = applied.frame().expect("the applied theme");
        let look = applied.content().expect("the applied theme");
        let covered = self.model.keyboard_modal().is_some();
        // The spec layers of the top layer draw into the binder of the layer, whose elements follow those of the window.
        let layers = match Part::SpecLayers.lies_in_the_layer(covered) {
            true => self.model.spec_layers(),
            false => Vec::new(),
        };
        let ids = layers.iter().map(|layer| layer.surface.clone()).collect();
        // The top layer is a window of its own, whose clock counts the elapsed texts of its frame.
        // The spec trees are drawn before `draw` borrows the window, so the mutable borrow of spec_draw is free.
        crate::spec_surface::spec_clock_frame(window, cx);
        let mut trees = self.spec_draw(binder.clone(), frame, ids, window, cx);
        crate::spec_surface::spec_clock_framed(window, cx);
        let model = &self.model;
        // The top layer seats no spec surface of a card: its spec layers draw apart below.
        let no_spec = RefCell::new(BTreeMap::new());
        let draw = Draw {
            binder: &binder,
            surfaces: &self.surfaces,
            model,
            applied: &applied,
            fields: &self.fields,
            frame,
            look,
            shell: cx.entity().downgrade(),
            spec: &no_spec,
            line_focus: &self.line_focus,
            status_folds: &self.status_folds,
            reduce_motion: crate::components::reduce_motion(window, cx),
        };
        let (_, viewport) = self.surfaces.drawn_size();
        let anchor = model.picker_anchor(&self.binder, self.plane);
        let spec = layers
            .into_iter()
            .filter_map(|layer| {
                let tree = trees.remove(&layer.surface)?;
                Some((layer, tree))
            })
            .collect();
        let parts = top_parts(
            &draw,
            &self.surfaces,
            &self.toast_focus,
            covered,
            anchor,
            viewport,
            spec,
            window,
            cx,
        );
        root.part(fill(parts)).into_any_element()
    }

    /// model returns what the window shows.
    pub fn model(&self) -> &Model {
        &self.model
    }

    /// document_regions returns the names of the document regions that the region record holds for surface.
    pub fn document_regions(&self, surface: &str) -> Vec<String> {
        self.view_regions.documents(surface)
    }

    /// region_event takes payload, the value `{surface, ...}` of the region event name of the host, or that value in an array of
    /// one, and passes it through `viewEvent` to the last view document of its surface that subscribed to the event, in the order of
    /// the calls of the views, so a later delivery starts after an earlier one; an event that no view document of its surface
    /// subscribed to is sent to no view, and an event without a surface shows its error. A delivery that the host refuses shows the
    /// error `view event <name>: <reason>` while that view document is still the subscriber and the placement holds its surface,
    /// and is dropped otherwise ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces), regions).
    pub fn region_event(&mut self, name: &str, payload: &Value, cx: &mut Context<Self>) {
        let data = match payload {
            Value::Array(items) if items.len() == 1 => &items[0],
            data => data,
        };
        let Some(surface) = data["surface"].as_str() else {
            self.model.fail(
                "region event",
                format!("the event {name} {payload} names no surface"),
            );
            cx.notify();
            return;
        };
        // A navigation commit of a region writes the session of its tab ([tab sessions](crate::tab_sessions)).
        if name == "document-state" && self.tab_sessions.navigated(data) {
            self.store_sessions_later(cx);
        }
        let Some(generation) = self.view_regions.subscriber(surface, name) else {
            return;
        };
        let event =
            json!({"surface": surface, "generation": generation, "event": name, "data": data});
        let (surface, name) = (surface.to_string(), name.to_string());
        self.then_in_order(
            view_calls::ORDER,
            move |calls| calls("viewEvent", event),
            move |shell, sent, cx| {
                let Err(reason) = sent else {
                    return;
                };
                let current = shell.view_regions.subscriber(&surface, &name) == Some(generation)
                    && shell
                        .held
                        .surfaces
                        .iter()
                        .any(|placed| placed["id"] == surface.as_str());
                // The error is of the workbench, as the page shows a refused delivery of a view event.
                if current {
                    shell
                        .model
                        .fail("workbench", format!("view event {name}: {reason}"));
                    cx.notify();
                }
            },
            cx,
        );
    }

    /// fields returns the text fields of the window.
    pub fn fields(&self) -> &Fields {
        &self.fields
    }

    /// status answers the status request method with params from the statuses of the window, and keeps changed as the receiver
    /// of a watched status ([methods](../../../docs/spec/exposure.md#methods)).
    pub fn status(
        &mut self,
        method: &str,
        params: &Value,
        changed: &Changed,
    ) -> Result<Value, Refusal> {
        let (model, binder, plane, held, verifying) = (
            &self.model,
            &self.binder,
            self.plane,
            &self.held,
            &self.verifying,
        );
        let answer = self.statuses.answer(
            method,
            params,
            changed,
            &|name| read_status(model, binder, plane, held, verifying, name),
            &|name, surface| read_surface_status(model, name, surface),
        );
        self.record_verification();
        answer
    }

    /// record_verification writes the record of each line that the reads of `core.verify` said since the last call, at the place
    /// `verify`: a failure at level `error` and a pass at level `info`
    /// ([failure behavior](../../../docs/spec/surface-composition.md#failure-behavior)).
    fn record_verification(&mut self) {
        for (failed, text) in self.verifying.take_lines() {
            match failed {
                true => self.model.record_error("verify", &text),
                false => self.model.record_info("verify", &text),
            }
        }
    }

    /// publish runs after each frame that the window drew: it keeps the size of the plane that the frame drew, arranges the window
    /// sidebars of the shown space on it ([Model::arrange_window_sidebars]), closes the selection
    /// layer whose anchor the frame did not draw, ends the activities of the tabs that left the window and publishes the activities of
    /// the spaces of each project of the window that changed (publish_activities), gives the receiver of each watched status the value
    /// that changed, and shows each read of a watched status that failed. Every change of the model draws a frame, so the activities
    /// follow each change of a layout, a project or a value.
    fn publish(&mut self, cx: &mut Context<Self>) {
        // The frame that drew the trees of the spec surfaces was presented ([spec_host](crate::spec_host)).
        self.spec.presented();
        self.model.events.extend(self.spec.take_events());
        // A part that fell back on a missing token, and a spec surface that the layout engine refused, queued its error in the frame,
        // which the log records once; no later frame is needed for it.
        for error in crate::components::take_draw_errors() {
            self.model.record_error("draw", &error);
        }
        // Each frame can show or hide a tab, so the memory saver observes the tabs after it.
        self.memory_later(cx);
        self.model.window_view.presented = true;
        self.publish_activities(cx);
        self.model.forget_left_press();
        self.read_shown_accounts(cx);
        self.read_shown_setup(cx);
        // The frame showed the end of a text that the debug view opened, and the scroll position of its pane is the distance that
        // the pane scrolled down; the subtraction from 0 keeps an unscrolled pane at 0 rather than -0.
        self.model.debug.tail = false;
        self.model.debug.scroll = 0. - f32::from(self.fields.debug_scroll.offset().y);
        if let Some(bounds) = cards::drawn_plane(&self.binder) {
            self.plane = Some(bounds.size);
        }
        // The placeholders of the frame show and withdraw their errors, and a change draws the next frame, which shows the toasts.
        if self.model.show_placeholder_errors() {
            cx.notify();
        }
        // The missing plugins of the drawn sidebars give and withdraw their warnings, as the page and mygo reconcile them when they
        // draw a sidebar ([missing plugins](../../../docs/spec/plugins.md#missing-plugins)).
        if self.model.show_missing_sidebar_notices(self.plane) {
            cx.notify();
        }
        // The window sidebars take their room from the plane, whose size only a frame knows, so the window arranges them after each
        // frame; an arrangement that changes the plane draws the next frame and stores the layout.
        let before = self.model.layout_write();
        match self.model.arrange_window_sidebars(self.plane) {
            Ok(false) => {}
            Ok(true) => cx.notify(),
            Err(error) => {
                self.model.fail("window sidebars", error);
                cx.notify();
            }
        }
        self.write_layout(before, "window sidebars", cx);
        // A layer stands under the button that opened it, so it closes with that button, as when its card closes or hides.
        if self.model.picker.is_some()
            && self.model.picker_anchor(&self.binder, self.plane).is_none()
        {
            self.model.picker = None;
            cx.notify();
        }
        self.settle_frame(cx);
        // A frame that shows the tab of a kept system notice removes its notification
        // ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
        self.sync_system_notices(cx);
        let (model, binder, plane, held, verifying) = (
            &self.model,
            &self.binder,
            self.plane,
            &self.held,
            &self.verifying,
        );
        let mut failures = self.statuses.publish(
            &|name| read_status(model, binder, plane, held, verifying, name),
            &|name, surface| read_surface_status(model, name, surface),
        );
        // The reads of the status of the settings tab behind answer from the page that this frame laid out behind the shown screen.
        let behind: Vec<(u64, Result<Value, Refusal>)> = std::mem::take(&mut self.behind_read)
            .into_iter()
            .map(|id| (id, Ok(model.settings_tab_status_behind(binder))))
            .collect();
        failures.extend(
            self.surfaces
                .take_failures()
                .into_iter()
                .map(|error| ("surface layout".to_string(), error)),
        );
        self.record_verification();
        // A part that met an error in the frame, such as radios whose value is no choice, queued it in the binder.
        failures.extend(self.binder.take_failures());
        self.send_changes(cx);
        for (id, answer) in behind {
            self.send_reply(id, &answer, cx);
        }
        self.follow_statuses(cx);
        self.follow_text_sizes(cx);
        self.follow_settings(cx);
        for (call, answer) in std::mem::take(&mut self.model.view_replies) {
            self.send_view_reply(&call, &answer, cx);
        }
        self.store_tab_states(cx);
        self.send_tab_files(cx);
        self.drive_toasts(cx);
        self.send_recovery(cx);
        for (project, plugin, key) in std::mem::take(&mut self.model.data_stored) {
            self.send_data_event(&project, &plugin, &key, cx);
        }
        self.follow_plugins(cx);
        self.tell_background(cx);
        self.place(cx);
        // A command answers after the placement that shows what it changed and after the keyboard call that follows it, so a key
        // that the caller sends after the answer is delivered to the surface
        // ([the keyboard follows the focus ring](../../../docs/spec/exposure.md#the-keyboard-follows-the-focus-ring)).
        if !self.placing && !self.keyboard.running {
            for (asker, answer) in std::mem::take(&mut self.replies) {
                match asker {
                    Asker::Request(id) => self.send_reply(id, &answer, cx),
                    Asker::View(call) => self.send_view_reply(&call, &answer, cx),
                }
            }
        }
        // The new start follows the replies, so the host takes them first.
        if self.replies.is_empty() && std::mem::take(&mut self.restart_due) {
            self.start_again(cx);
        }
        self.send_retain(cx);
        if !failures.is_empty() {
            for (name, error) in failures {
                self.model.fail(&name, error);
            }
            cx.notify();
        }
        self.write_notices(cx);
        self.send_events(cx);
    }

    /// read_notices reads the entries of `notices.json` through `workspace {kind: notices}` when the window starts; the stored entries
    /// come before the notices that the window gave before the answer, and a refused file shows its error at the place `notices.json`
    /// and keeps the window from writing it ([notice center](../../../docs/spec/notifications.md#notice-center)).
    pub fn read_notices(&mut self, cx: &mut Context<Self>) {
        self.call_in_order(
            notices::ORDER,
            notices::FILE,
            |calls| calls("workspace", json!({"kind": "notices"})),
            |model, answer| {
                let now = model.now();
                answer.and_then(|document| model.notices.take_stored(&document, &now))
            },
            cx,
        );
    }

    /// write_notices writes the entries of the notice center through `workspace {kind: noticesPut}` after a frame that follows a change
    /// of the entries, one write after the other. A refused write shows its error at the place `notices.json`; that error is no change
    /// that the window writes again, so a write that keeps failing does not repeat by itself, and the next change writes again.
    fn write_notices(&mut self, cx: &mut Context<Self>) {
        let now = self.model.now();
        let Some(request) = self.model.notices.take_write(&now) else {
            return;
        };
        self.call_in_order(
            notices::ORDER,
            notices::FILE,
            move |calls| calls("workspace", request),
            |model, written| {
                if let Err(error) = written {
                    model.fail(notices::FILE, error);
                    model.notices.unwritten = false;
                }
                Ok(())
            },
            cx,
        );
    }

    /// send_events delivers the queued events of the workbench to the writer of the host, one batch of at most
    /// [events::BATCH_EVENTS] events after the other through the host call `log`
    /// ([writers](../../../docs/spec/logging.md#writers)). A batch that the host refuses shows its error with the place
    /// `workbench log` and no record, because a failure of the writer cannot leave through the writer.
    fn send_events(&mut self, cx: &mut Context<Self>) {
        while let Some(batch) = self.model.take_batch() {
            let start = self.start.clone();
            self.call_in_order(
                "log",
                "workbench log",
                move |calls| events::send(calls, &start, batch),
                |model, sent| {
                    if let Err(error) = sent {
                        model.show_failure("workbench log", error);
                    }
                    Ok(())
                },
                cx,
            );
        }
    }

    /// place starts the placement of the lines that the frames left (start_placement), and ends the run of the window that waits for a
    /// placement when no placement runs: the run ends when the placement that started after the release of the drag has presented,
    /// failed or been cancelled, and at once when the release left nothing to place
    /// ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)).
    fn place(&mut self, cx: &mut Context<Self>) {
        if self.placing || self.keyboard.running {
            return;
        }
        if self.tell_theme(cx) {
            return;
        }
        if self.follow_keyboard(true, cx) {
            return;
        }
        self.start_placement(cx);
        if !self.placing && self.follow_keyboard(false, cx) {
            return;
        }
        if let Run::Ending { placed: false } = self.run {
            match self.placing {
                true => self.run = Run::Ending { placed: true },
                false => self.end_run(cx),
            }
        }
    }

    /// tell_background tells the host with `setDialogBackground {enabled, radius}`, radius the chrome metric scrim-blur, when the
    /// debug view, the dialog that the workbench draws itself, opened or closed, so the host blurs the documents, the image regions
    /// and the view of the workbench under it; the host derives a dialog surface from the placement, so an open dialog or a shown
    /// modal is not told
    /// ([native modals](../../../docs/spec/native-modals.md), [gpuikit decisions](../../../docs/spec/hosts.md#gpuikit-decisions)).
    fn tell_background(&mut self, cx: &mut Context<Self>) {
        let open = self.model.debug.open;
        if open == self.background_told {
            return;
        }
        self.background_told = open;
        self.call_in_order(
            "appearance",
            "setDialogBackground",
            move |calls| {
                calls(
                    "setDialogBackground",
                    json!({ "enabled": open, "radius": declarations().number("scrim-blur") }),
                )
            },
            |_, told| told.map(drop),
            cx,
        );
    }

    /// window_theme returns the theme of the window, `{scheme, tokens}`, and Err(waits) while it has none: waits is whether a
    /// placement waits for it, while the mode `system` waits for the appearance of the system and the host holds no theme yet. A
    /// theme that the window cannot compute shows as an error of the window once.
    fn window_theme(&mut self, cx: &mut Context<Self>) -> Result<Value, bool> {
        let theme = match self.model.look() {
            Ok(Some(applied)) => applied.page_theme(),
            Ok(None) => return Err(self.theme.is_none()),
            // default: an applied setting of another form shows where the window draws its look, and the host keeps its theme.
            Err(_) => return Err(false),
        };
        theme.map_err(|error| {
            if self.theme_error.as_ref() != Some(&error) {
                self.model.fail("theme", error.clone());
                self.theme_error = Some(error);
                cx.notify();
            }
            false
        })
    }

    /// tell_theme sends a changed theme of the window to the host with `setTheme`, and returns whether the placement waits: while
    /// that call runs, and while the window has no theme yet. A placement goes after the answer, so a view starts with the theme of
    /// the window and each theme change reaches the views ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)). A
    /// refused theme shows as an error of the window and is not held, so the next placement sends it again before its views.
    fn tell_theme(&mut self, cx: &mut Context<Self>) -> bool {
        let theme = match self.window_theme(cx) {
            Ok(theme) => theme,
            Err(waits) => return waits,
        };
        if self.theme.as_ref() == Some(&theme) || self.theme_failed.as_ref() == Some(&theme) {
            return false;
        }
        self.placing = true;
        let calls = self.calls.clone();
        let sent = theme.clone();
        cx.spawn(async move |shell, cx| {
            let answered = cx
                .background_executor()
                .spawn(async move { calls("setTheme", sent).map(drop) })
                .await;
            shell
                .update(cx, |shell, cx| {
                    shell.placing = false;
                    shell.theme_answered(theme, answered, true);
                    shell.place(cx);
                    if !shell.placing {
                        for id in std::mem::take(&mut shell.placement_waits) {
                            shell.placement_last(id, cx);
                        }
                    }
                    cx.notify();
                })
                // default: an update fails only for a shell that ended, whose window closed before the answer, and the answer of a
                // call of an ended workbench states nothing.
                .unwrap_or_default();
        })
        .detach();
        true
    }

    /// theme_answered takes the answer of `setTheme` with theme: the host holds an answered theme, and a refused one shows as an error
    /// of the window when shown, the name of the call with the error of the host, and goes again before the next placement.
    fn theme_answered(&mut self, theme: Value, answered: Result<(), String>, shown: bool) {
        match answered {
            Ok(()) => {
                self.theme = Some(theme);
                self.theme_failed = None;
            }
            Err(error) => {
                if shown {
                    self.model.fail("theme", format!("setTheme: {error}"));
                }
                self.theme_failed = Some(theme);
            }
        }
    }

    /// follow_keyboard gives the keyboard of the window to the surface that holds it (`Model::keyboard_surface`) when it moved since
    /// the last call, with `surfaceFocus {surface}`, and returns whether it started that call
    /// ([the keyboard follows the focus ring](../../../docs/spec/exposure.md#the-keyboard-follows-the-focus-ring)). before is whether
    /// a placement may follow: the call for the workbench and for a surface that the host holds goes before that placement, and the
    /// call for a surface that the host did not hold when the ring moved to it waits until the placements that show it ended. While
    /// the window shows a dialog or a modal the keyboard stays in it, and it takes the keyboard after the placement that shows it,
    /// so the keys that waited go to it ([dialogs](../../../docs/spec/plugins.md#dialogs)).
    fn follow_keyboard(&mut self, before: bool, cx: &mut Context<Self>) -> bool {
        let target = self
            .model
            .keyboard_modal()
            .or_else(|| self.model.keyboard_surface());
        if target == self.keyboard.sent {
            self.keyboard.after = None;
            return false;
        }
        let held = target
            .as_ref()
            .is_none_or(|surface| self.held.declared.contains(surface));
        match (before, held) {
            (true, true) if self.keyboard.after != target => {}
            (true, false) => {
                self.keyboard.after = target;
                return false;
            }
            (false, true) => {}
            _ => return false,
        }
        self.keyboard.after = None;
        self.keyboard.sent = target.clone();
        self.keyboard.running = true;
        let calls = self.calls.clone();
        cx.spawn(async move |shell, cx| {
            let answer = cx
                .background_executor()
                .spawn(async move { calls("surfaceFocus", json!({ "surface": target })) })
                .await;
            shell
                .update(cx, |shell, cx| {
                    shell.keyboard.running = false;
                    if let Err(error) = answer {
                        shell.model.fail("surfaceFocus", error);
                    }
                    shell.place(cx);
                    cx.notify();
                })
                // default: an update fails only for a shell that ended, whose window closed before the answer, and the answer of a
                // call of an ended workbench states nothing.
                .unwrap_or_default();
        })
        .detach();
        true
    }

    /// decide_keyboard sends the decided call `surfaceFocus {surface, decided: true}` of a release of a left press on the workbench,
    /// after the handlers of the press ran: the surface is the shown modal, or the surface that holds the keyboard
    /// (`Model::keyboard_surface`), when the host holds it, and null otherwise. The call waits for no placement and no earlier call
    /// ([keyboard of a surface](../../../docs/spec/native-surfaces.md#keyboard-of-a-surface)).
    pub fn decide_keyboard(&mut self, cx: &mut Context<Self>) {
        let target = self
            .model
            .keyboard_modal()
            .or_else(|| self.model.keyboard_surface())
            .filter(|surface| self.held.declared.contains(surface));
        if self.model.keyboard_modal().is_none() {
            self.keyboard.sent = target.clone();
        }
        let calls = self.calls.clone();
        cx.spawn(async move |shell, cx| {
            let answer = cx
                .background_executor()
                .spawn(async move {
                    calls(
                        "surfaceFocus",
                        json!({ "surface": target, "decided": true }),
                    )
                })
                .await;
            if let Err(error) = answer {
                shell
                    .update(cx, |shell, cx| {
                        shell.model.fail("surfaceFocus", error);
                        cx.notify();
                    })
                    // default: an update fails only for a shell that ended, whose window closed before the answer.
                    .unwrap_or_default();
            }
        })
        .detach();
    }

    /// end_run ends the run of the window and delivers to each status watch of the views the newest value that it held.
    fn end_run(&mut self, cx: &mut Context<Self>) {
        self.run = Run::Idle;
        self.follow_statuses(cx);
    }

    /// start_placement runs the placement of the lines that the frames left, while no placement runs: it builds the request of the lines
    /// ([placement](crate::placement)), declares each composition that the host does not hold, sends the preparation `syncSurfaces`
    /// and then its presentation `presentSurfaces`, one after the other on a thread of the background executor, because the
    /// preparation waits for the main thread ([layout replies](../../../docs/spec/native-surfaces.md#layout-replies)). A placement
    /// that sends no preparation cancels the transaction that a frame opened for it (`cancelSurfaces`), and a preparation that fails
    /// cancels it in the host ([native views](../../../docs/spec/hosts.md#native-views)). When the placement ends, the lines of the
    /// frames drawn meanwhile are placed at once. The services of the window are placed also when no frame drew other lines, with the
    /// lines of the last placement, and a service that the placement gave other start values restarts with `viewReload` after it
    /// ([services](../../../docs/spec/plugins.md#services)). Each refusal and failure shows as an error of the window; after a failed
    /// placement of the services alone, the services wait for the next frame that draws other lines, so the failure shows once.
    fn start_placement(&mut self, cx: &mut Context<Self>) {
        if self.placing {
            return;
        }
        let (lines, unframed) = match self.surfaces.take_placement() {
            Some(lines) => (lines, false),
            // An unload and the mount of a hidden tab change no line, so they place the lines of the last placement; an unload is a
            // request of its own, so it is placed also after a failed placement of the services alone.
            None => {
                let waits = self.model.unload_waits(&self.held);
                if self.services_failed && !waits {
                    return;
                }
                match placement::services_pending(&self.model, &self.held) {
                    Ok(pending)
                        if pending
                            || waits
                            || placement::mounts_pending(&self.model, &self.held)
                            || placement::layers_pending(&self.model, &self.held)
                            || placement::dialog_pending(&self.model, &self.held) =>
                    {
                        (self.surfaces.take_lines(), true)
                    }
                    Ok(_) => return,
                    Err(error) => {
                        self.services_failed = true;
                        self.model.memory_place_failed(&error);
                        self.model.fail("surface placement", error);
                        self.memory_later(cx);
                        cx.notify();
                        return;
                    }
                }
            }
        };
        self.services_failed = false;
        // The placement holds a seat for each section surface of the sidebars that the plane draws
        // ([section seats](../../../docs/spec/native-surfaces.md#section-seats)).
        let built = self
            .model
            .drawn_sidebars(self.plane)
            .and_then(|sidebars| placement::build(&self.model, &lines, &self.held, &sidebars));
        let built = match built {
            Ok(built) => built,
            Err(error) => {
                self.services_failed = unframed;
                self.model.memory_place_failed(&error);
                self.model.fail("surface placement", error);
                self.memory_later(cx);
                None
            }
        };
        // A theme that the host does not hold, refused before, goes before the preparation; a refusal refuses a placement that
        // holds a view ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)).
        let theme = self
            .window_theme(cx)
            // silent: a window theme that is not read gives no theme change.
            .ok()
            .filter(|theme| self.theme.as_ref() != Some(theme));
        let sent = theme.clone();
        let mut reloads = Vec::new();
        let (work, held): (PlacementWork, Option<Held>) = match built {
            Some(built) => {
                // The refusal of the origin of each tab is an origin of its own beside the failure of the placement.
                for refusal in &built.refusals {
                    self.model.fail_from(
                        "surface placement",
                        &format!("surface placement refusal {refusal}"),
                        refusal.clone(),
                    );
                }
                // The session file of a tab whose restore begins is read before the view of its new surface attaches a region.
                for tab in self.model.memory_placing(&built.held) {
                    self.seed_session(tab, cx);
                }
                // The views of the surfaces that the placement leaves out place nothing while it runs
                // ([region lifetime](../../../docs/spec/native-surfaces.md#region-lifetime)).
                let leaving: Vec<String> = self
                    .held
                    .surfaces
                    .iter()
                    .filter_map(|placed| placed["id"].as_str())
                    .filter(|id| !built.held.surfaces.iter().any(|kept| kept["id"] == *id))
                    .map(str::to_string)
                    .collect();
                self.view_regions.placing(leaving);
                self.verifying.placing(&lines.slots, &built.held);
                let (declares, request) = (built.declares, built.request);
                let opened = lines.opened;
                reloads = built.reloads;
                let views = request["surfaces"].as_array().is_some_and(|surfaces| {
                    surfaces
                        .iter()
                        .any(|surface| surface["composition"]["kind"] == "view")
                });
                (
                    Box::new(move |calls| {
                        let answered = theme.map(|theme| calls("setTheme", theme).map(drop));
                        let placed = match &answered {
                            Some(Err(error)) if views => {
                                refuse_placement(calls, format!("setTheme: {error}"), opened)
                            }
                            _ => send_placement(calls, &declares, request, opened).map(Some),
                        };
                        (answered, placed)
                    }),
                    Some(built.held),
                )
            }
            None => match lines.opened {
                Some(ticket) => (
                    Box::new(move |calls| {
                        (
                            None,
                            calls("cancelSurfaces", json!({ "ticket": ticket })).map(|_| None),
                        )
                    }),
                    None,
                ),
                None => {
                    self.surfaces.placement_ended();
                    cx.notify();
                    return;
                }
            },
        };
        self.placing = true;
        let calls = self.calls.clone();
        cx.spawn(async move |shell, cx| {
            let (answered, placed) = cx
                .background_executor()
                .spawn(async move { work(&calls) })
                .await;
            shell
                .update(cx, |shell, cx| {
                    shell.placing = false;
                    if let (Some(theme), Some(answered)) = (sent, answered) {
                        // A refusal that refused the placement shows as the error of the placement.
                        shell.theme_answered(theme, answered, placed.is_ok());
                    }
                    shell.surfaces.placement_ended();
                    shell.last_placement = placed.clone().map(drop);
                    shell
                        .verifying
                        .placed(&placed, &mut shell.model.controls_width);
                    match (&placed, &held) {
                        (Ok(_), Some(held)) => shell.view_regions.placed(true, |surface| {
                            held.surfaces.iter().any(|kept| kept["id"] == surface)
                        }),
                        _ => shell.view_regions.placed(false, |_| true),
                    }
                    match placed {
                        Ok(_) => {
                            shell.model.recovered("surface placement");
                            if let Some(held) = held {
                                let before = held_surfaces(&shell.held)
                                    .into_iter()
                                    .map(str::to_string)
                                    .collect();
                                shell.held = held;
                                shell.forget_left_surfaces(&before, cx);
                                shell.model.memory_placed(&shell.held);
                            }
                            for surface in reloads {
                                shell.reload_view(surface, "surface placement", cx);
                            }
                        }
                        Err(error) => {
                            // The host holds no start values after a refused request, so the next request sends them again; the
                            // refused request released no surface, so the host keeps the surfaces and the compositions it held.
                            shell.held.resend = true;
                            shell.held.last = None;
                            shell.services_failed = unframed;
                            shell.model.memory_place_failed(&error);
                            shell.model.fail("surface placement", error);
                        }
                    }
                    if shell.run == (Run::Ending { placed: true }) {
                        shell.end_run(cx);
                    }
                    // The placement may end an unload or a restore of the memory saver.
                    shell.memory_later(cx);
                    shell.place(cx);
                    // A placement that the end of this one started is the last placement of each request that waits.
                    if !shell.placing {
                        for id in std::mem::take(&mut shell.placement_waits) {
                            shell.placement_last(id, cx);
                        }
                        for end in std::mem::take(&mut shell.placement_ends) {
                            // default: a request whose answer waits for the end ended with its shell and reads it no more.
                            let _ = end.send(());
                        }
                    }
                    cx.notify();
                })
                // default: an update fails only for a shell that ended, whose window closed before the answer, and the answer of a
                // call of an ended workbench states nothing.
                .unwrap_or_default();
        })
        .detach();
    }

    /// publish_activities ends the values and the errors of the tabs that left every space of the projects of the window and sends
    /// each publication of the activities of the spaces of a project that changed through the host call `projectActivity`, one after
    /// the other in the order of their changes, and draws the window again when an error changed
    /// ([activity of a project](../../../docs/spec/activity.md#activity-of-a-project)). A layout that the derivation cannot read shows
    /// its error once with the source `activity`.
    fn publish_activities(&mut self, cx: &mut Context<Self>) {
        let shown = self.model.failures.clone();
        self.model.forget_left_activities();
        match self.model.activity_publications() {
            Ok(publications) => {
                self.model.withdraw(|failure| failure.place == "activity");
                for publication in publications {
                    let place = format!(
                        "projectActivity {}",
                        // default: each publication names its project id.
                        publication["id"].as_str().unwrap_or_default()
                    );
                    self.call_in_order(
                        "activity",
                        &place,
                        move |calls| calls("projectActivity", publication),
                        |_, sent| sent.map(drop),
                        cx,
                    );
                }
            }
            Err(error) => {
                if !self
                    .model
                    .failures
                    .iter()
                    .any(|failure| failure.place == "activity" && failure.text == error)
                {
                    self.model.withdraw(|failure| failure.place == "activity");
                    self.model.fail("activity", error);
                }
            }
        }
        if self.model.failures != shown {
            cx.notify();
        }
    }

    /// activity_status takes value, the value that the watch of the status status of the surface of tab delivered, null while the
    /// surface has not registered it ([activity of a tab](../../../docs/spec/activity.md#activity-of-a-tab),
    /// `Model::activity_status`), and draws the window again, after which the window publishes the activities that changed.
    pub fn activity_status(
        &mut self,
        tab: &str,
        status: &str,
        value: &Value,
        cx: &mut Context<Self>,
    ) {
        self.model.activity_status(tab, status, value);
        cx.notify();
    }

    /// activity_event takes value, the value of the event `activity` that the sidecar sidecar sent for the background session of tab
    /// (`Model::activity_event`), and draws the window again.
    pub fn activity_event(
        &mut self,
        tab: &str,
        sidecar: &str,
        value: &Value,
        cx: &mut Context<Self>,
    ) {
        self.model.activity_event(tab, sidecar, value);
        cx.notify();
    }

    /// activity_end ends the activity of the background session of tab (`Model::activity_end`) and draws the window again.
    pub fn activity_end(&mut self, tab: &str, cx: &mut Context<Self>) {
        self.model.activity_end(tab);
        cx.notify();
    }

    /// debug_event takes the host event name, `debug-save-progress` or `debug-save-done` of a save of the logs folder, with payload;
    /// a payload of another form shows as an error of the event ([files](../../../docs/spec/debug.md#files)).
    pub fn debug_event(&mut self, name: &str, payload: &Value, cx: &mut Context<Self>) {
        if let Err(error) = self.model.debug_save_event(name, payload) {
            self.model.fail(name, error);
        }
        cx.notify();
    }

    /// project_activity takes the record of the project activities that the host sent with the event `project-activity`
    /// (`Model::take_project_activity`) and draws the window again; a value of another form shows as an error of the window.
    pub fn project_activity(&mut self, published: &Value, cx: &mut Context<Self>) {
        if let Err(error) = self.model.take_project_activity(published) {
            self.model.fail("project-activity", error);
        }
        cx.notify();
    }

    /// exposure_request answers request, the value of the event `exposure-request` that the host sent to the window, and returns the
    /// answer through the host call `exposureReply` ([gpuikit host](../../../docs/spec/hosts.md#gpuikit-host)). A request with a surface
    /// is a request that the window forwarded to the view of that surface, which goes to the view (deliver_request); a request for an
    /// entry that the views of the window registered is forwarded to the view that the choice of a surface names (forward_request),
    /// after the checks of `command.run`. An element request is
    /// answered from the element tree of the last frame after the update of the shell ends, because the action of an element updates
    /// the shell; a request `command.run` runs its command after the checks of the page and answers after the next frame
    /// (run_request); every other request goes to the statuses of the window, which answer the status methods, send the values of a watch
    /// through the host call `exposureChanged` before the reply, and refuse another method. A value that is no request names no
    /// request to answer, so it shows as an error of the window.
    pub fn exposure_request(
        &mut self,
        request: &Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut request = match requests::read(request) {
            Ok(request) => request,
            Err(error) => {
                self.model.fail("exposure request", error);
                cx.notify();
                return;
            }
        };
        if let Some(surface) = request.surface.take() {
            self.deliver_request(request, surface, cx);
            return;
        }
        // Every request `command.run` that names a command records `workbench.command` at its reply
        // ([entrances](../../../docs/spec/logging.md#entrances)).
        if request.method == "command.run"
            && let Some(name) = request.params["name"].as_str()
        {
            self.command_runs
                .insert(request.id, (name.to_string(), std::time::Instant::now()));
        }
        if request.method == "command.run"
            && let Err(refusal) =
                registry::command_run(&request.params, |name| self.model.command_schema(name))
        {
            self.send_reply(request.id, &Err(refusal), cx);
            return;
        }
        let visible: Vec<String> = self
            .held
            .surfaces
            .iter()
            .filter(|placed| placed["visible"] == true)
            .filter_map(|placed| placed["id"].as_str().map(str::to_string))
            .collect();
        match self
            .model
            .forward_target(&request.method, &request.params, &visible)
        {
            Ok(None) => {}
            Ok(Some(surface)) => {
                if self.client_status(&request, &surface, cx) {
                    return;
                }
                if let Some(refusal) = self.inert_refusal(&request, &surface) {
                    self.send_reply(request.id, &Err(refusal), cx);
                    return;
                }
                let name = request.params["name"].as_str();
                match request.method.as_str() {
                    "command.run" if name.is_some_and(view_commands::delivered) => {
                        let id = request.id;
                        self.run_view_request(
                            request,
                            &surface,
                            move |shell, answer, cx| shell.send_reply(id, &answer, cx),
                            cx,
                        )
                    }
                    _ => self.forward_request(request, &surface, cx),
                }
                return;
            }
            Err(refusal) => {
                self.send_reply(request.id, &Err(refusal), cx);
                return;
            }
        }
        if request.method == "workbench.placement.last" {
            self.placement_last(request.id, cx);
            return;
        }
        if request.method == "exposure.list" {
            let answer = self.exposure_list(&request.params);
            self.send_reply(request.id, &answer, cx);
            return;
        }
        if request.method == "exposure.snapshot" {
            self.exposure_snapshot(request.id, &request.params, cx);
            return;
        }
        if matches!(request.method.as_str(), "element.rect" | "element.act") {
            // An element of a mounted spec surface is registered from its drawn tree; an action on one whose service is not running
            // is refused ([service end](../../../docs/spec/plugin-ui.md#service-end)).
            // default: an element request without a name names no element, and the lookup refuses it.
            let name = request.params["name"].as_str().unwrap_or_default();
            let spec = self.spec.surface_of(name).is_some();
            if request.method == "element.act"
                && let Some(refusal) = self.spec.inert_refusal(name)
            {
                let refusal = Refusal {
                    code: registry::INERT,
                    message: refusal,
                };
                self.send_reply(request.id, &Err(refusal), cx);
                return;
            }
            let binder = self.binder.clone();
            let shell = cx.entity().downgrade();
            window.defer(cx, move |window, cx| {
                let answer = registry::answer_of(
                    &binder,
                    &request.method,
                    &request.params,
                    spec,
                    window,
                    cx,
                );
                shell
                    .update(cx, |shell, cx| shell.send_reply(request.id, &answer, cx))
                    // default: an update fails only for a shell that ended, whose window closed, and the close of the window ends
                    // the request on the host.
                    .unwrap_or_default();
            });
            return;
        }
        if request.method == "command.run" {
            match registry::command_run(&request.params, |name| self.model.command_schema(name)) {
                Ok((command, params)) => {
                    // A forwarded request of a process of a surface names that surface in its caller, whose plugin made it.
                    let surface = match &request.params["caller"] {
                        caller if caller["kind"] == "surface" => {
                            caller["surface"].as_str().map(str::to_string)
                        }
                        _ => None,
                    };
                    let caller = surface
                        .as_deref()
                        .and_then(|surface| self.surface_plugin(surface));
                    let kind = request.params["caller"]["kind"]
                        .as_str()
                        // default: a request without a caller kind is a run of core.
                        .unwrap_or("core")
                        .to_string();
                    let caller = Caller {
                        plugin: caller,
                        surface,
                        kind,
                    };
                    self.run_request(Asker::Request(request.id), caller, command, params, cx)
                }
                Err(refusal) => self.send_reply(request.id, &Err(refusal), cx),
            }
            return;
        }
        // The settings tab behind the shown screen lists the elements of its page as the page shows them in front, so a read of its
        // status lays out that page in the next frame and answers after it ([status](../../../docs/spec/settings.md#status)).
        if request.method == "status.get"
            && request.params["name"] == "core.settings-tab"
            && request.params.get("surface").is_none()
            && self.model.settings.open
            && self.model.screen() != Screen::Settings
        {
            self.behind_read.push(request.id);
            cx.notify();
            return;
        }
        let changes = self.changes.clone();
        // A watch that names a surface sends the values of the status of that surface with the surface.
        let surface = request.params["surface"].as_str().map(str::to_string);
        let changed: Changed = Rc::new(move |name, value| {
            changes
                .borrow_mut()
                .push(requests::change(name, surface.as_deref(), value))
        });
        let answer = if request.method == "surface.window" {
            self.model.surface_window(&request.params)
        } else {
            self.status(&request.method, &request.params, &changed)
        };
        // The first read of the role of a tab reads its stored record, which the watches of the status then receive.
        if answer.is_ok()
            && request.params["name"] == roles::TAB_ROLE
            && let Some(tab) = request.params["surface"].as_str()
        {
            self.read_tab_role(tab, cx);
        }
        self.send_changes(cx);
        self.send_reply(request.id, &answer, cx);
    }

    /// exposure_list answers the request `exposure.list` that the host sends to the window, whose params are empty
    /// ([methods](../../../docs/spec/exposure.md#methods)): a core status is registered when the window serves it, a core element when
    /// the last frame drew an element of its name, and a core command when the window runs it ([commands](crate::commands)).
    fn exposure_list(&self, params: &Value) -> Result<Value, Refusal> {
        if params.as_object().is_none_or(|members| !members.is_empty()) {
            return Err(Refusal {
                code: registry::INVALID_PARAMS,
                message: format!("exposure.list of a window takes no params, not {params}"),
            });
        }
        let (model, binder, plane, held, verifying) = (
            &self.model,
            &self.binder,
            self.plane,
            &self.held,
            &self.verifying,
        );
        let drawn = binder.tree();
        exposure_list::list(model, &|kind, name| match kind {
            "status" => {
                read_status(model, binder, plane, held, verifying, name).is_some()
                    || registry::ON_SURFACE.contains(&name)
            }
            "element" => drawn.iter().any(|element| element.name == name),
            _ => commands::runner(name).is_some(),
        })
        .map_err(|message| Refusal {
            code: registry::FAILED,
            message,
        })
    }

    /// exposure_snapshot answers the request `exposure.snapshot` id with params that the host sends to the window: the layout, the
    /// plugins, the group of core and the unregistered entries as the window holds them now, and the group of each surface of
    /// `core.surfaces`, which the window reads from each loaded view that registered entries by forwarding the request to it, one view
    /// after another. With `surface` the groups hold only the group of that surface
    /// ([window snapshot](../../../docs/spec/exposure.md#window-snapshot)).
    fn exposure_snapshot(&mut self, id: u64, params: &Value, cx: &mut Context<Self>) {
        let (part, forwards) = match self.snapshot_part(id, params) {
            Ok(built) => built,
            Err(refusal) => {
                self.send_reply(id, &Err(refusal), cx);
                return;
            }
        };
        let calls = self.calls.clone();
        cx.spawn(async move |shell, cx| {
            let mut answers = Vec::new();
            for (_, argument) in &forwards {
                let calls = calls.clone();
                let argument = argument.clone();
                let answer = cx
                    .background_executor()
                    .spawn(async move { calls("exposureForward", argument) })
                    .await;
                answers.push(view_exposure::forwarded(answer));
            }
            shell
                .update(cx, |shell, cx| {
                    let answer = shell.snapshot_views(part, &forwards, answers);
                    shell.send_reply(id, &answer, cx)
                })
                // default: an update fails only for a shell that ended, whose window closed, and the close of the window ends the
                // request on the host.
                .unwrap_or_default();
        })
        .detach();
    }

    /// card_get answers `core.card.get` with params to asker: the state of the card ([Model::card_state]) after the window snapshot of
    /// the view of each of its tabs that the window holds and that registered an entry, from which [Model::summarized] takes the
    /// summary statuses ([status and queries](../../../docs/spec/groups.md#status-and-queries)). A refusal answers at once.
    fn card_get(&mut self, asker: Option<Asker>, params: &Value, cx: &mut Context<Self>) {
        let state = self.model.card_state(params, self.plane);
        let forwards: Vec<(String, Value)> = match &state {
            Ok(state) => state["tabs"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|tab| tab["tab"].as_str())
                .filter(|tab| {
                    self.held.surfaces.iter().any(|placed| placed["id"] == *tab)
                        && view_calls::holds_view_entries(
                            &self.model.registrations,
                            &self.model.served,
                            tab,
                        )
                })
                .map(|tab| {
                    let argument = view_exposure::start(tab, "exposure.snapshot", &json!({}));
                    (tab.to_string(), argument)
                })
                .collect(),
            Err(_) => Vec::new(),
        };
        let calls = self.calls.clone();
        cx.spawn(async move |shell, cx| {
            let mut snapshots = Vec::new();
            for (tab, argument) in forwards {
                let calls = calls.clone();
                let answer = cx
                    .background_executor()
                    .spawn(async move { calls("exposureForward", argument) })
                    .await;
                let snapshot = view_exposure::forwarded(answer).map_err(|refusal| refusal.message);
                snapshots.push((tab, snapshot));
            }
            shell
                .update(cx, |shell, cx| {
                    let answer = state
                        .and_then(|state| shell.model.summarized(state, snapshots))
                        .map_err(|message| Refusal {
                            code: registry::FAILED,
                            message,
                        });
                    if let Some(asker) = asker {
                        shell.replies.push((asker, answer));
                        cx.notify();
                    }
                })
                // default: an update fails only for a shell that ended, whose window closed, and the close of the window ends the
                // request on the host.
                .unwrap_or_default();
        })
        .detach();
    }

    /// snapshot_part returns the part of `exposure.snapshot` id with params that the window answers itself, with the group of each
    /// surface without its entries, and for each surface whose view answers its entries the index of its group and the argument of
    /// the forward. A surface of params that the window does not hold is refused with -32602.
    fn snapshot_part(
        &self,
        id: u64,
        params: &Value,
    ) -> Result<(Value, Vec<(usize, Value)>), Refusal> {
        let chosen = window_snapshot::surface_param(params)?;
        let failed = |message: String| Refusal {
            code: registry::FAILED,
            message,
        };
        let (model, binder, plane, held, verifying) = (
            &self.model,
            &self.binder,
            self.plane,
            &self.held,
            &self.verifying,
        );
        let surfaces = view_exposure::surfaces_status(model, held);
        // default: a placement without surfaces lists none.
        let surfaces = surfaces.as_array().cloned().unwrap_or_default();
        if let Some(chosen) = &chosen
            && !surfaces.iter().any(|surface| surface["surface"] == *chosen)
        {
            return Err(window_snapshot::unknown_surface(chosen));
        }
        let listed = self.exposure_list(&json!({}))?;
        let tree = binder.tree();
        let mut groups = Vec::new();
        if chosen.is_none() {
            let read = |name: &str| {
                read_status(model, binder, plane, held, verifying, name)
                    // default: a status that is not registered is the error of its read.
                    .unwrap_or_else(|| Err(format!("status {name} is not registered")))
            };
            groups.push(window_snapshot::core_group(&listed, &read, &tree).map_err(failed)?);
        }
        let mut forwards = Vec::new();
        for surface in &surfaces {
            let Some(name) = surface["surface"].as_str() else {
                continue;
            };
            if chosen.as_deref().is_some_and(|chosen| chosen != name) {
                continue;
            }
            // A spec surface has no view, so the statuses of its service alone ask no document of it.
            let registered =
                view_calls::holds_view_entries(&model.registrations, &model.served, name);
            // A spec surface is one group whose elements the window registered from its drawn tree.
            if let Some(names) = self.spec.elements().groups().remove(name) {
                let drawn = names
                    .into_iter()
                    .map(|element| {
                        let items = window_snapshot::drawn_items(&tree, &element);
                        (element, items)
                    })
                    .collect();
                let inert = self
                    .spec
                    .surface_of_id(name)
                    .is_some_and(|surface| surface.inert());
                groups.push(window_snapshot::spec_group(
                    window_snapshot::surface_group(surface),
                    drawn,
                    inert,
                ));
                continue;
            }
            if surface["state"] == "loaded" && registered {
                let argument = view_exposure::forward(name, id, "exposure.snapshot", &json!({}));
                forwards.push((groups.len(), argument));
            }
            groups.push(window_snapshot::surface_group(surface));
        }
        let part = json!({
            "layout": window_snapshot::layout(model, binder, plane).map_err(failed)?,
            "plugins": window_snapshot::plugins(model),
            "groups": groups,
            "unregistered": window_snapshot::unregistered(&listed),
        });
        Ok((part, forwards))
    }

    /// snapshot_views fills the groups of part, the part of `exposure.snapshot` that the window answered itself, with answers, the
    /// answer of each forward of forwards, and returns the snapshot. Each item of a view moves by the applied origin of its view and
    /// is inert while an open dialog stands over its view ([Shell::behind_dialog]).
    fn snapshot_views(
        &self,
        mut part: Value,
        forwards: &[(usize, Value)],
        answers: Vec<Result<Value, Refusal>>,
    ) -> Result<Value, Refusal> {
        for ((index, argument), answer) in forwards.iter().zip(answers) {
            // default: each forwarded argument names its surface as text; the empty surface is not reached.
            let surface = argument["surface"].as_str().unwrap_or_default();
            let inert = self.behind_dialog(surface);
            let origin =
                view_exposure::applied_origin(&self.held, surface).map_err(|message| Refusal {
                    code: registry::FAILED,
                    message,
                })?;
            let group = part["groups"][*index].take();
            part["groups"][*index] = window_snapshot::view_part(group, answer, origin, inert)?;
        }
        Ok(part)
    }

    /// behind_dialog returns whether an open dialog stands over the view of surface, which makes each element of its document inert
    /// ([exposure](../../../docs/spec/exposure.md)): a dialog of the workbench, such as the debug view, that the last frame laid out
    /// stands over every view, and the dialog surface that the window shows, the open dialog or the shown modal, over every view but
    /// its own.
    fn behind_dialog(&self, surface: &str) -> bool {
        let drawn = self
            .binder
            .tree()
            .iter()
            .any(|element| element.role == Some("dialog") && element.bounds.is_some());
        drawn
            || self
                .model
                .keyboard_modal()
                .is_some_and(|shown| shown != surface)
    }

    /// inert_refusal returns the refusal of the request `element.act` on an element of the view of surface while an open dialog
    /// stands over that view, with the code 1010 and the text of the page, and None for any other request
    /// ([exposure](../../../docs/spec/exposure.md)).
    fn inert_refusal(&self, request: &requests::Request, surface: &str) -> Option<Refusal> {
        if request.method != "element.act" || !self.behind_dialog(surface) {
            return None;
        }
        // default: an act without a name names the empty element, as the view would refuse it.
        let name = request.params["name"].as_str().unwrap_or_default();
        Some(Refusal {
            code: registry::INERT,
            message: format!("element {name} is behind the open dialog and takes no action"),
        })
    }

    /// run_request runs command with params for the request `command.run` id and answers it after the next frame that the window
    /// draws, which the statuses of that frame precede, so a request after the answer reads the elements and the statuses of what the
    /// command changed ([registration](../../../docs/spec/exposure.md#registration)). A command that calls the host answers once
    /// every host call that the window started before it ended, with the first failure that the window showed for the command since
    /// it started. caller is the surface and the plugin that made the request, through a view call or a process of its surface, or none
    /// for any other caller ([the caller of a command](../../../docs/spec/exposure.md#the-caller-of-a-command)); only
    /// `core.settings.secret.read` reads the plugin, and only the commands of the owned sessions read the surface.
    fn run_request(
        &mut self,
        asker: Asker,
        caller: Caller,
        command: String,
        params: Value,
        cx: &mut Context<Self>,
    ) {
        // A plugin command whose plugin, sidecar or index is no non-empty text, or whose end is not true, is refused as invalid
        // params ([plugin commands](../../../docs/spec/settings.md#plugin-commands)).
        if let Err(error) = plugin_state::check_params(&command, &params) {
            self.replies.push((
                asker,
                Err(Refusal {
                    code: registry::INVALID_PARAMS,
                    message: format!("{command}: {error}"),
                }),
            ));
            cx.notify();
            return;
        }
        // A search text or a choice of Browse of another form is invalid params of the request, as the page refuses it
        // ([browse](../../../docs/spec/settings.md#browse)).
        if let Err(message) = settings_tab_state::check_params(&command, &params) {
            let refusal = Refusal {
                code: registry::INVALID_PARAMS,
                message,
            };
            self.replies.push((asker, Err(refusal)));
            cx.notify();
            return;
        }
        // A command of the content of the settings tab needs the tab: while the window has no settings tab it is refused after the
        // params check and changes nothing ([opening and closing](../../../docs/spec/settings.md#opening-and-closing)).
        if settings_tab_state::NEEDS_THE_TAB.contains(&command.as_str())
            && !self.model.settings.open
        {
            let refusal = Refusal {
                code: registry::FAILED,
                message: settings_tab_state::NOT_OPEN.to_string(),
            };
            self.replies.push((asker, Err(refusal)));
            cx.notify();
            return;
        }
        // A project color that no workbench draws is invalid params of `core.project.open`, as the page and mygo refuse it
        // ([project folder](../../../docs/spec/projects.md#project-folder)).
        if command == "core.project.open"
            && let Err(message) = projects::open_color(&params)
        {
            let refusal = Refusal {
                code: registry::INVALID_PARAMS,
                message,
            };
            self.replies.push((asker, Err(refusal)));
            cx.notify();
            return;
        }
        // A command whose effect lands on the workbench behind an open dialog is refused before it runs
        // ([dialogs](../../../docs/spec/plugins.md#dialogs)).
        if let Some(message) = self.dialog_command_refusal(&command) {
            self.replies.push((
                asker,
                Err(Refusal {
                    code: registry::FAILED,
                    message,
                }),
            ));
            cx.notify();
            return;
        }
        // `core.ui.field.set` refuses an inert surface with 1010 and other params with -32602, which the error text of a command
        // cannot carry ([local input](../../../docs/spec/spec-renderer.md#local-input)).
        if command == CheckedCommand::UiFieldSet.name() {
            let answer = self.spec.field_set(&params).map(|()| Value::Null);
            self.replies.push((asker, answer));
            cx.notify();
            return;
        }
        // A command of the notice center refuses its params with -32602, which the error text of a command cannot carry.
        if notices::NOTICE_COMMANDS.contains(&command.as_str()) {
            let answer = self.model.notice_command(&command, &params);
            self.replies.push((asker, answer));
            cx.notify();
            return;
        }
        // An install of another list than a non-empty list of skill and mcp without repetition is invalid params of the request
        // ([agents](../../../docs/spec/settings.md#agents)).
        if command == ShellCommand::SetupInstall.name()
            && let Err(message) = crate::setup::install_kinds(&params["parts"])
        {
            let refusal = Refusal {
                code: registry::INVALID_PARAMS,
                message,
            };
            self.replies.push((asker, Err(refusal)));
            cx.notify();
            return;
        }
        // A tab of a command of the memory saver that no space of the window holds is invalid params of the request, as the page
        // and mygo refuse it ([tab memory](../../../docs/spec/exposure.md#tab-memory)).
        if [
            ShellCommand::TabUnload,
            ShellCommand::TabKeep,
            ShellCommand::TabMenu,
        ]
        .iter()
        .any(|memory| memory.name() == command)
            && let Err(message) = self.model.memory_tab(&params["tab"])
        {
            let refusal = Refusal {
                code: registry::INVALID_PARAMS,
                message,
            };
            self.replies.push((asker, Err(refusal)));
            cx.notify();
            return;
        }
        // The confirmation of a role runs on the surface of its caller, so a caller that is no surface makes a malformed request
        // ([confirmation](../../../docs/spec/agent-roles.md#confirmation)).
        if command == ShellCommand::TabRoleConfirm.name() && caller.surface.is_none() {
            let refusal = Refusal {
                code: registry::INVALID_PARAMS,
                message: format!("{command} requires the surface of its caller"),
            };
            self.replies.push((asker, Err(refusal)));
            cx.notify();
            return;
        }
        let shown = self.model.next_failure;
        self.model.answers.remove(&command);
        self.model.request_places.remove(&command);
        self.model.request_errors.remove(&command);
        let started = match commands::runner(&command) {
            None => {
                let refusal = Refusal {
                    code: registry::UNREGISTERED,
                    message: commands::unregistered(&command),
                };
                self.replies.push((asker, Err(refusal)));
                cx.notify();
                return;
            }
            Some(Runner::Shell(ShellCommand::SecretRead)) => self
                .read_secret(caller.plugin.as_deref(), &params, cx)
                .map(|()| None),
            // A key, a scope or a value that the checks of a settings write refuse is invalid params of the request, as the page
            // refuses it ([settings](../../../docs/spec/projects.md#settings)); a write that the host refuses fails as the command.
            Some(Runner::Shell(
                shell @ (ShellCommand::SettingsChange
                | ShellCommand::SettingsSet
                | ShellCommand::SettingsLink),
            )) => {
                let checked = match shell {
                    ShellCommand::SettingsSet => self.model.set_change(&params),
                    ShellCommand::SettingsLink => self.model.link_change(&params),
                    _ => self.model.setting_change(&params),
                };
                match checked {
                    Ok(change) => {
                        self.store_setting(&command, change, cx);
                        Ok(None)
                    }
                    Err(message) => {
                        let refusal = Refusal {
                            code: registry::INVALID_PARAMS,
                            message,
                        };
                        self.replies.push((asker, Err(refusal)));
                        cx.notify();
                        return;
                    }
                }
            }
            Some(Runner::Shell(
                command @ (ShellCommand::SessionOpen
                | ShellCommand::SessionStart
                | ShellCommand::SessionResize
                | ShellCommand::SessionEnd
                | ShellCommand::SessionInput
                | ShellCommand::SessionSend
                | ShellCommand::SessionSendNow
                | ShellCommand::SessionRead),
            )) => self
                .run_session(command.name(), &params, caller.surface.as_deref(), cx)
                .map(|()| None),
            Some(Runner::Shell(ShellCommand::SessionSecrets)) => self
                .run_session_secrets(caller.plugin.as_deref(), &params, cx)
                .map(|()| None),
            Some(Runner::Shell(ShellCommand::PluginsApply)) => {
                self.apply_plugins(Some(asker), cx);
                return;
            }
            Some(Runner::Shell(ShellCommand::CardGet)) => {
                self.card_get(Some(asker), &params, cx);
                return;
            }
            Some(_) => {
                self.caller = caller.value();
                let started = self.start(&command, &params, cx);
                self.caller = json!({"kind": "core"});
                started
            }
        };
        let place = self
            .model
            .request_places
            .remove(&command)
            // default: a command whose errors show at its own name answers with the first error of its name.
            .unwrap_or_else(|| command.clone());
        let Ok(None) = started else {
            let answer = started
                .map(Option::unwrap_or_default)
                .map_err(|error| Refusal {
                    code: registry::FAILED,
                    message: error,
                });
            self.replies.push((asker, answer));
            cx.notify();
            return;
        };
        let ended = self.orders_ended(cx);
        cx.spawn(async move |shell, cx| {
            for order in ended {
                // default: an order whose task the shell dropped ended with the shell, whose update below then fails.
                let _ = order.await;
            }
            shell
                .update(cx, |shell, cx| {
                    let failed = shell
                        .model
                        .failures
                        .iter()
                        .find(|failure| failure.id > shown && failure.place == place);
                    let answer = match (shell.model.request_errors.remove(&command), failed) {
                        (Some(error), _) => {
                            shell.model.answers.remove(&command);
                            Err(Refusal {
                                code: registry::FAILED,
                                message: error,
                            })
                        }
                        (None, Some(failure)) => Err(Refusal {
                            code: registry::FAILED,
                            message: failure.text.clone(),
                        }),
                        // default: a command that stored no answer answers null.
                        (None, None) => {
                            // default: a command that stored no answer answers null.
                            Ok(shell.model.answers.remove(&command).unwrap_or_default())
                        }
                    };
                    shell.replies.push((asker, answer));
                    cx.notify();
                })
                // default: an update fails only for a shell that ended, whose window closed, and the close of the window ends
                // the request on the host.
                .unwrap_or_default();
        })
        .detach();
    }

    /// orders_ended returns what ends when each host call that the window started so far has answered: each order takes a task that
    /// waits for its last call and then sends the end.
    fn orders_ended(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Vec<futures::channel::oneshot::Receiver<()>> {
        let orders: Vec<&'static str> = self.orders.keys().copied().collect();
        let mut ended = Vec::new();
        for order in orders {
            let Some(previous) = self.orders.remove(order) else {
                continue;
            };
            let (end, waits) = futures::channel::oneshot::channel();
            let task = cx.spawn(async move |_, _| {
                previous.await;
                // default: the request whose answer waits for the end ended with its shell and reads it no more.
                let _ = end.send(());
            });
            self.orders.insert(order, task);
            ended.push(waits);
        }
        ended
    }

    /// send_changes sends each value of a watch of the host that the statuses gave through the host call `exposureChanged`, in the
    /// order of the replies.
    fn send_changes(&mut self, cx: &mut Context<Self>) {
        let changes: Vec<Value> = self.changes.borrow_mut().drain(..).collect();
        for change in changes {
            // The host answer of a sent change does not change the model, so a sent change draws the window only when it fails
            // (read_in_order).
            self.read_in_order(
                requests::ORDER,
                "exposure change",
                move |calls| calls("exposureChanged", change),
                |_, sent| sent.map(|_| false),
                cx,
            );
        }
    }

    /// send_reply sends answer, the answer of the request id, through the host call `exposureReply`.
    fn send_reply(&mut self, id: u64, answer: &Result<Value, Refusal>, cx: &mut Context<Self>) {
        if let Some((name, started)) = self.command_runs.remove(&id) {
            // default: a command cannot run longer than u64 microseconds.
            let micros = u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX);
            let error = answer
                .as_ref()
                .err()
                .map(|refusal| format!("{}: {}", refusal.code, refusal.message));
            self.model.events.push(crate::events::command_event(
                &name,
                micros,
                error.as_deref(),
            ));
        }
        let reply = requests::reply(id, answer);
        self.call_in_order(
            requests::ORDER,
            "exposure reply",
            move |calls| calls("exposureReply", reply),
            |_, sent| sent.map(drop),
            cx,
        );
    }

    /// notification_event takes the event name of the notification center with payload: `notification-state` gives its state,
    /// `notification-posted` names a tab whose notification it accepted, and `notification-activated` runs `core.tab.select` for the
    /// tab of the pressed notification ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
    pub fn notification_event(&mut self, name: &str, payload: &Value, cx: &mut Context<Self>) {
        let surface = payload["surface"].as_str().map(str::to_string);
        match (name, surface) {
            ("notification-state", _) => {
                if let Err(error) = self.model.notification_state(payload) {
                    self.model.notification_failed("state", &error);
                }
            }
            ("notification-posted", Some(surface)) => self.model.notification_posted(&surface),
            // A notification of a plugin names no tab, so its press selects none.
            ("notification-activated", Some(surface)) if self.model.holds_tab(&surface) => {
                if let Err(error) = self.answer("core.tab.select", &json!({"tab": surface}), cx) {
                    self.model.notification_failed("activate", &error);
                }
            }
            ("notification-activated", Some(_)) => {}
            (name, None) => self
                .model
                .notification_failed(name, &format!("the event names no surface: {payload}")),
            _ => {}
        }
        cx.notify();
    }

    /// read_notification_state reads the state of the notification center through `notificationState` when the window starts
    /// ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
    fn read_notification_state(&mut self, cx: &mut Context<Self>) {
        self.call_in_order(
            NOTIFICATIONS,
            "notification state",
            |calls| calls("notificationState", Value::Null),
            |model, answer| {
                let read = answer.and_then(|state| model.notification_state(&state));
                if let Err(error) = read {
                    model.notification_failed("state", &error);
                }
                Ok(())
            },
            cx,
        );
    }

    /// sync_system_notices brings the notification center to the kept system notices of the window after a frame: it posts each new
    /// or changed one through `notify` and removes each one that left through `notificationRemove`, and records a refused call in
    /// `core.notifications` ([tab reports](../../../docs/spec/plugins.md#tab-reports)).
    fn sync_system_notices(&mut self, cx: &mut Context<Self>) {
        for (name, request) in self.model.system_calls() {
            let operation = match name {
                "notify" => "post",
                _ => "remove",
            };
            self.call_in_order(
                NOTIFICATIONS,
                name,
                move |calls| calls(name, request),
                move |model, sent| {
                    if let Err(error) = sent {
                        model.notification_failed(operation, &error);
                    }
                    Ok(())
                },
                cx,
            );
        }
    }

    /// view_call answers payload, the value of the event `view-call` that the host sent to the window
    /// ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)): a core command runs as the request `command.run`
    /// runs it and is answered after the next frame, `tab.params` changes the params of the tab of the view and writes the layout,
    /// and every other call is refused, as is a call that the kind of the surface of the view does not serve
    /// ([not_served](view_calls::not_served)). The cancel of the open call of the dialog removes the dialog and answers the call
    /// cancelled ([dialogs](../../../docs/spec/plugins.md#dialogs)); any other cancel ends nothing, because the window answers each
    /// other call before it reads the next event. A cancel of a call that runs a program passes to `programCancel`. An event of
    /// another form shows its error.
    pub fn view_call(&mut self, payload: &Value, cx: &mut Context<Self>) {
        let call = match view_calls::read(payload) {
            Ok(Incoming::Call(call)) => call,
            Ok(Incoming::Cancel { surface, id }) => {
                let ended = self
                    .model
                    .end_dialog(|dialog| dialog.call.surface == surface && dialog.call.id == id);
                if let Some(dialog) = ended {
                    let cancelled = Err(view_calls::failed("cancelled".to_string()));
                    self.send_view_reply(&dialog.call, &cancelled, cx);
                    cx.notify();
                } else {
                    self.cancel_program(surface, id, cx);
                }
                return;
            }
            Err(error) => {
                self.model.fail("view call", error);
                cx.notify();
                return;
            }
        };
        // A service reads and writes the tab state and the params of a spec surface of its plugin
        // ([plugin UI](../../../docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface)).
        let call = if self.model.surface_kind(&call.surface) == SurfaceKind::Service {
            match view_calls::spec_tab_call(&call, |surface| {
                self.model.is_spec_surface(&call.plugin, surface)
            }) {
                Ok(Some(spec)) if spec.command == "runtime.data.on" => {
                    let answer = self
                        .spec_data_on(&spec)
                        .map(|()| Value::Null)
                        .map_err(view_calls::failed);
                    self.send_view_reply(&spec, &answer, cx);
                    return;
                }
                Ok(Some(spec)) => spec,
                Ok(None) => call,
                Err(refusal) => {
                    self.send_view_reply(&call, &Err(view_calls::failed(refusal)), cx);
                    return;
                }
            }
        } else {
            call
        };
        if view_calls::route(&call.command) == Route::Spec {
            self.spec_call(call, cx);
            cx.notify();
            return;
        }
        if let Some(refusal) =
            view_calls::not_served(self.model.surface_kind(&call.surface), &call.command)
        {
            self.send_view_reply(&call, &Err(view_calls::failed(refusal)), cx);
            return;
        }
        let answer = match view_calls::route(&call.command) {
            Route::Command => {
                // Params that the schema of the command refuses are invalid params in every registry
                // ([command parameters](../../../docs/spec/exposure.md#command-parameters)).
                // A name that the declaration does not hold has no schema: it runs as runtime.command
                // runs it, which refuses it as not registered.
                let schema_refusal = match declarations().is_command(&call.command) {
                    true => declarations().params_refusal(&call.command, &call.params),
                    false => None,
                };
                if let Some(message) = schema_refusal {
                    Err(Refusal {
                        code: registry::INVALID_PARAMS,
                        message,
                    })
                } else if call.command == ShellCommand::ExposureRegister.name() {
                    // Core records an element of the layer frame under the view that draws it, with the generation of its
                    // document, so the end of that document ends it ([surface documents](../../../docs/spec/exposure.md#surface-documents)).
                    view_calls::core_registration(&call, self.model.surface_kind(&call.surface))
                        .map(|registration| {
                            if !self.model.registrations.contains(&registration) {
                                self.model.registrations.push(registration);
                            }
                            cx.notify();
                            Value::Null
                        })
                        .map_err(view_calls::failed)
                } else {
                    let (command, params) = (call.command.clone(), call.params.clone());
                    let caller = Caller {
                        plugin: Some(call.plugin.clone()),
                        surface: Some(call.surface.clone()),
                        kind: "surface".to_string(),
                    };
                    self.run_request(Asker::View(call), caller, command, params, cx);
                    return;
                }
            }
            Route::TabParams => {
                let before = self.model.layout_write();
                let changed = view_calls::tab_params(&call.params)
                    .map(|_| ())
                    .and_then(|()| {
                        view_calls::served_to_a_tab(&self.held, &call.surface, &call.command)
                    })
                    .and_then(|()| self.model.replace_tab_params(&call.surface, &call.params));
                if changed.is_ok() {
                    self.write_layout(before, "tab.params", cx);
                    cx.notify();
                }
                changed.map(|()| Value::Null).map_err(view_calls::failed)
            }
            // The tab of a view is the tab whose identifier is the surface of the view.
            Route::TabModified => view_calls::modified(&call.params)
                .map(|modified| {
                    self.model.set_modified(&call.surface, modified);
                    cx.notify();
                    Value::Null
                })
                .map_err(view_calls::failed),
            // The view reports work in progress, which protects its tab from the memory saver
            // ([memory saver](../../../docs/spec/plugins.md#memory-saver)).
            Route::TabKeep => self
                .model
                .tab_keep(&call.surface, &call.params)
                .map(|()| Value::Null)
                .map_err(view_calls::failed),
            Route::CommandRegister => self
                .register_command(&call)
                .map(|()| Value::Null)
                .map_err(view_calls::failed),
            // The tab of a view is the tab whose identifier is the surface of the view.
            // The tab state store keeps the title of a tab of a plugin with surface.unload, so the call waits for the store.
            Route::TabTitle => match crate::tab_texts::reported(&call.command, &call.params) {
                Ok(title) if self.model.keeps_label(&call.plugin) => {
                    self.stored_call(call, cx, move |model, call| {
                        model
                            .report_tab_title(&call.surface, &call.plugin, title)
                            .map_err(view_calls::failed)
                    });
                    return;
                }
                Ok(title) => {
                    self.model.set_tab_label(&call.surface, title);
                    cx.notify();
                    Ok(Value::Null)
                }
                Err(error) => Err(view_calls::failed(error)),
            },
            // The notice calls of a view run the path of core.notices.add, core.notices.progress and core.notices.done
            // ([plugin notices](../../../docs/spec/notifications.md#plugin-notices)).
            Route::TabNotify => {
                let given = self
                    .model
                    .tab_notify(&call.surface, &call.plugin, &call.params);
                cx.notify();
                given.map(Value::from).map_err(view_calls::failed)
            }
            Route::PageNotify => {
                let given = self.model.page_notify(&call.plugin, &call.params);
                cx.notify();
                given.map(Value::from).map_err(view_calls::failed)
            }
            // The tab of a view is the tab whose identifier is the surface of the view.
            Route::TabError => crate::tab_errors::reported(&call.params)
                .map(|error| {
                    self.model.set_tab_error(&call.surface, error);
                    cx.notify();
                    Value::Null
                })
                .map_err(view_calls::failed),
            Route::TabFocus => focus::reported(&call.params)
                .map(|focus| {
                    self.model
                        .take_view_focus(&call.surface, call.generation, focus);
                    cx.notify();
                    Value::Null
                })
                .map_err(view_calls::failed),
            Route::TabDirectory => view_calls::directory(&call.params)
                .map(|directory| {
                    self.model.set_directory(&call.surface, directory);
                    Value::Null
                })
                .map_err(view_calls::failed),
            Route::Data => match self.data_call(&call, cx) {
                Ok(Some(answer)) => Ok(answer),
                Ok(None) => return,
                Err(error) => Err(view_calls::failed(error)),
            },
            Route::Native => match self.native_call(&call, cx) {
                Ok(()) => return,
                Err(error) => Err(view_calls::failed(error)),
            },
            // The data files of the plugin of the view run in their own order, so the host receives the calls of a view in the order of
            // the view ([data files](../../../docs/spec/native-surfaces.md#data-files)).
            Route::DataFile => {
                match view_calls::data_file(&call, self.model.keeps_tab_files(&call)) {
                    Ok((name, argument)) => {
                        let call = call.clone();
                        // A tab file call runs in the order of the folders of the tab files, after the move of the folder of a placed
                        // modal to its tab.
                        let order = match argument["tab"] == true {
                            true => crate::tab_files::ORDER,
                            false => DATA_FILE_ORDER,
                        };
                        self.call_in_order(
                            order,
                            &format!("view call {name}"),
                            move |calls| calls(name, argument),
                            move |model, taken| {
                                model
                                    .view_replies
                                    .push((call, taken.map_err(view_calls::failed)));
                                Ok(())
                            },
                            cx,
                        );
                        return;
                    }
                    Err(error) => Err(view_calls::failed(error)),
                }
            }
            Route::NativeOn => {
                let kind = self.model.surface_kind(&call.surface);
                view_calls::native_on(&call.params, kind)
                    .map(|()| {
                        // default: native_on accepts only a text name, so the empty name is not reached.
                        match call.params["name"].as_str().unwrap_or_default() {
                            // ui.on subscribes to the events of the plugin UI protocol, so their call registers nothing.
                            name if view_calls::SPEC_EVENTS.contains(&name) => {}
                            view_calls::REQUEST_EVENT => {
                                self.request_watches
                                    .insert((call.surface.clone(), call.generation));
                            }
                            crate::group_choices::CHOICE_EVENT => {
                                self.choice_watches
                                    .insert((call.surface.clone(), call.generation));
                            }
                            event => self.view_regions.subscribe(&call, event),
                        }
                        Value::Null
                    })
                    .map_err(view_calls::failed)
            }
            Route::StatusWatch => match self.status_watch(&call) {
                Ok(()) => {
                    self.send_view_reply(&call, &Ok(Value::Null), cx);
                    self.follow_statuses(cx);
                    return;
                }
                Err(error) => {
                    // default: a call that names no status watch records its error at the surface without a name.
                    let name = status_watches::name(&call.command, &call.params).unwrap_or("");
                    self.model
                        .record_error(&format!("surface {} status {name}", call.surface), &error);
                    Err(view_calls::failed(error))
                }
            },
            Route::StatusUnwatch => self
                .status_unwatch(&call)
                .map(|()| {
                    cx.notify();
                    Value::Null
                })
                .map_err(view_calls::failed),
            Route::DataOn => self
                .data_on(&call)
                .map(|()| Value::Null)
                .map_err(view_calls::failed),
            Route::State => {
                self.state_call(call, cx);
                return;
            }
            // The point of a right click is in the coordinates of the view, which the applied frame of the surface moves into the window.
            Route::SurfaceMenu => view_calls::menu_point(&call.params)
                .and_then(|(x, y)| {
                    let (left, top) = view_exposure::applied_origin(&self.held, &call.surface)
                        .map_err(|error| format!("view call surface.menu {error}"))?;
                    self.surface_menu(&call.surface, (x + left, y + top))
                })
                .map(|opened| {
                    cx.notify();
                    Value::Bool(opened)
                })
                .map_err(view_calls::failed),
            Route::TextSizeRead => self
                .view_text_size(&call, false)
                .map(|scale| json!(scale))
                .map_err(view_calls::failed),
            Route::TextSizeOn => self
                .view_text_size(&call, true)
                .map(|_| Value::Null)
                .map_err(view_calls::failed),
            Route::HostCall => match view_host_calls::host_call(&call) {
                Ok((name, argument)) => {
                    self.view_host_call(call, name, argument, cx);
                    return;
                }
                Err(error) => Err(view_calls::failed(error)),
            },
            Route::SidecarSend => match view_sidecars::send_request(&self.model, &call) {
                Ok(request) => {
                    self.then_in_order(
                        view_sidecars::SIDECAR_ORDER,
                        move |calls| calls("viewSidecarSend", request),
                        move |shell, sent, cx| {
                            shell.send_view_reply(&call, &sent.map_err(view_calls::failed), cx)
                        },
                        cx,
                    );
                    return;
                }
                Err(error) => Err(view_calls::failed(error)),
            },
            Route::CommandRun => match self.command_run(&call, cx) {
                Ok(()) => return,
                Err(error) => Err(view_calls::failed(error)),
            },
            // The view reports the footer text of its tab, or removes it with null.
            Route::TabFooter => crate::tab_texts::reported(&call.command, &call.params)
                .map(|text| {
                    self.model.set_tab_footer(&call.surface, text);
                    cx.notify();
                    Value::Null
                })
                .map_err(view_calls::failed),
            Route::NoticeReport => self
                .model
                .notice_report(&call.command, &call.params)
                .map(|()| {
                    cx.notify();
                    Value::Null
                })
                .map_err(view_calls::failed),
            Route::SettingsRead => Ok(self.model.view_settings(&call.plugin)),
            // The view follows the values that it would read now, so the first event is the first change.
            Route::SettingsOn => {
                let values = self.model.view_settings(&call.plugin);
                self.view_follows.settings.insert(
                    call.surface.clone(),
                    view_runtime::Follow {
                        generation: call.generation,
                        plugin: call.plugin.clone(),
                        sent: Some(values),
                    },
                );
                Ok(Value::Null)
            }
            Route::LogLevelsOn => {
                self.view_follows
                    .follow_levels(&call.surface, call.generation, &call.plugin);
                Ok(Value::Null)
            }
            Route::ShortcutsRead => Ok(view_runtime::shortcuts(declarations().shortcuts())),
            Route::Contributions => self
                .model
                .view_contributions(&call.plugin, &call.params)
                .map_err(view_calls::failed),
            Route::ContributionsFail => self
                .model
                .fail_contribution(&call.plugin, &call.params)
                .map(|()| {
                    cx.notify();
                    Value::Null
                })
                .map_err(view_calls::failed),
            // The view shows the error on its own page, so the window records it and shows nothing.
            Route::Error => view_runtime::error_line(&call.params)
                .map(|(place, text)| {
                    self.model
                        .record_error(&format!("surface {} {place}", call.surface), text);
                    cx.notify();
                    Value::Null
                })
                .map_err(view_calls::failed),
            // The host routes the messages of the session to the view and posts them itself.
            Route::SidecarOn => match self.view_sidecars.route(&self.model, &call) {
                Ok(None) => Ok(Value::Null),
                Ok(Some(route)) => {
                    self.then_in_order(
                        view_calls::ORDER,
                        move |calls| calls("viewSidecarRoute", route),
                        move |shell, routed, cx| {
                            let answer = routed.map(|_| Value::Null).map_err(|error| {
                                shell.view_sidecars.unroute(&call);
                                view_calls::failed(error)
                            });
                            shell.send_view_reply(&call, &answer, cx);
                        },
                        cx,
                    );
                    return;
                }
                Err(error) => Err(view_calls::failed(error)),
            },
            Route::SidecarOnFailure => self
                .view_sidecars
                .follow_failures(&call)
                .map(|()| Value::Null)
                .map_err(view_calls::failed),
            Route::SessionWatch | Route::SessionUnwatch => {
                let changed = match call.command.as_str() {
                    "runtime.session.watch" => self.view_sidecars.watch(&self.model, &call),
                    _ => self.view_sidecars.unwatch(&self.model, &call),
                };
                match changed {
                    Ok(None) => Ok(Value::Null),
                    Ok(Some(screen)) => {
                        self.send_screen(screen, Some(call), cx);
                        return;
                    }
                    Err(error) => Err(view_calls::failed(error)),
                }
            }
            Route::Files => match view_sidecars::files_request(&call) {
                Ok((host, request)) => {
                    self.then_in_order(
                        view_sidecars::FILES_ORDER,
                        move |calls| calls(host, request),
                        move |shell, replied, cx| {
                            let answer = match host {
                                "filesWatch" => {
                                    replied.and_then(|reply| view_sidecars::watched(&reply))
                                }
                                _ => replied.map(|_| Value::Null),
                            };
                            shell.send_view_reply(&call, &answer.map_err(view_calls::failed), cx);
                        },
                        cx,
                    );
                    return;
                }
                Err(error) => Err(view_calls::failed(error)),
            },
            // The open call waits for the close of the dialog, which answers it ([dialogs](crate::dialogs)).
            Route::DialogOpen => match self.model.open_dialog(&call) {
                Ok(()) => {
                    cx.notify();
                    return;
                }
                Err(error) => Err(view_calls::failed(error)),
            },
            Route::CompositionDeclaration => {
                view_regions::declaration(&self.held, &call.surface).map_err(view_calls::failed)
            }
            // The host places the snapshot in the order of the calls of the views, so the revisions arrive in their order.
            // A view whose surface a placement leaves out or left out places nothing, because the host removes its composition
            // with the place ([region lifetime](../../../docs/spec/native-surfaces.md#region-lifetime)).
            Route::CompositionPlace if self.view_regions.composition_paused(&call.surface) => {
                Ok(Value::Null)
            }
            Route::CompositionPlace => match self.view_regions.place(&call) {
                Ok(place) => {
                    self.then_in_order(
                        view_calls::ORDER,
                        move |calls| calls("compositionPlace", place),
                        move |shell, placed, cx| {
                            shell.send_view_reply(&call, &placed.map_err(view_calls::failed), cx)
                        },
                        cx,
                    );
                    return;
                }
                Err(error) => Err(view_calls::failed(error)),
            },
            // The close replies before the open call, as the dialog view ends after its close.
            Route::DialogClose => match self.model.close_dialog(&call) {
                Ok(open) => {
                    self.send_view_reply(&call, &Ok(Value::Null), cx);
                    // The close of a modal answers no open call, because nothing waits for it.
                    if let Some((open, result)) = open {
                        self.send_view_reply(&open, &Ok(result), cx);
                    }
                    cx.notify();
                    return;
                }
                Err(error) => Err(view_calls::failed(error)),
            },
            // A report records the failure of the composition and shows nothing, as the page records it.
            Route::CompositionReport => view_regions::report(&call.params)
                .map(|(place, text)| {
                    self.model.record_error(&place, &text);
                    Value::Null
                })
                .map_err(view_calls::failed),
            // The host runs the operations of the regions in the order of the calls of the views.
            Route::Region => match view_regions::request(&call) {
                // The first attach of a region of a tab passes the session that the file of the tab stores, once, and a region that
                // refuses it attaches again without it ([tab sessions](crate::tab_sessions)).
                Ok(view_regions::Request { region, .. }) if call.command == "document.attach" => {
                    let stored = self.tab_sessions.stored.clone();
                    let surface = call.surface.clone();
                    let document = region.clone();
                    self.then_in_order(
                        view_calls::ORDER,
                        move |calls| tab_sessions::attach(&stored, calls, &surface, &document),
                        move |shell, attached, cx| {
                            // A file that does not read is written to the log and not shown, and the region attaches without a
                            // session ([memory saver](../../../docs/spec/plugins.md#memory-saver)).
                            if let Some(unread) = &attached.unread {
                                shell.model.record_error(
                                    "memory saver",
                                    &format!("tab {}: session read failed: {unread}", call.surface),
                                );
                            }
                            if let Some(refused) = &attached.refused {
                                shell.model.restore_refused(&call.surface, refused);
                            }
                            let history = attached.history;
                            let answer = attached
                                .reply
                                .and_then(|reply| {
                                    shell.view_regions.answered(&call, &region, reply)
                                })
                                .map(|_| json!({"history": history}));
                            shell.send_view_reply(&call, &answer.map_err(view_calls::failed), cx);
                            cx.notify();
                        },
                        cx,
                    );
                    return;
                }
                // The host closed the regions of a surface that a placement it took left out, so a detach or an unsubscribe of its
                // view closes nothing and answers null ([region lifetime](../../../docs/spec/native-surfaces.md#region-lifetime)).
                Ok(view_regions::Request { host, .. })
                    if view_regions::CLOSERS.contains(&host)
                        && self.view_regions.released(&call.surface) =>
                {
                    Ok(Value::Null)
                }
                Ok(view_regions::Request {
                    host,
                    argument,
                    region,
                }) => {
                    self.then_in_order(
                        view_calls::ORDER,
                        move |calls| calls(host, argument),
                        move |shell, replied, cx| {
                            let answer = replied.and_then(|reply| {
                                shell.view_regions.answered(&call, &region, reply)
                            });
                            shell.send_view_reply(&call, &answer.map_err(view_calls::failed), cx)
                        },
                        cx,
                    );
                    return;
                }
                Err(error) => Err(view_calls::failed(error)),
            },
            Route::Refused(error) => Err(view_calls::failed(error)),
            // The spec calls were served above, before the refusals of a surface kind.
            Route::Spec => unreachable!("the spec host serves {} above", call.command),
        };
        self.send_view_reply(&call, &answer, cx);
    }

    /// send_screen sends the watch request of screen to the sidecar of its session in the order of the sidecar sends and answers call,
    /// the call `runtime.session.watch` or `runtime.session.unwatch` that made it, or None for the end of a view: a watch answers the
    /// reply of the sidecar and holds no watch after an error, and an unwatch answers null and shows the error of the reply
    /// ([owned sessions](../../../docs/spec/plugins.md#owned-sessions)).
    fn send_screen(
        &mut self,
        screen: view_sidecars::Screen,
        call: Option<Call>,
        cx: &mut Context<Self>,
    ) {
        let send = screen.send.clone();
        self.then_in_order(
            view_sidecars::SIDECAR_ORDER,
            move |calls| send.send(calls),
            move |shell, sent, cx| {
                if sent.listened {
                    shell
                        .model
                        .sessions
                        .listened
                        .insert((screen.send.sidecar.clone(), screen.send.owner.clone()));
                }
                let answer = sent.reply.and_then(|reply| {
                    view_sidecars::watching(&reply, &screen.session, screen.enabled)
                });
                match call {
                    Some(call) if screen.enabled => {
                        if answer.is_err() {
                            shell.view_sidecars.unwatched(&call, &screen.session);
                        }
                        let answer = answer.map(|()| Value::Null).map_err(view_calls::failed);
                        shell.send_view_reply(&call, &answer, cx);
                    }
                    call => {
                        if let Err(error) = answer {
                            shell
                                .model
                                .fail(&format!("runtime.session.watch {}", screen.session), error);
                            cx.notify();
                        }
                        if let Some(call) = call {
                            shell.send_view_reply(&call, &Ok(Value::Null), cx);
                        }
                    }
                }
            },
            cx,
        );
    }

    /// release_screens sends the watch requests that released, the screen watches that the end of views released, give, and shows
    /// the error of a request that could not be built.
    fn release_screens(
        &mut self,
        released: Result<Vec<view_sidecars::Screen>, String>,
        cx: &mut Context<Self>,
    ) {
        match released {
            Ok(released) => {
                for screen in released {
                    self.send_screen(screen, None, cx);
                }
            }
            Err(error) => {
                self.model.fail("runtime.session.watch", error);
                cx.notify();
            }
        }
    }

    /// deliver_screen sends `session.screen {session}` to view through `viewEvent`, one event at a time: a change during a delivery is
    /// delivered once after it, so the last read after the last event reads the last screen
    /// ([owned session messages](../../../docs/spec/persistent-services.md#owned-session-messages)).
    fn deliver_screen(
        &mut self,
        view: view_sidecars::View,
        session: String,
        cx: &mut Context<Self>,
    ) {
        if !self.view_sidecars.deliver(&view, &session) {
            return;
        }
        let event = json!({"surface": view.0.clone(), "generation": view.1, "event": "session.screen",
            "data": {"session": session.clone()}});
        self.then_in_order(
            view_calls::ORDER,
            move |calls| calls("viewEvent", event),
            move |shell, sent, cx| {
                if let Err(error) = sent {
                    shell.model.fail("view event session.screen", error);
                    cx.notify();
                }
                if shell.view_sidecars.delivered(&view, &session) {
                    shell.deliver_screen(view, session, cx);
                }
            },
            cx,
        );
    }

    /// state_call answers the view call `tab.state.*` or `overlay.state.*` of call from the tab state store of the window: a call
    /// before the store is open waits, in the order of the store, for the read that the start of the window made
    /// ([open_tab_states](Self::open_tab_states)), so a read at the start of a view answers the stored value and the window reads the
    /// store once ([memory saver](../../../docs/spec/plugins.md#memory-saver),
    /// [overlay state](../../../docs/spec/plugins.md#overlay-state)). A store that the read at the start did not open is read again;
    /// a store that fails to open answers the call with its error and shows it.
    fn state_call(&mut self, call: Call, cx: &mut Context<Self>) {
        self.stored_call(call, cx, |model, call| {
            match call.command.starts_with("tab.") {
                true => model.tab_state(&call.surface, &call.plugin, &call.command, &call.params),
                false => model.overlay_state(&call.surface, &call.command, &call.params),
            }
            .map_err(view_calls::failed)
        });
    }

    /// stored_call answers the view call call with answer on the open tab state store of the window: a call before the store is
    /// open waits, in the order of the store, for the read that the start of the window made
    /// ([open_tab_states](Self::open_tab_states)), so the window reads the store once. A store that the read at the start did not
    /// open is read again, `workspace {kind: "tabState"}`; a store that fails to open answers the call with its error and shows it.
    fn stored_call(
        &mut self,
        call: Call,
        cx: &mut Context<Self>,
        answer: impl FnOnce(&mut Model, &Call) -> Result<Value, Refusal> + 'static,
    ) {
        if self.model.tab_states.is_open() {
            self.stored_call_open(call, cx, answer);
            return;
        }
        self.then_in_order(
            tab_state::ORDER,
            |_| (),
            move |shell, (), cx| shell.stored_call_open(call, cx, answer),
            cx,
        );
    }

    /// stored_call_open answers call with answer on the open tab state store, and reads the store first when it is not open
    /// ([stored_call](Self::stored_call)).
    fn stored_call_open(
        &mut self,
        call: Call,
        cx: &mut Context<Self>,
        answer: impl FnOnce(&mut Model, &Call) -> Result<Value, Refusal> + 'static,
    ) {
        if self.model.tab_states.is_open() {
            let answered = answer(&mut self.model, &call);
            self.send_view_reply(&call, &answered, cx);
            cx.notify();
            return;
        }
        self.call_in_order(
            tab_state::ORDER,
            "tab state",
            |calls| calls("workspace", json!({"kind": "tabState"})),
            move |model, read| {
                let opened = match model.tab_states.is_open() {
                    true => Ok(()),
                    false => read.and_then(|document| model.tab_states.open(&document)),
                };
                model.reconcile_tab_states();
                let answered = match &opened {
                    Ok(()) => answer(model, &call),
                    Err(error) => Err(view_calls::failed(error.clone())),
                };
                model.view_replies.push((call, answered));
                opened
            },
            cx,
        );
    }

    /// store_tab_states writes the entries of the tab state store that changed, one second after the first change that no write
    /// took yet, so the writes of one entry come at most once per second and each change is stored within one second; each put is
    /// the event `workbench.tab.state.stored` ([memory saver](../../../docs/spec/plugins.md#memory-saver)). The delay is a timer,
    /// because the passing of time has no event source.
    fn store_tab_states(&mut self, cx: &mut Context<Self>) {
        if self.tab_state_delay.is_some() || !self.model.tab_states.has_pending() {
            return;
        }
        self.tab_state_delay = Some(cx.spawn(async move |shell, cx| {
            cx.background_executor().timer(tab_state::DELAY).await;
            shell
                .update(cx, |shell, cx| shell.flush_tab_states(cx))
                // default: an update fails only for a shell that ended, whose window closed before the delay ended.
                .unwrap_or_default();
        }));
    }

    /// drive_toasts gives the shown toasts their deadlines and runs a timer to the first deadline that ends, which closes its toast and
    /// draws the window again; the timer is kept while that end does not move. The deadline is a timer, because the passing of time has
    /// no event source ([toasts](../../../docs/spec/notifications.md#toasts)).
    fn drive_toasts(&mut self, cx: &mut Context<Self>) {
        let now = Instant::now();
        self.model.sync_toast_deadlines(now);
        // The timers of the success and info toasts, of the status lines and of the undo toast of the settings tab run on the clock
        // of the model ([places](../../../docs/spec/notifications.md#places)).
        let timers = self
            .model
            .next_timer_end()
            .map(|remaining| Duration::from_millis(remaining.unsigned_abs()));
        let wait = match (self.model.next_toast_expiry(now), timers) {
            (Some(deadline), Some(timer)) => Some(deadline.min(timer)),
            (deadline, timer) => deadline.or(timer),
        };
        let Some(wait) = wait else {
            self.toast_expiry = None;
            return;
        };
        let end = now + wait;
        if self.toast_expiry.as_ref().is_some_and(|(at, _)| {
            at.duration_since(end).as_millis() == 0 && end.duration_since(*at).as_millis() == 0
        }) {
            return;
        }
        let task = cx.spawn(async move |shell, cx| {
            cx.background_executor().timer(wait).await;
            shell
                .update(cx, |shell, cx| {
                    shell.toast_expiry = None;
                    let expired = shell.model.expire_toasts(Instant::now());
                    if shell.model.end_timers() || expired {
                        cx.notify();
                    }
                })
                // default: an update fails only for a shell that ended, whose window closed before the deadline ended.
                .unwrap_or_default();
        });
        self.toast_expiry = Some((end, task));
    }

    /// point_toast records that the pointer is on the toast id while on holds and that it left the toast otherwise, and draws the
    /// window again, whose frame holds the toast ([hold_toasts](Shell::hold_toasts)).
    pub fn point_toast(&mut self, id: &str, on: bool, cx: &mut Context<Self>) {
        if self.toast_pointer.iter().any(|item| item == id) == on {
            return;
        }
        match on {
            true => self.toast_pointer.push(id.to_string()),
            false => self.toast_pointer.retain(|item| item != id),
        }
        cx.notify();
    }

    /// hold_toasts gives each shown toast its focus handle and stands the deadline of a toast while the pointer is on it or the
    /// keyboard focus is in it, and runs it on when both left, as the page holds a toast by `:hover` and `:focus-within` and mygo by
    /// `Hovered() || FocusWithin()` ([toasts](../../../docs/spec/notifications.md#toasts)). The focus of the last frame tells whether
    /// the focus is in a toast, as the element of the toast tracked its handle there.
    fn hold_toasts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let now = Instant::now();
        let shown: Vec<String> = self
            .model
            .toasts()
            .iter()
            .map(|toast| toast.id.clone())
            .collect();
        self.toast_pointer.retain(|id| shown.contains(id));
        let mut focus = HashMap::with_capacity(shown.len());
        for id in shown {
            let name = SharedString::from(format!("toast-focus/{id}")).into();
            let handle = part_focus_handle(name, false, window, cx);
            let held = self.toast_pointer.contains(&id) || handle.contains_focused(window, cx);
            self.model.hold_toast(&id, held, now);
            self.model.hold_notice(&id, NoticePlace::Toast, held);
            focus.insert(id, handle);
        }
        self.toast_focus = focus;
        // The card status lines hold their notices; no sidebar draws a status line.
        let lines: Vec<String> = self
            .model
            .notices
            .lines
            .iter()
            .map(|line| line.id.clone())
            .collect();
        self.line_pointer.retain(|id| lines.contains(id));
        let mut focus = HashMap::with_capacity(lines.len());
        for id in lines {
            let name = SharedString::from(format!("line-focus/{id}")).into();
            let handle = part_focus_handle(name, false, window, cx);
            let held = self.line_pointer.contains(&id) || handle.contains_focused(window, cx);
            self.model.hold_notice(&id, NoticePlace::Line, held);
            focus.insert(id, handle);
        }
        self.line_focus = focus;
        // A place that is no longer drawn holds its notice no more, as the page releases the hold of an element that it removes.
        let released: Vec<(String, NoticePlace)> = self
            .model
            .notices
            .timers
            .iter()
            .flat_map(|(id, timer)| timer.holders.iter().map(move |place| (id.clone(), *place)))
            .filter(|(id, place)| match place {
                NoticePlace::Toast => !self.toast_focus.contains_key(id),
                NoticePlace::Line => !self.line_focus.contains_key(id),
            })
            .collect();
        for (id, place) in released {
            self.model.hold_notice(&id, place, false);
        }
    }

    /// point_line records that the pointer is on the status line of the notice id while on holds and that it left the line otherwise,
    /// and draws the window again, whose frame holds the notice ([hold_toasts](Shell::hold_toasts)).
    pub fn point_line(&mut self, id: &str, on: bool, cx: &mut Context<Self>) {
        if self.line_pointer.iter().any(|item| item == id) == on {
            return;
        }
        match on {
            true => self.line_pointer.push(id.to_string()),
            false => self.line_pointer.retain(|item| item != id),
        }
        cx.notify();
    }

    /// toast_focus returns the focus handle of the shown toast id, which its element tracks.
    pub fn toast_focus(&self, id: &str) -> Option<&FocusHandle> {
        self.toast_focus.get(id)
    }

    /// send_tab_files sends the operations of the folders of the tab files that the model queued, in their order and in the order of
    /// the tab file calls of the views ([tab files](crate::tab_files)): a reconcile and a drop list the folders first and remove those
    /// that they name, a modal removes or moves its folder. A failure shows its error at the place `tab files`.
    fn send_tab_files(&mut self, cx: &mut Context<Self>) {
        for operation in self.model.tab_files.take_pending() {
            match operation {
                crate::tab_files::Operation::Reconcile
                | crate::tab_files::Operation::Dropped(_) => {
                    self.call_in_order(
                        crate::tab_files::ORDER,
                        "tab files",
                        |calls| {
                            calls("workspace", json!({"kind": "tabFiles"}))
                                .and_then(|answer| crate::tab_files::listed(&answer))
                        },
                        move |model, listed| {
                            let listed = listed?;
                            let removed = match &operation {
                                crate::tab_files::Operation::Dropped(tabs) => {
                                    crate::tab_files::dropped(&listed, tabs)
                                }
                                _ => model.orphan_tab_files(&listed)?,
                            };
                            model.tab_files_removals(removed);
                            Ok(())
                        },
                        cx,
                    );
                }
                crate::tab_files::Operation::Remove(surface) => {
                    self.call_in_order(
                        crate::tab_files::ORDER,
                        "tab files",
                        move |calls| calls("workspace", crate::tab_files::remove_call(&surface)),
                        |_, removed| removed.map(|_| ()),
                        cx,
                    );
                }
                crate::tab_files::Operation::Move { from, to } => {
                    self.call_in_order(
                        crate::tab_files::ORDER,
                        "tab files",
                        move |calls| {
                            calls(
                                "workspace",
                                json!({"kind": "tabFilesMove", "tab": from, "to": to}),
                            )
                        },
                        |_, moved| moved.map(|_| ()),
                        cx,
                    );
                }
            }
        }
    }

    /// flush_tab_states writes each entry of the tab state store that changed at once, in the order of the writes of the store,
    /// and ends the delay of the next write. The close of the window and `core.projects.flush`, which a reload of the page runs,
    /// flush the store, so no change waits for a delay that the close or the reload ends.
    fn flush_tab_states(&mut self, cx: &mut Context<Self>) {
        self.tab_state_delay = None;
        for (tab, entry) in self.model.tab_states.take_pending() {
            let request = json!({"kind": "tabStatePut", "tab": tab, "entry": entry});
            self.call_in_order(
                tab_state::ORDER,
                "tab state",
                move |calls| calls("workspace", request),
                move |model, put| {
                    let bytes = put?
                        .as_u64()
                        .ok_or_else(|| format!("tabStatePut of {tab} answered no size"))?;
                    model.record_tab_state_stored(&tab, bytes);
                    Ok(())
                },
                cx,
            );
        }
    }

    /// native_call answers the view call `runtime.native.call` of call ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces),
    /// view exposure): `registered` registers an entry of the view, `exposureReply` passes the reply of the view to a request that the
    /// host forwarded to it, and `changed` passes a value of a status that the view registered to the watches of its surface; the
    /// view is answered null when the host takes the call.
    fn native_call(&mut self, call: &Call, cx: &mut Context<Self>) -> Result<(), String> {
        let (name, argument) = match view_calls::native(call)? {
            Native::Registered => return self.register_entry(call, cx),
            Native::Reply(reply) => ("exposureReply", reply),
            Native::Changed {
                name,
                value,
                version,
            } => {
                // A service sends the value of a status of a spec surface of its plugin with that surface.
                let watched = view_calls::changed_surface(
                    call,
                    self.model.surface_kind(&call.surface),
                    |surface| self.model.is_spec_surface(&call.plugin, surface),
                )?;
                let taken = self.status_watches.take(&watched, &name, &value, version);
                // A status that declares activity on the surface of a tab gives the activity of the tab
                // ([activity of a tab](../../../docs/spec/activity.md#activity-of-a-tab)).
                if taken.views {
                    if self
                        .activity_follows
                        .contains(&(watched.clone(), name.clone()))
                    {
                        self.activity_status(&watched, &name, &value, cx);
                    }
                    self.follow_statuses(cx);
                }
                if !taken.client {
                    self.send_view_reply(call, &Ok(Value::Null), cx);
                    return Ok(());
                }
                (
                    "exposureChanged",
                    view_calls::changed(&watched, &name, &value),
                )
            }
        };
        let call = call.clone();
        self.call_in_order(
            requests::ORDER,
            &format!("view call {name}"),
            move |calls| calls(name, argument),
            move |model, taken| {
                let answer = taken.map(|_| Value::Null).map_err(view_calls::failed);
                model.view_replies.push((call, answer));
                Ok(())
            },
            cx,
        );
        Ok(())
    }

    /// forward_request forwards request, a request of the exposure for an entry that the view of surface registered, to that view
    /// through the host call `exposureForward`, and answers the request with the reply of the view. The forward runs outside the
    /// orders of the host calls, because it waits for the reply of the view, which the view sends through the host calls of the
    /// window ([relay](../../../docs/spec/exposure.md#relay)). The rectangle that a view answers to `element.rect` is in the
    /// coordinates of its document, and the shell adds the applied origin of the view when the answer arrives
    /// ([methods](../../../docs/spec/exposure.md#methods)).
    fn forward_request(
        &mut self,
        request: requests::Request,
        surface: &str,
        cx: &mut Context<Self>,
    ) {
        // A status of a spec surface is answered by the service that registered it there
        // ([plugin UI](../../../docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface)).
        let service = request
            .method
            .starts_with("status.")
            .then(|| request.params["name"].as_str())
            .flatten()
            .and_then(|name| self.model.served_by(surface, name));
        let argument = match &service {
            Some(service) => view_exposure::forward_served(
                service,
                surface,
                request.id,
                &request.method,
                &request.params,
            ),
            None => view_exposure::forward(surface, request.id, &request.method, &request.params),
        };
        let calls = self.calls.clone();
        let surface = surface.to_string();
        cx.spawn(async move |shell, cx| {
            let answer = cx
                .background_executor()
                .spawn(async move { calls("exposureForward", argument) })
                .await;
            shell
                .update(cx, |shell, cx| {
                    let mut answer = view_exposure::forwarded(answer);
                    if request.method == "status.watch"
                        && answer.is_err()
                        && let Some(name) = request.params["name"].as_str()
                    {
                        shell
                            .status_watches
                            .clients
                            .remove(&(surface.clone(), name.to_string()));
                    }
                    if request.method == "element.rect"
                        && let Ok(rect) = answer
                    {
                        answer = view_exposure::applied_origin(&shell.held, &surface)
                            .and_then(|origin| view_exposure::in_window(rect, origin))
                            .map_err(|message| Refusal {
                                code: registry::FAILED,
                                message,
                            });
                    }
                    shell.send_reply(request.id, &answer, cx)
                })
                // default: an update fails only for a shell that ended, whose window closed, and the close of the window ends the
                // request on the host.
                .unwrap_or_default();
        })
        .detach();
    }

    /// deliver_request delivers request, which the host forwarded to the view of surface, to that view. A request `command.run` of
    /// a command that the view registered with `runtime.command.register` goes to the view as `viewRequest`, and the reply of the
    /// view answers it through `exposureReply` with the surface ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces),
    /// view exposure). Every other request goes through the host call `viewEvent` with the event `exposure-request` and
    /// `{id, surface, served?, method, params}` while the view subscribed to the event, and is refused through `exposureReply` with the
    /// surface while the view did not, so the request ends with that refusal.
    fn deliver_request(
        &mut self,
        request: requests::Request,
        surface: String,
        cx: &mut Context<Self>,
    ) {
        if let Some(refusal) = self.inert_refusal(&request, &surface) {
            let reply = view_exposure::reply(request.id, &surface, &Err(refusal));
            self.call_in_order(
                view_calls::ORDER,
                "exposure request",
                move |calls| calls("exposureReply", reply),
                |_, sent| sent.map(drop),
                cx,
            );
            return;
        }
        let name = request.params["name"].as_str();
        if request.method == "command.run"
            && let Some(name) = name.filter(|name| view_commands::delivered(name))
            && self.model.registrations.iter().any(|entry| {
                entry.surface == surface && entry.kind == "command" && entry.name == name
            })
        {
            let id = request.id;
            let replied = surface.clone();
            self.run_view_request(
                request,
                &surface,
                move |shell, answer, cx| {
                    let reply = view_exposure::reply(id, &replied, &answer);
                    shell.call_in_order(
                        view_calls::ORDER,
                        "exposure request",
                        move |calls| calls("exposureReply", reply),
                        |_, sent| sent.map(drop),
                        cx,
                    );
                },
                cx,
            );
            return;
        }
        let subscribed = self
            .request_watches
            .iter()
            .filter(|(watched, _)| *watched == surface)
            .map(|(_, generation)| *generation)
            .max();
        let (name, argument) = match subscribed {
            Some(generation) => {
                let mut data = json!({"id": request.id, "surface": surface, "method": request.method, "params": request.params});
                if let Some(served) = &request.served {
                    data["served"] = json!(served);
                }
                (
                    "viewEvent",
                    json!({"surface": surface, "generation": generation, "event": view_calls::REQUEST_EVENT, "data": data}),
                )
            }
            None => (
                "exposureReply",
                view_exposure::refusal(
                    request.id,
                    &surface,
                    &format!(
                        "the view of surface {surface} has not subscribed to {}",
                        view_calls::REQUEST_EVENT
                    ),
                ),
            ),
        };
        self.call_in_order(
            view_calls::ORDER,
            "exposure request",
            move |calls| calls(name, argument),
            |_, sent| sent.map(drop),
            cx,
        );
    }

    /// register_entry answers the view call `runtime.native.call {name: "registered", payload: {kind, name}}` of call: it checks the
    /// entry against the declarations of the start values of the view, passes it to the host with `exposureRegister`, records it when
    /// the host takes it and answers null; an entry that the view registered before is answered null at once
    /// ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces), view exposure).
    fn register_entry(&mut self, call: &Call, cx: &mut Context<Self>) -> Result<(), String> {
        let plugin = self
            .model
            .plugins
            .iter()
            .find(|plugin| plugin.id == call.plugin)
            .ok_or_else(|| format!("unknown plugin {}", call.plugin))?;
        let kind_of_surface = self.model.surface_kind(&call.surface);
        let mut registration =
            view_calls::registration(call, kind_of_surface, &placement::declarations_of(plugin)?)?;
        // A service registers a status that its plugin keeps per spec surface on that surface; the host records it with the view of
        // the service, which has the view ([plugin UI](../../../docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface)).
        let host_surface = registration.surface.clone();
        let served = view_calls::status_surface(call, kind_of_surface, |surface| {
            self.model.is_spec_surface(&call.plugin, surface)
        })?;
        if let Some(spec) = &served {
            registration.surface = spec.clone();
        }
        if self.model.registrations.contains(&registration) {
            self.send_view_reply(call, &Ok(Value::Null), cx);
            return Ok(());
        }
        let mut request =
            json!({"surface": host_surface, "kind": registration.kind, "name": registration.name});
        let served = served.map(|spec| {
            request["served"] = json!(spec);
            (spec, host_surface, registration.name.clone())
        });
        let call = call.clone();
        self.call_in_order(
            view_calls::ORDER,
            "view call registered",
            move |calls| calls("exposureRegister", request),
            move |model, taken| {
                let answer = taken.map(|_| {
                    if !model.registrations.contains(&registration) {
                        model.registrations.push(registration);
                    }
                    if let Some(served) = served
                        && !model.served.contains(&served)
                    {
                        model.served.push(served);
                    }
                    Value::Null
                });
                model
                    .view_replies
                    .push((call, answer.map_err(view_calls::failed)));
                Ok(())
            },
            cx,
        );
        Ok(())
    }

    /// run_view_request runs request, an exposure request `command.run` of a command that the view of surface registered, as a request of
    /// that view, and gives the reply of the view to done, which answers the exposure request.
    fn run_view_request(
        &mut self,
        request: requests::Request,
        surface: &str,
        done: impl FnOnce(&mut Shell, Result<Value, Refusal>, &mut Context<Shell>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let params = &request.params;
        let run = view_commands::Request {
            // default: the caller found the name among the commands that the view registered, and a command.run without params
            // runs its command with null.
            command: params["name"].as_str().unwrap_or_default().to_string(),
            // default: a command.run without params runs its command with null.
            params: params.get("params").cloned().unwrap_or(Value::Null),
            caller: params["caller"].clone(),
            cids: params.get("cids").cloned(),
            ui: params.get("ui").cloned(),
        };
        self.request_view(surface, run, done, cx);
    }

    /// request_view delivers request to the view of surface that registered its command, through the host call `viewRequest`, and
    /// gives the answer to done: the reply of the view, which the event `view-reply` carries, the refusal of a view without a ready
    /// document, the failure of the host call, or the end of the view before it replied ([view
    /// commands](../../../docs/spec/native-surfaces.md#view-surfaces)). A surface that registered no such command refuses the request
    /// with 1002. The window numbers the requests that it delivers, because a request comes from the exposure and from the steps of
    /// the workbench alike.
    pub fn request_view(
        &mut self,
        surface: &str,
        request: view_commands::Request,
        done: impl FnOnce(&mut Shell, Result<Value, Refusal>, &mut Context<Shell>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let generation = self
            .model
            .registrations
            .iter()
            .filter(|entry| {
                entry.surface == surface && entry.kind == "command" && entry.name == request.command
            })
            .map(|entry| entry.generation)
            .max();
        let Some(generation) = generation else {
            let refusal = Refusal {
                code: registry::UNREGISTERED,
                message: format!(
                    "surface {surface} has not registered command {}",
                    request.command
                ),
            };
            done(self, Err(refusal), cx);
            return;
        };
        self.view_request_id += 1;
        let id = self.view_request_id;
        let surface = surface.to_string();
        self.view_requests
            .insert((surface.clone(), id), (generation, Box::new(done)));
        // A view registers its commands through runtime.command.register, which keeps its plugin; a registration that the window
        // holds otherwise belongs to a held tab, whose plugin names the view.
        let plugin = self
            .model
            .processes
            .plugin_of(&surface)
            .map(str::to_string)
            .or_else(|| {
                self.model
                    .held_tabs()
                    .iter()
                    .find(|tab| tab["id"] == surface.as_str())
                    .and_then(|tab| tab["plugin"].as_str().map(str::to_string))
            });
        if let Some(plugin) = plugin {
            self.model
                .processes
                .open_call(&surface, id, &plugin, now_ms());
        }
        let argument = view_commands::argument(&surface, generation, id, request);
        self.then_in_order(
            view_calls::ORDER,
            move |calls| calls("viewRequest", argument),
            move |shell, taken, cx| {
                let refusal = match taken {
                    Ok(answer) => view_commands::taken(&surface, &answer),
                    Err(message) => Some(Refusal {
                        code: registry::FAILED,
                        message,
                    }),
                };
                if let Some(refusal) = refusal
                    && let Some((_, done)) = shell.view_requests.remove(&(surface.clone(), id))
                {
                    shell.model.processes.close_call(&surface, id);
                    done(shell, Err(refusal), cx);
                }
            },
            cx,
        );
    }

    /// view_reply takes payload, the event `view-reply` of a view, and gives the answer of the view to the request that it answers;
    /// a reply of another form or to no waiting request shows its error at the place `view reply`.
    pub fn view_reply(&mut self, payload: &Value, cx: &mut Context<Self>) {
        let reply = match view_commands::reply(payload) {
            Ok(reply) => reply,
            Err(error) => {
                self.model.fail("view reply", error);
                cx.notify();
                return;
            }
        };
        match self
            .view_requests
            .remove(&(reply.surface.clone(), reply.id))
        {
            Some((_, done)) => {
                self.model.processes.close_call(&reply.surface, reply.id);
                done(self, reply.answer, cx);
            }
            // A reply to a request that ended is late, a loss of its plugin ([plugin processes](crate::plugin_processes)).
            None if self.model.processes.late_reply(&reply.surface, reply.id) => cx.notify(),
            None => {
                self.model.fail(
                    "view reply",
                    format!("view-reply {payload} answers no waiting request"),
                );
                cx.notify();
            }
        }
    }

    /// view_responsiveness takes payload, the event `view-responsiveness` `{surface, plugin, generation, responsive}` of the host, and
    /// records whether the view answers the responsiveness check in `core.plugin.views`. A notice of a generation older than an entry
    /// of the view is left, and a payload of another form shows its error at the place `view responsiveness`.
    pub fn view_responsiveness(&mut self, payload: &Value, cx: &mut Context<Self>) {
        let (Some(surface), Some(plugin), Some(generation), Some(responsive)) = (
            payload["surface"].as_str(),
            payload["plugin"].as_str(),
            payload["generation"].as_u64(),
            payload["responsive"].as_bool(),
        ) else {
            self.model.fail(
                "view responsiveness",
                format!(
                    "the event view-responsiveness {payload} is not {{surface, plugin, generation, responsive}}"
                ),
            );
            cx.notify();
            return;
        };
        let stale = self
            .model
            .registrations
            .iter()
            .any(|entry| entry.surface == surface && entry.generation > generation);
        if !stale {
            self.model.processes.responsive(surface, plugin, responsive);
        }
        cx.notify();
    }

    /// presentation_abandoned takes payload, the event `view-presentation-abandoned` `{surface}` of the host, and counts the wait for
    /// the presentation of the view that ended without it as a loss of the plugin of the tab of surface in `core.plugin.losses`. A
    /// surface that no held tab names is left, and a payload of another form shows its error at the place `view presentation`.
    pub fn presentation_abandoned(&mut self, payload: &Value, cx: &mut Context<Self>) {
        let Some(surface) = payload["surface"].as_str() else {
            self.model.fail(
                "view presentation",
                format!("the event view-presentation-abandoned {payload} names no surface"),
            );
            cx.notify();
            return;
        };
        let plugin = self
            .model
            .held_tabs()
            .iter()
            .find(|tab| tab["id"] == surface)
            .and_then(|tab| tab["plugin"].as_str().map(str::to_string));
        if let Some(plugin) = plugin {
            self.model.processes.abandoned(&plugin);
        }
        cx.notify();
    }

    /// end_view_requests ends each request of a view that waits for a reply and for which ended returns true, with the refusal of a
    /// view that ended. A request whose surface closed is a lost peer of its plugin in `core.plugin.losses`, and a request whose view
    /// process ended is not ([plugin processes](crate::plugin_processes)).
    fn end_view_requests(
        &mut self,
        ended: impl Fn(&str, u64) -> bool,
        closed: bool,
        cx: &mut Context<Self>,
    ) {
        let keys: Vec<(String, u64)> = self
            .view_requests
            .iter()
            .filter(|((surface, _), (generation, _))| ended(surface, *generation))
            .map(|(key, _)| key.clone())
            .collect();
        for (surface, id) in keys {
            if let Some((_, done)) = self.view_requests.remove(&(surface.clone(), id)) {
                if closed {
                    self.model.processes.peer_lost(&surface, id);
                } else {
                    self.model.processes.close_call(&surface, id);
                }
                done(self, Err(view_commands::ended(&surface, id)), cx);
            }
        }
    }

    /// register_command answers the view call `runtime.command.register` of call: the window keeps the command as an entry of the
    /// view, which the requests of the command reach ([view commands](crate::view_commands)).
    fn register_command(&mut self, call: &Call) -> Result<(), String> {
        let plugin = self
            .model
            .plugins
            .iter()
            .find(|plugin| plugin.id == call.plugin)
            .ok_or_else(|| format!("unknown plugin {}", call.plugin))?;
        let registration =
            view_commands::registration(call, &plugin.exposes, &self.model.registrations)?;
        self.model.registrations.push(registration);
        self.model
            .processes
            .view_plugin(&call.surface, &call.plugin);
        Ok(())
    }

    /// view_ended takes payload, the value of the event `view-process-ended` `{surface, generation}`: the entries and the follows of
    /// the documents of that view up to that generation end, and the restarted view registers them again.
    pub fn view_ended(&mut self, payload: &Value, cx: &mut Context<Self>) {
        let (Some(surface), Some(generation)) =
            (payload["surface"].as_str(), payload["generation"].as_u64())
        else {
            self.model.fail(
                "view process",
                format!("the event view-process-ended {payload} names no surface and generation"),
            );
            cx.notify();
            return;
        };
        self.model
            .registrations
            .retain(|entry| entry.surface != surface || entry.generation > generation);
        // The statuses that the ended service registered on spec surfaces end with it.
        let ended: Vec<(String, String, String)> = self
            .model
            .served
            .iter()
            .filter(|(spec, service, _)| service == surface || spec == surface)
            .cloned()
            .collect();
        self.model.registrations.retain(|entry| {
            !ended.iter().any(|(spec, _, name)| {
                entry.surface == *spec && entry.kind == "status" && entry.name == *name
            })
        });
        self.model.served.retain(|served| !ended.contains(served));
        // The ended page disposed its surface, which ends its protection keep:busy.
        self.model.forget_busy(|busy| busy != surface);
        self.data_watches
            .retain(|(watched, held, _)| watched != surface || *held > generation);
        self.spec_data_watches
            .retain(|(watched, held, _, _)| watched != surface || *held > generation);
        self.request_watches
            .retain(|(watched, held)| watched != surface || *held > generation);
        self.choice_watches
            .retain(|(watched, held)| watched != surface || *held > generation);
        self.status_watches.view_ended(surface, generation);
        self.view_regions.view_ended(surface, generation);
        let released = self
            .view_sidecars
            .forget(&self.model, |held, at| held == surface && at <= generation);
        self.release_screens(released, cx);
        self.view_scales
            .views
            .retain(|held, view| held != surface || view.generation > generation);
        self.view_follows.view_ended(surface, generation);
        self.model.forget_view_focus(surface, generation);
        self.end_view_requests(|held, at| held == surface && at <= generation, false, cx);
        // The end of the opener view ends the open call of its dialog, which removes the dialog
        // ([dialogs](../../../docs/spec/plugins.md#dialogs)).
        self.model.end_dialog(|dialog| {
            dialog.call.surface == surface && dialog.call.generation <= generation
        });
        cx.notify();
    }

    /// start_project returns the id of the project of the start values of the view surface, and refuses a view whose start values
    /// carry no project.
    fn start_project(&self, command: &str, surface: &str) -> Result<String, String> {
        self.held
            .starts
            .get(surface)
            .and_then(|start| start["project"]["id"].as_str())
            .map(str::to_string)
            .ok_or_else(|| format!("view call {command} requires a project"))
    }

    /// call_project returns the start project of the surface of call: for a call of a service for its spec surface, the start project
    /// of that spec surface, which the placement records with the start values of the views (placement::spec_starts)
    /// ([plugin UI](../../../docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface)).
    fn call_project(&self, call: &Call) -> Result<String, String> {
        self.start_project(&call.command, &call.surface)
    }

    /// spec_data_on answers `runtime.data.on {surface, plugin?}` of a service, call being retargeted to the spec surface: the service
    /// follows the project data of that surface, of its plugin or of the dependency that `plugin` names.
    fn spec_data_on(&mut self, call: &Call) -> Result<(), String> {
        let command = &call.command;
        let followed = match call.params.get("plugin") {
            None => None,
            Some(named) => {
                // default: a plugin member that is no text is refused below as the empty plugin.
                let named = named.as_str().unwrap_or_default();
                if named.is_empty() {
                    return Err(format!("view call {command} requires a non-empty plugin"));
                }
                self.model.data_dependency(command, &call.plugin, named)?;
                Some(named.to_string())
            }
        };
        self.call_project(call)?;
        // default: a retargeted call always names its service.
        let service = call.caller.clone().unwrap_or_default();
        self.spec_data_watches
            .insert((service, call.generation, call.surface.clone(), followed));
        Ok(())
    }

    /// data_call answers the view call `runtime.data.get`, `set` or `replace` of call for the project of the start values of its view
    /// ([project data](../../../docs/spec/plugins.md#project-data)): a read answers at once, and a write that the window holds is
    /// stored through the host, in the order of the writes, and answered when the store answers, so it returns None. A replace whose
    /// base differs from the value of the key answers false and writes nothing. A write that the store refuses answers with its reason
    /// and takes the value back out.
    fn data_call(&mut self, call: &Call, cx: &mut Context<Self>) -> Result<Option<Value>, String> {
        let request = project_data::request(&call.command, &call.plugin, &call.params)?;
        let project = self.call_project(call)?;
        let (key, value, answer) = match request {
            DataRequest::Get { key, plugin } => {
                let owner = match plugin {
                    Some(named) => {
                        self.model
                            .data_dependency(&call.command, &call.plugin, &named)?;
                        named
                    }
                    None => call.plugin.clone(),
                };
                return self
                    .model
                    .data_value(&call.command, &project, &owner, &key)
                    .map(Some);
            }
            DataRequest::Set { key, value } => (key, value, Value::Null),
            DataRequest::Replace { key, base, value } => {
                let stands = self
                    .model
                    .data_value(&call.command, &project, &call.plugin, &key)?;
                if !project_data::same(&base, &stands) {
                    return Ok(Some(json!(false)));
                }
                (key, value, json!(true))
            }
        };
        let write = self
            .model
            .data_write(&call.command, &project, &call.plugin, &key, value)?;
        let (request, call) = (write.request.clone(), call.clone());
        self.call_in_order(
            "project-data",
            &call.command.clone(),
            move |calls| calls("workspace", request),
            move |model, stored| {
                model.data_answered(&write);
                let answer = match stored {
                    Ok(_) => {
                        model
                            .data_stored
                            .push((write.project, write.plugin, write.key));
                        Ok(answer)
                    }
                    Err(error) => {
                        model.data_refused(&write);
                        Err(view_calls::failed(error))
                    }
                };
                model.view_replies.push((call, answer));
                Ok(())
            },
            cx,
        );
        Ok(None)
    }

    /// data_on answers the view call `runtime.data.on` of call: the view follows the project data of its plugin, or of the dependency
    /// that `plugin` names, for the project of its start values, and a second call registers nothing. A plugin that is empty, that is
    /// the plugin of the view or that is no dependency of it is refused as a read that names it is.
    fn data_on(&mut self, call: &Call) -> Result<(), String> {
        let command = &call.command;
        let followed = match call.params.get("plugin") {
            None => None,
            Some(named) => {
                // default: a plugin member that is no text is refused below as the empty plugin.
                let named = named.as_str().unwrap_or_default();
                if named.is_empty() {
                    return Err(format!("view call {command} requires a non-empty plugin"));
                }
                self.model.data_dependency(command, &call.plugin, named)?;
                Some(named.to_string())
            }
        };
        self.start_project(command, &call.surface)?;
        self.data_watches
            .insert((call.surface.clone(), call.generation, followed));
        Ok(())
    }

    /// ask_owner sends the event `group-choice` with data to the view of the owner tab owner when that view subscribed to it, to its
    /// latest generation; a view that did not subscribe receives nothing ([owned groups](../../../docs/spec/groups.md#owned-groups)).
    fn ask_owner(&mut self, owner: String, data: Value, cx: &mut Context<Self>) {
        let Some(generation) = self
            .choice_watches
            .iter()
            .filter(|(watched, _)| *watched == owner)
            .map(|(_, generation)| *generation)
            .max()
        else {
            return;
        };
        let event = json!({"surface": owner, "generation": generation, "event": group_choices::CHOICE_EVENT, "data": data});
        self.call_in_order(
            view_calls::ORDER,
            "view event",
            move |calls| calls("viewEvent", event),
            |_, sent| sent.map(drop),
            cx,
        );
    }

    /// send_data_event sends, after the store accepted a write of key of the project data of plugin for project, the event `data`
    /// `{key}` to each view of plugin that follows its project data and the event `data:<plugin>` `{key}` to each view that follows
    /// plugin as a dependency, of the views whose start values carry project.
    fn send_data_event(&mut self, project: &str, plugin: &str, key: &str, cx: &mut Context<Self>) {
        let mut watches: Vec<(String, u64, String)> = self
            .data_watches
            .iter()
            .filter_map(|(surface, generation, followed)| {
                let start = self.held.starts.get(surface)?;
                // A plugin key, written with no project, changes for the views of every project.
                if !project.is_empty() && start["project"]["id"].as_str() != Some(project) {
                    return None;
                }
                let event = match followed {
                    None if self.surface_plugin(surface).as_deref() == Some(plugin) => {
                        "data".to_string()
                    }
                    Some(followed) if followed == plugin => format!("data:{plugin}"),
                    _ => return None,
                };
                Some((surface.clone(), *generation, event))
            })
            .collect();
        let mut spec_watches: Vec<(String, u64, String, String)> = self
            .spec_data_watches
            .iter()
            .filter_map(|(service, generation, spec, followed)| {
                let start = self.held.starts.get(spec)?;
                if !project.is_empty() && start["project"]["id"].as_str() != Some(project) {
                    return None;
                }
                let event = match followed {
                    None if self.surface_plugin(service).as_deref() == Some(plugin) => {
                        "data".to_string()
                    }
                    Some(followed) if followed == plugin => format!("data:{plugin}"),
                    _ => return None,
                };
                Some((service.clone(), *generation, event, spec.clone()))
            })
            .collect();
        spec_watches.sort();
        for (service, generation, name, spec) in spec_watches {
            let event = json!({"surface": service, "generation": generation, "event": name, "data": {"key": key, "surface": spec}});
            self.call_in_order(
                view_calls::ORDER,
                "view event",
                move |calls| calls("viewEvent", event),
                |_, sent| sent.map(drop),
                cx,
            );
        }
        watches.sort();
        for (surface, generation, name) in watches {
            let event = json!({"surface": surface, "generation": generation, "event": name, "data": {"key": key}});
            self.call_in_order(
                view_calls::ORDER,
                "view event",
                move |calls| calls("viewEvent", event),
                |_, sent| sent.map(drop),
                cx,
            );
        }
    }

    /// forget_left_surfaces ends the entries and the follows of the views that the last placement left out, whose surfaces the host
    /// closed; before holds the surfaces that the placement before it held.
    fn forget_left_surfaces(&mut self, before: &HashSet<String>, cx: &mut Context<Self>) {
        let placed = held_surfaces(&self.held);
        self.model
            .registrations
            .retain(|entry| placed.contains(entry.surface.as_str()));
        self.model.served.retain(|(spec, service, _)| {
            placed.contains(spec.as_str()) && placed.contains(service.as_str())
        });
        self.data_watches
            .retain(|(surface, _, _)| placed.contains(surface.as_str()));
        self.spec_data_watches.retain(|(service, _, spec, _)| {
            placed.contains(service.as_str()) && placed.contains(spec.as_str())
        });
        self.request_watches
            .retain(|(surface, _)| placed.contains(surface.as_str()));
        self.choice_watches
            .retain(|(surface, _)| placed.contains(surface.as_str()));
        self.status_watches.keep(|surface| placed.contains(surface));
        self.view_regions.keep(|surface| placed.contains(surface));
        self.tab_sessions.forget(|surface| placed.contains(surface));
        self.view_scales
            .views
            .retain(|surface, _| placed.contains(surface.as_str()));
        self.view_follows.keep(|surface| placed.contains(surface));
        self.model
            .keep_view_focus(|surface| placed.contains(surface));
        self.model
            .processes
            .keep_views(|surface| placed.contains(surface));
        // The failed state ends with the view that the host closed: a surface that the placement before held and this one left out
        // ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)). A surface that no placement held has no view to
        // close, so a placement that its own error toast starts keeps its failed state.
        self.model
            .forget_left_stopped(|surface| before.contains(surface) && !placed.contains(surface));
        // The protection keep:busy ends when the surface is disposed.
        self.model.forget_busy(|surface| placed.contains(surface));
        let released = self
            .view_sidecars
            .forget(&self.model, |surface, _| !placed.contains(surface));
        let placed: HashSet<String> = placed.into_iter().map(str::to_string).collect();
        // The close of the opener surface ends the open call of its dialog, which removes the dialog
        // ([dialogs](../../../docs/spec/plugins.md#dialogs)).
        if self
            .model
            .end_dialog(|dialog| !placed.contains(&dialog.opener))
            .is_some()
        {
            cx.notify();
        }
        self.end_view_requests(|surface, _| !placed.contains(surface), true, cx);
        self.release_screens(released, cx);
    }

    /// view_stopped applies the event `view-stopped` of the host to the surface that it names (`Model::view_stopped`) and draws the
    /// window again.
    /// A dialog whose view stopped its restarts is removed, the error display shows the reason at `dialog <plugin> <name>`, and its
    /// open call fails with it ([dialogs](../../../docs/spec/plugins.md#dialogs)).
    pub fn view_stopped(&mut self, payload: &Value, cx: &mut Context<Self>) {
        match self.model.stop_dialog(payload) {
            Some((Some(open), reason)) => {
                self.send_view_reply(&open, &Err(view_calls::failed(reason)), cx)
            }
            // A modal whose view stopped ended, and no open call waits for it.
            Some((None, _)) => {}
            None => self.model.view_stopped(payload),
        }
        cx.notify();
    }

    /// status_watch registers the status watch of the view call `runtime.status.watch {name, surface?}` of call: the name is a core
    /// status, a status of the plugin of the view or a status of a plugin that the view treats as a dependency, and a named surface is
    /// a surface of that plugin, or of the plugin of the view for a core status, that the window holds. A second watch of the same
    /// name and surface registers nothing ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)).
    fn status_watch(&mut self, call: &Call) -> Result<(), String> {
        let name = status_watches::name(&call.command, &call.params)?;
        let owner = self.model.watched_status(&call.plugin, name)?;
        let named = status_watches::named_surface(
            &call.params,
            &call.plugin,
            &owner,
            &self.held,
            |plugin, surface| self.model.is_spec_surface(plugin, surface),
        )?;
        let core = owner == Owner::Core;
        // A core status of a surface has no value without one, so its watch is refused before any read, and a refused watch leaves
        // no watcher ([tab role state](../../../docs/spec/agent-roles.md#tab-role-state)).
        let on_surface = core && registry::ON_SURFACE.contains(&name);
        if on_surface && named.is_none() {
            return Err(format!("status.watch for {name} requires a surface"));
        }
        if core
            && !on_surface
            && read_status(
                &self.model,
                &self.binder,
                self.plane,
                &self.held,
                &self.verifying,
                name,
            )
            .is_none()
        {
            return Err(format!(
                "view call {} {name} is not implemented in the gpuikit workbench",
                call.command
            ));
        }
        self.status_watches.add(StatusWatch {
            surface: call.surface.clone(),
            plugin: call.plugin.clone(),
            generation: call.generation,
            name: name.to_string(),
            named,
            core,
            delivered: None,
            held: None,
            failed: None,
        });
        Ok(())
    }

    /// view_text_size answers the view call `runtime.textSize.read` or, with follows, `runtime.textSize.on` of call with the text
    /// scale of its view ([rendering](../../../docs/spec/text-size.md#rendering)): the scale of its surface in the shown space; for a
    /// view of a space off the screen the scale that it read last, or before it has read one the scale of its stored card; and
    /// `surface <surface> is not in the layout` for a surface that no space of the window holds. The window keeps the scale, from
    /// which a following view receives each change.
    fn view_text_size(&mut self, call: &Call, follows: bool) -> Result<f64, String> {
        let sections = self.section_surfaces();
        let kept = self
            .view_scales
            .views
            .get(&call.surface)
            .filter(|view| view.generation == call.generation)
            .cloned();
        let scale = match self.model.surface_text_size(&call.surface, &sections)? {
            Some(scale) => scale,
            None => match &kept {
                Some(view) => view.scale,
                None => self
                    .model
                    .stored_text_size(&call.surface)?
                    .ok_or_else(|| format!("surface {} is not in the layout", call.surface))?,
            },
        };
        self.view_scales.views.insert(
            call.surface.clone(),
            text_size::ViewScale {
                generation: call.generation,
                scale,
                follows: follows || kept.is_some_and(|view| view.follows),
            },
        );
        Ok(scale)
    }

    /// section_surfaces returns the section surfaces of the sidebars that the plane draws.
    fn section_surfaces(&self) -> Vec<String> {
        self.model
            .drawn_sidebars(self.plane)
            // silent: sidebars that do not read hold no section, and the placement of the frame shows their error.
            .unwrap_or_default()
            .into_iter()
            .flat_map(|sidebar| sidebar.sections.into_iter().map(|drawn| drawn.surface_id))
            .collect()
    }

    /// follow_text_sizes sends the event `textSize` with the new scale through `viewEvent` to each view that follows its text scale
    /// and whose scale in the shown space differs from the scale that it received last; a view that the shown space does not hold
    /// keeps its scale ([rendering](../../../docs/spec/text-size.md#rendering)). A read that fails shows once and sends nothing.
    fn follow_text_sizes(&mut self, cx: &mut Context<Self>) {
        if !self.view_scales.views.values().any(|view| view.follows) {
            return;
        }
        let sections = self.section_surfaces();
        let mut events = Vec::new();
        let mut failed = None;
        for (surface, view) in self
            .view_scales
            .views
            .iter_mut()
            .filter(|(_, view)| view.follows)
        {
            match self.model.surface_text_size(surface, &sections) {
                Ok(Some(scale)) if scale != view.scale => {
                    view.scale = scale;
                    events.push(json!({"surface": surface, "generation": view.generation, "event": "textSize", "data": scale}));
                }
                Ok(_) => {}
                Err(error) => failed = Some(error),
            }
        }
        match &failed {
            Some(error) if failed != self.view_scales.failed => {
                self.model.fail("text size", error.clone());
                cx.notify();
            }
            _ => {}
        }
        self.view_scales.failed = failed;
        events.sort_by(|one, other| one["surface"].as_str().cmp(&other["surface"].as_str()));
        for event in events {
            self.call_in_order(
                view_calls::ORDER,
                "view event",
                move |calls| calls("viewEvent", event),
                |_, sent| sent.map(drop),
                cx,
            );
        }
    }

    /// view_host_call runs the host call name with argument that answers call, and answers the view with the reply of the host that
    /// [view_host_calls::answered] checks. The host call runs outside the orders of the host calls of the window, because a program
    /// or the clipboard of the system can take long to answer and the window answers the other calls of its views meanwhile.
    fn view_host_call(
        &mut self,
        call: Call,
        name: &'static str,
        argument: Value,
        cx: &mut Context<Self>,
    ) {
        let run = (call.surface.clone(), call.id);
        if name == "programRun" {
            self.program_runs.insert(run.clone());
        }
        let calls = self.calls.clone();
        cx.spawn(async move |shell, cx| {
            let reply = cx
                .background_executor()
                .spawn(async move { calls(name, argument) })
                .await;
            shell
                .update(cx, |shell, cx| {
                    shell.program_runs.remove(&run);
                    let answer =
                        view_host_calls::answered(&call, reply).map_err(view_calls::failed);
                    shell.send_view_reply(&call, &answer, cx);
                })
                // default: an update fails only for a shell that ended, whose window closed, and the close of the window ends the
                // view of the call.
                .unwrap_or_default();
        })
        .detach();
    }

    /// cancel_program passes the cancel of the view call id of the view of surface to the host call `programCancel {surface, id}`
    /// while that call runs a program, whose run the host then ends and answers; the cancel of another call ends nothing, because
    /// its host call or its view answers it ([program runs](../../../docs/spec/native-surfaces.md#program-runs)). A failed cancel
    /// shows its error.
    fn cancel_program(&mut self, surface: String, id: u64, cx: &mut Context<Self>) {
        if !self.program_runs.contains(&(surface.clone(), id)) {
            return;
        }
        let calls = self.calls.clone();
        cx.spawn(async move |shell, cx| {
            let cancelled = cx
                .background_executor()
                .spawn(async move { calls("programCancel", json!({"surface": surface, "id": id})) })
                .await;
            shell
                .update(cx, |shell, cx| {
                    if let Err(error) = cancelled {
                        shell.model.fail("program cancel", error);
                        cx.notify();
                    }
                })
                // default: an update fails only for a shell that ended, whose window closed, and the close of the window ends the
                // run.
                .unwrap_or_default();
        })
        .detach();
    }

    /// command_run runs the view call `runtime.command.run {name, surface, params?}` of call: a command of the plugin of the view, or
    /// a command that a plugin that the plugin treats as a dependency declares, runs on the named surface of its owner, whose view
    /// receives it through `viewRequest` with the calling view as the caller; the window answers the call with the reply of that view
    /// ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)). A call of another form, a command of another plugin, an
    /// undeclared command of a dependency and a surface that is not a surface of the owner are refused with the texts of the page.
    fn command_run(&mut self, call: &Call, cx: &mut Context<Self>) -> Result<(), String> {
        let command = &call.command;
        let fields = call
            .params
            .as_object()
            .ok_or_else(|| format!("view call {command} requires an object"))?;
        let name = fields
            .get("name")
            .and_then(Value::as_str)
            .filter(|name| !name.is_empty())
            .ok_or_else(|| format!("view call {command} requires a non-empty name"))?;
        let owner = name.split_once('.').map_or(name, |(owner, _)| owner);
        let other = owner != call.plugin
            && !owner.is_empty()
            && self.model.dependency_plugins(&call.plugin).contains(owner);
        if owner != call.plugin && !other {
            return Err(format!(
                "view call {command} {name} is not a command of {}",
                call.plugin
            ));
        }
        let declared = || {
            self.model
                .plugins
                .iter()
                .find(|plugin| plugin.id == owner)
                .and_then(|plugin| plugin.exposes.get("commands"))
                .and_then(Value::as_array)
                .is_some_and(|commands| commands.iter().any(|entry| entry["name"] == name))
        };
        if other && !declared() {
            return Err(format!(
                "view call {command} {name} is not a declared command"
            ));
        }
        let surface = fields
            .get("surface")
            .and_then(Value::as_str)
            .filter(|surface| !surface.is_empty())
            .ok_or_else(|| format!("view call {command} requires a non-empty surface"))?;
        if self.surface_plugin(surface).as_deref() != Some(owner) {
            return Err(format!(
                "view call {command} surface {surface} is not a surface of {owner}"
            ));
        }
        let request = view_commands::Request {
            command: name.to_string(),
            // default: a command without params runs with null, as runtime.command sends it.
            params: fields.get("params").cloned().unwrap_or(Value::Null),
            caller: json!({"kind": "surface", "surface": call.surface}),
            cids: call.cids.as_ref().map(|cids| json!(cids)),
            // ui is set only by a run of a spec event; a view call of a plugin runs no event of a surface.
            ui: None,
        };
        let asked = call.clone();
        let surface = surface.to_string();
        self.request_view(
            &surface,
            request,
            move |shell, answer, cx| shell.send_view_reply(&asked, &answer, cx),
            cx,
        );
        Ok(())
    }

    /// follow_settings sends the event `settings` with the values of the settings of its plugin through `viewEvent` to each view that
    /// follows them and whose values differ from the values that it was sent last, so a change of another setting sends nothing
    /// ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)).
    fn follow_settings(&mut self, cx: &mut Context<Self>) {
        let mut events = Vec::new();
        for (surface, follow) in self.view_follows.settings.iter_mut() {
            let values = self.model.view_settings(&follow.plugin);
            if follow.sent.as_ref() != Some(&values) {
                events.push(json!({"surface": surface, "generation": follow.generation, "event": "settings", "data": values}));
                follow.sent = Some(values);
            }
        }
        events.sort_by(|one, other| one["surface"].as_str().cmp(&other["surface"].as_str()));
        self.send_view_events(events, cx);
    }

    /// log_policy takes published, the value `{classes}` of the host event `log-policy` that the host sends at each load of the policy
    /// file that puts a policy in force, and sends the event `log.levels` with the classes through `viewEvent` to each view that
    /// follows the log levels and was sent other levels last ([policy](../../../docs/spec/logging.md#policy)). A value of another form
    /// shows its error.
    pub fn log_policy(&mut self, published: &Value, cx: &mut Context<Self>) {
        match self.view_follows.take_policy(published) {
            Ok(events) => self.send_view_events(events, cx),
            Err(error) => {
                self.model.fail("log-policy", error);
                cx.notify();
            }
        }
    }

    /// send_view_events sends each event of events through the host call `viewEvent`, in the order of the answers to the views.
    fn send_view_events(&mut self, events: Vec<Value>, cx: &mut Context<Self>) {
        for event in events {
            self.call_in_order(
                view_calls::ORDER,
                "view event",
                move |calls| calls("viewEvent", event),
                |_, sent| sent.map(drop),
                cx,
            );
        }
    }

    /// status_unwatch ends the status watch of the view call `runtime.status.unwatch {name, surface?}` of call. The surface is not
    /// checked, because the surface of a watch can close before the view unwatches it, and a watch that the view does not hold
    /// changes nothing.
    fn status_unwatch(&mut self, call: &Call) -> Result<(), String> {
        let name = status_watches::name(&call.command, &call.params)?;
        self.model.status_owner(&call.command, &call.plugin, name)?;
        let named = call.params.get("surface").and_then(Value::as_str);
        self.status_watches
            .remove(&call.surface, call.generation, name, named);
        Ok(())
    }

    /// follow_statuses delivers the value of each status watch of the views that differs from the value it delivered last, and follows
    /// the statuses of surfaces that the watches read: a core status is read in the statuses of the window, and a status of a plugin
    /// on the surface that the watch names or that the window chooses for the name as for a request without surface, with null while
    /// no surface registers it ([choosing a surface](../../../docs/spec/exposure.md#choosing-a-surface)). The window forwards
    /// `status.watch` to the view of each surface that it starts to follow and `status.unwatch` to the view of each surface that it
    /// stops following while no client of the exposure watches the status there. A read that fails shows once at the place of the
    /// watch and delivers nothing. While the drag of a group header runs, a watch that has delivered a value holds the values that
    /// differ, and each held value that a newer value replaces is recorded as `workbench.view.event.cancel`
    /// ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)).
    fn follow_statuses(&mut self, cx: &mut Context<Self>) {
        // The window follows each status that declares activity on the surface of each tab that registered it, and a status that
        // the surface no longer registers gives no activity ([activity of a tab](../../../docs/spec/activity.md#activity-of-a-tab)).
        let activity = self.model.activity_follows();
        let held: HashSet<String> = self
            .model
            .held_tabs()
            .iter()
            .filter_map(|tab| tab["id"].as_str().map(str::to_string))
            .collect();
        // A tab that left the window ends its follow without a request to its surface, which closes and ends its watches.
        let left: HashSet<(String, String)> = self
            .activity_follows
            .iter()
            .filter(|(tab, _)| !held.contains(tab))
            .cloned()
            .collect();
        let ended: Vec<(String, String)> = self
            .activity_follows
            .difference(&activity)
            .filter(|key| !left.contains(*key))
            .cloned()
            .collect();
        self.activity_follows = activity.clone();
        if !ended.is_empty() {
            for (tab, name) in &ended {
                self.model.end_activity_follow(tab, name);
            }
            cx.notify();
        }
        for key in &left {
            self.status_watches.followed.remove(key);
        }
        if self.status_watches.views.is_empty()
            && self.status_watches.followed.is_empty()
            && activity.is_empty()
        {
            return;
        }
        let run = self.model.dragging.is_some() || self.run != Run::Idle;
        let visible = self.visible_surfaces();
        let mut wanted = std::collections::BTreeSet::new();
        let mut events = Vec::new();
        let mut failures = Vec::new();
        let mut cancels = Vec::new();
        let mut unread = Vec::new();
        for index in 0..self.status_watches.views.len() {
            let watch = &self.status_watches.views[index];
            let read = match (watch.core, &watch.named) {
                // A core status of a surface is read for the surface that the watch names, and its first read reads the stored
                // record of the tab.
                (true, Some(named)) if registry::ON_SURFACE.contains(&watch.name.as_str()) => {
                    if self.model.role_unread(named) {
                        unread.push(named.clone());
                    }
                    read_surface_status(&self.model, &watch.name, named)
                        // default: a status that is not registered is the error of its read.
                        .unwrap_or_else(|| Err(format!("status {} is not registered", watch.name)))
                        .map(Some)
                }
                (true, _) => read_status(
                    &self.model,
                    &self.binder,
                    self.plane,
                    &self.held,
                    &self.verifying,
                    &watch.name,
                )
                // default: a status that is not registered is the error of its read.
                .unwrap_or_else(|| Err(format!("status {} is not registered", watch.name)))
                .map(Some),
                (false, _) => self
                    .status_target(watch, &visible)
                    .map(|target| match target {
                        Some(surface) => {
                            let value = self.status_watches.value(&surface, &watch.name).cloned();
                            wanted.insert((surface, watch.name.clone()));
                            value
                        }
                        None => Some(Value::Null),
                    }),
            };
            let watch = &mut self.status_watches.views[index];
            match read {
                Ok(value) => {
                    watch.failed = None;
                    if let Some(value) = value {
                        let offered = watch.offer(value, run);
                        events.extend(offered.event);
                        if offered.replaced {
                            cancels.push((watch.plugin.clone(), watch.surface.clone()));
                        }
                    }
                }
                Err(error) => {
                    if watch.failed.as_ref() != Some(&error) {
                        failures.push((watch.place(), error.clone()));
                        watch.failed = Some(error);
                    }
                }
            }
        }
        wanted.extend(activity);
        let started: Vec<(String, String)> = wanted
            .iter()
            .filter(|key| !self.status_watches.followed.contains_key(*key))
            .cloned()
            .collect();
        let ended: Vec<(String, String)> = self
            .status_watches
            .followed
            .keys()
            .filter(|key| !wanted.contains(*key))
            .cloned()
            .collect();
        for key in &started {
            self.status_watches.followed.insert(key.clone(), None);
        }
        for key in &ended {
            self.status_watches.followed.remove(key);
        }
        for (place, error) in failures {
            self.model.fail(&place, error);
            cx.notify();
        }
        for tab in unread {
            self.read_tab_role(&tab, cx);
        }
        for (plugin, surface) in cancels {
            self.model
                .record_view_event_cancel(&plugin, &surface, "status");
        }
        for event in events {
            self.call_in_order(
                view_calls::ORDER,
                "view event",
                move |calls| calls("viewEvent", event),
                |_, sent| sent.map(drop),
                cx,
            );
        }
        for (surface, name) in started {
            self.forward_status(surface, "status.watch", name, cx);
        }
        for (surface, name) in ended {
            if !self
                .status_watches
                .clients
                .contains(&(surface.clone(), name.clone()))
            {
                self.forward_status(surface, "status.unwatch", name, cx);
            }
        }
    }

    /// status_target returns the surface whose status the status watch of a plugin status watch reads: the surface that the watch
    /// names while it registered the status, else the surface that the window chooses for a request of the status without surface,
    /// and None while no surface registers it. The choice reads only the surfaces that the window holds, because the registrations of
    /// a surface that the placement left out end ([choosing a surface](../../../docs/spec/exposure.md#choosing-a-surface)).
    fn status_target(
        &self,
        watch: &StatusWatch,
        visible: &[String],
    ) -> Result<Option<String>, String> {
        if let Some(named) = &watch.named {
            let registered = self.model.registrations.iter().any(|entry| {
                entry.surface == *named && entry.kind == "status" && entry.name == watch.name
            });
            return Ok(registered.then(|| named.clone()));
        }
        match self
            .model
            .forward_target("status.watch", &json!({ "name": watch.name }), visible)
        {
            Ok(target) => Ok(target),
            Err(refusal) if refusal.code == registry::UNREGISTERED => Ok(None),
            Err(refusal) => Err(refusal.message),
        }
    }

    /// visible_surfaces returns the surfaces that the window shows, in the order of the placement.
    fn visible_surfaces(&self) -> Vec<String> {
        self.held
            .surfaces
            .iter()
            .filter(|placed| placed["visible"] == true)
            .filter_map(|placed| placed["id"].as_str().map(str::to_string))
            .collect()
    }

    /// forward_status forwards the request method, `status.watch` or `status.unwatch`, of the status name to the view of surface
    /// through the host call `exposureForward` without an origin, because the window watches for its views and no request of the
    /// exposure started it ([relay](../../../docs/spec/exposure.md#relay)). A status of a spec surface goes to the service that
    /// registered it there, with `served`, because a spec surface has no view of its own
    /// ([plugin UI](../../../docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface)). The forward runs outside the orders
    /// of the host calls, because the view answers it through the host calls of the window, and after the last forward to the same
    /// view. A refusal of the view shows at the place `status <name>`.
    fn forward_status(
        &mut self,
        surface: String,
        method: &'static str,
        name: String,
        cx: &mut Context<Self>,
    ) {
        let params = json!({"name": name, "surface": surface});
        let (view, argument) = match self.model.served_by(&surface, &name) {
            Some(service) => {
                let argument = view_exposure::start_served(&service, &surface, method, &params);
                (service, argument)
            }
            None => (
                surface.clone(),
                view_exposure::start(&surface, method, &params),
            ),
        };
        let calls = self.calls.clone();
        let previous = self.status_follows.remove(&view);
        let place = format!("status {name}");
        let forwarded = surface.clone();
        let task = cx.spawn(async move |shell, cx| {
            if let Some(previous) = previous {
                previous.await;
            }
            let answer = cx
                .background_executor()
                .spawn(async move { calls("exposureForward", argument) })
                .await;
            shell
                .update(cx, |shell, cx| {
                    if let Err(refusal) = view_exposure::forwarded(answer) {
                        shell.model.fail(
                            &place,
                            format!("{method} on {forwarded}: {}", refusal.message),
                        );
                        cx.notify();
                    }
                })
                // default: an update fails only for a shell that ended, whose window closed with the view of the surface.
                .unwrap_or_default();
        });
        self.status_follows.insert(view, task);
    }

    /// client_status takes request, a status request of a client of the exposure that the window forwards to the view of surface,
    /// and returns whether the window answered it: a watch is recorded as a watch of a client, so the values that the view sends for it
    /// go to the host, and an unwatch of a status that the window follows for its views is answered null without a forward, because
    /// the views still follow it on that view.
    fn client_status(
        &mut self,
        request: &requests::Request,
        surface: &str,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(name) = request.params["name"].as_str() else {
            return false;
        };
        let key = (surface.to_string(), name.to_string());
        match request.method.as_str() {
            "status.watch" => {
                self.status_watches.clients.insert(key);
                false
            }
            "status.unwatch" => {
                self.status_watches.clients.remove(&key);
                if !self.status_watches.followed.contains_key(&key) {
                    return false;
                }
                self.send_reply(request.id, &Ok(Value::Null), cx);
                true
            }
            _ => false,
        }
    }

    /// unload_tab decides the unload of the hidden tab tab with trigger, one of `memory_saver::TRIGGERS`: a reason other than those
    /// of its document regions that the trigger waits for refuses it at once (`Model::begin_unload`). The decision asks each
    /// document region that the region record holds for the tab with `documentQuery`, one after the other in the order of the calls
    /// of the views; a query that fails gives `media-unknown` and is written to the log. The replies are the region reasons of the
    /// tab, and an unload that no reason stops marks the tab unloaded: the next placement leaves its surface out, and the unload
    /// ends when the host took that placement. A tab whose surface the last placement does not hold has no view to release, so its
    /// unload ends at once ([memory saver](../../../docs/spec/plugins.md#memory-saver)).
    pub fn unload_tab(
        &mut self,
        tab: &str,
        trigger: &'static str,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let standing = self.model.unload_standing(tab, trigger, false)?;
        if !standing.is_empty() {
            return Err(format!("tab {tab} is protected: {}", standing.join(", ")));
        }
        let documents = self.view_regions.documents(tab);
        if documents.is_empty() {
            if self.model.decide_unload(tab, trigger, Vec::new()) {
                self.unload_begun(cx);
            }
            self.memory_later(cx);
            cx.notify();
            return Ok(());
        }
        let surface = tab.to_string();
        let tab = tab.to_string();
        self.then_in_order(
            view_calls::ORDER,
            move |calls| {
                documents
                    .into_iter()
                    .map(|document| {
                        let reply = calls(
                            "documentQuery",
                            json!({"surface": surface, "document": document}),
                        );
                        (document, reply)
                    })
                    .collect::<Vec<_>>()
            },
            move |shell, replies, cx| {
                for (document, reply) in &replies {
                    if let Err(error) = reply {
                        shell.model.record_error(
                            "memory saver",
                            &format!("tab {tab}: document region {document}: {error}"),
                        );
                    }
                }
                let replies: Vec<Result<Value, String>> =
                    replies.into_iter().map(|(_, reply)| reply).collect();
                let reasons = crate::memory_saver::region_reasons(&replies);
                if shell.model.unload_admitted(&tab, trigger, reasons.clone()) {
                    // The session of the tab is written before the placement that closes its regions; the decision runs again
                    // after the write.
                    shell.capture_session(
                        tab.clone(),
                        move |shell, captured, cx| {
                            match captured {
                                Ok(()) => {
                                    if shell.model.decide_unload(&tab, trigger, reasons) {
                                        shell.unload_begun(cx);
                                    }
                                }
                                Err(error) => shell.model.unload_unread(&tab, trigger, &error),
                            }
                            shell.memory_later(cx);
                        },
                        cx,
                    );
                }
                shell.memory_later(cx);
                cx.notify();
            },
            cx,
        );
        Ok(())
    }

    /// seed_session reads the session file of the tab tab whose restore began, in the order of the calls of the views, so the first
    /// attach of each region of its new surface takes the session that the file stores, and gives the memory saver whether the file
    /// stores one; a read that fails is written to the log, not shown, and gives no history
    /// ([memory saver](../../../docs/spec/plugins.md#memory-saver)).
    fn seed_session(&mut self, tab: String, cx: &mut Context<Self>) {
        let stored = self.tab_sessions.stored.clone();
        let surface = tab.clone();
        self.then_in_order(
            view_calls::ORDER,
            move |calls| tab_sessions::seed(&stored, calls, &surface),
            move |shell, seeded, cx| {
                // silent: the seed error is recorded on the model, and the history starts empty.
                let history = seeded.unwrap_or_else(|error| {
                    shell.model.record_error(
                        "memory saver",
                        &format!("tab {tab}: session read failed: {error}"),
                    );
                    false
                });
                shell.model.restore_read(&tab, history);
                cx.notify();
            },
            cx,
        );
    }

    /// store_sessions_later writes the sessions of the tabs whose navigation waits for it after [tab_sessions::DELAY], unless a
    /// delay already runs, so the session of a tab is written at most once per second and each navigation within one second.
    fn store_sessions_later(&mut self, cx: &mut Context<Self>) {
        if self.session_delay.is_some() {
            return;
        }
        self.session_delay = Some(cx.spawn(async move |shell, cx| {
            cx.background_executor().timer(tab_sessions::DELAY).await;
            shell
                .update(cx, |shell, cx| shell.store_sessions(cx))
                // default: an update fails only for a shell that ended, whose window closed before the delay ended.
                .unwrap_or_default();
        }));
    }

    /// store_sessions writes the session of each tab whose navigation waits for it and ends the delay; a write that fails shows its
    /// error at the place `tab session <tab>`.
    fn store_sessions(&mut self, cx: &mut Context<Self>) {
        self.session_delay = None;
        for tab in self.tab_sessions.take_pending() {
            self.capture_session(
                tab.clone(),
                move |shell, captured, _| {
                    if let Err(error) = captured {
                        shell.model.fail(
                            &format!("tab session {tab}"),
                            format!("tab session of {tab}: {error}"),
                        );
                    }
                },
                cx,
            );
        }
    }

    /// capture_session reads the `interactionState` of each document region of the tab tab that the region record holds and writes
    /// the session of the tab, in the order of the calls of the views, and gives done its outcome
    /// ([tab sessions](crate::tab_sessions)).
    fn capture_session(
        &mut self,
        tab: String,
        done: impl FnOnce(&mut Shell, Result<(), String>, &mut Context<Shell>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let documents = self.view_regions.documents(&tab);
        if documents.is_empty() {
            done(self, Ok(()), cx);
            return;
        }
        let surface = tab.clone();
        self.then_in_order(
            view_calls::ORDER,
            move |calls| tab_sessions::capture(calls, &surface, &documents),
            move |shell, captured, cx| {
                let captured = captured.map(|captured| {
                    shell.model.session_captured(&tab, &captured);
                    if captured.stored.is_some() {
                        shell.tab_sessions.written(&tab);
                    }
                });
                done(shell, captured, cx);
                cx.notify();
            },
            cx,
        );
    }

    /// unload_begun places the window without the surface of a tab whose unload began, or ends the unload at once when the last
    /// placement does not hold its surface.
    fn unload_begun(&mut self, cx: &mut Context<Self>) {
        match self.model.unload_waits(&self.held) {
            true => self.place(cx),
            false => {
                self.model.memory_placed(&self.held);
                self.memory_later(cx);
            }
        }
    }

    /// memory_pressure takes payload, the memory pressure report `{level, seq}` of the host, or that report in an array of one, which
    /// the host sends as the event `memory-pressure`: a level other than normal unloads the hidden tabs one at a time, and a report of
    /// another form shows its error at the place `memory-pressure` ([memory pressure](../../../docs/spec/hosts.md#memory-pressure)).
    pub fn memory_pressure(&mut self, payload: &Value, cx: &mut Context<Self>) {
        let report = match payload {
            Value::Array(items) if items.len() == 1 => &items[0],
            report => report,
        };
        if let Err(error) = self.model.memory_pressure(report) {
            self.model.fail("memory-pressure", error);
        }
        self.memory_later(cx);
        cx.notify();
    }

    /// memory_later runs a step of the memory saver after the current update, once however many changes ask for it in that update, so
    /// a step that starts an unload never runs inside a placement or an answer.
    fn memory_later(&mut self, cx: &mut Context<Self>) {
        if self.memory_deferred {
            return;
        }
        self.memory_deferred = true;
        let shell = cx.weak_entity();
        cx.defer(move |cx| {
            shell
                .update(cx, |shell, cx| {
                    shell.memory_deferred = false;
                    shell.memory_step(cx);
                })
                // default: an update fails only for a shell that ended, whose window closed, and a closed window unloads nothing.
                .unwrap_or_default();
        });
    }

    /// memory_step observes the tabs of the window at the time of its clock, starts the next attempt of a run of the pressure or of
    /// a passed delay deadline while no such attempt runs, and arms the one timer for the earliest deadline. An attempt that the window
    /// refuses at once ends and is written to the log ([memory saver](../../../docs/spec/plugins.md#memory-saver)).
    fn memory_step(&mut self, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        self.model.memory_observe(now);
        if let Some((tab, trigger)) = self.model.memory_next(&self.held) {
            if let Err(error) = self.unload_tab(&tab, trigger, cx) {
                self.model.attempt_ended(&tab, trigger, false, true);
                self.model
                    .record_error("memory saver", &format!("tab {tab}: {error}"));
                self.memory_later(cx);
            }
            cx.notify();
        }
        let deadline = self.model.memory_deadline(&self.held);
        if deadline == self.memory_armed {
            return;
        }
        self.memory_armed = deadline;
        // timer clock tab hidden time: a tab that stays hidden for the delay of the memory saver is unloaded, so elapsed time is the
        // input, and the unload records workbench.tab.unloaded.
        self.memory_timer = deadline.map(|deadline| {
            let wait = deadline.saturating_duration_since(now);
            cx.spawn(async move |shell, cx| {
                cx.background_executor().timer(wait).await;
                shell
                    .update(cx, |shell, cx| {
                        shell.memory_armed = None;
                        shell.memory_step(cx);
                    })
                    // default: an update fails only for a shell that ended, whose window closed before the deadline.
                    .unwrap_or_default();
            })
        });
    }

    /// surface_plugin returns the plugin of the view surface that the last placement placed.
    fn surface_plugin(&self, surface: &str) -> Option<String> {
        self.held
            .surfaces
            .iter()
            .find(|placed| placed["id"].as_str() == Some(surface))
            .and_then(|placed| placed["plugin"].as_str())
            .map(str::to_string)
    }

    /// surface_menu opens the `surface.menu` of the plugin of the view surface that the last placement placed in the selection layer
    /// at the window point (x, y) and returns true, or returns false when the plugin declares no menu
    /// ([plugin.json](../../../docs/spec/plugins.md#pluginjson)). A surface that the placement does not hold is refused. The window
    /// places no section surface, so every placed surface with a menu opens it.
    fn surface_menu(&mut self, surface: &str, (x, y): (f64, f64)) -> Result<bool, String> {
        let plugin = self
            .surface_plugin(surface)
            .ok_or_else(|| format!("surface {surface} is not placed in this window"))?;
        let Some(loaded) = self.model.plugins.iter().find(|loaded| loaded.id == plugin) else {
            return Err(format!("surface {surface}: unknown plugin {plugin}"));
        };
        if loaded.menu.is_empty() {
            return Ok(false);
        }
        let (name, items) = (loaded.name.clone(), loaded.menu.clone());
        let at = Bounds::new(Point::new(px(x as f32), px(y as f32)), Size::default());
        self.model.refuse_modal()?;
        self.model.open_surface_menu(surface, &name, &items, at);
        Ok(true)
    }

    /// run_surface_pick runs the command of the item of a surface context menu that a pick chose on its surface without parameters:
    /// the window forwards the request `command.run` to the view of the surface through the host call `exposureForward` without an
    /// origin, because no request of the exposure started it, and shows a refusal of the view as an error of `core.surface.menu`
    /// ([plugin.json](../../../docs/spec/plugins.md#pluginjson), [relay](../../../docs/spec/exposure.md#relay)).
    fn run_surface_pick(&mut self, cx: &mut Context<Self>) {
        let Some((surface, command)) = self.model.surface_pick.take() else {
            return;
        };
        let failed = format!("{command} on {surface}");
        self.run_on_view(&surface, &command, json!({}), cx, move |shell, ran, cx| {
            if let Err(error) = ran {
                shell
                    .model
                    .fail("core.surface.menu", format!("{failed}: {error}"));
                cx.notify();
            }
        });
    }

    /// run_on_view runs command with params on the view of surface as a core caller: the window forwards the request `command.run`
    /// to the view through the host call `exposureForward` without an origin, because no request of the exposure started it, and
    /// runs ended with the result of the command or the message of its refusal ([relay](../../../docs/spec/exposure.md#relay)).
    fn run_on_view(
        &mut self,
        surface: &str,
        command: &str,
        params: Value,
        cx: &mut Context<Self>,
        ended: impl FnOnce(&mut Self, Result<Value, String>, &mut Context<Self>) + 'static,
    ) {
        let run = json!({"name": command, "params": params, "caller": {"kind": "core"}});
        let argument = view_exposure::start(surface, "command.run", &run);
        let calls = self.calls.clone();
        cx.spawn(async move |shell, cx| {
            let answer = cx
                .background_executor()
                .spawn(async move { calls("exposureForward", argument) })
                .await;
            shell
                .update(cx, |shell, cx| {
                    let ran = view_exposure::forwarded(answer).map_err(|refusal| refusal.message);
                    ended(shell, ran, cx);
                })
                // default: an update fails only for a shell that ended, whose window closed with the view of the surface.
                .unwrap_or_default();
        })
        .detach();
    }

    /// files_dropped takes payload, the value of the event `files-dropped`: the JSON text of `{urls, x, y}`, the file URLs dropped on
    /// the window and the drop point in window points. The window runs the `surface.drop` command of the plugin of the view under
    /// the point on that view with `{urls}`, and `core.drop` reports the drop with what is known of it. A text that is no such
    /// object, a point under no view and a plugin without a drop command run nothing, and those reasons and a refusal of the command
    /// set `error` of `core.drop` and show at `drop` ([input over native views](../../../docs/spec/native-surfaces.md#input-over-native-views)).
    pub fn files_dropped(&mut self, payload: &Value, cx: &mut Context<Self>) {
        // Each drop is an operation of its own, so its error is a new occurrence and no redraw of the error of the drop before it, as
        // the page records the error of each drop (`file-drop-records`, [notices](../../../docs/spec/notifications.md#notices)).
        self.model.recovered("drop");
        let mut record = json!({"urls": null, "x": null, "y": null, "surface": null, "command": null, "error": null});
        let started = self.run_drop(payload, &mut record);
        match started {
            Ok((surface, command, urls)) => {
                let ran = record.clone();
                self.run_on_view(
                    &surface,
                    &command,
                    json!({ "urls": urls }),
                    cx,
                    move |shell, answer, cx| {
                        if let Err(error) = answer {
                            let mut ran = ran;
                            ran["error"] = json!(error);
                            shell.model.last_drop = Some(ran);
                            shell.model.fail("drop", error);
                            cx.notify();
                        }
                    },
                );
            }
            Err(error) => {
                record["error"] = json!(error);
                self.model.fail("drop", error);
            }
        }
        self.model.last_drop = Some(record);
        cx.notify();
    }

    /// run_drop reads the drop of payload into record and returns the surface under its point, the drop command of the plugin of
    /// that surface and the URLs, or the reason why the drop runs nothing. A shown modal covers every view under it.
    fn run_drop(
        &self,
        payload: &Value,
        record: &mut Value,
    ) -> Result<(String, String, Vec<Value>), String> {
        let invalid = || "the application sent an invalid file drop".to_string();
        // The refusal is the one text of every workbench (docs/spec/cases/page-wire/file-drop-records.json), so the parse error of
        // the payload stays out of it.
        let dropped: Value =
            serde_json::from_str(payload.as_str().ok_or_else(invalid)?).map_err(|_| invalid())?;
        let urls = dropped["urls"]
            .as_array()
            .filter(|urls| urls.iter().all(Value::is_string))
            .ok_or_else(invalid)?;
        let point = (dropped["x"].as_f64(), dropped["y"].as_f64());
        record["urls"] = json!(urls);
        record["x"] = point.0.map_or(Value::Null, |x| json!(x));
        record["y"] = point.1.map_or(Value::Null, |y| json!(y));
        let (Some(x), Some(y)) = point else {
            return Err(invalid());
        };
        if urls.is_empty() {
            return Err(invalid());
        }
        let modal = self.model.modals.first().map(|modal| modal.tab.as_str());
        // A placed surface holds its id, its plugin and its applied frame, which the placement writes for each surface.
        let (surface, plugin) = self
            .held
            .surfaces
            .iter()
            .filter(|placed| placed["visible"] == true)
            .find_map(|placed| {
                let id = placed["id"].as_str()?;
                let (left, top) = (placed["x"].as_f64()?, placed["y"].as_f64()?);
                let (width, height) = (placed["w"].as_f64()?, placed["h"].as_f64()?);
                let under = modal.is_none_or(|modal| modal == id)
                    && (left..left + width).contains(&x)
                    && (top..top + height).contains(&y);
                under.then_some((id.to_string(), placed["plugin"].as_str()?))
            })
            .ok_or_else(|| "no surface is under the drop point".to_string())?;
        record["surface"] = json!(surface);
        let command = self
            .model
            .plugins
            .iter()
            .find(|loaded| loaded.id == plugin)
            .and_then(|loaded| loaded.drop.clone())
            .ok_or_else(|| format!("plugin {plugin} declares no drop command"))?;
        record["command"] = json!(command);
        Ok((surface, command, urls.clone()))
    }

    /// reload_view restarts the view of surface through the host call `viewReload {surface}`, in the order of the calls of the views,
    /// and shows a failure with place.
    fn reload_view(&mut self, surface: String, place: &str, cx: &mut Context<Self>) {
        self.call_in_order(
            view_calls::ORDER,
            place,
            move |calls| calls("viewReload", json!({ "surface": surface })),
            |_, reloaded| reloaded.map(drop),
            cx,
        );
    }

    /// send_view_reply sends answer, the answer of the view call call, as the host call `viewReply`, in the order of the replies.
    fn send_view_reply(
        &mut self,
        call: &Call,
        answer: &Result<Value, Refusal>,
        cx: &mut Context<Self>,
    ) {
        let reply = view_calls::reply(&self.start, call, answer);
        self.call_in_order(
            view_calls::ORDER,
            "view reply",
            move |calls| calls("viewReply", reply),
            |_, sent| sent.map(drop),
            cx,
        );
    }

    /// perform runs the declared command command with params and shows its error as a toast of the window. Params that the declared
    /// schema of the command refuses run nothing and show the refusal
    /// ([command parameters](../../../docs/spec/exposure.md#command-parameters)). A command that calls the host changes the model
    /// when the host answers.
    pub fn perform(&mut self, command: &str, params: &Value, cx: &mut Context<Self>) {
        self.performed(command, params, cx);
    }

    /// performed runs command as [perform](Self::perform) does and returns whether it started without a refusal.
    fn performed(&mut self, command: &str, params: &Value, cx: &mut Context<Self>) -> bool {
        // A command of a plugin, which an element of a plugin page runs, is checked by the schema that its plugin declares.
        let refusal = match (
            declarations().is_command(command),
            self.model.command_schema(command),
        ) {
            (false, Some(schema)) => match params {
                Value::Object(members) => {
                    soksak_host::command_params::command_params_refusal(command, &schema, members)
                }
                _ => Some(format!("command.run for {command} requires params")),
            },
            _ => declarations().params_refusal(command, params),
        };
        if let Some(refusal) = refusal.or_else(|| self.dialog_command_refusal(command)) {
            self.model.fail(command, refusal);
            return false;
        }
        let was_open = self.model.settings.open;
        let started = self.start(command, params, cx);
        let ran = started.is_ok();
        if let Err(error) = started {
            self.model.fail(command, error);
        }
        // When the settings page opens, the window reads the stored state of every declared secret key
        // ([secret settings](../../../docs/spec/settings.md#secret-settings)).
        if !was_open && self.model.settings.open {
            self.read_secrets(cx);
        }
        self.tell_following(cx);
        ran
    }

    /// run_view_command runs command, which no runner of the window knows, as a command of a plugin from an element of the window:
    /// a command that a view of the window registered goes to the view that the visible surfaces choose through the host call
    /// `exposureForward` without an origin, as a request of the window itself, and a refusal of the view shows at the command; any
    /// other command is refused as unregistered ([relay](../../../docs/spec/exposure.md#relay)).
    fn run_view_command(
        &mut self,
        command: &str,
        params: &Value,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let visible: Vec<String> = self
            .held
            .surfaces
            .iter()
            .filter(|placed| placed["visible"] == true)
            .filter_map(|placed| placed["id"].as_str().map(str::to_string))
            .collect();
        let request = json!({"name": command, "params": params});
        let surface = match self.model.forward_target("command.run", &request, &visible) {
            Ok(Some(surface)) => surface,
            Ok(None) => return Err(commands::unregistered(command)),
            Err(refusal) => return Err(refusal.message),
        };
        let argument = view_exposure::start(&surface, "command.run", &request);
        let calls = self.calls.clone();
        let place = command.to_string();
        cx.spawn(async move |shell, cx| {
            let answer = cx
                .background_executor()
                .spawn(async move { calls("exposureForward", argument) })
                .await;
            shell
                .update(cx, |shell, cx| {
                    if let Err(refusal) = view_exposure::forwarded(answer) {
                        shell.model.fail(&place, refusal.message);
                        cx.notify();
                    }
                })
                // default: an update fails only for a shell that ended, whose window closed with its views.
                .unwrap_or_default();
        })
        .detach();
        Ok(())
    }

    /// run_session runs the command command of an owned session with params for the calling surface caller: the model checks it and
    /// returns its messages, which the window sends to the sidecar of the session in the order of the session requests, and the model
    /// takes the reply ([owned sessions](../../../docs/spec/plugins.md#owned-sessions)).
    fn run_session(
        &mut self,
        command: &str,
        params: &Value,
        caller: Option<&str>,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let send = self.model.session_request(command, params, caller)?;
        let work = send.clone();
        let taken = command.to_string();
        self.call_in_order(
            "sessions",
            command,
            move |calls| work.send(calls),
            move |model, sent| model.take_session_reply(&taken, send, sent),
            cx,
        );
        Ok(())
    }

    /// run_session_secrets runs `core.session.secrets` with params for plugin, the plugin of the caller or none for a caller that is no
    /// plugin: the model checks it, and the window reads each value and sends the env message to the sidecar of the session under its
    /// owner in the order of the session requests ([owned sessions](../../../docs/spec/plugins.md#owned-sessions)). No value stays in
    /// the window.
    fn run_session_secrets(
        &mut self,
        plugin: Option<&str>,
        params: &Value,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        const COMMAND: &str = "core.session.secrets";
        let secrets = self.model.session_secrets(params, plugin)?;
        let send = secrets.send.clone();
        self.call_in_order(
            "sessions",
            COMMAND,
            move |calls| secrets.send(calls),
            move |model, sent| model.take_session_reply(COMMAND, send, sent),
            cx,
        );
        Ok(())
    }

    /// sidecar_message takes payload, the value of the event `sidecar-message` `{sidecar, surface, body}` that the host sent for a pair
    /// of a sidecar and a surface that the window listens to: the events `session.program` and `session.ended` of an owner change its
    /// owned sessions ([owned session messages](../../../docs/spec/persistent-services.md#owned-session-messages)), and the connection
    /// notice of a reconnection sends the watch request again for each session of the owner that a view watches
    /// ([ViewSidecars::rewatch](view_sidecars::ViewSidecars::rewatch)). An event without a surface shows its error.
    pub fn sidecar_message(&mut self, payload: &Value, cx: &mut Context<Self>) {
        let Some(surface) = payload["surface"].as_str() else {
            self.model.fail(
                "sidecar message",
                format!("the event sidecar-message {payload} names no surface"),
            );
            cx.notify();
            return;
        };
        // The connection notice of a reconnection registers the watched screens of the owner again at the new connection.
        match self
            .view_sidecars
            .rewatch(&self.model, surface, &payload["body"])
        {
            Some(Ok(screens)) => {
                for screen in screens {
                    self.send_screen(screen, None, cx);
                }
                return;
            }
            Some(Err(error)) => {
                self.model.fail("runtime.session.watch", error);
                cx.notify();
                return;
            }
            None => {}
        }
        match view_sidecars::screen_event(&self.model, surface, &payload["body"]) {
            Some(Ok(session)) => {
                for view in self.view_sidecars.screened(&session) {
                    self.deliver_screen(view, session.clone(), cx);
                }
            }
            Some(Err((place, error))) => {
                self.model.fail(&place, error);
                cx.notify();
            }
            None => {
                if self.model.session_message(surface, &payload["body"]) {
                    cx.notify();
                }
            }
        }
    }

    /// sidecar_failure takes payload, the value of the event `sidecar-failure` `{sidecar, surface, reason}`: each view that follows the
    /// failures of the session id surface receives it as the view event `sidecar.failure {id, reason}`, and a failure that no view
    /// follows shows as `sidecar <sidecar> failed for surface <surface>: <reason>`, as the main page reports a failure that no handler
    /// takes ([page interface](../../../docs/spec/sidecars.md#page-interface)). An event of another form shows its error.
    pub fn sidecar_failure(&mut self, payload: &Value, cx: &mut Context<Self>) {
        let (Some(sidecar), Some(surface), Some(reason)) = (
            payload["sidecar"].as_str(),
            payload["surface"].as_str(),
            payload["reason"].as_str(),
        ) else {
            self.model.fail(
                "sidecar failure",
                format!("the event sidecar-failure {payload} names no sidecar, surface and reason"),
            );
            cx.notify();
            return;
        };
        let views = self.view_sidecars.failed(surface);
        if views.is_empty() {
            self.model.fail(
                "sidecar failure",
                format!("sidecar {sidecar} failed for surface {surface}: {reason}"),
            );
            cx.notify();
            return;
        }
        for (view, generation) in views {
            let event = json!({"surface": view, "generation": generation, "event": "sidecar.failure",
                "data": {"id": surface, "reason": reason}});
            self.call_in_order(
                view_calls::ORDER,
                "view event",
                move |calls| calls("viewEvent", event),
                |_, sent| sent.map(drop),
                cx,
            );
        }
    }

    /// drag_to resolves the drag of a group header at the point x, y of the plane that the last frame drew; an error of the layout
    /// shows at `core.drag` ([moving and dropping](../../../docs/spec/groups.md#moving-and-dropping)).
    pub fn drag_to(&mut self, x: f64, y: f64, cx: &mut Context<Self>) {
        if let Err(error) = self.model.drag_to(x, y, self.plane) {
            self.model.fail("core.drag", error);
        }
        if let Some(index) = self.strip_index(x) {
            self.model.drag_strip_index(index);
        }
        cx.notify();
    }

    /// tab_hold starts the drag of a tab from the window point at of its press, in points of the plane that the last frame drew
    /// ([moving and dropping](../../../docs/spec/groups.md#moving-and-dropping)).
    pub fn tab_hold(
        &mut self,
        drag: &crate::plane_drag::TabDrag,
        at: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let origin =
            cards::drawn_plane(&self.binder).map_or_else(Point::default, |plane| plane.origin);
        let number = |pixels: Pixels| f64::from(f32::from(pixels));
        let (x, y) = (number(at.x - origin.x), number(at.y - origin.y));
        self.model.tab_drag_begin(drag.command.clone(), x, y);
        cx.notify();
    }

    /// strip_index returns the tab index of the plane point x on the tab strip that the drag of a tab targets: the number of the drawn
    /// tabs of that card whose middle lies before x, the dragged tab left out, as `stripIndex` of mygo counts them, or None while the
    /// drag targets no tab strip ([target search](../../../docs/spec/groups.md#target-search)).
    fn strip_index(&self, x: f64) -> Option<usize> {
        let dragging = self.model.dragging.as_ref()?;
        let card = dragging.strip()?;
        // silent: a plane without a layout tree has no tab strip, so the drag targets no strip index.
        let tree = self.model.plane_tree(self.plane).ok()?;
        let origin = cards::drawn_plane(&self.binder)
            .map_or(0., |plane| f64::from(f32::from(plane.origin.x)));
        let data = crate::card_commands::card_data_of(&tree, card);
        let index = crate::layout::card_data::drawn_tabs(&data)
            .iter()
            .filter_map(|held| held["id"].as_str())
            .filter(|id| Some(*id) != dragging.tab.as_deref())
            .filter_map(|id| self.binder.reported_bounds("core.card.tab", id))
            .filter(|bounds| {
                let middle = f64::from(f32::from(bounds.origin.x + bounds.size.width / 2.));
                middle - origin < x
            })
            .count();
        Some(index)
    }

    /// divider_hold starts the drag of a divider at the point from of the pointer along its axis in the stage, from where the line of
    /// its drag command stands on the plane that the last frame drew; a line that the plane does not hold shows its error at
    /// `core.divider` and starts no drag ([drawing](../../../docs/spec/groups.md#drawing)).
    pub fn divider_hold(
        &mut self,
        drag: &crate::plane_drag::DividerDrag,
        from: f64,
        cx: &mut Context<Self>,
    ) {
        let params = &drag.command.params;
        let line = params["axis"]
            .as_str()
            .and_then(crate::layout::state::Axis::parse)
            .zip(params["line"].as_f64());
        let base = match (line, self.model.plane_tree(self.plane)) {
            (Some((axis, line)), Ok(tree)) => tree.grid().boundary_pos(axis, line),
            (None, _) => {
                let error = format!("{}: no axis and line in {params}", drag.command.name);
                self.model.fail("core.divider", error);
                return;
            }
            (_, Err(error)) => {
                self.model.fail("core.divider", error);
                return;
            }
        };
        self.model.divider_hold(drag.command.clone(), base, from);
        cx.notify();
    }

    /// divider_to moves the drag of a divider in progress to the point at of the pointer along its axis in the stage; the plane draws
    /// its line there.
    pub fn divider_to(&mut self, at: f64, cx: &mut Context<Self>) {
        self.model.divider_to(at);
        cx.notify();
    }

    /// drag_release ends the drag of a group header or of a tab: a release on the stage (dropped) with a target runs its drag command,
    /// `core.card.move` or `core.tab.move`, to that target, and a release with no target, outside the stage or of a press of a tab that
    /// did not move cancels the drag, changes nothing and shows no error. It ends the drag of a divider
    /// too, wherever the pointer is: its drag command, `core.boundary.move`, runs once with the position where the drag left the
    /// line, which gives the result of every move of a boundary and its record ([minimum size](../../../docs/spec/groups.md#minimum-size)).
    pub fn drag_release(&mut self, dropped: bool, cx: &mut Context<Self>) {
        if let Some((command, position)) = self.model.divider_release() {
            let mut params = command.params.clone();
            params["position"] = json!(position);
            self.perform(&command.name, &params, cx);
            cx.notify();
        }
        let Some(dragging) = self.model.drag_end() else {
            return;
        };
        if !dragging.moved() {
            cx.notify();
            return;
        }
        self.run = Run::Ending { placed: false };
        if let Some(params) = dragging.move_params().filter(|_| dropped) {
            self.perform(&dragging.command.name, &params, cx);
        }
        cx.notify();
    }

    /// read_secrets reads the stored state of each declared secret key with the host call `secretGet`, in the order of the secret
    /// calls; a read that fails leaves its key without a state and shows its error at the place of the key. The read of the page is
    /// an origin of its own beside the commands of the key, so a command that fails with the text of a failed read is a new
    /// occurrence, not a redraw of the read ([notices](../../../docs/spec/notifications.md#notices)).
    fn read_secrets(&mut self, cx: &mut Context<Self>) {
        for key in secrets::declared_keys(&self.model.plugin_settings) {
            let argument = json!({"plugin": key.plugin, "key": key.key});
            let name = key.name();
            let place = key.place();
            let origin = format!("{place} read");
            let order_place = place.clone();
            self.call_in_order(
                "secrets",
                &order_place,
                move |calls| calls("secretGet", argument),
                move |model, read| {
                    match read.and_then(|answer| secrets::stored_value(&answer)) {
                        // A read that succeeds recovers the place of the key and so the origin of the read.
                        Ok(stored) => {
                            model.secrets.states.insert(name, stored.is_some());
                        }
                        Err(error) => {
                            model.secrets.states.remove(&name);
                            model.secrets.failed(&error);
                            model.fail_from(&place, &origin, error);
                        }
                    }
                    Ok(())
                },
                cx,
            );
        }
    }

    /// read_secret runs `core.settings.secret.read {plugin, key}` for caller, the plugin that asked, or none for any other caller: it
    /// refuses a caller that is not the consumer of the key, reads the value with the host call `secretGet` in the order of the
    /// secret calls, records the stored state of the key and answers `{value}`, null for a key without a stored value; a failed
    /// read shows its error at the place of the key. The value is not kept.
    fn read_secret(
        &mut self,
        caller: Option<&str>,
        params: &Value,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        const COMMAND: &str = "core.settings.secret.read";
        let key = secrets::secret_key(&self.model.plugin_settings, params)?;
        secrets::check_reader(&key, caller)?;
        let argument = json!({"plugin": key.plugin, "key": key.key});
        let name = key.name();
        self.model
            .request_places
            .insert(COMMAND.to_string(), key.place());
        self.call_in_order(
            "secrets",
            &key.place(),
            move |calls| calls("secretGet", argument),
            move |model, read| {
                let stored = read
                    .and_then(|answer| secrets::stored_value(&answer))
                    .inspect_err(|error| model.secrets.failed(error))?;
                model.secrets.states.insert(name, stored.is_some());
                model
                    .answers
                    .insert(COMMAND.to_string(), json!({"value": stored}));
                Ok(())
            },
            cx,
        );
        Ok(())
    }

    /// write_secret runs `core.settings.secret.set {plugin, key, value}` with the host call `secretSet`, or
    /// `core.settings.secret.clear {plugin, key}` with `secretDelete`, in the order of the secret calls, and records the stored state
    /// of the key; a key that is not a declared secret and a value that is not a text are refused before the keychain is called, and a
    /// failed call keeps the stored state and shows its error at the place of the key. The value is not kept.
    fn write_secret(
        &mut self,
        command: &str,
        params: &Value,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let key = secrets::secret_key(&self.model.plugin_settings, params)?;
        let (call, argument, set) = match command {
            "core.settings.secret.set" => {
                let value = secrets::secret_value(&key, params)?;
                (
                    "secretSet",
                    json!({"plugin": key.plugin, "key": key.key, "value": value}),
                    true,
                )
            }
            _ => (
                "secretDelete",
                json!({"plugin": key.plugin, "key": key.key}),
                false,
            ),
        };
        let name = key.name();
        self.model
            .request_places
            .insert(command.to_string(), key.place());
        self.call_in_order(
            "secrets",
            &key.place(),
            move |calls| calls(call, argument),
            move |model, answer| {
                answer.inspect_err(|error| model.secrets.failed(error))?;
                model.secrets.states.insert(name, set);
                Ok(())
            },
            cx,
        );
        Ok(())
    }

    /// tell_following tells the host through `debugFollow` each change of whether the debug view follows the event files, so the host
    /// sends `debug-log-changed` only to a window that follows; a refused call is the error of the view
    /// ([following](../../../docs/spec/debug.md#following)).
    fn tell_following(&mut self, cx: &mut Context<Self>) {
        let Some(following) = self.model.debug_told() else {
            return;
        };
        let previous = self.orders.remove("debug-follow");
        let calls = self.calls.clone();
        let task = cx.spawn(async move |shell, cx| {
            if let Some(previous) = previous {
                previous.await;
            }
            let told = cx
                .background_executor()
                .spawn(async move { calls("debugFollow", json!({ "following": following })) })
                .await;
            if let Err(error) = told {
                shell
                    .update(cx, |shell, cx| {
                        shell.model.debug_follow_refused(error);
                        cx.notify();
                    })
                    // default: an update fails only for a shell that ended, whose window closed before the answer.
                    .unwrap_or_default();
            }
        });
        self.orders.insert("debug-follow", task);
    }

    /// tell_diagnostics tells the host each diagnostic setting that changed since the host was told it, in the order of the earlier
    /// tellings: the log policy through `log {action: "policy", classes}` and the switch of the performance trace through
    /// `performance {action}` ([logging policy](../../../docs/spec/logging.md#policy),
    /// [performance trace](../../../docs/spec/performance-trace.md)); a refused call shows its error, and the next change tells it
    /// again.
    fn tell_diagnostics(&mut self, cx: &mut Context<Self>) {
        let tell = self.model.diagnostics_told();
        if tell.is_empty() {
            return;
        }
        let previous = self.orders.remove("diagnostics");
        let calls = self.calls.clone();
        let task = cx.spawn(async move |shell, cx| {
            if let Some(previous) = previous {
                previous.await;
            }
            let refused: Vec<(&str, String)> = cx
                .background_executor()
                .spawn(async move {
                    tell.into_iter()
                        .filter_map(|(call, request)| {
                            calls(call, request).err().map(|error| (call, error))
                        })
                        .collect()
                })
                .await;
            if refused.is_empty() {
                return;
            }
            shell
                .update(cx, |shell, cx| {
                    for (call, error) in refused {
                        shell.model.diagnostics_refused(call, error);
                    }
                    cx.notify();
                })
                // default: an update fails only for a shell that ended, whose window closed before the answer.
                .unwrap_or_default();
        });
        self.orders.insert("diagnostics", task);
    }

    /// debug_log_changed takes the host event `debug-log-changed {path, size, notices, coalesced}`: a notice of an event file reads the
    /// rows that the files grew by while the timeline follows, and a payload without a path shows as an error of the event
    /// ([following](../../../docs/spec/debug.md#timeline-following)).
    pub fn debug_log_changed(&mut self, payload: &Value, cx: &mut Context<Self>) {
        let Some(path) = payload["path"].as_str() else {
            self.model.fail(
                "debug-log-changed",
                format!("debug-log-changed carries {payload}, which names no file"),
            );
            cx.notify();
            return;
        };
        if debug_timeline::is_event_file(path) {
            self.follow_growth("debug", cx);
        }
    }

    /// follow_growth reads the rows that the files grew by while the timeline follows, with the error place place; a read that adds no
    /// row draws nothing.
    fn follow_growth(&mut self, place: &str, cx: &mut Context<Self>) {
        let reading = match self.model.debug_growth() {
            Ok(Some(reading)) => reading,
            Ok(None) => return,
            Err(error) => {
                self.model.fail(place, error);
                cx.notify();
                return;
            }
        };
        let token = reading.token;
        self.read_in_order(
            "debug",
            place,
            move |calls| debug_timeline::read_growth(calls.as_ref(), reading.request),
            move |model, read| model.debug_grown(token, read),
            cx,
        );
    }

    /// start runs the declared command command with params, which its declared schema takes, and returns its answer, or None for a
    /// command that calls the host and answers when the host answers, whose failure the window shows with the place of the command.
    /// A command that the window does not run fails with the error of an unregistered command.
    fn start(
        &mut self,
        command: &str,
        params: &Value,
        cx: &mut Context<Self>,
    ) -> Result<Option<Value>, String> {
        // An open of a tab with the start parameter role gives the tab that it adds that role; a modal is no tab and takes no role
        // ([start parameters](../../../docs/spec/agent-roles.md#start-parameters)).
        if command == "core.layout.open"
            && params["presentation"] != "modal"
            && let Some(role) = roles::start_role(params)?
        {
            self.open_with_role(params, role, cx);
            return Ok(None);
        }
        let shell = match commands::runner(command) {
            None => return self.run_view_command(command, params, cx).map(|()| None),
            Some(Runner::Shell(shell)) => shell,
            Some(Runner::Text) => {
                let before = self.model.layout_write();
                let changed = self.model.text_change(command);
                // A card factor is saved with the space, as the layout after each change.
                self.write_layout(before, command, cx);
                return changed
                    .map(|change| {
                        // The frame factor is the common setting textSize, which the settings write stores.
                        if let Some(change) = change {
                            let request = change.request();
                            self.call_in_order(
                                "settings",
                                command,
                                move |calls| calls("workspace", request),
                                move |model, answer| {
                                    answer.and_then(|_| model.apply_setting(change))
                                },
                                cx,
                            )
                        }
                    })
                    .map(|()| None);
            }
            // A command of an account list shows its errors at the place `settings <plugin>`, the place of a pressed button of the
            // list, and its request answers with the error of that place ([accounts](../../../docs/spec/plugins.md#accounts)).
            Some(Runner::Account) => {
                let plugin = params["plugin"]
                    .as_str()
                    .ok_or_else(|| format!("{command}: the parameter plugin is no text"))?;
                let place = format!("settings {plugin}");
                self.model
                    .request_places
                    .insert(command.to_string(), place.clone());
                let ran = self
                    .model
                    .account_operation(command, params)
                    .and_then(|operation| self.run_account(command, &place, operation, cx));
                if let Err(error) = ran {
                    self.model.fail(&place, error);
                }
                return Ok(None);
            }
            Some(Runner::Checked(checked)) => {
                return self.run_checked(command, checked, params, cx).map(Some);
            }
        };
        match shell {
            // A theme stores the theme, the mode and the shape of the theme in one write, as the page and mygo store them, the
            // diagnostic switch stores its two settings in one write, and a reset removes the project values of its keys in one write.
            ShellCommand::SettingsChange
            | ShellCommand::SidebarToggle
            | ShellCommand::SettingsTheme
            | ShellCommand::SettingsDebug
            | ShellCommand::SettingsReset => match shell {
                ShellCommand::SidebarToggle => self.model.sidebar_toggle(params),
                ShellCommand::SettingsTheme => self.model.theme_change(params),
                ShellCommand::SettingsDebug => self.model.debug_change(params),
                ShellCommand::SettingsReset => self.model.reset_change(params),
                _ => self.model.setting_change(params),
            }
            .map(|change| self.store_setting(command, change, cx)),
            ShellCommand::SettingsSet => self
                .model
                .set_change(params)
                .map(|change| self.store_setting(command, change, cx)),
            ShellCommand::SettingsLink => self
                .model
                .link_change(params)
                .map(|change| self.store_setting(command, change, cx)),
            ShellCommand::SetsCreate
            | ShellCommand::SetsUpdate
            | ShellCommand::SetsRow
            | ShellCommand::SetsDelete => self.store_sets(command, command, params, cx),
            // A yes answer to the confirmation of a removal deletes the set in the scope that the settings tab shows, or removes the
            // plugin with core.plugins.remove and returns to Installed ([plugin page](../../../docs/spec/settings.md#plugin-page)).
            ShellCommand::SettingsTabConfirm => match self.model.confirm_removal(params)? {
                Some(Confirm::Set(id)) => {
                    let scope = self.model.settings_scope();
                    self.store_sets(
                        command,
                        "core.settings.sets.delete",
                        &json!({"id": id, "scope": scope}),
                        cx,
                    )
                }
                Some(Confirm::Plugin(plugin)) => {
                    self.run_plugin("core.plugins.remove", &json!({"plugin": plugin}), cx)?;
                    self.model
                        .run(ModelCommand::SettingsTabPlugin, &json!({"plugin": null}))
                        .map(drop)
                }
                None => Ok(()),
            },
            // The undo removes the toast and runs the change of the toast with the old value through the same store, without a
            // toast of its own; without a toast it changes nothing ([saving and undo](../../../docs/spec/settings.md#saving-and-undo)).
            ShellCommand::SettingsTabUndo => {
                if let Some(change) = self.model.take_undo()? {
                    self.store_setting(command, change, cx);
                }
                Ok(())
            }
            ShellCommand::SettingsChooseFolder => {
                self.choose_folder(params, cx);
                Ok(())
            }
            // The service restarts through the host and answers its surface when the host took the reload
            // ([services](../../../docs/spec/plugins.md#services)).
            ShellCommand::ServiceReload => {
                placement::held_service(&self.held, &self.model.window, &params["plugin"]).map(
                    |surface| {
                        let answer = json!({ "surface": surface });
                        self.call_in_order(
                            view_calls::ORDER,
                            command,
                            move |calls| calls("viewReload", json!({ "surface": surface })),
                            move |model, reloaded| {
                                reloaded.map(|_| {
                                    model.answers.insert("core.service.reload".into(), answer);
                                })
                            },
                            cx,
                        )
                    },
                )
            }
            // The view of a tab restarts through the host, which ends it without a failure and creates it again from its record,
            // and the command answers the tab when the host took the reload; a tab that the last placement did not place has no
            // view record ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)).
            ShellCommand::TabReload => {
                let tab = params["tab"].as_str().ok_or_else(|| {
                    format!(
                        "{command}: the parameter tab is {}, not a text",
                        params["tab"]
                    )
                })?;
                if self.model.tab_unloaded(tab) {
                    return Err(format!("tab {tab} is unloaded"));
                }
                if self.surface_plugin(tab).is_none() {
                    return Err(format!("tab {tab} has no view"));
                }
                let (surface, answer) = (tab.to_string(), json!({ "tab": tab }));
                let restarted = tab.to_string();
                self.call_in_order(
                    view_calls::ORDER,
                    command,
                    move |calls| calls("viewReload", json!({ "surface": surface })),
                    move |model, reloaded| {
                        reloaded.map(|_| {
                            // The restarted view ends the failed state of its surface.
                            model.view_reloaded(&restarted);
                            model.answers.insert("core.tab.reload".into(), answer);
                        })
                    },
                    cx,
                );
                Ok(())
            }
            // The host shows the save panel in the project root of the window, or asks a client that watches host.dialog, and
            // answers the chosen file relative to the root or null for a cancel; it refuses a name that is no file name, a window
            // without a project and a place outside the project ([plugin.json](../../../docs/spec/plugins.md#pluginjson)). The panel
            // waits for the person, so it runs in an order of its own.
            ShellCommand::FilePlace => {
                let name = params["name"].as_str().ok_or_else(|| {
                    format!(
                        "{command}: the parameter name is {}, not a text",
                        params["name"]
                    )
                })?;
                let argument = json!({ "name": name });
                self.call_in_order(
                    "file place",
                    command,
                    move |calls| calls("filePlace", argument),
                    |model, placed| {
                        placed.map(|placed| {
                            model.answers.insert("core.file.place".into(), placed);
                        })
                    },
                    cx,
                );
                Ok(())
            }
            // The host creates the folder name in parent and answers its root and identity
            // ([native host](../../../docs/spec/native-host.md)).
            ShellCommand::FolderCreate => {
                let text = |key: &str| {
                    params[key].as_str().ok_or_else(|| {
                        format!(
                            "{command}: the parameter {key} is {}, not a text",
                            params[key]
                        )
                    })
                };
                let argument = json!({"parent": text("parent")?, "name": text("name")?});
                self.call_in_order(
                    "projects",
                    command,
                    move |calls| calls("projectCreate", argument),
                    |model, created| {
                        created.map(|created| {
                            model.answers.insert("core.folder.create".into(), created);
                        })
                    },
                    cx,
                );
                Ok(())
            }
            ShellCommand::SurfaceMenu => {
                let surface = params["surface"].as_str().ok_or_else(|| {
                    format!(
                        "{command}: the parameter surface is {}, not a text",
                        params["surface"]
                    )
                })?;
                let point = match (params["x"].as_f64(), params["y"].as_f64()) {
                    (Some(x), Some(y)) if x.is_finite() && y.is_finite() => (x, y),
                    _ => return Err(format!("{command} requires x and y as finite numbers")),
                };
                if !self.surface_menu(surface, point)? {
                    return Err(format!(
                        "surface {surface}: its plugin declares no surface.menu"
                    ));
                }
                cx.notify();
                Ok(())
            }
            ShellCommand::SecretSet | ShellCommand::SecretClear => {
                self.write_secret(command, params, cx)
            }
            // A command that the workbench runs itself, a press or a key, has no plugin as its caller.
            ShellCommand::SecretRead => self.read_secret(None, params, cx),
            // A command that the workbench runs itself has no surface as its caller, which an owned session refuses.
            ShellCommand::SessionOpen
            | ShellCommand::SessionStart
            | ShellCommand::SessionResize
            | ShellCommand::SessionEnd
            | ShellCommand::SessionInput
            | ShellCommand::SessionSend
            | ShellCommand::SessionSendNow
            | ShellCommand::SessionRead => self.run_session(command, params, None, cx),
            // A command that the workbench runs itself has no plugin as its caller, which no secret setting names as its consumer.
            ShellCommand::SessionSecrets => self.run_session_secrets(None, params, cx),
            // The host checks and stores a role definition and answers the stored definition, or true for a removal; it changes
            // roles.json also when it fails for a tab of the role, so the window reads the role status after each answer
            // ([commands](../../../docs/spec/agent-roles.md#commands)).
            ShellCommand::RoleDefine | ShellCommand::RoleRemove => {
                self.model.role_request(shell, params).map(|request| {
                    let answered = command.to_string();
                    self.call_in_order(
                        "roles",
                        command,
                        move |calls| {
                            let answer = calls("workspace", request);
                            (answer, calls("workspace", json!({"kind": "rolesStatus"})))
                        },
                        move |model, (answer, read)| {
                            model.take_roles(read);
                            model.answers.insert(answered, answer?);
                            Ok(())
                        },
                        cx,
                    )
                })
            }
            // The host reads, installs and changes the setup parts and answers `{parts}`; a refused or failed operation shows
            // `setup: <error>` and keeps the parts of the last answer, and its request answers the error
            // ([agents](../../../docs/spec/settings.md#agents)).
            ShellCommand::SetupCheck | ShellCommand::SetupInstall | ShellCommand::SetupChange => {
                self.model
                    .request_places
                    .insert(command.to_string(), crate::setup::PLACE.to_string());
                let started = match shell {
                    ShellCommand::SetupCheck => Ok(self.model.setup.read()),
                    _ => self.model.setup.operation(command, params),
                };
                match started {
                    Err(error) => self.model.fail(crate::setup::PLACE, error),
                    Ok(call) => {
                        let answered = command.to_string();
                        let (name, argument) = (call.name, call.argument.clone());
                        self.call_in_order(
                            "setup",
                            command,
                            move |calls| calls(name, argument),
                            move |model, answer| {
                                match model.setup.answered(&call, answer) {
                                    Ok(value) => {
                                        model.answers.insert(answered, value);
                                        model.show_part_errors();
                                    }
                                    Err(error) => model.fail(crate::setup::PLACE, error),
                                }
                                Ok(())
                            },
                            cx,
                        );
                    }
                }
                Ok(())
            }
            // A press of Apply has no request to answer.
            ShellCommand::PluginsApply => {
                self.apply_plugins(None, cx);
                Ok(())
            }
            // A run without a request reads the card and answers nothing.
            ShellCommand::CardGet => {
                self.card_get(None, params, cx);
                Ok(())
            }
            ShellCommand::ProjectActivate | ShellCommand::HomeOpen => {
                self.model.opening(params, command).map(|opening| {
                    let command = command.to_string();
                    let replaced = opening.before.replaced.clone();
                    self.settle_replaced(
                        replaced,
                        move |shell, cx| {
                            shell.call_in_order(
                                "projects",
                                &command,
                                move |calls| {
                                    open_through(calls, &opening).map(|opened| (opening.id, opened))
                                },
                                |model, answer| {
                                    answer.and_then(|(id, opened)| model.take_opened(&id, opened))
                                },
                                cx,
                            )
                        },
                        cx,
                    )
                })
            }
            // The pin stores the project record through `workspace patch`, as the page and mygo store it, and the model takes it
            // when the host answers.
            ShellCommand::HomePin => self.model.pin(params).map(|(id, pinned)| {
                let request = json!({"kind": "patch", "id": id, "patch": {"pinned": pinned}});
                self.call_in_order(
                    "projects",
                    command,
                    move |calls| calls("workspace", request),
                    move |model, answer| answer.and_then(|_| model.take_pin(&id, pinned)),
                    cx,
                )
            }),
            ShellCommand::DebugOpen => {
                // A dialog refuses the debug view; an open debug view answers again.
                if !self.model.debug.open {
                    self.model.refuse_modal()?;
                }
                if self.model.debug_opening() {
                    self.record_debug(cx);
                }
                Ok(())
            }
            ShellCommand::DebugView | ShellCommand::DebugSave => self
                .model
                .debug_shown()
                .and_then(|()| {
                    params["path"]
                        .as_str()
                        .map(str::to_string)
                        .ok_or_else(|| format!("{command}: the parameter path is no text"))
                })
                .map(|path| match shell {
                    ShellCommand::DebugView => self.call_in_order(
                        "debug",
                        command,
                        move |calls| {
                            calls("debugRead", json!({"path": path}))
                                .and_then(|read| debug::read_viewing(&read))
                        },
                        |model, read| model.debug_viewed(read),
                        cx,
                    ),
                    _ => {
                        self.model.debug_saving("save", Some(&path));
                        let place = command.to_string();
                        self.call_in_order(
                            "debug",
                            command,
                            move |calls| calls("debugSave", json!({"path": path})),
                            move |model, saved| {
                                let saved = model.debug_saved(saved)?;
                                model.answers.insert(place, saved);
                                Ok(())
                            },
                            cx,
                        )
                    }
                }),
            ShellCommand::DebugState => {
                let path = params["path"]
                    .as_str()
                    .map(str::to_string)
                    .ok_or_else(|| format!("{command}: the parameter path is no text"))?;
                self.model.debug_state(&path).map(|()| {
                    self.call_in_order(
                        "debug",
                        command,
                        {
                            let path = path.clone();
                            move |calls| {
                                calls("debugRead", json!({"path": path}))
                                    .and_then(|read| debug::read_state(&path, &read))
                            }
                        },
                        move |model, read| model.debug_state_read(path, read),
                        cx,
                    )
                })
            }
            ShellCommand::DebugStateCompare => {
                let with = params["with"]
                    .as_str()
                    .ok_or_else(|| format!("{command}: the parameter with is no text"))?;
                self.model.debug_compare(with).map(|read| {
                    if let Some(with) = read {
                        self.call_in_order(
                            "debug",
                            command,
                            {
                                let with = with.clone();
                                move |calls| {
                                    calls("debugRead", json!({"path": with}))
                                        .and_then(|read| debug::read_state(&with, &read))
                                }
                            },
                            move |model, read| model.debug_compared(with, read),
                            cx,
                        )
                    }
                })
            }
            ShellCommand::DebugTimeline => self.model.debug_timeline().map(|request| {
                self.call_in_order(
                    "debug",
                    command,
                    move |calls| {
                        calls("logQuery", Value::Object(request))
                            .and_then(debug_timeline::read_page)
                    },
                    |model, read| model.debug_timeline_shown(read),
                    cx,
                )
            }),
            ShellCommand::DebugTimelineFilter => {
                self.model.debug_filter(params).map(|(filter, request)| {
                    self.call_in_order(
                        "debug",
                        command,
                        move |calls| {
                            calls("logQuery", Value::Object(request))
                                .and_then(debug_timeline::read_page)
                        },
                        move |model, read| model.debug_filtered(filter, read),
                        cx,
                    )
                })
            }
            ShellCommand::DebugTimelineOlder => self.model.debug_older().map(|reading| {
                if let Some(reading) = reading {
                    let token = reading.token;
                    self.call_in_order(
                        "debug",
                        command,
                        move |calls| {
                            calls("logQuery", Value::Object(reading.request))
                                .and_then(debug_timeline::read_page)
                        },
                        move |model, read| model.debug_older_read(token, read),
                        cx,
                    )
                }
            }),
            ShellCommand::DebugTimelineSelect => self.model.debug_select(params),
            ShellCommand::DebugTimelineFollow => self.model.debug_follow(params).map(|resumed| {
                if resumed {
                    self.follow_growth(command, cx);
                }
            }),
            ShellCommand::DebugTimelineContext => self.model.debug_context(params).map(|reading| {
                let token = reading.token;
                self.call_in_order(
                    "debug",
                    command,
                    move |calls| {
                        calls("logQuery", Value::Object(reading.request))
                            .and_then(debug_timeline::read_page)
                    },
                    move |model, read| model.debug_context_read(token, read),
                    cx,
                )
            }),
            ShellCommand::DebugTimelineSave => {
                self.model
                    .debug_save_rows(Timestamp::now())
                    .map(|argument| {
                        let place = command.to_string();
                        self.call_in_order(
                            "debug",
                            command,
                            move |calls| calls("debugSaveText", argument),
                            move |model, saved| {
                                let saved = model.debug_saved(saved)?;
                                model.answers.insert(place, saved);
                                Ok(())
                            },
                            cx,
                        )
                    })
            }
            ShellCommand::DebugSaveAll => self.model.debug_save_all().map(|()| {
                self.call_in_order(
                    "debug",
                    command,
                    |calls| calls("debugSaveAll", Value::Null),
                    |model, started| {
                        let started = model.debug_save_all_started(started)?;
                        model
                            .answers
                            .insert("core.debug.save-all".to_string(), started);
                        Ok(())
                    },
                    cx,
                )
            }),
            ShellCommand::AppUpdate => self.update_app(cx),
            ShellCommand::PluginsInstall
            | ShellCommand::PluginsUpdate
            | ShellCommand::PluginsRemove
            | ShellCommand::PluginsEnable
            | ShellCommand::PluginsDisable => self.run_plugin(command, params, cx),
            ShellCommand::PluginsUpdateAll => self.update_all(cx),
            ShellCommand::PluginsReplace | ShellCommand::PluginsRegistry => {
                plugin_state::check_params(command, params)?;
                let (call, argument) = match shell {
                    ShellCommand::PluginsReplace => {
                        ("sidecarsReplace", json!({"sidecar": params["sidecar"]}))
                    }
                    _ => ("pluginsUseRegistry", json!({"index": params["index"]})),
                };
                self.call_in_order(
                    "plugins",
                    command,
                    move |calls| calls(call, argument),
                    |_, answer| answer.map(drop),
                    cx,
                );
                // core.plugins.registry reads the plugin state again after the call, in the order of the plugin reads; a replacement
                // changes `host.sidecars`, whose `sidecars-changed` event reads it ([plugin commands](../../../docs/spec/settings.md#plugin-commands)).
                if shell == ShellCommand::PluginsRegistry {
                    self.read_plugins(cx);
                }
                Ok(())
            }
            ShellCommand::ProjectsFlush => {
                self.store_geometry(command, cx);
                self.flush_tab_states(cx);
                Ok(())
            }
            ShellCommand::AppRelease => self.model.app.release().map(|page| {
                self.call_in_order(
                    "app-update",
                    command,
                    move |calls| calls("linkOpen", json!({ "url": page })),
                    |_, opened| opened.map(drop),
                    cx,
                )
            }),
            ShellCommand::HomeConfirm => self.model.confirm(params).map(|removed| {
                if let Some(id) = removed {
                    self.remove_project("core.home.remove", id, cx);
                }
            }),
            ShellCommand::ProjectClose => params["id"]
                .as_str()
                .ok_or_else(|| format!("{command}: the parameter id is no text"))
                .and_then(|id| match self.model.project(id) {
                    Some(_) => Ok(id.to_string()),
                    None => Err(format!("{command}: no project {id}")),
                })
                .map(|id| self.close_project(command, id, cx)),
            ShellCommand::SpaceClose => params["id"]
                .as_str()
                .ok_or_else(|| format!("{command}: the parameter id is no text"))
                .map(str::to_string)
                .and_then(|id| self.settle_space_close(command, id, cx)),
            ShellCommand::HomeRemove => params["project"]
                .as_str()
                .ok_or_else(|| format!("{command}: the parameter project is no text"))
                .and_then(|id| match self.model.project(id) {
                    Some(_) => Ok(id.to_string()),
                    None => Err(format!("{command}: no project {id}")),
                })
                .map(|id| self.remove_project(command, id, cx)),
            ShellCommand::HomeOpenPath => {
                let path = params["path"]
                    .as_str()
                    .map(str::trim)
                    .filter(|path| !path.is_empty())
                    .ok_or_else(|| format!("{command}: the parameter path is no path"));
                path.and_then(|path| {
                    let path = path.to_string();
                    self.add_folder(command, cx, move |calls| {
                        calls("projectFolder", json!(path)).map(Some)
                    })
                })
            }
            // An endpoint client opens a folder as the project home form does for a person: the folder becomes a project of the color,
            // `#ffb36b` when it names none and a refusal when no workbench draws it, opens, and the request answers the stored project, as the page and mygo run it.
            ShellCommand::ProjectOpen => {
                // default: the declared schema requires a text root.
                let root = params["root"].as_str().unwrap_or_default().to_string();
                if root.trim().is_empty() {
                    return Err("Project directory is empty".to_string());
                }
                let color = projects::open_color(params)?;
                let answered = command.to_string();
                self.add_folder_then(
                    command,
                    Some(color),
                    cx,
                    move |calls| calls("projectFolder", json!(root)).map(Some),
                    move |model, added| {
                        let record = match &added {
                            Ok(Some(added)) => Some(added.project.record.clone()),
                            _ => None,
                        };
                        model.take_added(added)?;
                        if let Some(record) = record {
                            model.answers.insert(answered, record);
                        }
                        Ok(())
                    },
                )
            }
            // The move and the pin store the project record through `workspace move` and `workspace patch`, as the page and mygo
            // store them, and the model takes them when the host answers; a move past either end moves nothing.
            ShellCommand::ProjectMove => {
                // default: the declared schema requires a text id and an integer delta.
                let id = params["id"].as_str().unwrap_or_default().to_string();
                // default: the declared schema requires a text id and an integer delta, checked before dispatch.
                let delta = params["delta"].as_i64().unwrap_or_default();
                let request = json!({"kind": "move", "id": id, "delta": delta});
                self.call_in_order(
                    "projects",
                    command,
                    move |calls| calls("workspace", request),
                    move |model, answer| answer.map(|_| model.take_move(&id, delta)),
                    cx,
                );
                Ok(())
            }
            // An unload by request answers once the host took the placement without the tab, with the failure of the unload when
            // the host refused that placement, and a tab that is unloaded already answers at once, as the page and mygo answer it
            // ([tab memory](../../../docs/spec/exposure.md#tab-memory)).
            ShellCommand::TabUnload => {
                const ORDER: &str = "surface placement";
                // default: the request refused a tab that is no text (memory_tab), and the unload refuses the empty id.
                let tab = params["tab"].as_str().unwrap_or_default();
                if self.model.tab_unloaded(tab) {
                    return Ok(None);
                }
                self.model
                    .request_places
                    .insert(command.to_string(), "memory saver".to_string());
                self.unload_tab(tab, "command", cx)?;
                if self.placing {
                    let (end, ended) = futures::channel::oneshot::channel();
                    self.placement_ends.push(end);
                    self.hold_order(ORDER, ended, cx);
                }
                Ok(())
            }
            // The host assigns the role in the order of the layout writes, so it finds a tab whose layout the window stored, and a
            // refused role is the answer of the request and the error of the tab
            // ([tab role state](../../../docs/spec/agent-roles.md#tab-role-state)).
            ShellCommand::TabRole => {
                // default: the declared schema requires a text tab and a role that is a text or null, which names the role null.
                let tab = params["tab"].as_str().unwrap_or_default().to_string();
                // default: the declared schema requires a text tab and a role that is text or null.
                let role = params["role"].as_str().unwrap_or("null").to_string();
                let request = json!({"kind": "rolePut", "tab": tab, "role": params["role"]});
                self.write_role(command, tab, request, Some(role), None, cx);
                Ok(())
            }
            // A view runs core.exposure.register through its view call, which records the registration with the generation of
            // its document; any other caller has no view document to register for.
            ShellCommand::ExposureRegister => Err(format!("{command} requires the surface of its caller")),
            // default: the declared schema requires a text tab.
            ShellCommand::TabRead => self
                .model
                // default: the declared schema requires a text tab, checked before dispatch.
                .tab_read(params["tab"].as_str().unwrap_or_default())
                .map(drop),
            // The confirmation names no tab: it runs on the surface of its caller, and its error is the answer of its request
            // ([confirmation](../../../docs/spec/agent-roles.md#confirmation)).
            ShellCommand::TabRoleConfirm => {
                let surface = self.caller["surface"]
                    .as_str()
                    .filter(|_| self.caller["kind"] == "surface")
                    .ok_or_else(|| format!("{command} requires the surface of its caller"))?
                    .to_string();
                let request = json!({"kind": "roleConfirm", "tab": surface, "fingerprint": params["fingerprint"]});
                self.write_role(command, surface, request, None, None, cx);
                Ok(())
            }
            // default: the request refused a tab that is no text (memory_tab), the declared schema requires a boolean keep and
            // numbers x and y, and the memory saver refuses the empty id.
            ShellCommand::TabKeep => self.model.keep_tab(
                // default: the declared schema requires a text tab, checked before dispatch.
                params["tab"].as_str().unwrap_or_default(),
                // default: the declared schema requires a boolean keep, checked before dispatch.
                params["keep"].as_bool().unwrap_or_default(),
            ),
            // The menu of the idle layers of a room opens under its waiting button, which the last frame drew
            // ([layers](../../../docs/spec/plugins.md#layers), Status bar).
            ShellCommand::LayersWaiting => self
                .model
                .waiting_layers(params["room"].as_str(), &self.binder)
                .map(|_| cx.notify()),
            // The menu of the layers of a fold button opens under it, which the last frame drew
            // ([layers](../../../docs/spec/plugins.md#layers), Status bar overflow drawing).
            ShellCommand::LayersFolded => {
                // default: the declared schema requires a kind of fold or lump, checked before dispatch.
                let kind = params["kind"].as_str().unwrap_or_default();
                let fold = self.status_folds.borrow().iter().find(|fold| fold.kind == kind).cloned();
                self.model.folded_layers_menu(kind, fold, &self.binder).map(|_| cx.notify())
            }
            ShellCommand::TabMenu => {
                // default: the declared schema requires a text tab, checked before dispatch.
                let tab = params["tab"].as_str().unwrap_or_default();
                let (x, y) = match (params["x"].as_f64(), params["y"].as_f64()) {
                    (Some(x), Some(y)) if x.is_finite() && y.is_finite() => (x, y),
                    _ => return Err(format!("the menu of tab {tab} needs x and y as numbers")),
                };
                let at = Bounds::new(Point::new(px(x as f32), px(y as f32)), Size::default());
                self.model.tab_menu(tab, at).map(|()| cx.notify())
            }
            ShellCommand::ProjectPin => {
                // default: the declared schema requires a text id and a boolean pinned.
                let id = params["id"].as_str().unwrap_or_default().to_string();
                // default: the declared schema requires a text id and a boolean pinned.
                let pinned = params["pinned"].as_bool().unwrap_or_default();
                let request = json!({"kind": "patch", "id": id, "patch": {"pinned": pinned}});
                self.call_in_order(
                    "projects",
                    command,
                    move |calls| calls("workspace", request),
                    // The host refuses a project that it does not hold; a project that the window does not hold takes nothing.
                    move |model, answer| {
                        answer.map(|_| {
                            if model.project(&id).is_some() {
                                // default: take_pin fails only for a project that the window does not hold.
                                model.take_pin(&id, pinned).unwrap_or_default();
                            }
                        })
                    },
                    cx,
                );
                Ok(())
            }
            ShellCommand::HomeOpenFolder => self.add_folder(command, cx, |calls| {
                match calls("folderChoose", Value::Null)? {
                    Value::Null => Ok(None),
                    Value::String(root) => calls("projectFolder", json!(root)).map(Some),
                    chosen => Err(format!(
                        "folderChoose answered {chosen}, which is no folder"
                    )),
                }
            }),
            ShellCommand::HomeAdd => self.add_folder(command, cx, |calls| {
                let saved = calls("folderSave", json!({"suggestedName": NEW_FOLDER_NAME}))?;
                let path = match saved {
                    Value::Null => return Ok(None),
                    Value::String(path) => path,
                    saved => return Err(format!("folderSave answered {saved}, which is no path")),
                };
                let path = Path::new(&path);
                let (Some(parent), Some(name)) = (
                    path.parent().and_then(Path::to_str),
                    path.file_name().and_then(OsStr::to_str),
                ) else {
                    return Err(format!(
                        "folderSave answered {}, which has no parent folder and name",
                        path.display()
                    ));
                };
                calls("projectCreate", json!({"parent": parent, "name": name})).map(Some)
            }),
            ShellCommand::HomeClone => params["address"]
                .as_str()
                .ok_or_else(|| format!("{command}: the parameter address is no text"))
                .and_then(repository_name)
                .and_then(|(address, name)| {
                    let (address, name) = (address.to_string(), name.to_string());
                    // The home shows the progress line of the clone until the clone answers.
                    let ended = |model: &mut Model, added| {
                        model.cloning = None;
                        model.take_added(added)
                    };
                    let cloning = self.add_folder_then(
                        command,
                        None,
                        cx,
                        move |calls| {
                            let destination = match calls("folderChoose", Value::Null)? {
                                Value::Null => return Ok(None),
                                Value::String(destination) => destination,
                                chosen => {
                                    return Err(format!(
                                        "folderChoose answered {chosen}, which is no folder"
                                    ));
                                }
                            };
                            let target = Path::new(&destination).join(&name);
                            let target = target.to_str().ok_or_else(|| {
                                format!("the target {} is no text", target.display())
                            })?;
                            calls(
                                "projectClone",
                                json!({"address": address, "target": target}),
                            )
                            .map(Some)
                        },
                        ended,
                    );
                    if cloning.is_ok() {
                        self.model.cloning = Some(None);
                    }
                    cloning
                }),
        }
        .map(|()| None)
    }

    /// answer runs the declared command command with params on the model of the window and returns its answer, null for a command
    /// whose result is null and for a command that calls the host, whose answer changes the model when the host answers, or its
    /// error, which the window does not show. Params that the declared schema of the command refuses
    /// run nothing and fail with the refusal ([command parameters](../../../docs/spec/exposure.md#command-parameters)).
    pub fn answer(
        &mut self,
        command: &str,
        params: &Value,
        cx: &mut Context<Self>,
    ) -> Result<Value, String> {
        if let Some(refusal) = declarations()
            .params_refusal(command, params)
            .or_else(|| self.dialog_command_refusal(command))
        {
            return Err(refusal);
        }
        // A command that settles at once stores its answer while it starts, so the stored answer is the answer.
        self.start(command, params, cx)
            .map(|answered| answered.or_else(|| self.model.answers.remove(command)))
            .map(Option::unwrap_or_default)
    }

    /// dialog_command_refusal returns the refusal of a run of the command command, which the window runs and whose declaration
    /// carries `inert`, while the window shows a dialog or a modal, or None: such a command is refused after the check of its params
    /// and before it runs ([dialogs](../../../docs/spec/plugins.md#dialogs)). A declared command that the window does not run is
    /// refused as unregistered by its run.
    fn dialog_command_refusal(&self, command: &str) -> Option<String> {
        if commands::runner(command).is_none() || !declarations().is_inert(command) {
            return None;
        }
        self.model.dialog_refusal()
    }

    /// answer_as is answer for a view call of the tab surface, whose caller is that surface
    /// ([the caller of a command](../../../docs/spec/exposure.md#the-caller-of-a-command)).
    pub fn answer_as(
        &mut self,
        surface: &str,
        command: &str,
        params: &Value,
        cx: &mut Context<Self>,
    ) -> Result<Value, String> {
        self.caller = json!({"kind": "surface", "surface": surface});
        let answered = self.answer(command, params, cx);
        self.caller = json!({"kind": "core"});
        answered
    }

    /// run_checked runs the declared command command of checked with params, which its declared schema takes, on the model of the window and
    /// returns its answer. A command of the card head reads the plane and the elements of the last frame
    /// ([card tools](../../../docs/spec/example-model.md#card-tools)). A command that changed the layout of the shown project stores
    /// it through the host, as the page stores the layout after each change ([persistence](../../../docs/spec/projects.md#persistence)).
    fn run_checked(
        &mut self,
        command: &str,
        checked: Checked,
        params: &Value,
        cx: &mut Context<Self>,
    ) -> Result<Value, String> {
        let before = self.model.layout_write();
        let answer = match checked {
            Checked::Card => {
                let value = self
                    .model
                    .card_command(command, params, &self.binder, self.plane)?;
                // The pick of a folded choice of a group header asks the owner as a press of its segment does
                // ([owned groups](../../../docs/spec/groups.md#owned-groups)).
                match value.get("groupChoice") {
                    Some(choice) => {
                        match self.model.choice_command(
                            "core.group.choice",
                            choice,
                            &self.caller,
                        )? {
                            Asked::Stored => cx.notify(),
                            Asked::Kept => {}
                            Asked::Ask { owner, data } => self.ask_owner(owner, data, cx),
                        }
                        Ok(Value::Null)
                    }
                    None => Ok(value),
                }
            }
            Checked::Layout => {
                self.model
                    .layout_command(command, params, &self.caller, &self.binder, self.plane)
            }
            Checked::Url => self
                .model
                .url_command(command, params, &self.caller, self.plane),
            Checked::Move => self.model.move_command(command, params, self.plane),
            // A plan answers the frames of its cards in the window, so it reads the place of the plane that the last frame drew.
            Checked::Plan => self.model.plan_command(
                command,
                params,
                cards::drawn_plane(&self.binder),
                &self.caller,
            ),
            Checked::Modal => self.model.modal_command(command, params, self.plane),
            // The drag of the chip of a layer names the card under a point of the window, so it reads the place of the plane that the
            // last frame drew.
            Checked::Layer => self.model.layer_command(
                command,
                params,
                self.plane,
                cards::drawn_plane(&self.binder),
            ),
            Checked::Badge => {
                if self.model.badge_command(command, params, &self.caller)? {
                    cx.notify();
                }
                Ok(Value::Null)
            }
            Checked::Choice => {
                match self.model.choice_command(command, params, &self.caller)? {
                    Asked::Stored => cx.notify(),
                    Asked::Kept => {}
                    Asked::Ask { owner, data } => self.ask_owner(owner, data, cx),
                }
                Ok(Value::Null)
            }
            Checked::Sidebar => self.model.sidebar_command(command, params, self.plane),
            Checked::Section => self.model.section_command(command, params, self.plane),
            Checked::Rename => self.model.rename_command(command, params, self.plane),
            Checked::AccountField => self.model.account_field(command, params),
            Checked::Notice => self
                .model
                .notice_command(command, params)
                .map_err(|refusal| refusal.message),
            // The select of the tab of a layer returns it to its home card at its place ([layers](crate::layers)).
            Checked::Model(ModelCommand::TabSelect)
                if self
                    .model
                    // default: the declared schema requires a text tab, checked before dispatch.
                    .is_shown_layer(params["tab"].as_str().unwrap_or_default()) =>
            {
                self.model
                    // default: the declared schema requires a text tab, checked before dispatch.
                    .select_layer_tab(params["tab"].as_str().unwrap_or_default(), self.plane)
            }
            Checked::Model(command) => self.model.run(command, params),
            Checked::Shell(shell) => match shell {
                CheckedCommand::RenameCommit => {
                    if let Committed::Project { id, title } =
                        self.model.commit_rename(self.plane)?
                    {
                        self.store_title(command, id, title, cx);
                    }
                    Ok(Value::Null)
                }
                // The search field of the project home takes the keyboard, where a query or the address of a Git repository is typed
                // ([project home](../../../docs/spec/projects.md#project-home)).
                CheckedCommand::HomeSearchFocus | CheckedCommand::HomeImport => {
                    if self.model.screen() != Screen::Home {
                        return Err("the project home is not shown".to_string());
                    }
                    self.search_focus = true;
                    cx.notify();
                    Ok(Value::Null)
                }
                CheckedCommand::FindFocus => {
                    if self.model.screen() != Screen::Settings {
                        return Err("the settings tab is not shown".to_string());
                    }
                    self.find_focus = true;
                    cx.notify();
                    Ok(Value::Null)
                }
                CheckedCommand::ProjectRename => {
                    let (id, title) = self.model.project_rename(params)?;
                    self.store_title(command, id, title, cx);
                    Ok(Value::Null)
                }
                CheckedCommand::UiFieldSet => {
                    // A request runs it in run_request with the code of its refusal; this path keeps the text.
                    self.spec
                        .field_set(params)
                        .map_err(|refusal| refusal.message)?;
                    cx.notify();
                    Ok(Value::Null)
                }
                CheckedCommand::FocusSet => {
                    self.element_focus = Some(focus_handle_of(&self.binder, params)?);
                    cx.notify();
                    Ok(Value::Null)
                }
            },
        }?;
        // A pick in a surface context menu runs the command of its item on its surface.
        self.run_surface_pick(cx);
        // A tab that the command took out of the window ends its program state and the error of its value.
        self.model.forget_left_programs();
        self.write_layout(before, command, cx);
        Ok(answer)
    }

    /// store_title stores the title title of the project id through `workspace patch`, as the pin stores the project record, and the
    /// model takes it when the host answers.
    fn store_title(&mut self, command: &str, id: String, title: String, cx: &mut Context<Self>) {
        let request = json!({"kind": "patch", "id": id, "patch": {"title": title}});
        self.call_in_order(
            "projects",
            command,
            move |calls| calls("workspace", request),
            move |model, answer| answer.and_then(|_| model.take_title(&id, &title)),
            cx,
        );
    }

    /// write_layout stores the layout of the shown project through the host when it differs from before, the layout write of the
    /// model before a change, and shows a refused write as an error of place. A write that drops a tab or a space of the same
    /// project makes a retain due, which follows the write in its order ([send_retain](Shell::send_retain)). The entries of the tab
    /// state store of the tabs that the write drops, and of their tab overlays, are removed once the host confirms the write; a
    /// refused write removes none ([persistence](../../../docs/spec/projects.md#persistence)).
    fn write_layout(&mut self, before: Option<Value>, place: &str, cx: &mut Context<Self>) {
        // A change of the layout that removed the owner of a group releases the group, and the write stores it so
        // ([owned groups](../../../docs/spec/groups.md#owned-groups)).
        self.model.release_groups();
        if let Some(write) = self
            .model
            .layout_write()
            .filter(|after| before.as_ref() != Some(after))
        {
            let mut dropped = Vec::new();
            if let Some(before) = before.filter(|before| before["id"] == write["id"]) {
                self.model.sessions.retain |= session_recovery::left_layouts(&before, &write);
                // A layout that the window cannot read drops no tab that it knows, so the write removes no entry; the
                // reconcile of the next load removes the entries of the tabs that no layout holds.
                if let (Ok(held), Ok(kept)) = (
                    space_tab_ids(&before["patch"]),
                    space_tab_ids(&write["patch"]),
                ) {
                    dropped = held.into_iter().filter(|tab| !kept.contains(tab)).collect();
                }
            }
            self.call_in_order(
                "layout",
                place,
                move |calls| calls("workspace", write),
                move |model, written| {
                    written?;
                    model.tab_states.remove_tabs(&dropped);
                    model.drop_tab_files(&dropped);
                    Ok(())
                },
                cx,
            );
        }
    }

    /// program_status takes value, the value that the watch of the program status of the surface of tab delivered
    /// ([following](../../../docs/spec/program-state.md#following)), checks it and shows a refused value as an error with the source
    /// `program <tab>` (`Model::program_status`), writes the overlays that the change stored on the tabs through the host, as the page
    /// writes the layout after it stores them, and draws the window again.
    pub fn program_status(
        &mut self,
        tab: &str,
        status: &str,
        value: &Value,
        cx: &mut Context<Self>,
    ) {
        let before = self.model.layout_write();
        self.model.program_status(tab, status, value);
        self.write_layout(before, "workspace", cx);
        cx.notify();
    }

    /// program_event takes value, the member `program` of the event `program.state` that the sidecar sidecar sent for the background
    /// session of tab ([background sessions](../../../docs/spec/program-state.md#background-sessions)), checks it and shows a refused
    /// value as an error with the source `program <tab>` (`Model::program_event`), writes the overlays that the change stored on the
    /// tabs through the host and draws the window again.
    pub fn program_event(
        &mut self,
        tab: &str,
        sidecar: &str,
        value: &Value,
        cx: &mut Context<Self>,
    ) {
        let before = self.model.layout_write();
        self.model.program_event(tab, sidecar, value);
        self.write_layout(before, "workspace", cx);
        cx.notify();
    }

    /// program_end ends the program state of the background session of tab and the error of its value (`Model::program_end`) and
    /// draws the window again.
    pub fn program_end(&mut self, tab: &str, cx: &mut Context<Self>) {
        self.model.program_end(tab);
        cx.notify();
    }

    /// settle_modified asks about each modified tab of scope before an operation proceeds, one tab at a time
    /// ([modified tabs](crate::modified_tabs)), and runs done with true when every tab was answered with Close without saving, at once for a
    /// scope without a modified tab, and with false when a tab was kept or the questions failed. A project tab that the window does
    /// not show opens through the host as `core.project.activate` opens it. A settle that starts while another asks ends the other
    /// with false, as a new question replaces the open one. A failure shows its error at the place `tabs`.
    pub fn settle_modified(
        &mut self,
        scope: Settle,
        done: impl FnOnce(&mut Shell, bool, &mut Context<Shell>) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.settle_asking(scope, Unsaved::Settle, done, cx);
    }

    /// settle_asking settles the modified tabs of scope as [settle_modified](Self::settle_modified) does, with the question then:
    /// the question of a removal or the question of the apply of a plugin change.
    fn settle_asking(
        &mut self,
        scope: Settle,
        then: Unsaved,
        done: impl FnOnce(&mut Shell, bool, &mut Context<Shell>) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.end_settling(false, cx);
        match self.model.unsettled(&scope) {
            Ok(queue) => {
                self.settling = Some(Settling {
                    queue: queue.into(),
                    then,
                    step: SettleStep::Opening,
                    done: Box::new(done),
                });
                self.settle_next(cx);
            }
            Err(error) => {
                self.model.fail("tabs", error);
                done(self, false, cx);
                cx.notify();
            }
        }
    }

    /// settle_next asks about the next tab of the running settle that is still modified, after the window shows its project and its
    /// space, and ends the settle with true after the last one.
    fn settle_next(&mut self, cx: &mut Context<Self>) {
        let next = loop {
            let Some(settling) = self.settling.as_mut() else {
                return;
            };
            match settling.queue.pop_front() {
                None => break None,
                Some(at) if self.model.still_unsettled(&at) => break Some(at),
                Some(_) => {}
            }
        };
        let Some(at) = next else {
            self.end_settling(true, cx);
            return;
        };
        if self.model.shown.as_deref() == Some(at.project.as_str()) {
            self.settle_show(at, cx);
            return;
        }
        let opening = self
            .model
            .project(&at.project)
            .ok_or_else(|| format!("no project {}", at.project))
            .and_then(|project| Opening::of(project, false));
        match opening {
            Ok(opening) => self.then_in_order(
                "projects",
                move |calls| open_through(calls, &opening).map(|opened| (opening.id, opened)),
                move |shell, answer, cx| match answer
                    .and_then(|(id, opened)| shell.model.take_opened(&id, opened))
                {
                    Ok(()) => shell.settle_show(at, cx),
                    Err(error) => {
                        shell.model.fail("tabs", error);
                        shell.end_settling(false, cx);
                    }
                },
                cx,
            ),
            Err(error) => {
                self.model.fail("tabs", error);
                self.end_settling(false, cx);
            }
        }
    }

    /// settle_show shows the space of at, whose project the window shows, and leaves the question to the frame that draws it.
    fn settle_show(&mut self, at: Unsettled, cx: &mut Context<Self>) {
        let before = self.model.layout_write();
        let shown = self.model.show_unsettled(&at);
        self.write_layout(before, "tabs", cx);
        match shown {
            Ok(()) => {
                if let Some(settling) = self.settling.as_mut() {
                    settling.step = SettleStep::Showing(at);
                }
            }
            Err(error) => {
                self.model.fail("tabs", error);
                self.end_settling(false, cx);
            }
        }
        cx.notify();
    }

    /// settle_frame takes the step of the running settle after a frame: it asks at the tab that the frame drew, and goes on or ends
    /// with the answer to the open question.
    fn settle_frame(&mut self, cx: &mut Context<Self>) {
        let Some((step, then)) = self
            .settling
            .as_ref()
            .map(|settling| (settling.step.clone(), settling.then.clone()))
        else {
            return;
        };
        match step {
            SettleStep::Opening => {}
            SettleStep::Showing(at) => {
                if !self.model.unsettled_shown(&at) {
                    return;
                }
                match self.model.ask_settle(&at, then, &self.binder, self.plane) {
                    Ok(true) => {
                        if let Some(settling) = self.settling.as_mut() {
                            settling.step = SettleStep::Asked(at);
                        }
                    }
                    Ok(false) => {}
                    Err(error) => {
                        self.model.fail("tabs", error);
                        self.end_settling(false, cx);
                    }
                }
                cx.notify();
            }
            SettleStep::Asked(at) => match self.model.settle_answer(&at.tab, &then) {
                None => {}
                Some(true) => {
                    if let Some(settling) = self.settling.as_mut() {
                        settling.step = SettleStep::Opening;
                    }
                    self.settle_next(cx);
                }
                Some(false) => self.end_settling(false, cx),
            },
        }
    }

    /// end_settling ends the running settle, closes its open question and runs its done with settled.
    fn end_settling(&mut self, settled: bool, cx: &mut Context<Self>) {
        if let Some(settling) = self.settling.take() {
            self.model.end_settle();
            (settling.done)(self, settled, cx);
            cx.notify();
        }
    }

    /// window_ready reports the window ready with the host call `windowReady` after the registry read that the window started, as a
    /// main page reports ready after it read the registry at its start ([workbench](../../../docs/spec/hosts.md#workbench)): the host
    /// then sends the window its close questions, its first responder and the record of the project activities.
    pub fn window_ready(&mut self, cx: &mut Context<Self>) {
        self.call_in_order(
            "workspace-read",
            "window",
            |calls| calls("windowReady", Value::Null),
            |_, ready| ready.map(drop),
            cx,
        );
    }

    /// start_at shows the project that the address of the window names and then reports the window ready; a window whose address names
    /// no project starts at the project home ([project opening](../../../docs/spec/projects.md#project-opening)).
    pub fn start_at(&mut self, project: Option<String>, cx: &mut Context<Self>) {
        let Some(id) = project else {
            self.window_ready(cx);
            return;
        };
        self.starting = Some(id.clone());
        // The registry read that the window started gives the project record.
        self.then_in_order(
            "workspace-read",
            |_| (),
            move |shell, (), cx| {
                // default: a project that left the registry opens nothing, so the window starts at the project home.
                if shell.model.project(&id).is_some() {
                    shell.perform("core.project.activate", &json!({"id": id}), cx);
                }
                shell.then_in_order(
                    "projects",
                    |_| (),
                    |shell, (), cx| {
                        shell.starting = None;
                        shell.window_ready(cx);
                    },
                    cx,
                );
            },
            cx,
        );
    }

    /// addressed returns the project that the address of the window names for the next start of its workbench: the project that the
    /// start still opens or that the window shows, and None for a window that shows the project home.
    pub fn addressed(&self) -> Option<&str> {
        self.starting.as_deref().or_else(|| {
            self.model
                .shown
                .as_deref()
                .filter(|_| !self.model.browsing)
        })
    }

    /// project_activated answers the event `project-activate`, with which the host asks this window to show the project that it owns
    /// ([project opening](../../../docs/spec/projects.md#project-opening)).
    pub fn project_activated(&mut self, payload: &Value, cx: &mut Context<Self>) {
        let params = json!({"id": payload});
        // Another window may have added the project, so the window reads the registry first.
        self.read_workspace(cx);
        self.then_in_order(
            "workspace-read",
            |_| (),
            move |shell, (), cx| shell.perform("core.project.activate", &params, cx),
            cx,
        );
    }

    /// close_request answers the event `project-close-request`, in which the host asks the window to close for a close or a quit
    /// ([window close](crate::window_close)): the close waits for the registry reads that the window started before it (`registry`),
    /// asks about each modified tab of the window (`tabs`), saves the geometry and waits for every host call of the window (`save`),
    /// and answers `windowClose`, or `windowCloseKept` when a tab was kept (`close`). A request while a close is pending is that
    /// close.
    pub fn close_request(&mut self, cx: &mut Context<Self>) {
        if self.model.closing.is_some() {
            return;
        }
        self.close_step(Some("registry"), cx);
        self.then_in_order(
            "workspace-read",
            |_| (),
            |shell, (), cx| {
                shell.close_step(Some("tabs"), cx);
                shell.settle_modified(
                    Settle::Window,
                    |shell, settled, cx| match settled {
                        true => shell.close_save(cx),
                        false => shell.close_end("windowCloseKept", cx),
                    },
                    cx,
                );
            },
            cx,
        );
    }

    /// close_step keeps step as the step of the close of the window that `core.window.close` reports.
    fn close_step(&mut self, step: Option<&'static str>, cx: &mut Context<Self>) {
        self.model.closing = step;
        cx.notify();
    }

    /// close_save stores the geometry of the shown project and the changed entries of the tab state store as `core.projects.flush`
    /// does and ends the close with `windowClose` once every host call that the window started has answered, the writes of the
    /// layout and the settings among them.
    fn close_save(&mut self, cx: &mut Context<Self>) {
        self.close_step(Some("save"), cx);
        self.store_geometry("window close", cx);
        self.flush_tab_states(cx);
        // The save of the close writes the session of each tab with document regions before the host closes them
        // ([tab sessions](crate::tab_sessions)).
        self.session_delay = None;
        self.tab_sessions.take_pending();
        for tab in self.view_regions.surfaces() {
            self.capture_session(
                tab.clone(),
                move |shell, captured, _| {
                    if let Err(error) = captured {
                        shell.model.fail(
                            &format!("tab session {tab}"),
                            format!("tab session of {tab}: {error}"),
                        );
                    }
                },
                cx,
            );
        }
        let ended = self.orders_ended(cx);
        cx.spawn(async move |shell, cx| {
            for order in ended {
                // default: an order whose task the shell dropped ended with the shell, whose update below then fails.
                let _ = order.await;
            }
            shell
                .update(cx, |shell, cx| shell.close_end("windowClose", cx))
                // default: an update fails only for a shell that ended, whose window closed, which ends the close.
                .unwrap_or_default();
        })
        .detach();
    }

    /// close_end answers the close with the host call call, `windowClose` or `windowCloseKept`, and ends the step when the host
    /// answers; a failed call shows its error at the place `window close`.
    fn close_end(&mut self, call: &'static str, cx: &mut Context<Self>) {
        self.close_step(Some("close"), cx);
        self.then_in_order(
            "window",
            move |calls| calls(call, Value::Null),
            |shell, answer, cx| {
                if let Err(error) = answer {
                    shell.model.fail("window close", error);
                }
                shell.close_step(None, cx);
            },
            cx,
        );
    }

    /// window_responder keeps the first responder of the window that the event `window-responder` gave, and shows the error of a value
    /// of another form at the place `window responder` ([keyboard focus](../../../docs/spec/exposure.md#keyboard-focus)).
    pub fn window_responder(&mut self, payload: &Value, cx: &mut Context<Self>) {
        if let Err(error) = self.model.take_responder(payload) {
            self.model.fail("window responder", error);
            cx.notify();
        }
    }

    /// store_geometry stores the normal geometry of the window as the geometry of the shown project in the order of the layout writes,
    /// after the writes of the layout before it, as `core.projects.flush` and the close of the window save it; a window that shows no
    /// project stores none ([persistence](../../../docs/spec/projects.md#persistence)).
    fn store_geometry(&mut self, place: &str, cx: &mut Context<Self>) {
        let Some((id, stored)) = self.model.shown_geometry() else {
            return;
        };
        self.call_in_order(
            "layout",
            place,
            move |calls| {
                window_ready::store_geometry_through(calls, &id, &stored)
                    .map(|geometry| (id, geometry))
            },
            |model, stored| {
                stored.map(|(id, geometry)| {
                    if let Some(geometry) = geometry {
                        model.take_geometry(&id, geometry);
                    }
                })
            },
            cx,
        );
    }

    /// placement_last answers the request `workbench.placement.last` id when the placement that the window runs or holds has ended,
    /// with the failure of that placement, and at once while none runs
    /// ([host commands](../../../docs/spec/exposure.md#host-entries)).
    fn placement_last(&mut self, id: u64, cx: &mut Context<Self>) {
        if self.placing {
            self.placement_waits.push(id);
            return;
        }
        let answer = self
            .last_placement
            .clone()
            .map(|()| Value::Null)
            .map_err(|message| Refusal {
                code: registry::FAILED,
                message,
            });
        self.send_reply(id, &answer, cx);
    }

    /// remove_request answers the event `project-remove-request` of the host, in which another window asks whether the project
    /// that this window holds may be removed: the window asks about each modified tab of the project and answers
    /// `projectRemoveAnswer {id, allowed}`, allowed false for a kept tab ([settings](../../../docs/spec/projects.md#settings)).
    pub fn remove_request(&mut self, payload: &Value, cx: &mut Context<Self>) {
        const PLACE: &str = "project-remove-request";
        let Some(id) = payload.as_str().map(str::to_string) else {
            self.model
                .fail(PLACE, format!("the project {payload} is no text"));
            cx.notify();
            return;
        };
        self.settle_modified(
            Settle::Project(id.clone()),
            move |shell, allowed, cx| {
                shell.call_in_order(
                    "projects",
                    PLACE,
                    move |calls| {
                        calls("projectRemoveAnswer", json!({"id": id, "allowed": allowed}))
                    },
                    |_, answered| answered.map(drop),
                    cx,
                )
            },
            cx,
        );
    }

    /// remove_project removes the project id from the registry through the host calls of command after the questions of its modified
    /// tabs ([Shell::settle_modified]), and takes it out of the window when the host removed it; a kept tab keeps it. A window that
    /// showed the project then opens the first other project that it holds as a project tab, or shows the project home without one
    /// ([settings](../../../docs/spec/projects.md#settings)).
    fn remove_project(&mut self, command: &str, id: String, cx: &mut Context<Self>) {
        let command = command.to_string();
        self.settle_modified(
            Settle::Project(id.clone()),
            move |shell, settled, cx| {
                if settled {
                    shell.remove_settled(&command, id, false, cx);
                }
            },
            cx,
        );
    }

    /// close_project runs `core.project.close {id}`: it removes the project id as remove_project removes it, and the request
    /// answers after the questions and the removal with `{closed}`, false when a kept tab or the host kept the project.
    fn close_project(&mut self, command: &str, id: String, cx: &mut Context<Self>) {
        let command = command.to_string();
        let end = self.hold(cx);
        self.settle_modified(
            Settle::Project(id.clone()),
            move |shell, settled, cx| {
                if settled {
                    shell.remove_settled(&command, id, true, cx);
                } else {
                    shell
                        .model
                        .answers
                        .insert(command, json!({"closed": false}));
                }
                shell.release_after("projects", end, cx);
            },
            cx,
        );
    }

    /// hold holds the answer of each request that runs now until the returned end is sent or dropped: a request answers when the
    /// host calls that it started have answered, and an operation that waits for the questions of modified tabs starts its host
    /// calls only after the person answered them.
    fn hold(&mut self, cx: &mut Context<Self>) -> futures::channel::oneshot::Sender<()> {
        let previous = self.orders.remove(HELD);
        let (end, ended) = futures::channel::oneshot::channel();
        let task = cx.spawn(async move |_, _| {
            if let Some(previous) = previous {
                previous.await;
            }
            // default: an end that was dropped ended with its operation, which holds the requests no longer.
            let _ = ended.await;
        });
        self.orders.insert(HELD, task);
        end
    }

    /// release_after sends end, which hold returned, after the host calls of order that the window started so far have answered.
    fn release_after(
        &mut self,
        order: &'static str,
        end: futures::channel::oneshot::Sender<()>,
        cx: &mut Context<Self>,
    ) {
        self.then_in_order(
            order,
            |_| (),
            move |_, (), _| {
                // default: a request whose answer waited for end ended with its window and reads it no more.
                let _ = end.send(());
            },
            cx,
        );
    }

    /// settle_space_close runs `core.space.close {id}`: it asks about each modified tab of the space id of the shown project and
    /// closes the space after the questions, and the request answers with `{closed}`, false when a tab was kept or the space is the
    /// only one.
    fn settle_space_close(
        &mut self,
        command: &str,
        id: String,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let Some(project) = self.model.space_closing(&id)? else {
            self.model
                .answers
                .insert(command.to_string(), json!({"closed": false}));
            return Ok(());
        };
        let command = command.to_string();
        let end = self.hold(cx);
        let scope = Settle::Space {
            project: project.clone(),
            space: id.clone(),
        };
        self.settle_modified(
            scope,
            move |shell, settled, cx| {
                let closed = if settled {
                    let before = shell.model.layout_write();
                    let closed = shell.model.close_space(&project, &id);
                    shell.model.forget_left_programs();
                    shell.write_layout(before, &command, cx);
                    closed
                } else {
                    Ok(false)
                };
                match closed {
                    Ok(closed) => {
                        shell
                            .model
                            .answers
                            .insert(command, json!({"closed": closed}));
                    }
                    Err(error) => shell.model.fail(&command, error),
                }
                shell.release_after("layout", end, cx);
            },
            cx,
        );
        Ok(())
    }

    /// remove_settled removes the project id, whose modified tabs were answered, as remove_project states, and with answering it
    /// stores the answer `{closed}` of command.
    fn remove_settled(
        &mut self,
        command: &str,
        id: String,
        answering: bool,
        cx: &mut Context<Self>,
    ) {
        let answered = answering.then(|| command.to_string());
        let model = &self.model;
        // The window holds the next project as a project tab already, so its open asks for no separate window.
        let next = (model.shown.as_deref() == Some(id.as_str()))
            .then(|| {
                model
                    .open
                    .iter()
                    .filter(|open| **open != id)
                    .find_map(|open| model.project(open))
            })
            .flatten()
            .map(|project| Opening::of(project, false));
        self.call_in_order(
            "projects",
            command,
            move |calls| {
                if !remove_through(calls, &id)? {
                    return Ok(None);
                }
                let opened = next.map(|opening| {
                    opening.and_then(|opening| {
                        open_through(calls, &opening).map(|opened| (opening.id, opened))
                    })
                });
                Ok(Some((id, opened)))
            },
            move |model, answer: Result<Option<Removed>, String>| {
                let removed = answer?;
                if let Some(command) = answered {
                    model
                        .answers
                        .insert(command, json!({"closed": removed.is_some()}));
                }
                let Some((id, opened)) = removed else {
                    return Ok(());
                };
                model.drop_project(&id);
                opened.map_or(Ok(()), |opened| {
                    opened.and_then(|(next, opened)| model.take_opened(&next, opened))
                })
            },
            cx,
        );
    }

    /// choose_folder runs `core.settings.choose-folder {key, scope}` in the order of the settings writes: it shows the folder dialog of
    /// the host, `folderChoose`, and stores the chosen folder as `core.settings.change` stores the value of key in scope; a cancelled
    /// dialog changes nothing, and a refused value or a failed call shows its error at the place of the command.
    fn choose_folder(&mut self, params: &Value, cx: &mut Context<Self>) {
        const COMMAND: &str = "core.settings.choose-folder";
        let previous = self.orders.remove("settings");
        let calls = self.calls.clone();
        let params = params.clone();
        let task = cx.spawn(async move |shell, cx| {
            if let Some(previous) = previous {
                previous.await;
            }
            let chosen = cx
                .background_executor()
                .spawn(async move { calls("folderChoose", Value::Null) })
                .await;
            shell
                .update(cx, |shell, cx| {
                    let stored = match chosen {
                        Ok(Value::Null) => Ok(()),
                        Ok(Value::String(folder)) => {
                            let mut params = params;
                            params["value"] = json!(folder);
                            shell
                                .model
                                .setting_change(&params)
                                .map(|change| shell.store_setting(COMMAND, change, cx))
                        }
                        Ok(chosen) => Err(format!(
                            "folderChoose answered {chosen}, which is no folder"
                        )),
                        Err(error) => Err(error),
                    };
                    if let Err(error) = stored {
                        shell.model.fail(COMMAND, error);
                    }
                    cx.notify();
                })
                // default: an update fails only for a shell that ended, whose window closed before the answer, and the answer of a
                // call of an ended workbench states nothing.
                .unwrap_or_default();
        });
        self.orders.insert("settings", task);
    }

    /// store_setting writes change, which its checks accepted, through the host call `workspace` in the order of the settings writes,
    /// and applies it to the model when the host answers; a failed write shows its error at the place of command.
    fn store_setting(&mut self, command: &str, change: SettingChange, cx: &mut Context<Self>) {
        self.store_setting_then(command, change, |_| {}, cx)
    }

    /// store_setting_then stores change as store_setting does, and runs then on the model after the model applied it.
    fn store_setting_then(
        &mut self,
        command: &str,
        change: SettingChange,
        then: impl FnOnce(&mut Model) + 'static,
        cx: &mut Context<Self>,
    ) {
        let request = change.request();
        self.call_in_order(
            "settings",
            command,
            move |calls| calls("workspace", request),
            move |model, answer| {
                answer.and_then(|_| model.apply_setting(change))?;
                then(model);
                Ok(())
            },
            cx,
        )
    }

    /// store_sets stores the change of the sets that command, a command of the sidebar sets, asks for with params, and shows a failed
    /// write at place; a create answers the id of its set once the change is stored, and the settings tab follows the stored change
    /// ([set editor](../../../docs/spec/settings.md#set-editor)).
    fn store_sets(
        &mut self,
        place: &str,
        command: &str,
        params: &Value,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let (change, created) = self.model.sets_change(command, params)?;
        let set = match created {
            Some(id) => {
                self.model
                    .answers
                    .insert(place.to_string(), json!({"id": id}));
                id
            }
            // The commands other than a create name their set, which sets_change found.
            // default: sets_change found the set of each command other than a create, so its id is text.
            None => params["id"].as_str().unwrap_or_default().to_string(),
        };
        let stored = command.to_string();
        self.store_setting_then(
            place,
            change,
            move |model| model.sets_stored(&stored, &set),
            cx,
        );
        Ok(())
    }

    /// add_folder adds the folder that choose finds through the host calls of command, `{root, identity}` of the host or None for a
    /// dialog that the person cancelled, as a project of the record that the model issues, and opens it
    /// ([project folder](../../../docs/spec/projects.md#project-folder)).
    fn add_folder(
        &mut self,
        command: &str,
        cx: &mut Context<Self>,
        choose: impl FnOnce(&Calls) -> Result<Option<Value>, String> + Send + 'static,
    ) -> Result<(), String> {
        self.add_folder_then(command, None, cx, choose, Model::take_added)
    }

    /// add_folder_then is add_folder whose answer answered puts into the model; a new project takes the color color, or the color
    /// that the window issues when it is None.
    fn add_folder_then(
        &mut self,
        command: &str,
        color: Option<String>,
        cx: &mut Context<Self>,
        choose: impl FnOnce(&Calls) -> Result<Option<Value>, String> + Send + 'static,
        answered: impl FnOnce(&mut Model, Result<Option<Added>, String>) -> Result<(), String> + 'static,
    ) -> Result<(), String> {
        let mut new = self.model.new_project()?;
        if let Some(color) = color {
            new.color = color;
        }
        let separate = self.model.separate();
        let before = self.model.before();
        let command = command.to_string();
        self.settle_replaced(
            before.replaced.clone(),
            move |shell, cx| {
                shell.call_in_order(
                    "projects",
                    &command,
                    move |calls| {
                        choose(calls)?
                            .map(|folder| add_through(calls, &folder, &new, separate, &before))
                            .transpose()
                    },
                    answered,
                    cx,
                )
            },
            cx,
        );
        Ok(())
    }

    /// settle_replaced runs open at once, or, for an open in the opening mode `replace` that replaces the shown project replaced,
    /// after the questions of the modified tabs of that project ([Shell::settle_modified]): a kept tab keeps the shown project and
    /// runs nothing ([settings](../../../docs/spec/projects.md#settings)). A request answers after the open.
    fn settle_replaced(
        &mut self,
        replaced: Option<String>,
        open: impl FnOnce(&mut Shell, &mut Context<Shell>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let Some(replaced) = replaced else {
            open(self, cx);
            return;
        };
        let end = self.hold(cx);
        self.settle_modified(
            Settle::Project(replaced),
            move |shell, settled, cx| {
                if settled {
                    open(shell, cx);
                }
                shell.release_after("projects", end, cx);
            },
            cx,
        );
    }

    /// check_folders asks the host through `projectFolder` for the folder of each check of round, the folder and the number of its
    /// check, and settles each check with its answer; the calls of a new round replace those of the last.
    fn check_folders(&mut self, round: Vec<(String, u64)>, cx: &mut Context<Self>) {
        self.folder_checks = round
            .into_iter()
            .map(|(root, check)| {
                let calls = self.calls.clone();
                cx.spawn(async move |shell, cx| {
                    let asked = root.clone();
                    let answer = cx
                        .background_executor()
                        .spawn(async move { calls("projectFolder", json!(asked)) })
                        .await;
                    shell
                        .update(cx, |shell, cx| {
                            shell.model.settle_folder(&root, check, answer.err());
                            cx.notify();
                        })
                        // default: an update fails only for a shell that ended, whose window closed before the answer, and the
                        // answer of a call of an ended workbench states nothing.
                        .unwrap_or_default();
                })
            })
            .collect();
    }

    /// call_in_order runs work, the host calls of command, with the calls of the window on the background executor after the work of
    /// order before it has answered, and then runs answered with the answer of work on the model and draws the window again; an
    /// error of answered shows as a toast of command. A shell that ended before the answer runs no answer, as a workbench that ended
    /// runs no answer of a call that it made ([workbench](../../../docs/spec/hosts.md#workbench)).
    fn call_in_order<T: Send + 'static>(
        &mut self,
        order: &'static str,
        command: &str,
        work: impl FnOnce(&Calls) -> T + Send + 'static,
        answered: impl FnOnce(&mut Model, T) -> Result<(), String> + 'static,
        cx: &mut Context<Self>,
    ) {
        self.read_in_order(
            order,
            command,
            work,
            |model, answer| answered(model, answer).map(|()| true),
            cx,
        );
    }

    /// read_in_order runs work and answered as call_in_order does, and draws the window again only when answered returns that the
    /// answer changed the model or fails: a read that finds what the window holds draws nothing
    /// ([plugin operations](../../../docs/spec/installation.md#plugin-operations-in-the-application)).
    fn read_in_order<T: Send + 'static>(
        &mut self,
        order: &'static str,
        command: &str,
        work: impl FnOnce(&Calls) -> T + Send + 'static,
        answered: impl FnOnce(&mut Model, T) -> Result<bool, String> + 'static,
        cx: &mut Context<Self>,
    ) {
        let command = command.to_string();
        self.then_in_order(
            order,
            work,
            move |shell, answer, cx| {
                let shown = shell.model.next_failure;
                // default: an answer that does not apply shows its error at the command and counts as a change.
                let changed = match answered(&mut shell.model, answer) {
                    Ok(changed) => {
                        // An operation that succeeded and showed no error recovered its place, so its next error is a new
                        // occurrence ([notices](../../../docs/spec/notifications.md#notices)).
                        if shell.model.next_failure == shown {
                            shell.model.recovered(&command);
                        }
                        changed
                    }
                    Err(error) => {
                        shell.model.fail(&command, error);
                        true
                    }
                };
                shell.tell_following(cx);
                shell.tell_diagnostics(cx);
                shell.follow_plugins(cx);
                if changed {
                    cx.notify();
                }
            },
            cx,
        );
    }

    /// then_in_order runs work on a thread of the background in the order order, after the last call of that order, and gives its
    /// answer to answered with the shell on the thread of the window.
    fn then_in_order<T: Send + 'static>(
        &mut self,
        order: &'static str,
        work: impl FnOnce(&Calls) -> T + Send + 'static,
        answered: impl FnOnce(&mut Shell, T, &mut Context<Shell>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let previous = self.orders.remove(order);
        let calls = self.calls.clone();
        // A write of the settings is being saved from its start until its answer ([settings](../../../docs/spec/projects.md#settings)).
        let saving = order == "settings";
        if saving {
            self.model.settings_saving += 1;
        }
        let task = cx.spawn(async move |shell, cx| {
            if let Some(previous) = previous {
                previous.await;
            }
            let answer = cx
                .background_executor()
                .spawn(async move { work(&calls) })
                .await;
            shell
                .update(cx, |shell, cx| {
                    if saving {
                        shell.model.settings_saving = shell.model.settings_saving.saturating_sub(1);
                    }
                    answered(shell, answer, cx)
                })
                // default: an update fails only for a shell that ended, whose window closed before the answer, and the answer of a
                // call of an ended workbench states nothing.
                .unwrap_or_default();
        });
        self.orders.insert(order, task);
    }
}

/// Caller is who made a request: the surface that made it and the plugin of that surface, both None for a caller that is no surface
/// ([the caller of a command](../../../docs/spec/exposure.md#the-caller-of-a-command)).
struct Caller {
    plugin: Option<String>,
    surface: Option<String>,
    /// kind is the kind of the caller: surface, core or outside.
    kind: String,
}

impl Caller {
    /// value is the caller as a command handler reads it ([the caller of a command](../../../docs/spec/exposure.md#the-caller-of-a-command)).
    fn value(&self) -> Value {
        match &self.surface {
            Some(surface) => json!({"kind": "surface", "surface": surface}),
            None => json!({"kind": self.kind}),
        }
    }
}

/// Run is the end of the run of a window, the drag of a group header ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)):
/// Idle while no released drag waits, and Ending from the release until the placement after it presents, fails or is cancelled, with
/// whether that placement started. The drag itself runs while the model holds it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Run {
    Idle,
    Ending { placed: bool },
}

/// Asker is what an answer that the shell sends after a frame answers: the request `command.run` of its id, or a call of a view.
enum Asker {
    Request(u64),
    View(Call),
}

/// PlacementWork is the host calls of a placement, which a thread of the background executor runs: the answer of the `setTheme`
/// call that goes before it, None without one, and the result of the placement: the preparation that the host
/// answered for a request that it presented, or None for a placement that sent no request.
type PlacementWork =
    Box<dyn FnOnce(&Calls) -> (Option<Result<(), String>>, Result<Option<Value>, String>) + Send>;

/// refuse_placement refuses a placement with error before its preparation and cancels the transaction opened, which no preparation
/// took over.
fn refuse_placement(
    calls: &Calls,
    error: String,
    opened: Option<u64>,
) -> Result<Option<Value>, String> {
    match opened {
        Some(ticket) => match calls("cancelSurfaces", json!({ "ticket": ticket })) {
            Ok(_) => Err(error),
            Err(cancel) => Err(format!("{error}; cancelling the opened layout: {cancel}")),
        },
        None => Err(error),
    }
}

/// send_placement declares each composition of declares, sends the preparation request, presents the preparation that the host
/// answered and returns that preparation. A declaration that fails cancels the transaction opened, which no preparation took over.
fn send_placement(
    calls: &Calls,
    declares: &[Value],
    request: Value,
    opened: Option<u64>,
) -> Result<Value, String> {
    for declare in declares {
        if let Err(error) = calls("compositionDeclare", declare.clone()) {
            return match opened {
                Some(ticket) => match calls("cancelSurfaces", json!({ "ticket": ticket })) {
                    Ok(_) => Err(error),
                    Err(cancel) => Err(format!("{error}; cancelling the opened layout: {cancel}")),
                },
                None => Err(error),
            };
        }
    }
    let prepared = calls("syncSurfaces", request)?;
    let (Some(ticket), Some(placements)) =
        (prepared["ticket"].as_u64(), prepared.get("placements"))
    else {
        return Err(format!(
            "syncSurfaces answered {prepared}, which names no ticket and placements"
        ));
    };
    calls(
        "presentSurfaces",
        json!({"ticket": ticket, "placements": placements, "settled": true}),
    )?;
    Ok(prepared)
}

/// now_ms returns the time of the wall clock in milliseconds since the epoch, the start of an open command of a view.
fn now_ms() -> u64 {
    // default: a wall clock before the epoch gives 0, which no command starts at.
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64)
}

/// focus_handle_of returns the focus handle of the element of `core.focus.set {name, index}` in the tree of the last frame of
/// binder: the element of the name at the index, the first without one. It refuses a name that the declaration does not hold, an
/// index that no element of the name has and an element that takes no keyboard focus
/// ([keyboard focus](../../../docs/spec/exposure.md#keyboard-focus)).
fn focus_handle_of(binder: &Binder, params: &Value) -> Result<FocusHandle, String> {
    // default: the declared schema requires name as a text, which the check of the params ran before.
    let name = params["name"].as_str().unwrap_or_default();
    if !declarations().is_element(name) {
        return Err(format!("unknown element {name}"));
    }
    // default: a request without index names the first element of the name.
    let index = params.get("index").and_then(Value::as_i64).unwrap_or(0);
    let element = usize::try_from(index)
        // silent: a negative index names no element, and the error below reports it.
        .ok()
        .and_then(|at| {
            binder
                .tree()
                .into_iter()
                .filter(|element| element.name == name)
                .nth(at)
        })
        .ok_or_else(|| format!("element {name} has no element at index {index}"))?;
    element
        .focus
        .ok_or_else(|| format!("element {name} at index {index} takes no keyboard focus"))
}

/// read_surface_status reads the status name of the surface surface of the window that shows model: its value, and None for a status
/// that the gpuikit workbench does not serve on a surface ([ON_SURFACE](registry::ON_SURFACE)).
fn read_surface_status(model: &Model, name: &str, surface: &str) -> Option<Result<Value, String>> {
    match name {
        "core.tab.role" => Some(Ok(model.tab_role(surface))),
        _ => None,
    }
}

/// read_status reads the status name of the window that shows model and whose elements record into binder, with the plane of the
/// size plane and the surfaces of the placement held: its value or the error of its read, and None for a status that the gpuikit
/// workbench does not register.
fn read_status(
    model: &Model,
    binder: &Binder,
    plane: Option<Size<Pixels>>,
    held: &Held,
    verifying: &Verifying,
    name: &str,
) -> Option<Result<Value, String>> {
    match name {
        "core.grid" => Some(cards::grid(model, binder, plane)),
        "core.rail" => Some(cards::rail(model, binder, plane)),
        "core.sidebars" => Some(model.sidebars_status(binder, plane, held)),
        "core.diagnostics" => Some(Ok(json!(model.debug_on()))),
        "core.plugin-categories" => Some(Ok(model.plugin_categories())),
        "core.plugin.open-calls" => Some(Ok(model.processes.open_calls())),
        "core.plugin.losses" => Some(Ok(model.processes.losses())),
        "core.plugin.views" => Some(Ok(model.processes.views())),
        "core.pointer" => Some(Ok(model.pointer.status())),
        "core.ui.load" => Some(Ok(model.spec_load.clone())),
        "core.ui.layout" => {
            let surfaces: Vec<Value> = model
                .spec_layouts
                .iter()
                .filter_map(|(id, rects)| rects.status(id))
                .collect();
            Some(Ok(json!({"surfaces": surfaces})))
        }
        "core.surfaces" => {
            let mut listed = view_exposure::surfaces_status(model, held);
            if let Some(rows) = listed.as_array_mut() {
                rows.extend(model.placeholder_rows());
            }
            Some(Ok(listed))
        }
        "core.picker" => Some(model.picker_status()),
        "core.window.close" => Some(Ok(model.window_close_status())),
        "core.focus" => Some(Ok(model.focus_status(binder))),
        "core.workbench.audit" => Some(Ok(json!({"unbound": binder.audit()}))),
        "core.verify" => Some(Ok(plane_verify::verify_status(model, binder, verifying))),
        "core.activity" => Some(model.activity_state()),
        "core.modals" => Some(Ok(model.modals_status())),
        "core.layers" => Some(Ok(model.layers_status())),
        "core.modal" => Some(Ok(model.modal_status())),
        "core.rename" => Some(Ok(model.rename_status())),
        // The drag of the chip of a layer and the drag of a group header are two kinds of one status.
        "core.drag" => Some(Ok(match model.layer_drag_status() {
            Some(layer) => layer,
            None => model.drag_status(),
        })),
        // default: the state of the last drop is null before the first drop.
        "core.drop" => Some(Ok(model.last_drop.clone().unwrap_or(Value::Null))),
        "core.app" => Some(Ok(model.app.status())),
        "core.layout" => Some(Ok(model.layout_status(plane))),
        "core.text" => Some(model.text_status()),
        "core.accounts" => Some(model.accounts_status()),
        "core.sessions" => Some(Ok(model.sessions_status())),
        "core.roles" => Some(model.roles_status()),
        "core.setup" => Some(Ok(model.setup.status())),
        "core.settings.secret" => Some(Ok(model.secrets.status())),
        "core.settings-tab" => Some(Ok(model.settings_tab_status(binder))),
        "core.tab.memory" => Some(model.tab_memory_status()),
        "core.plugins" => Some(model.plugins_status()),
        "core.contributions" => Some(Ok(contributions::status(&model.contributions))),
        "core.debug" => Some(Ok(model.debug_status())),
        "core.appearance" => Some(match &model.appearance {
            Some(mode) => Ok(json!({"mode": mode})),
            None => Err("the system appearance is read before the host reported it".to_string()),
        }),
        "core.toasts" => Some(Ok(model.toasts_status())),
        "core.notices" => Some(Ok(model.notices_status())),
        "core.notifications" => Some(Ok(model.notifications_status())),
        "core.home" => Some(Ok(model.home_status())),
        "core.screen" => Some(Ok(model.screen_status())),
        "core.themes" => Some(Ok(json!(declarations().themes()))),
        "core.projects" => Some(Ok(model.projects_status())),
        "core.project" => Some(Ok(model.project_status())),
        "core.settings" => Some(Ok(model.settings_status())),
        "core.window.workbench" => Some(model.workbench_status()),
        "core.chrome" => Some(Ok(
            json!({"controlsWidth": model.controls_width, "projectTabs": model.applied("projectTabs").0}),
        )),
        _ => None,
    }
}

impl Shell {
    /// give_back_focus keeps the focus of the window when the menu layer opens, before the layer takes the keyboard in the elements
    /// of the frame, and gives it back when the layer has closed: to the element that held it, or to no element when none held it. The
    /// main document of the page keeps its focused element while the layer holds the keyboard in its own web view, so its close gives
    /// the keyboard back to that element ([card tools](../../../docs/spec/example-model.md#card-tools)).
    fn give_back_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match (self.model.picker.is_some(), self.layer_held.is_some()) {
            (true, false) => self.layer_held = Some(window.focused(cx)),
            (false, true) => match self.layer_held.take().flatten() {
                Some(held) => window.focus(&held, cx),
                None => window.blur(cx),
            },
            _ => {}
        }
    }
}

/// The spec surfaces of the window ([spec_host](crate::spec_host)): the view calls `ui.*` of the services, one frame of the mounted
/// surfaces before the window draws, and the presses of their elements, which run on the service of the plugin.
impl Shell {
    /// spec_call serves the view call `ui.*` call. Only a service is served it: `ui.on` subscribes the service of its plugin and is
    /// answered before `ui.mounted` of each mounted surface; a message waits for the next frame of its surface, which answers it.
    fn spec_call(&mut self, call: Call, cx: &mut Context<Self>) {
        if self.model.surface_kind(&call.surface) != SurfaceKind::Service {
            let refusal = format!("view call {} is served only to a service", call.command);
            self.send_view_reply(&call, &Err(view_calls::failed(refusal)), cx);
            return;
        }
        if call.command == "ui.on" {
            self.spec_services
                .insert(call.plugin.clone(), (call.surface.clone(), call.generation));
            self.send_view_reply(&call, &Ok(Value::Null), cx);
            let pushes = self.spec.on(&call.plugin);
            self.push_spec(pushes, cx);
            return;
        }
        // A scroll applies to the drawn list at once and is drawn at the next frame
        // ([messages](../../../docs/spec/plugin-ui.md#messages)).
        if call.command == "ui.scroll" {
            let answer = self
                .spec
                .scroll(&call.plugin, &call.params)
                .map(|()| Value::Null)
                .map_err(view_calls::failed);
            self.send_view_reply(&call, &answer, cx);
            return;
        }
        let (answers, asked) = (self.spec_answers.clone(), call.clone());
        let answer = Box::new(move |answer: Result<SpecReply, String>| {
            let answer = answer
                .map(|reply| json!({"outcome": reply.outcome, "current": reply.current}))
                .map_err(view_calls::failed);
            answers.borrow_mut().push((asked, answer));
        });
        if let Err(refusal) =
            self.spec
                .offer(&call.plugin, &call.command, call.params.clone(), answer)
        {
            self.send_view_reply(&call, &Err(view_calls::failed(refusal)), cx);
        }
    }

    /// push_spec sends each event of pushes to the view of the service of its plugin that subscribed with `ui.on`.
    fn push_spec(&mut self, pushes: Vec<SpecPush>, cx: &mut Context<Self>) {
        for (plugin, name, data) in pushes {
            let Some((surface, generation)) = self.spec_services.get(&plugin).cloned() else {
                continue;
            };
            let event =
                json!({"surface": surface, "generation": generation, "event": name, "data": data});
            self.call_in_order(
                view_calls::ORDER,
                "view event",
                move |calls| calls("viewEvent", event),
                |_, sent| sent.map(drop),
                cx,
            );
        }
    }

    /// spec_frame mounts and unmounts the spec surfaces of the window, applies the messages that each holds, asks the services for the
    /// windows of rows that the trees need, answers the messages and returns the drawn tree of each mounted surface by its id, drawn
    /// with the generated components at the look of the frame.
    fn spec_frame(
        &mut self,
        look: FrameLook,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> BTreeMap<String, Drawn> {
        // silent: a window that drew no plane has no sidebars, and a sidebar that does not read shows its error where it is drawn.
        let sidebars = self.model.drawn_sidebars(self.plane).unwrap_or_default();
        let wanted = self.model.spec_mounts(&sidebars);
        let model = &self.model;
        let pushes = self.spec.sync(wanted, |mount| {
            let declared = model.spec_ui(&mount.plugin, &mount.ui)?;
            let folder = model.plugin_folders.get(&mount.plugin).ok_or_else(|| {
                format!(
                    "ui {}: plugin {} has no release folder",
                    mount.surface, mount.plugin
                )
            })?;
            let spec = std::fs::read_to_string(Path::new(folder).join(&declared.spec)).map_err(
                |error| {
                    format!(
                        "ui {}: spec {} of {}: {error}",
                        mount.surface, declared.spec, mount.plugin
                    )
                },
            )?;
            Ok((spec, declared.max_bytes))
        });
        let statuses = self.spec.statuses();
        for (id, (_, error)) in &statuses {
            let known = self.model.spec_surfaces.get(id).map(|(_, error)| error);
            if let Some(error) = error
                && known != Some(&Some(error.clone()))
            {
                self.model.fail(&format!("ui {id}"), error.clone());
            }
        }
        self.model.spec_surfaces = statuses;
        // The generated kinds draw the element names of the spec trees, which the binder takes as the mounted surfaces declare them,
        // and the model answers their requests as core registers them.
        self.model.spec_elements = self.spec.elements().groups();
        self.binder.set_spec_elements(
            self.model
                .spec_elements
                .values()
                .flatten()
                .cloned()
                .collect(),
        );
        self.push_spec(pushes, cx);
        let mut rows = Vec::new();
        let framed = self.spec.frame();
        // Each process of the load is the service of its plugin.
        let services = &self.spec_services;
        let load = self.spec.load(|plugin| {
            services
                .get(plugin)
                .map(|(service, _)| service.clone())
                // default: a plugin whose service has not started has no service name in the load.
                .unwrap_or_default()
        });
        self.model.spec_load = json!({"plugins": load});
        for (id, frame) in framed {
            // default: a surface that the frame just mounted has its mount, so its plugin is known.
            let plugin = self
                .model
                .spec_surfaces
                .get(&id)
                .map(|(plugin, _)| plugin.clone())
                // default: a surface that the frame just mounted has its mount, so its plugin is known.
                .unwrap_or_default();
            for scrolled in frame.scrolled {
                rows.push((plugin.clone(), "ui.scrolled", json!(scrolled)));
            }
            for request in frame.rows {
                rows.push((plugin.clone(), "ui.rows", json!(request)));
            }
        }
        self.push_spec(rows, cx);
        self.model.events.extend(self.spec.take_events());
        let answers = std::mem::take(&mut *self.spec_answers.borrow_mut());
        for (call, answer) in answers {
            self.send_view_reply(&call, &answer, cx);
        }
        let ids: Vec<String> = self.model.spec_surfaces.keys().cloned().collect();
        // region_frame drops the placement of a region: the root of a region reads its height of the last frame from it.
        let regions = &self.spec.regions;
        self.model
            .spec_layouts
            .retain(|id, _| ids.contains(id) || regions.holds(id));
        let drawn = self.spec_draw(self.binder.clone(), look, ids, window, cx);
        for gap in std::mem::take(&mut *self.spec_gaps.borrow_mut()) {
            self.model.fail("ui", gap);
        }
        drawn
    }

    /// region_frame gives each region that the window shows its state and returns its drawn tree by its id, drawn at look: the region
    /// settings-accounts of each plugin whose accounts the settings tab shows
    /// ([regions](../../../docs/spec/spec-renderer.md#regions-of-the-workbench)).
    fn region_frame(
        &mut self,
        look: FrameLook,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> BTreeMap<String, Drawn> {
        // The until and the resets of an account are written in the time zone of the system (docs/spec/plugins.md#accounts).
        // default: jiff answers UTC for a system that names no time zone.
        let zone = jiff::tz::TimeZone::system();
        let mut ids = Vec::new();
        for plugin in self.model.shown_account_plugins() {
            let declared = match self.model.account_plugin(&plugin) {
                Ok(declared) => declared,
                // invariant: shown_account_plugins lists only plugins that declare accounts.
                Err(error) => panic!("the accounts of {plugin}: {error}"),
            };
            // default: records that the store refuses show no account; the read of the page showed their error when the page appeared.
            let accounts = self.model.account_rows(&plugin).unwrap_or_default();
            // default: a plugin whose row New account was never typed in holds no identifier and no chosen kind.
            let fields = self
                .model
                .accounts
                .new
                .get(&plugin)
                .cloned()
                .unwrap_or_default();
            let state = account_region_state(&plugin, &accounts, &declared, &fields, &zone);
            let id = accounts_region(&plugin);
            match self.spec.regions.give(&id, "settings-accounts", state) {
                Ok(problems) => {
                    for problem in problems {
                        self.model.record_error("ui", &problem);
                    }
                    ids.push(id);
                }
                Err(error) => crate::components::draw_error(format!("the accounts of {plugin}: {error}")),
            }
        }
        let regions = &self.spec.regions;
        self.model
            .spec_layouts
            .retain(|id, _| ids.contains(id) || !regions.holds(id));
        self.spec_draw(self.binder.clone(), look, ids, window, cx)
    }

    /// spec_draw returns the drawn tree of each spec surface of ids that holds a tree, drawn with the generated components at look into
    /// binder, the binder of the window or of its top layer; a press of a drawn element runs through [Shell::spec_press], and a kind
    /// without a component is reported to the next frame of the window.
    fn spec_draw(
        &mut self,
        binder: Rc<Binder>,
        look: FrameLook,
        ids: Vec<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> BTreeMap<String, Drawn> {
        let gaps = self.spec_gaps.clone();
        let report: Rc<dyn Fn(String)> = Rc::new(move |gap| gaps.borrow_mut().push(gap));
        let shell = cx.entity().downgrade();
        // An element keeps the surface that drew it: two surfaces can draw the same element name and the same row.
        let press_of = |surface: &str| {
            let (shell, surface) = (shell.clone(), surface.to_string());
            SpecPress::new(
            move |expose: &str,
                  item: &str,
                  event: &str,
                  chosen: Option<SharedString>,
                  _window: &mut Window,
                  cx: &mut App| {
                let (expose, item, event) =
                    (expose.to_string(), item.to_string(), event.to_string());
                let ran = shell.update(cx, |shell, cx| {
                    shell.spec_press(
                        &surface,
                        &expose,
                        &item,
                        &event,
                        chosen.map(|value| value.to_string()),
                        cx,
                    );
                    cx.notify();
                });
                if let Err(error) = ran {
                    shell_gone(format!(
                        "{expose}: the shell of a drawn spec element is gone: {error}"
                    ));
                }
            },
            )
        };
        let mut drawn = BTreeMap::new();
        for id in ids {
            if let Some(tree) = self.spec.tree(&id) {
                // The layout engine places each drawn node of the surface at its rect in the seat of the root
                // ([placement](../../../docs/spec/spec-layout.md#placement)).
                let rects = self
                    .model
                    .spec_layouts
                    .entry(id.clone())
                    .or_default()
                    .clone();
                let dispatcher = SpecDispatcher::new(
                    "gpuikit",
                    report.clone(),
                    vec![generated_spec_kinds(binder.clone(), look, press_of(&id))],
                )
                .placed(rects.clone());
                // The widgets of a surface keep their state under its id.
                let nodes = window.with_id(SharedString::from(id.clone()), |window| {
                    dispatcher.draw(&id, &tree, window, cx)
                });
                let root = spec_root(nodes, tree, look, rects);
                let root = match self.spec.regions.holds(&id) {
                    true => root.of_content(),
                    false => root,
                };
                drawn.insert(id, Drawn::of(root));
            }
        }
        drawn
    }

    /// spec_press runs the event slot of the element expose in the row item of the spec surface id on the service of its plugin, or of
    /// the region id as a command of core, with the chosen value of a select under params.value. An inert surface runs nothing and
    /// records `workbench.ui.inert`.
    fn spec_press(
        &mut self,
        id: &str,
        expose: &str,
        item: &str,
        slot: &str,
        chosen: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let id = id.to_string();
        // A text widget reports its text and its keys as events of its own; a commit by Enter clears the draft once it ran, and a
        // press or a select the drafts that it read. A row of the suggestion list runs its suggest command, whose answer becomes the
        // draft and the caret.
        let (call, sent, suggest) =
            match self.spec.input(&id, expose, item, slot, chosen.as_deref()) {
                Some(SpecInput::Commit(call, true)) => {
                    (Some(call), vec![expose.to_string()], false)
                }
                Some(SpecInput::Commit(call, false)) => (Some(call), Vec::new(), false),
                Some(SpecInput::Suggest(call)) => (Some(call), Vec::new(), true),
                Some(SpecInput::Drafted | SpecInput::Kept) => {
                    // The caret, the mark or the keys of the suggestion list change what the tree draws.
                    cx.notify();
                    (None, Vec::new(), false)
                }
                None => match self.spec.surface_mut(&id) {
                    Some(surface) => (
                        surface.press(expose, item, slot, chosen.as_deref()),
                        surface.event_drafts(expose, item, slot),
                        false,
                    ),
                    None => (None, Vec::new(), false),
                },
            };
        let Some(call) = call else {
            self.model.events.extend(self.spec.take_events());
            return;
        };
        // The event of a region runs a command of core as a press of the window does, and a command that ran clears the drafts it read.
        if self.spec.regions.holds(&id) {
            if self.performed(&call.command, &Value::Object(call.params), cx) {
                for field in &sent {
                    self.spec.committed(&id, field, item);
                }
            }
            return;
        }
        // The event runs on the view of the service of the plugin, which registered the command, with the drawn revision.
        let Some((service, _)) = self
            .model
            .spec_surfaces
            .get(&id)
            .and_then(|(plugin, _)| self.spec_services.get(plugin))
            .cloned()
        else {
            let refusal = format!("ui {id}: the service of its plugin has not subscribed");
            self.model.fail(&format!("ui {id}"), refusal);
            return;
        };
        let request = crate::spec_host::spec_request(&id, call);
        let (expose, item) = (expose.to_string(), item.to_string());
        let (command, started) = (request.command.clone(), std::time::Instant::now());
        self.request_view(
            &service,
            request,
            move |shell, answer, cx| {
                // default: a press cannot run longer than u64 microseconds.
                let micros = u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX);
                let error = answer
                    .as_ref()
                    .err()
                    .map(|refusal| format!("{}: {}", refusal.code, refusal.message));
                shell.model.events.push(crate::events::command_event(
                    &command,
                    micros,
                    error.as_deref(),
                ));
                spec_answered(shell, answer, &id, (&expose, &item), (&sent, suggest), cx)
            },
            cx,
        );
    }
}

/// spec_answered takes the answer of the service to the press of the element expose in the row item of the spec surface id: a refusal
/// is the error of the surface, a command that ran clears the drafts of the fields sent, and the answer {text, caret} of a suggest
/// command becomes the draft and the caret when suggest holds.
fn spec_answered(
    shell: &mut Shell,
    answer: Result<Value, Refusal>,
    id: &str,
    (expose, item): (&str, &str),
    (sent, suggest): (&[String], bool),
    cx: &mut Context<Shell>,
) {
    match answer {
        Err(refusal) => {
            shell.model.fail(&format!("ui {id}"), refusal.message);
            cx.notify();
        }
        Ok(answer) if suggest => {
            shell.spec.suggested(id, expose, item, &answer);
            cx.notify();
        }
        Ok(_) if !sent.is_empty() => {
            for field in sent {
                shell.spec.committed(id, field, item);
            }
            cx.notify();
        }
        Ok(_) => {}
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The statuses follow each frame: the work deferred here runs after GPUI has drawn the frame, when the binder holds its tree
        // and its reports.
        cx.defer_in(window, |shell, _, cx| shell.publish(cx));
        self.model.window_view.take(window);
        self.give_back_focus(window, cx);
        // The text fields of the filter of the debug timeline show the filter, except the field that the person types in.
        if let Some(timeline) = self.model.debug.timeline.as_ref() {
            for ((member, _, _), field) in
                debug_timeline::FIELDS.iter().zip(&self.fields.debug_filter)
            {
                field.show(timeline.filter.value(member), window, cx);
            }
        }
        // The home checks the folder of each project each time it is shown and each time the projects change.
        match self.model.screen() {
            Screen::Home => {
                if let Some(round) = self.model.folder_round() {
                    self.check_folders(round, cx);
                }
                self.model.show_previews();
            }
            _ => self.model.folders_hidden(),
        }
        // The spec surfaces apply their messages once per frame, before the frame draws their trees with the generated components.
        let spec_look = self
            .model
            .drawn_look()
            // invariant: drawn_look returns a look whose palette reads.
            .map(|applied| applied.frame().expect("the applied theme"));
        // The clock of the window counts the elapsed texts of this frame: none drawn stops its timer.
        crate::spec_surface::spec_clock_frame(window, cx);
        let spec_drawn = RefCell::new(match spec_look {
            Some(look) => self.spec_frame(look, window, cx),
            None => BTreeMap::new(),
        });
        // The regions of the settings tab draw at the look of its content.
        if let Some(look) = self
            .model
            .drawn_look()
            // invariant: drawn_look returns a look whose palette reads.
            .map(|applied| applied.content().expect("the applied theme").unframed())
        {
            let regions = self.region_frame(look, window, cx);
            spec_drawn.borrow_mut().extend(regions);
        }
        crate::spec_surface::spec_clock_framed(window, cx);
        self.hold_toasts(window, cx);
        self.drive_toasts(cx);
        let model = &self.model;
        // A window whose look is not known yet, because its mode is system and the host has not reported the appearance yet, draws
        // nothing, as the page applies no theme before the appearance read.
        let Some(applied) = model.drawn_look() else {
            return Root::new(self.binder.clone()).surfaces(self.surfaces.clone());
        };
        let screen = match (model.screen(), model.opened()) {
            (Screen::Work, None) => Screen::Home,
            (screen, _) => screen,
        };
        // The search field takes the focus when the home is shown, so the keys of the home run while it holds the keyboard
        // ([project home](../../../docs/spec/projects.md#project-home)).
        let asked = std::mem::take(&mut self.search_focus);
        if screen == Screen::Home && (self.drawn != Some(Screen::Home) || asked) {
            self.fields.home_search.focus(window, cx);
        }
        // A command sets the query without the field, as the key of `core.home.search` clears it, and the field shows it.
        let field = self.fields.home_search.state().clone();
        if field.read(cx).value().as_ref() != model.query {
            let query = model.query.clone();
            field.update(cx, |field, cx| field.set_value(query, window, cx));
        }
        // A Number or Slider item of the shown page edits its value in a field that the window keeps across frames.
        if screen == Screen::Settings {
            for key in settings_tab_view::number_keys(model) {
                self.fields
                    .settings_numbers
                    .entry(key)
                    .or_insert_with(|| FieldState::new(window, cx));
            }
            for key in settings_tab_view::text_keys(model, false) {
                self.fields
                    .settings_texts
                    .entry(key)
                    .or_insert_with(|| FieldState::new(window, cx));
            }
            for command in settings_tab_view::search_commands(model) {
                self.fields
                    .settings_searches
                    .entry(command)
                    .or_insert_with(|| FieldState::new(window, cx));
            }
            for key in settings_tab_view::text_keys(model, true) {
                self.fields
                    .settings_secrets
                    .entry(key)
                    .or_insert_with(|| FieldState::new(window, cx));
            }
        }
        if std::mem::take(&mut self.find_focus) && screen == Screen::Settings {
            self.fields.settings_find.focus(window, cx);
        }
        if let Some(focus) = self.element_focus.take() {
            window.focus(&focus, cx);
        }
        self.drawn = Some(screen);
        match (&model.renaming, self.rename_seeded) {
            (Some(renaming), false) => {
                let value = renaming.value.clone();
                self.fields
                    .rename
                    .state()
                    .update(cx, |state, cx| state.set_value(value, window, cx));
                self.rename_seeded = true;
            }
            (None, true) => self.rename_seeded = false,
            _ => {}
        }
        // invariant: drawn_look returns a look whose palette reads, and frame, content and page read only that palette.
        let frame = applied.frame().expect("the applied theme");
        let look = applied.content().expect("the applied theme");
        let draw = Draw {
            binder: &self.binder,
            surfaces: &self.surfaces,
            model,
            applied: &applied,
            fields: &self.fields,
            frame,
            look,
            shell: cx.entity().downgrade(),
            spec: &spec_drawn,
            line_focus: &self.line_focus,
            status_folds: &self.status_folds,
            reduce_motion: crate::components::reduce_motion(window, cx),
        };
        let viewport = window.viewport_size();
        let (width, height) = (viewport.width, viewport.height);
        let top = chrome_height(&frame);
        self.surfaces.drawn(top, viewport);
        let bar = chrome::status_bar_height(&draw);
        let content = (height - top - bar).max(px(0.));
        let root = WindowRoot::new((width, height), frame, applied.font_stack())
            .on_down(press_frame(&draw))
            .on_up(release_pointer(&draw))
            .on_left_release(release_frame(&draw))
            .on_key(&self.root_focus, press_key(&draw))
            .part(chrome_bar(&draw));
        // The settings tab and the project home draw with the look of a page, at no text size factor.
        let page = Draw {
            // invariant: drawn_look returns a look whose palette reads, and page reads only that palette.
            look: applied.page().expect("the applied theme"),
            shell: draw.shell.clone(),
            ..draw
        };
        let root = match (screen, model.opened()) {
            (Screen::Settings, _) => root.part(settings_tab_host(
                width,
                content,
                settings_tab_view::settings_tab(&page),
            )),
            (Screen::Work, Some(project)) => {
                let root = root.part(cards::work(&draw, project, width, content));
                // A shown layer of a spec tab has no view: the window draws its tree at the frame of the layer above the cards, in
                // the order of the raises, as a part of the top layer unless a dialog surface covers the workbench
                // ([seats without a view](../../../docs/spec/spec-renderer.md#seats-without-a-view)).
                let root =
                    match Part::SpecLayers.lies_in_the_layer(model.keyboard_modal().is_some()) {
                        true => root,
                        false => model.spec_layers().into_iter().fold(root, |root, layer| {
                            match spec_drawn.borrow_mut().remove(&layer.surface) {
                                Some(tree) => root.part(spec_layer_part(&layer, tree, None)),
                                None => root,
                            }
                        }),
                    };
                root
            }
            _ => root.part(home_page::home(&page, width, content)),
        };
        let root = root.part(chrome::status_bar(&draw, width, bar, window));
        // A read of the status of the settings tab behind the shown screen lays out its page without drawing it, so the status lists
        // the elements of the page as the page shows them when the tab comes to the front ([status](../../../docs/spec/settings.md#status)).
        let root =
            match !self.behind_read.is_empty() && model.settings.open && screen != Screen::Settings
            {
                true => root.part(Behind::new(
                    self.binder.clone(),
                    Point::new(px(0.), top),
                    Size {
                        width,
                        height: content,
                    },
                    settings_tab_host(width, content, settings_tab_view::settings_tab(&page)),
                )),
                false => root,
            };
        // A dialog surface, the open dialog or the shown modal, stands over the workbench: every element below it is inert and takes
        // no pointer, the title bar included, which the seat of the dialog leaves out, while the error toasts lie above it
        // ([exposure](../../../docs/spec/exposure.md)). The generated backdrop covers the window and occludes it; the host blurs it.
        let covered = model.keyboard_modal().is_some();
        self.binder.cover(covered);
        if let Some(layer) = &self.layer {
            layer.cover(covered);
        }
        // The selection layer belongs to its card: under a dialog surface it stays in the base layer, under the cover and the view of
        // the dialog, as the top layer keeps the stacking order of the window ([top layer](crate::top_layer)).
        let root = match Part::Picker.lies_in_the_layer(covered) {
            true => root,
            false => {
                let anchor = model.picker_anchor(&self.binder, self.plane);
                match picker_part(&draw, anchor, None) {
                    Some(picker) => root.part(picker),
                    None => root,
                }
            }
        };
        let root = match covered {
            true => root.part(crate::components_chrome::DialogBackdrop::new(draw.frame)),
            false => root,
        };
        // The parts of the top layer lie above the cover in the stacking order of the window; once the host opened the top layer of
        // the window, its view draws them ([top layer](crate::top_layer)).
        let root = match self.surfaces.layered() {
            // The selection layer in the window of the top layer takes only the presses of its panel, the input shape of the layer,
            // and no keyboard of the platform, which stays with this window: this window takes the keys of the layer and closes it
            // for a press anywhere in it, as a press outside the panel does in one window ([top layer](crate::top_layer)).
            true => match Part::Picker.lies_in_the_layer(covered) {
                true => match card_commands::layer_relay(&draw) {
                    Some(relay) => root.part(relay),
                    None => root,
                },
                false => root,
            },
            false => {
                let anchor = model.picker_anchor(&self.binder, self.plane);
                let spec = model
                    .spec_layers()
                    .into_iter()
                    .filter_map(|layer| {
                        let tree = spec_drawn.borrow_mut().remove(&layer.surface)?;
                        Some((layer, tree))
                    })
                    .collect();
                top_parts(
                    &draw,
                    &self.surfaces,
                    &self.toast_focus,
                    covered,
                    anchor,
                    viewport,
                    spec,
                    window,
                    cx,
                )
                .into_iter()
                .fold(root, |root, part| root.part(part))
            }
        };
        Root::new(self.binder.clone())
            .surfaces(self.surfaces.clone())
            .part(root)
    }
}

/// shell_gone queues the error of a handler of a drawn element whose shell the window released before the event reached it, once per
/// text, and the handler then does nothing: an event that arrives while a window closes never stops the application.
pub fn shell_gone(text: String) {
    crate::components::draw_error(text);
}

/// default_look returns the look of the declared defaults of the settings in the dark scheme, the look that a window draws when its
/// stored settings give none.
pub fn default_look() -> Applied {
    let d = declarations();
    // default: a setting that workbench.json declares no default for takes the built-in default.
    let text = |key: &str, fallback: &str| d.default(key).as_str().unwrap_or(fallback).to_string();
    // default: a setting that workbench.json declares no default for takes the built-in default.
    let number = |key: &str, fallback: f64| d.default(key).as_f64().unwrap_or(fallback) as f32;
    Applied {
        theme: text("theme", "midnight"),
        mode: "dark".to_string(),
        scheme: "dark".to_string(),
        text_size: number("textSize", 1.),
        gap: number("gap", 12.),
        radius: number("radius", 10.),
        font: text("font", "sans-system"),
        size: number("size", 13.),
    }
}

/// held_surfaces returns the surfaces that held states that the host holds: the surfaces of the request and each spec surface, which
/// has no seat in the request and whose start values the placement holds.
fn held_surfaces(held: &Held) -> HashSet<&str> {
    held.surfaces
        .iter()
        .filter_map(|placed| placed["id"].as_str())
        .chain(held.starts.keys().map(String::as_str))
        .collect()
}
