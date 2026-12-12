package workbench

// The state of the settings tab that its commands change (docs/spec/settings.md#status). The state is part of the key of the model
// where the model reads it, so a change builds the model once.

// settingsBrowse is the state of Browse: its search text, its switch and the number of rows it shows.
type settingsBrowse struct {
	query         string
	hideInstalled bool
	// maker is the choice of the segment core.settings-tab.browse-maker: all, official (the maker soksak) or community (every other maker).
	maker string
	// sort is the choice of the select core.settings-tab.browse-sort: installs (the most installs first), updated (the newest update date first)
	// or name.
	sort string
	// category is the choice of the chip core.settings-tab.browse-category: all, or a category of the catalog.
	category string
	// limit is the number of catalog rows shown; it starts at the first 30 rows and grows by 30 with core.settings-tab.browse {more}.
	limit int
}

// settingsBrowseFirst is the number of rows that Browse shows at once (docs/spec/settings.md#plugins).
const settingsBrowseFirst = 30

// settingsBrowseMakers are the choices of the segment core.settings-tab.browse-maker of Browse (docs/spec/settings.md#plugins).
var settingsBrowseMakers = []string{"all", "official", "community"}

// settingsBrowseSorts are the choices of the select core.settings-tab.browse-sort of Browse (docs/spec/settings.md#plugins).
var settingsBrowseSorts = []string{"installs", "updated", "name"}

// settingsConfirm is the open confirmation of a set or a plugin removal (docs/spec/settings.md#pages).
type settingsConfirm struct {
	kind, id string
}

// settingsUndo is the toast of the last change on the tab: the key, the label and the old and new values, with the scope of the change,
// the unique id of its notice-clock deadline and the cancel of that deadline.
type settingsUndo struct {
	id                string
	key, label, scope string
	old, new          any
	// mode is the mode before a theme change, which the undo of the theme restores with the old theme.
	mode string
	// reset says that the undo removes the project override, because the value had none before the change.
	reset  bool
	text   string
	cancel func()
}

// settingsBrowseStatus is the browse member of the status.
type settingsBrowseStatus struct {
	Query         string `json:"query"`
	HideInstalled bool   `json:"hideInstalled"`
	Maker         string `json:"maker"`
	Category      string `json:"category"`
	Sort          string `json:"sort"`
	Shown         int    `json:"shown"`
}

// settingsActionStatus is one action button of the plugin rows and pages.
type settingsActionStatus struct {
	Plugin   string `json:"plugin"`
	Action   string `json:"action"`
	Disabled bool   `json:"disabled"`
}

// settingsUndoStatus is the toast of the status.
type settingsUndoStatus struct {
	Key   string `json:"key"`
	Label string `json:"label"`
	Old   any    `json:"old"`
	New   any    `json:"new"`
}

// settingsConfirmStatus is the open confirmation of the status.
type settingsConfirmStatus struct {
	Kind string `json:"kind"`
	ID   string `json:"id"`
}

// settingsErrorStatus is one error line that the tab shows.
type settingsErrorStatus struct {
	Key  string `json:"key"`
	Text string `json:"text"`
}

// settingsResultsStatus is the result of a search: the keys of the matching settings, the ids of the matching installed plugins and the
// number of matching catalog plugins.
type settingsResultsStatus struct {
	Settings []string `json:"settings"`
	Plugins  []string `json:"plugins"`
	Catalog  int      `json:"catalog"`
}
