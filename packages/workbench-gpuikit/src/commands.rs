//! The core commands that the gpuikit workbench runs: each command that the window handles is named once, in the table of the part
//! of the window that runs it, and the dispatch of the shell and of the model reads these tables. A declared core command outside
//! them has no handler in the window, so `exposure.list` answers it as not registered and a request for it fails with the error of
//! an unregistered name ([methods](../../../docs/spec/exposure.md#methods)).

use crate::{
    accounts::{ACCOUNT_COMMANDS, FIELD_COMMANDS},
    card_badge::BADGE_COMMANDS,
    card_commands::CARD_COMMANDS,
    card_moves::MOVE_COMMANDS,
    card_sidebars::SIDEBAR_COMMANDS,
    group_choices::CHOICE_COMMANDS,
    layers::LAYER_COMMANDS,
    layout_operations::LAYOUT_COMMANDS,
    layout_plan::PLAN_COMMANDS,
    modals::MODAL_COMMANDS,
    notices::NOTICE_COMMANDS,
    rename::RENAME_COMMANDS,
    sidebar_sections::SECTION_COMMANDS,
    text_size::TEXT_COMMANDS,
    url_open::URL_COMMANDS,
};

/// named declares the enum kind of the commands of one part of the window and the table of their names, from which the enum maps a
/// name to its command and a command to its name; a match on the enum then handles every command of the table.
macro_rules! named {
    ($(#[$doc:meta])* $kind:ident, $table:ident { $($variant:ident = $name:literal,)* }) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum $kind {
            $($variant,)*
        }

        /// The name of each command of the enum.
        const $table: &[(&str, $kind)] = &[$(($name, $kind::$variant),)*];

        impl $kind {
            /// of returns the command of the name name, or None for a name that is no command of the enum.
            pub fn of(name: &str) -> Option<Self> {
                $table
                    .iter()
                    .find(|(declared, _)| *declared == name)
                    .map(|(_, command)| *command)
            }

            /// name returns the declared name of the command.
            pub fn name(self) -> &'static str {
                match self {
                    $(Self::$variant => $name,)*
                }
            }
        }
    };
}

named! {
    /// ShellCommand is a command that the shell runs itself, most of them through the host.
    ShellCommand, SHELL_COMMANDS {
        SettingsChange = "core.settings.change",
        SidebarToggle = "core.sidebar.toggle",
        SettingsTheme = "core.settings.theme",
        SettingsDebug = "core.settings.debug",
        SettingsReset = "core.settings.reset",
        SettingsSet = "core.settings.set",
        SettingsLink = "core.settings.link",
        SetsCreate = "core.settings.sets.create",
        SetsUpdate = "core.settings.sets.update",
        SetsRow = "core.settings.sets.row",
        SetsDelete = "core.settings.sets.delete",
        SettingsTabConfirm = "core.settings-tab.confirm",
        SettingsTabUndo = "core.settings-tab.undo",
        SettingsChooseFolder = "core.settings.choose-folder",
        ServiceReload = "core.service.reload",
        TabReload = "core.tab.reload",
        SurfaceMenu = "core.surface.menu",
        FilePlace = "core.file.place",
        FolderCreate = "core.folder.create",
        SecretSet = "core.settings.secret.set",
        SecretClear = "core.settings.secret.clear",
        SecretRead = "core.settings.secret.read",
        ProjectActivate = "core.project.activate",
        ProjectClose = "core.project.close",
        SpaceClose = "core.space.close",
        HomeOpen = "core.home.open",
        HomePin = "core.home.pin",
        DebugOpen = "core.debug.open",
        DebugView = "core.debug.view",
        DebugSave = "core.debug.save",
        DebugState = "core.debug.state",
        DebugStateCompare = "core.debug.state.compare",
        DebugTimeline = "core.debug.timeline",
        DebugTimelineFilter = "core.debug.timeline.filter",
        DebugTimelineOlder = "core.debug.timeline.older",
        DebugTimelineSelect = "core.debug.timeline.select",
        DebugTimelineFollow = "core.debug.timeline.follow",
        DebugTimelineContext = "core.debug.timeline.context",
        DebugTimelineSave = "core.debug.timeline.save",
        DebugSaveAll = "core.debug.save-all",
        AppUpdate = "core.app.update",
        AppRelease = "core.app.release",
        HomeConfirm = "core.home.confirm",
        HomeRemove = "core.home.remove",
        HomeOpenPath = "core.home.open-path",
        HomeOpenFolder = "core.home.open-folder",
        HomeAdd = "core.home.add",
        HomeClone = "core.home.clone",
        PluginsInstall = "core.plugins.install",
        PluginsUpdate = "core.plugins.update",
        PluginsRemove = "core.plugins.remove",
        PluginsEnable = "core.plugins.enable",
        PluginsDisable = "core.plugins.disable",
        PluginsUpdateAll = "core.plugins.update-all",
        PluginsReplace = "core.plugins.replace",
        PluginsRegistry = "core.plugins.registry",
        SessionOpen = "core.session.open",
        SessionStart = "core.session.start",
        SessionSecrets = "core.session.secrets",
        SessionResize = "core.session.resize",
        SessionEnd = "core.session.end",
        SessionInput = "core.session.input",
        SessionSend = "core.session.send",
        SessionSendNow = "core.session.sendnow",
        SessionRead = "core.session.read",
        ProjectsFlush = "core.projects.flush",
        RoleDefine = "core.role.define",
        RoleRemove = "core.role.remove",
        PluginsApply = "core.plugins.apply",
        CardGet = "core.card.get",
        SetupCheck = "core.setup.check",
        SetupInstall = "core.setup.install",
        SetupChange = "core.setup.change",
        ProjectOpen = "core.project.open",
        ProjectMove = "core.project.move",
        ProjectPin = "core.project.pin",
        TabUnload = "core.tab.unload",
        TabKeep = "core.tab.keep",
        TabMenu = "core.tab.menu",
        LayersWaiting = "core.layers.waiting",
        LayersFolded = "core.layers.folded",
        TabRole = "core.tab.role",
        TabRoleConfirm = "core.tab.role.confirm",
        TabRead = "core.tab.read",
        ExposureRegister = "core.exposure.register",
    }
}

named! {
    /// CheckedCommand is a command that the shell runs on the model and the elements of the window and that answers at once.
    CheckedCommand, CHECKED_COMMANDS {
        RenameCommit = "core.rename.commit",
        HomeSearchFocus = "core.home.search.focus",
        HomeImport = "core.home.import",
        FindFocus = "core.settings-tab.find.focus",
        ProjectRename = "core.project.rename",
        FocusSet = "core.focus.set",
        UiFieldSet = "core.ui.field.set",
    }
}

named! {
    /// ModelCommand is a command that the model runs alone.
    ModelCommand, MODEL_COMMANDS {
        ProjectsBrowse = "core.projects.browse",
        HomeShow = "core.home.show",
        HomeSearch = "core.home.search",
        HomeSelect = "core.home.select",
        HomeBack = "core.home.back",
        SpaceActivate = "core.space.activate",
        SpaceAdd = "core.space.add",
        TabSelect = "core.tab.select",
        SettingsOpen = "core.settings.open",
        SettingsClose = "core.settings.close",
        SettingsTabNav = "core.settings-tab.nav",
        SettingsTabPlugin = "core.settings-tab.plugin",
        SettingsTabBack = "core.settings-tab.back",
        SettingsTabScope = "core.settings-tab.scope",
        SettingsTabEdit = "core.settings-tab.edit",
        SettingsTabFind = "core.settings-tab.find",
        SettingsTabFilter = "core.settings-tab.filter",
        SettingsTabSearch = "core.settings-tab.search",
        SettingsTabBrowse = "core.settings-tab.browse",
        NoticesToggle = "core.notices.toggle",
        NoticesClose = "core.notices.close",
        DebugClose = "core.debug.close",
        DebugList = "core.debug.list",
        TabOverlay = "core.tab.overlay",
        ToastsList = "core.toasts.list",
        PluginsBrowse = "core.plugins.browse",
        PluginsShowUpdates = "core.plugins.show-updates",
    }
}

/// Runner is the part of the window that runs a core command: a command that the shell runs through the host, or one that answers
/// at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Runner {
    Shell(ShellCommand),
    /// A command of [ACCOUNT_COMMANDS].
    Account,
    /// A command of [TEXT_COMMANDS].
    Text,
    Checked(Checked),
}

/// Checked is a command that answers at once and whose change of the layout the shell stores: a command of one of the named enums,
/// or a command of the table of a module whose function runs each command of that table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Checked {
    Shell(CheckedCommand),
    Model(ModelCommand),
    /// A command of [CARD_COMMANDS].
    Card,
    /// A command of [LAYOUT_COMMANDS].
    Layout,
    /// A command of [MOVE_COMMANDS].
    Move,
    /// A command of [PLAN_COMMANDS].
    Plan,
    /// A command of [MODAL_COMMANDS].
    Modal,
    /// A command of [LAYER_COMMANDS].
    Layer,
    /// A command of [BADGE_COMMANDS].
    Badge,
    /// A command of [CHOICE_COMMANDS].
    Choice,
    /// A command of [SIDEBAR_COMMANDS].
    Sidebar,
    /// A command of [SECTION_COMMANDS].
    Section,
    /// A command of [RENAME_COMMANDS].
    Rename,
    /// A command of [FIELD_COMMANDS].
    AccountField,
    /// A command of [NOTICE_COMMANDS].
    Notice,
    /// A command of [URL_COMMANDS].
    Url,
}

/// TABLES are the tables of the modules whose function runs each command of its table, with the runner of their commands.
const TABLES: [(&[&str], Runner); 16] = [
    (&CARD_COMMANDS, Runner::Checked(Checked::Card)),
    (&LAYOUT_COMMANDS, Runner::Checked(Checked::Layout)),
    (&MOVE_COMMANDS, Runner::Checked(Checked::Move)),
    (&PLAN_COMMANDS, Runner::Checked(Checked::Plan)),
    (&MODAL_COMMANDS, Runner::Checked(Checked::Modal)),
    (&LAYER_COMMANDS, Runner::Checked(Checked::Layer)),
    (&BADGE_COMMANDS, Runner::Checked(Checked::Badge)),
    (&CHOICE_COMMANDS, Runner::Checked(Checked::Choice)),
    (&SIDEBAR_COMMANDS, Runner::Checked(Checked::Sidebar)),
    (&SECTION_COMMANDS, Runner::Checked(Checked::Section)),
    (&RENAME_COMMANDS, Runner::Checked(Checked::Rename)),
    (&FIELD_COMMANDS, Runner::Checked(Checked::AccountField)),
    (&NOTICE_COMMANDS, Runner::Checked(Checked::Notice)),
    (&URL_COMMANDS, Runner::Checked(Checked::Url)),
    (&ACCOUNT_COMMANDS, Runner::Account),
    (&TEXT_COMMANDS, Runner::Text),
];

/// HOST_RUN are the declared core commands that the host runs and the window does not: the native menu opens a new window
/// ([keyboard shortcuts](../../../docs/spec/exposure.md#keyboard-shortcuts)).
pub const HOST_RUN: [&str; 1] = ["core.window.new"];

/// NOT_RUN are the declared core commands that the page runs and the gpuikit window does not run yet, so that a request for one
/// answers as not registered. Each is a gap of the window, which the features list tracks.
pub const NOT_RUN: [&str; 0] = [];

/// runner returns the part of the window that runs the command name, or None for a command that the window does not run.
pub fn runner(name: &str) -> Option<Runner> {
    ShellCommand::of(name)
        .map(Runner::Shell)
        .or_else(|| {
            CheckedCommand::of(name).map(|command| Runner::Checked(Checked::Shell(command)))
        })
        .or_else(|| ModelCommand::of(name).map(|command| Runner::Checked(Checked::Model(command))))
        .or_else(|| {
            TABLES
                .iter()
                .find(|(table, _)| table.contains(&name))
                .map(|(_, runner)| *runner)
        })
}

/// names returns the name of each command that the window runs.
pub fn names() -> Vec<&'static str> {
    SHELL_COMMANDS
        .iter()
        .map(|(name, _)| *name)
        .chain(CHECKED_COMMANDS.iter().map(|(name, _)| *name))
        .chain(MODEL_COMMANDS.iter().map(|(name, _)| *name))
        .chain(TABLES.iter().flat_map(|(table, _)| table.iter().copied()))
        .collect()
}

/// unregistered returns the error of a request for the command name, which the window does not run, as a view answers a command
/// that it did not register ([view surfaces](../../../docs/spec/native-surfaces.md#view-surfaces)).
pub fn unregistered(name: &str) -> String {
    format!("command {name} is not registered")
}
