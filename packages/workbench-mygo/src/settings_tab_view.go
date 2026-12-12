package workbench

import (
	"encoding/json"
	"errors"
	"fmt"
	"maps"
	"slices"
	"strconv"
	"strings"
	"time"

	"github.com/egoist/mygo/ui"
	sok "github.com/soksak-app/core/packages/sok/go/src"
)

// The settings tab of the mygo host (docs/spec/settings.md): native UI instead of the modal web view of the other hosts. A
// model of the card holds its controls in document order, the status reads it and the drawing draws it, so the two cannot
// differ.

// LoadedSection is a sidebar section of a loaded plugin.
type LoadedSection struct{ ID, Name string }

// LoadedPlugin is a plugin that the window loaded.
type LoadedPlugin struct {
	ID, Name, Description string
	// Version is the installed version, and Dependencies the sidecar ranges of plugin.json.
	Version      string
	Dependencies map[string]string
	// Composition is the kind of the surface composition, and nil without one.
	Composition *string
	// Mark is the short text and Icon the SVG elements of the add menu, Menu the context menu of the surface, and Save the command
	// that saves a surface.
	Mark, Icon, Save string
	// Ink is the theme token of the color of the plugin in a library preview, and empty without one.
	Ink      string
	Menu     []PluginMenuItem
	Sections []LoadedSection
	Surface  bool
	// Params is surface.params, the schema of the parameters of a tab, and nil for a plugin that opens tabs without them.
	Params any
	// Categories are the plugin categories that the plugin serves (docs/spec/plugins.md#plugin-categories).
	Categories []string
	// TabOverlays are the views that the plugin draws over the tabs of the plugins of a category (docs/spec/plugins.md#tab-overlays).
	TabOverlays []TabOverlay
	// Settings are the settings pages that plugin.json declares, which its page draws (docs/spec/settings.md#declarations).
	Settings []DeclaredPage
}

// settingsName is the title of the settings tab.
const settingsName = "설정"

// The kinds of a control of the card.
type controlKind int

const (
	controlButton controlKind = iota
	controlSwatch
	controlSwitch
	controlSelect
	// controlSegment is a choice of two or three listed values, with one button per value (docs/spec/settings.md#controls).
	controlSegment
	// controlChips is the chip row of a choice with its count, the chip component of the web page (.set-cats): a choice with no plugin is
	// disabled, except all (docs/spec/settings.md#browse).
	controlChips
	controlSlider
	// controlStepper is a small bounded integer with its unit, changed one step at a time by its − and + buttons.
	controlStepper
	controlText
	controlCaption
	// controlFolder is the path of a folder setting followed by its button core.settings-tab.choose-folder, which is its browse control.
	controlFolder
	// controlMark is the mark of the common tab that the project value of its setting applies.
	controlMark
	// controlSetup is a row of the agent group, with the name, state, file and optional action of a setup part.
	controlSetup
	// controlAccount is a row of the group Accounts, with the line and the usage lines of an account and its buttons.
	controlAccount
	// controlChip is a section chip of a set, and controlBadge a badge of a row (docs/spec/settings.md#pages).
	controlChip
	controlBadge
	// controlStatus is a row of a Status: the badge of its state, its label over its path, and its action (docs/spec/settings.md#declarations).
	controlStatus
	// controlElement is an element of the status that no row draws as a control: a box or a field that a component draws around or
	// inside its control, such as the pane, a set card, a plugin row or the box of a Segmented (docs/spec/settings.md#status).
	controlElement
)

// ControlCommand is the command of a control, without the value that the control adds.
type ControlCommand struct {
	Name   string         `json:"name"`
	Params map[string]any `json:"params"`
}

// OptionGroup is a heading of the options of a select box.
type OptionGroup struct {
	Label  string   `json:"label"`
	Values []string `json:"values"`
}

// SettingsControl is a control of the card as the status reports it.
type SettingsControl struct {
	// small is the size sm of a button, 24 points high (docs/spec/settings.md#controls).
	small bool
	// prompt is the text of the choice of the empty value that the select lists first and shows while nothing is chosen, and the status
	// lists that value as its first option, as the page lists the value of its prompt (docs/spec/settings.md#status); "" for a select
	// without one.
	prompt string
	// elementItem is the item of the drawn element when it differs from the key of the status: the order buttons share the key of their
	// order, as the page reports it, and each element is addressed by its row and its direction (docs/spec/settings.md#status).
	elementItem string
	// pluginItem says that the item is a plugin of the group Plugins with settings (docs/spec/settings.md#menu).
	pluginItem bool
	// menuGroup is the label of the group of the menu that holds the item, and menuIcon the declared design icon at its start
	// (docs/spec/settings.md#menu).
	menuGroup, menuIcon string
	// dot says that the item of the menu shows the dot of an enabled plugin (docs/spec/settings.md#menu).
	dot bool
	// Badge is the Off badge of a disabled plugin item of the menu (docs/spec/settings.md#menu).
	Badge string `json:"badge,omitempty"`
	// Title is the tooltip of a badge: the menu badge of Installed and the development build badge name their counts or versions
	// (docs/spec/settings.md#menu, docs/spec/settings.md#plugins).
	Title   string          `json:"title,omitempty"`
	Name    string          `json:"name"`
	Index   int             `json:"index"`
	Key     *string         `json:"key"`
	Label   string          `json:"label"`
	On      *bool           `json:"on"`
	Value   *string         `json:"value"`
	Command *ControlCommand `json:"command"`
	Options []string        `json:"options"`
	// counts holds the count that each option of a controlChips shows.
	counts map[string]int
	Groups []OptionGroup `json:"groups"`
	// Disabled is true while the control takes no press: a dependent setting whose parent is off, a side whose switch is off for its
	// set select, and the first row's ↑ or the last row's ↓ (docs/spec/settings.md#status).
	Disabled bool `json:"disabled"`
	// Primary says that the button is the primary button of its group, drawn with the accent color (docs/spec/settings.md#controls).
	Primary bool `json:"primary"`
	// Icon is the name of the declared icon that a badge or a button shows before its text: the warning icon of the summary of the agent
	// group (docs/spec/settings.md#agents), and the plus icon of the button core.settings-tab.create (docs/spec/settings.md#sidebar-sets).
	Icon string `json:"icon,omitempty"`

	kind controlKind
	// missingTip is the tooltip of a section chip whose plugin is not loaded (docs/spec/plugins.md#missing-plugins).
	missingTip string
	// validate gives the line under a text field for the value that it shows, as the validate of the web Text does; an empty message
	// means no line (docs/spec/settings.md#sidebar-sets).
	validate   func(value string) string
	title      string            // the title of a button, which shows as its tip while the pointer rests on it (docs/spec/settings.md#pages)
	param      string            // the parameter that takes the value of the control
	labels     map[string]string // the text of each option
	hints      map[string]string // the hint of each option, drawn after its text (docs/spec/settings.md#sidebar-sets)
	variant    string            // the variant ghost or danger of a button; primary is Primary (docs/spec/settings.md#controls)
	remove     *SettingsControl  // the × of a removable chip, drawn at the end of the chip
	lo, hi     float64           // the bounds of a slider
	step       float64           // the change of a stepper by one of its buttons, and the step a slider snaps to (docs/spec/settings.md#controls)
	unit       string
	theme      *CatalogTheme // the theme of a swatch
	maxLength  int           // the most characters of a text field, Unicode scalar values, none when 0 (docs/spec/settings.md#controls)
	searchable bool          // a field that runs its command for each change, as the plugin search does
	// draft is the key of the text of a plugin Search in settingsTab.drafts, empty for the search of the menu (docs/spec/settings.md#declarations).
	draft    string
	tone     string      // the tone of a badge: ok, acc, warn, err or neutral (docs/spec/settings.md#controls)
	setup    *setupRow   // the content of a row of the agent group
	account  *accountRow // the content of a row of the group Accounts
	status   *statusLine // the content of a row of a Status
	iconOnly bool        // a button that draws its icon and no visible label; its label is its tip and its accessible name
	mono     bool        // a text field of an address, which draws its text in the mono font
	// masked says that a text field hides what it holds, as the field of a secret setting does (docs/spec/settings.md#secret-settings).
	masked bool
	// draftValue says that a button sends the typed text of the field of its item as the value parameter, as the set button of a secret does.
	draftValue bool
	// draftKey says that a masked field only keeps its typed text in the drafts, which keyDraft of a button sends as the parameter key:
	// the key field of the new account row runs no command of its own (docs/spec/plugins.md#accounts).
	draftKey bool
	keyDraft string
	// blocked says that Enter in a draftKey field runs nothing, while the button that it stands for is disabled.
	blocked bool

	kbd    string           // the key text of the shortcut hint of a Search, or empty
	browse *SettingsControl // the button of a folder control, which chooses another folder
	// strong says that a caption is a name in the text color at weight 600 and the control size, as the name of a set card (.set-set__head).
	strong bool
	// helpText says that a caption is the help text of a set card, drawn at the help size set-text-help in fg3 (.c-desc of the design).
	helpText bool
	// nameLine says that a caption stands in the name line of a set card, where the name at weight 600 gives the caption its weight.
	nameLine bool
	// accountKind says that the control is the kind select of the new account, drawn at the declared width of the select
	// (docs/spec/settings.md#plugin-page).
	accountKind bool
	// browseSort marks the select sort of Browse, which is drawn at the width of the design (docs/spec/settings.md#browse).
	browseSort bool
}

// accountRow is the content of a row of the group Accounts: the identifier and the kind value of the account, its login badge, its
// captions, its usage lines and its controls (docs/spec/settings.md#plugin-page).
type accountRow struct {
	id string
	// kind is the kind value of the account, in the mono font; kindLabel is its label, which is its tooltip.
	kind      string
	kindLabel string
	login     *SettingsControl
	// detail holds the captions under the head: the end of the login as the until caption of docs/spec/settings.md#plugin-page when it is set.
	detail []string
	// source is the source caption of the login, the element core.settings-tab.account-source, nil when the status names none.
	source *SettingsControl
	// error is the text of the failure of the last status run of the account, "" when it has none (docs/spec/plugins.md#accounts).
	error    string
	usage    []string
	controls []*SettingsControl
	// key holds the masked key field of an account of a custom provider and its buttons Set and Clear, drawn in settingsAccountKey, and
	// models its model rows and the add model button, drawn in settingsAccountModels; both are nil for an account of a kind
	// (docs/spec/plugins.md#accounts).
	key    []*SettingsControl
	models *accountModels
}

// accountModels is the model mapping of the row of an account of a custom provider: one line per row and the add model button.
type accountModels struct {
	rows []accountModelLine
	add  *SettingsControl
}

// accountModelLine is one row of a model mapping: the element core.settings-tab.account-model with the row number as its item, its
// alias select or field, its model field, its remove button and its error line (docs/spec/plugins.md#accounts).
type accountModelLine struct {
	row                  *SettingsControl
	alias, model, remove *SettingsControl
	// errorKey is the item of the error line of the row, account-model:<id>:<row>, and error its text, "" without one.
	errorKey, error string
}

// settingsRow is a row of a group: a name and its controls, with the key and the description of a declared setting.
type settingsRow struct {
	name        string
	key         string
	description string
	// crumb is the group name that a row of a search result shows above itself, settingsSearchCrumb of the spec
	// (docs/spec/settings.md#search).
	crumb string
	// plugin is the id of the plugin of a row of Installed, which the row is named by (docs/spec/settings.md#plugins).
	plugin string
	// markID and markName are the plugin or app whose letter mark the row draws, when the row names no plugin of Installed (docs/spec/projects.md#mark).
	markID, markName string
	controls         []*SettingsControl
	// badges are the badges of a row of Installed, which stand in its name line, and operation the line of its running or failed
	// operation under its meta line (docs/spec/settings.md#installed).
	badges    []*SettingsControl
	operation string
	// list says that the controls stand in the flow of a line, one after the other (.set-list).
	list bool
	// editor says that the row is a line of the editor of the edited set, which drawSetEditor draws in settingsSetEditor; adder is the
	// select Add section… under the chips of the line Sections (docs/spec/settings.md#set-editor).
	editor bool
	adder  *SettingsControl
	// accountNew says that the row is the form of a new account, which drawAccountNew draws in settingsAccountNew
	// (docs/spec/settings.md#plugin-page).
	accountNew bool
	// drawn is the generated part that holds the line of a list row in place of a plain row, as setupSummary holds the summary of the
	// setup group.
	drawn func(c *ui.Context, children func())
	// holder is the generated part that holds this row and the holds-1 rows after it, as setupStatus holds the rows of the setup group.
	holder func(c *ui.Context, children func())
	holds  int
	// needs says that the row is the row Requires of a plugin page before installation: its controls are pairs of the name of a required
	// plugin and its badge, drawn as the line settingsPluginNeeds of the spec, and a row without controls shows its description there
	// (docs/spec/settings.md#plugin-page).
	needs bool
	// sections says that the controls of the row are the read-only chips of the sections of a plugin, drawn as settingsPluginSections
	// of the spec (docs/spec/settings.md#plugin-page).
	sections bool
	// pluginWarn says that the description of the row is a warning, drawn as settingsPluginWarn of the spec under its name, as the row Requires
	// of an installed plugin that lacks a required plugin (docs/spec/settings.md#plugin-page).
	pluginWarn bool
	// removal says that the controls of the row are the removal control of a plugin page, drawn as the line settingsPluginRemoval of the
	// spec (docs/spec/settings.md#plugin-page).
	removal bool
	// account says that the row is an account row of a plugin, an account or the row New account, which stand in the column
	// settingsAccountList of the spec (docs/spec/settings.md#plugin-page).
	account bool
	// setNew says that the row is the line of the button New set under the set cards, settingsSetNew of the spec
	// (docs/spec/settings.md#sidebar-sets).
	setNew bool
	// wide says that the row is the row of a wide component, its label over its control across the row (.c-row.wide), and sides
	// holds the rows of the side list of a wide Order (docs/spec/settings.md#rows).
	wide  bool
	sides []settingsRow
	// side says that the row is a row of the sidebar list: number is its number in the order, and name its side name
	// (docs/spec/settings.md#pages). sideItem keys the row core.settings-tab.side-row as <order key>:<side>.
	side     bool
	number   string
	sideItem string
	// catalog says that the row is a row of Browse, drawn as settingsPluginRow: catalogName is its name button, catalogLines the
	// description and the meta line of its head, badges its badges and controls its install action or state (docs/spec/settings.md#browse).
	catalog bool
	// preview says that the row is the first row of the page of an uninstalled plugin, settingsPluginPreviewRow of the spec.
	preview      bool
	catalogName  *SettingsControl
	catalogLines []*SettingsControl
	// card says that the row is a sidebar set drawn as the card of the design's .set-row, with the lines of its body in its first
	// column and its controls, the actions, in a second column (docs/spec/settings.md#sidebar-sets). current says that the card is the
	// edited set, whose edge takes the rail color.
	card, current bool
	lines         [][]*SettingsControl
	// status says that the row is a Status, whose controls are its rows in the list of the design's .integ-list under the label.
	status bool
	// browse says that the row is the browse card of the page nav:installed: its title, its text and its button in a dashed box
	// (docs/spec/settings.md#installed).
	browse bool
	// browseHead says that the row is the head of Browse, settingsBrowseHead of the spec: its controls are the search, the sort, the
	// category chips, the maker, the switch and the count line (docs/spec/settings.md#browse).
	browseHead bool
	// tool says that the row is the toolbar of the page nav:installed: the search, the filter and the buttons in one wrapping line (docs/spec/settings.md#plugins).
	tool bool
	// warn is the warning line under the controls of a choice whose value equals its warnIf (docs/spec/settings.md#declarations).
	warn string
	// help is the error line under the controls of the row New account, the error of its identifier, and helpKey its item of
	// core.settings-tab.text-error (docs/spec/settings.md#controls).
	help, helpKey string
	// note is the focus note of a window side row, shown beside its name (docs/spec/settings.md#plugin-page).
	note string
	// indent says that the row depends on a parent setting, so it is indented under it, and disabled that its controls take no
	// press while the parent is off (docs/spec/settings.md#dependency-and-validation-rules).
	indent, disabled bool
}

// settingsGroup is a group of rows with its name and its one-line text.
type settingsGroup struct {
	name, text string
	// preview says that the group is the preview of the cards of the look page: its name is the label of the section, which is not drawn.
	preview bool
	rows    []settingsRow
	// keys are the pairs of the shortcut line under the box of the workspace sidebar group (docs/spec/settings.md#order-rows).
	keys []keyPair
	// caption holds the controls of the line under the box of a plugin side list: the badge of the project order and its reset
	// (docs/spec/settings.md#plugin-page).
	caption []*SettingsControl
	// note is the note line under the box of a section, settingsSectionNote of the spec (docs/spec/settings.md#plugin-page).
	note string
	// bare says that the set rows and the button New set of the group stand on the page without the card of a group, u-4 apart, as
	// the design's .sets; the rows between them, the editor of the edited set, stand in a card (docs/spec/settings.md#sidebar-sets).
	bare bool
	// browse says that the rows of the group are the head, the rows and the row of more of Browse, which stand in the column
	// settingsBrowseColumn of the spec without the card of a group, as on the page and in gpuikit (docs/spec/settings.md#browse).
	browse bool
	// order says that the rows of the group are the rows of a side list, which stand in the design's order list (docs/spec/settings.md#order-rows).
	order bool
}

// pluginHead is the head of the page of a plugin, which draws its name and its description once (docs/spec/settings.md#plugin-page).
type pluginHead struct {
	back  *SettingsControl
	name  string
	about string
}

// settingsModel is the card: its section buttons, its scope buttons, the folder of the project scope and its groups.
type settingsModel struct {
	close        *SettingsControl
	find         *SettingsControl
	nav, scopes  []*SettingsControl
	scopeBox     *SettingsControl // the box of the Segmented of the scopes in the status, labeled with the texts of its segments
	headBadge    *SettingsControl // the Global only badge of a page with no setting that a project can override, in place of the scopes
	sources      []string         // the statuses that the data items of the page read, which the tab follows while it shows the page
	pluginHead   *pluginHead      // the head of the page of a plugin: its back button, its name and its description lines
	folder       string
	groups       []settingsGroup
	declaredRows []settingsRow
	listed       []string
	controls     []*SettingsControl
	// actions are the action buttons of the plugin rows and pages, labels the row name of each control key, shown the number of
	// catalog rows that Browse shows, and results the result of a search.
	actions []settingsActionStatus
	labels  map[string]string
	shown   int
	results *settingsResultsStatus
	// searchTitle and searchLine are the title and the count line of the head of a search result, which the head draws in place of the
	// title and the description of the page (docs/spec/settings.md#search).
	searchTitle, searchLine string
}

// settingsTab is the state of the window of a shell. Its section, scope, search, plugin and edited set outlast a close.
type settingsTab struct {
	open bool
	// front says that the tab stands in front of the work screen. A press on a project tab clears it while the tab stays open behind
	// (docs/spec/settings.md#opening-and-closing).
	front       bool
	page, scope string
	// find is the text of the menu search, filter the filter of Installed and back the page of the back link of the plugin page.
	find, filter, back string
	// browse is the state of Browse, confirm the open confirmation and undo the toast of the last change.
	browse  settingsBrowse
	confirm settingsConfirm
	undo    *settingsUndo
	// undoSerial gives each undo toast a distinct deadline id.
	undoSerial int
	// reverting says that the undo button runs its change, which shows no toast of its own.
	reverting bool
	// locale is the language of the frame that the model was built for.
	locale          string
	query           string
	chosen, editing string
	width, height   float64
	scroll          ui.ScrollState
	scrollKey       string
	// revealGroup is the name of the group that the draws keep in view, from core.settings-tab.nav with a group, until a person
	// scrolls the pane (keepReveal). revealDrawn is whether a draw has run since the request, and revealLeft is the offset at the
	// start of the last draw, which is where a reveal that moved nothing left the pane.
	revealGroup string
	revealDrawn bool
	revealLeft  [2]float32
	drafts      map[string]string
	// accountDrafts holds the draft of the group Accounts of each plugin (docs/spec/plugins.md#accounts). accountDraftsVersion counts the
	// changes of the drafts, so the model is built again after one.
	accountDrafts        map[string]*accountDraft
	accountDraftsVersion int
	// builds counts the models that settingsBuild built, which the tests read (SettingsModelBuilds).
	builds int
	// inputs advances with each change of a setting, the plugins or the accounts; the model is kept while its key holds.
	inputs uint64
	model  *settingsModel
	key    settingsKey
	// sources are the statuses that the data items of the shown page read, with their last values.
	sources map[string]*settingsSource
}

// settingsKey is what the settings model reads besides the settings, the plugins and the accounts: a change of any field rebuilds the
// model (docs/spec/settings.md#performance).
type settingsKey struct {
	inputs, setup                    uint64
	plugins                          int
	operation                        PluginOperation
	locale, project                  string
	page, scope, query, find, filter string
	browse                           settingsBrowse
	confirm                          settingsConfirm
	chosen, editing                  string
	accountDrafts                    int
}

// settingsInputsChanged records a change that the settings model reads and asks the window for a frame.
func (s *Shell) settingsInputsChanged() {
	s.settingsState.inputs++
	s.options.Invalidate()
}

// SettingsModelBuilds returns how many settings models the shell has built.
func (s *Shell) SettingsModelBuilds() int { return s.settingsState.builds }

func newSettingsTab() settingsTab {
	return settingsTab{page: "look", scope: "common", filter: "all", back: "installed", browse: settingsBrowse{limit: settingsBrowseFirst, maker: "all", sort: "installs", category: "all"}, drafts: map[string]string{}}
}

// builder adds the controls of a card in document order.
type settingsBuilder struct {
	model  *settingsModel
	counts map[string]int
	// descriptions holds the description of each declared row, by its setting key (docs/spec/settings.md#rows).
	descriptions map[string]string
}

// declaredDescriptions returns the description of each declared row that has one, by its setting key.
func declaredDescriptions(rows declaredRows) map[string]string {
	descriptions := map[string]string{}
	for _, groups := range rows.Groups {
		for _, group := range groups {
			for _, row := range group.Rows {
				if row.Description != "" {
					descriptions[row.Key] = row.Description
				}
			}
		}
	}
	return descriptions
}

func (b *settingsBuilder) add(control SettingsControl) *SettingsControl {
	control.Index = b.counts[control.Name]
	b.counts[control.Name]++
	added := &control
	b.model.controls = append(b.model.controls, added)
	return added
}

func text(value string) *string { return &value }

// element adds to the status an element that a component draws without a control of its own, with its key, or no key when key is empty,
// and its label (docs/spec/settings.md#status).
func (b *settingsBuilder) element(name, key, label string) *SettingsControl {
	control := SettingsControl{Name: name, Label: label, kind: controlElement}
	if key != "" {
		control.Key = text(key)
	}
	return b.add(control)
}

func settingCommand(name string, params map[string]any) *ControlCommand {
	if params == nil {
		params = map[string]any{}
	}
	return &ControlCommand{Name: name, Params: params}
}

// button is a button with its key, its element name and its command.
func (b *settingsBuilder) button(key, name, label, command string, params map[string]any) *SettingsControl {
	return b.add(SettingsControl{Name: name, Key: text(key), Label: label, Command: settingCommand(command, params), kind: controlButton})
}

// small is a button of the small size sm, which is 24 points high (docs/spec/settings.md#controls).
func (b *settingsBuilder) small(key, name, label, command string, params map[string]any) *SettingsControl {
	control := b.button(key, name, label, command, params)
	control.small = true
	return control
}

// pressedButton is a button that shows that it is on.
func (b *settingsBuilder) pressedButton(key, name, label, command string, params map[string]any, on bool) *SettingsControl {
	control := b.button(key, name, label, command, params)
	control.On = &on
	return control
}

// valueText is a value as a control shows it.
func valueText(value any) string {
	switch typed := value.(type) {
	case string:
		return typed
	case float64:
		return sok.JSNumber(typed)
	}
	return fmt.Sprint(value)
}

// menuBadges sets the badge or the count at the end of the menu items: the warn count of the setup parts that are not ok on nav:agents,
// the warn count of the plugins with a problem, else the acc count of the plugins with an update, else the folder count of the plugin state
// on nav:installed, and the catalog count on nav:browse (docs/spec/settings.md#menu).
func (s *Shell) menuBadges(items []*SettingsControl) error {
	rows := s.pluginRowsOf(s.pluginOperations.Status())
	entries, err := s.installedEntries(rows)
	if err != nil {
		return err
	}
	counts := map[string]int{}
	for _, entry := range entries {
		for _, name := range []string{"updates", "problems"} {
			if installedMatches(entry, name) {
				counts[name]++
			}
		}
	}
	for _, item := range items {
		switch *item.Key {
		case "nav:agents":
			if warn := countSetupWarnings(s.setupOperations.Parts()); warn > 0 {
				item.Badge, item.tone = strconv.Itoa(warn), "warn"
			}
		case "nav:installed":
			switch {
			case counts["problems"] > 0:
				item.Badge, item.tone, item.Title = strconv.Itoa(counts["problems"]), "warn", "문제 "+strconv.Itoa(counts["problems"])
			case counts["updates"] > 0:
				item.Badge, item.tone, item.Title = strconv.Itoa(counts["updates"]), "acc", "업데이트 "+strconv.Itoa(counts["updates"])
			default:
				// The plain count is the folder count of the plugin state; before the state is read there is none.
				if state := s.pluginOperations.State(); state != nil {
					item.Badge = strconv.Itoa(*state.Folders)
				}
			}
		case "nav:browse":
			item.Badge = strconv.Itoa(len(rows))
		}
	}
	return nil
}

// settingsBuild builds the card of the current state and the current values.
func (s *Shell) settingsBuild() (*settingsModel, error) {
	w := &s.settingsState
	store := s.settings
	if store.Project() == "" {
		w.scope = "common"
	}
	w.builds++
	model := &settingsModel{labels: map[string]string{}}
	b := &settingsBuilder{model: model, counts: map[string]int{}, descriptions: declaredDescriptions(s.settings.Catalog.Rows)}
	model.close = b.add(SettingsControl{Name: "core.settings-tab.close", Key: text("close"), Label: "닫는다", Command: settingCommand("core.settings.close", nil), kind: controlButton})
	// The menu lists the groups of settingsMenu with their labels, and in each group its pages with their declared labels and icons
	// (docs/spec/settings.md#menu).
	groups, err := s.settings.Catalog.menu()
	if err != nil {
		return nil, err
	}
	for _, group := range groups {
		for _, page := range group.Pages {
			item := b.pressedButton("nav:"+page.ID, "core.settings-tab.nav", page.Name, "core.settings-tab.nav",
				map[string]any{"page": page.ID}, page.ID == w.page)
			item.menuGroup, item.menuIcon = group.Label, page.Icon
			model.nav = append(model.nav, item)
		}
	}
	if err := s.menuBadges(model.nav); err != nil {
		return nil, err
	}
	// The installed plugins follow the pages in the group of their plugin items, by id (docs/spec/settings.md#menu).
	for _, plugin := range s.menuPlugins() {
		item := b.pressedButton("plugin:"+plugin.ID, "core.settings-tab.plugin-item", plugin.Name, "core.settings-tab.plugin",
			map[string]any{"plugin": plugin.ID}, w.page == "plugin" && w.chosen == plugin.ID)
		item.pluginItem = true
		item.menuGroup, item.menuIcon = "설정이 있는 플러그인", "chevron"
		// Every listed plugin is enabled, so its item shows the dot of an enabled plugin (docs/spec/settings.md#menu).
		item.dot = true
		model.nav = append(model.nav, item)
	}
	// The search field stands at the top of the menu and runs core.settings-tab.find for each change (docs/spec/settings.md#menu).
	// The find field shows the key of core.settings-tab.find.focus at its end, in the key text of the platform, as the design draws ⌘F
	// on macOS (docs/spec/settings.md#menu).
	findHint, err := ShortcutText(s.options.Declared.Shortcuts, "core.settings-tab.find.focus")
	if err != nil {
		return nil, err
	}
	model.find = b.add(SettingsControl{Name: "core.settings-tab.find", Key: text("find"), Value: text(w.find), Command: settingCommand("core.settings-tab.find", nil),
		kind: controlText, param: "query", searchable: true, Label: "설정 찾기", kbd: findHint})
	// The pane below the head scrolls and holds the controls of the page (docs/spec/settings.md#pages).
	b.element("core.settings-tab.pane", "", "")
	scopes := [][2]string{{"common", "전역"}}
	if store.Project() != "" {
		scopes = append(scopes, [2]string{"project", ""})
	}
	model.scopeBox = b.element("core.settings-tab.segmented", "scope", "")
	for _, scope := range scopes {
		model.scopes = append(model.scopes, b.pressedButton("scope:"+scope[0], "core.settings-tab.scope", scope[1], "core.settings-tab.scope",
			map[string]any{"scope": scope[0]}, scope[0] == w.scope))
	}
	if w.scope == "project" {
		project := s.opened()
		if project == nil {
			return nil, errors.New("the project settings scope has no active project")
		}
		model.folder = project.Root
	}
	// A query of the menu search replaces the page with its results (docs/spec/settings.md#search).
	if w.find != "" {
		match := s.matchSettings(store, w.find)
		model.results = &settingsResultsStatus{Settings: match.keys(), Plugins: match.installed, Catalog: len(match.catalog)}
		model.searchTitle, model.searchLine = fmt.Sprintf("“%s” 찾기", w.find), searchCountLine(match)
		// The head of a search result names the query with the heading core.settings-tab.title (docs/spec/settings.md#search).
		b.element("core.settings-tab.title", "", model.searchTitle)
		if err := s.buildSearch(b, w.find, match); err != nil {
			return nil, err
		}
		s.setProjectScopeLabel(model)
		s.setSearchScope(b, model, match.keys(), store.Project() != "")
		return model, nil
	}
	if err := s.pageBuilders()[w.page](b); err != nil {
		return nil, err
	}
	// The head names the page with the heading core.settings-tab.title: the name of the shown plugin on its page, and the declared
	// title of a core page (docs/spec/settings.md#page-head).
	if model.pluginHead != nil {
		b.element("core.settings-tab.title", "", model.pluginHead.name)
	} else {
		b.element("core.settings-tab.title", "", s.pageHeadTitle())
	}
	// The head shows the scope segment only while a project is selected, on a page with a setting that a project can override; a page with
	// settings and none that a project can override shows the global badge core.settings-tab.badge in its place; Installed and Browse have no scope control
	// (docs/spec/settings.md#page-head). The agents page is global (docs/spec/settings.md#agents).
	switch {
	case w.page == "installed" || w.page == "browse" || len(model.groups) == 0:
		s.dropScopes(model)
	case w.page == "agents" || !s.hasProjectOverride(model):
		s.dropScopes(model)
		model.headBadge = b.add(SettingsControl{Name: "core.settings-tab.badge", Label: "전역 전용", tone: "neutral", kind: controlBadge})
	case store.Project() == "":
		s.dropScopes(model)
	default:
		s.setProjectScopeLabel(model)
	}
	// The box of the scopes reads the texts of its segments, as the page reads the text of the box (docs/spec/settings.md#status).
	if model.scopeBox != nil {
		var label strings.Builder
		for _, scope := range model.scopes {
			label.WriteString(scope.Label)
		}
		model.scopeBox.Label = label.String()
	}
	return model, nil
}

// dropScopes removes the scope segment of the page head.
func (s *Shell) dropScopes(model *settingsModel) {
	model.scopes, model.scopeBox = nil, nil
	kept := model.controls[:0]
	for _, control := range model.controls {
		if control.Name != "core.settings-tab.scope" && (control.Name != "core.settings-tab.segmented" || control.Key == nil || *control.Key != "scope") {
			kept = append(kept, control)
		}
	}
	model.controls = kept
}

// setProjectScopeLabel names the project scope as <project> · <n>, where n counts the settings of the page that the project overrides
// (docs/spec/settings.md#page-head).
func (s *Shell) setProjectScopeLabel(model *settingsModel) {
	if len(model.scopes) < 2 || s.opened() == nil {
		return
	}
	count := 0
	for key := range model.labels {
		if s.settings.Overridden(key) {
			count++
		}
	}
	model.scopes[1].Label = fmt.Sprintf("%s · %d", s.opened().Title, count)
}

// setSearchScope sets the scope head of a search result as the head of a page: the scope segment while a project is selected and a
// result is a setting that the project can override, and the global badge Global only otherwise (docs/spec/settings.md#search).
func (s *Shell) setSearchScope(b *settingsBuilder, model *settingsModel, keys []string, projectSelected bool) {
	for _, key := range keys {
		if !isGlobal(s.settings.Catalog.GlobalKeys, key) && projectSelected {
			return
		}
	}
	s.dropScopes(model)
	model.headBadge = b.add(SettingsControl{Name: "core.settings-tab.badge", Label: "전역 전용", tone: "neutral", kind: controlBadge})
}

// pageBuilders returns the builder of each page of the settings tab, by page id.
func (s *Shell) pageBuilders() map[string]func(*settingsBuilder) error {
	return map[string]func(*settingsBuilder) error{"look": s.buildLook, "workspace": s.buildWorkspace, "sets": s.buildSets,
		"behavior": s.buildBehavior, "agents": s.buildAgents, "diag": s.buildDiag, "installed": s.buildInstalled, "browse": s.buildBrowse,
		"plugin": s.buildPluginTab}
}

func (b *settingsBuilder) group(name, text string, rows ...settingsRow) {
	// A row without its own description takes the declared description of its setting, as the web rows do.
	for i := range rows {
		if rows[i].description == "" && len(rows[i].controls) > 0 && rows[i].controls[0].Key != nil {
			rows[i].description = b.descriptions[*rows[i].controls[0].Key]
		}
	}
	b.model.groups = append(b.model.groups, settingsGroup{name: name, text: text, rows: rows})
	// A group with a name draws it as the heading core.settings-tab.section-title (docs/spec/settings.md#rows).
	if name != "" {
		b.element("core.settings-tab.section-title", "", name)
	}
}

// row is a row of one control. A setting that the project overrides adds its reset button in the project tab and its mark in
// the common tab.
// sideGroup adds a sidebar group, whose rows stand in the order list (docs/spec/settings.md#order-rows).
func (b *settingsBuilder) sideGroup(name, text string, rows ...settingsRow) {
	b.group(name, text, rows...)
	b.model.groups[len(b.model.groups)-1].order = true
}

// keyPair is one item of a key line: the key text in its key box and the label after it.
type keyPair struct{ key, label string }

// sideShortcuts are the pairs of the shortcut line of the workspace sidebar group: the key of core.sidebar.toggle for each side in
// shortcuts.json and the side name, in the fixed order left, right, top, bottom, which does not follow the rows. A side without a key is
// left out (docs/spec/settings.md#order-rows).
func (s *Shell) sideShortcuts() ([]keyPair, error) {
	var pairs []keyPair
	for _, side := range []string{"left", "right", "top", "bottom"} {
		key, err := ShortcutTextOf(s.options.Declared.Shortcuts, "core.sidebar.toggle", "side", side)
		if err != nil {
			return nil, err
		}
		if key != "" {
			pairs = append(pairs, keyPair{key, sideNames[side]})
		}
	}
	return pairs, nil
}

func (s *Shell) row(b *settingsBuilder, name string, control *SettingsControl) settingsRow {
	row := settingsRow{name: name, controls: []*SettingsControl{control}}
	if control.Key != nil {
		b.model.labels[*control.Key] = name
		row.controls = append(row.controls, s.overrideControls(b, *control.Key, name)...)
	}
	return row
}

// overrideControls are the controls of a setting that the selected project overrides: in the project tab the project value badge and the
// reset core.settings-tab.reset titled by the label, in the common tab the warn chip <project>: <value> that opens the project tab
// (docs/spec/settings.md#scope-of-a-control).
func (s *Shell) overrideControls(b *settingsBuilder, key, name string) []*SettingsControl {
	if !s.settings.Overridden(key) || s.settings.Project() == "" {
		return nil
	}
	project := s.opened().Title
	if s.settingsState.scope == "project" {
		badge := b.add(SettingsControl{Name: "core.settings-tab.override", Key: text(key), Label: project + " 값", tone: "acc", kind: controlBadge})
		return []*SettingsControl{badge, b.resetButton(key, name+" 전역 값으로 되돌리기")}
	}
	chip := b.add(SettingsControl{Name: "core.settings-tab.applied", Key: text("applied:" + key),
		Label: project + ": " + s.undoValueText(key, s.settings.Value(key)), tone: "warn", kind: controlBadge,
		Command: settingCommand("core.settings-tab.scope", map[string]any{"scope": "project"})})
	return []*SettingsControl{chip}
}

// settingOf is the setting of the key of a control: links for a link, sets for a control of the set editor, and the key itself
// for every other control.
func settingOf(key string) string {
	for _, prefix := range []string{"title:", "layout:", "row:"} {
		if strings.HasPrefix(key, prefix) {
			return "sets"
		}
	}
	if strings.HasPrefix(key, "link:") {
		return "links"
	}
	return key
}

// controlScope is the scope that a control of the settings tab shows and writes: the scope of the tab. The common tab shows the common
// value of a setting that the project overrides, with the chip of the project value (docs/spec/settings.md#scope-of-a-control).
func (s *Shell) controlScope(string) string {
	if s.settingsState.scope == "project" {
		return "project"
	}
	return "common"
}

func (b *settingsBuilder) resetButton(key, label string) *SettingsControl {
	// A reset names the project scope, the only scope that holds an override (docs/spec/settings.md#reset-of-project-values).
	return iconControl(b.button("reset:"+key, "core.settings-tab.reset", label, "core.settings.reset", map[string]any{"keys": []string{key}, "scope": "project"}),
		"settings-reset")
}

// setting is the command of a control of the setting key: core.settings.change, or core.settings.link for a link key of the
// form link:<place>:<plugin>.
func (s *Shell) setting(key string) (*ControlCommand, string) {
	scope := s.controlScope(key)
	if rest, ok := strings.CutPrefix(key, "link:"); ok {
		place, plugin, _ := strings.Cut(rest, ":") // silent: the key of a link control is written with both parts.
		params := map[string]any{"place": place, "plugin": nil, "scope": scope}
		if plugin != "" {
			params["plugin"] = plugin
		}
		return settingCommand("core.settings.link", params), "set"
	}
	return settingCommand("core.settings.change", map[string]any{"key": key, "scope": scope}), "value"
}

func (s *Shell) value(key string) any { return s.settings.Scoped(key, s.controlScope(key)) }

// choose is the select box of the setting key.
// choose draws the choice of key as kind: a Segmented with one entry per value, or a select box. The caller names the kind, because a
// sidebar set reference is always a select box, whatever the number of its options (docs/spec/settings.md#controls).
func (s *Shell) choose(b *settingsBuilder, key string, options [][2]string, now string, kind controlKind) (*SettingsControl, error) {
	values := make([]string, len(options))
	labels := make(map[string]string, len(options))
	for i, option := range options {
		values[i], labels[option[0]] = option[0], option[1]
	}
	if !slices.Contains(values, now) {
		return nil, fmt.Errorf("unknown settings choice %s for %s", now, key)
	}
	command, param := s.setting(key)
	// A global choice takes no press in the project scope (docs/spec/settings.md#scope-of-a-control).
	disabled := s.settingsState.scope == "project" && isGlobal(s.settings.Catalog.GlobalKeys, key)
	if kind == controlSegment {
		// The box of the Segmented is a control of the status with its element name and the key of its setting, and its label is the
		// texts of its segments in order, as the page reads it (docs/spec/settings.md#controls). The box is not drawn apart from its segments.
		var box strings.Builder
		for _, value := range values {
			box.WriteString(labels[value])
		}
		// The labels of the box are the labels the undo toast names a value with (undoValueText reads the first control of the key).
		b.add(SettingsControl{Name: "core.settings-tab.segmented", Key: text(key), Label: box.String(), kind: controlSegment, labels: labels})
		// Each segment is one choice entry of the status, with its label, its on state and the command of its setting with the value
		// that the segment writes, as the page reports it; the drawn segments are not status entries (docs/spec/settings.md#controls).
		for _, value := range values {
			on := value == now
			params := make(map[string]any, len(command.Params)+1)
			for name, given := range command.Params {
				params[name] = given
			}
			if param != "" {
				params[param] = value
			}
			segment := &ControlCommand{Name: command.Name, Params: params}
			b.add(SettingsControl{Name: "core.settings-tab.choice", Key: text(key), Label: labels[value], Value: text(value), On: &on, Command: segment, Disabled: disabled, kind: kind, param: param})
		}
		return &SettingsControl{Name: "core.settings-tab.choice", Key: text(key), Value: text(now), Command: command, Options: values, Disabled: disabled, kind: kind, param: param, labels: labels}, nil
	}
	return b.add(SettingsControl{Name: "core.settings-tab.choice", Key: text(key), Value: text(now), Command: command, Options: values, Disabled: disabled, kind: kind, param: param, labels: labels}), nil
}

// choiceKind is the control of a listed choice: a segment for two or three values, a select box for more (docs/spec/settings.md#controls).
func choiceKind(count int) controlKind {
	if count <= 3 {
		return controlSegment
	}
	return controlSelect
}

// choosePlugin is the select box of a plugin setting: its options are the loaded plugins of the category by id, labeled with their names,
// and it has no selected value while nothing is chosen (docs/spec/settings.md#controls).
func (s *Shell) choosePlugin(b *settingsBuilder, key string, options [][2]string, now any) *SettingsControl {
	values := make([]string, len(options))
	labels := make(map[string]string, len(options))
	for i, option := range options {
		values[i], labels[option[0]] = option[0], option[1]
	}
	var value *string
	if id, ok := now.(string); ok {
		value = text(id)
	}
	command, param := s.setting(key)
	// A setting without a value lists the empty-value prompt choice first and shows it (docs/spec/settings.md#plugins).
	prompt := ""
	if value == nil {
		prompt = "선택"
	}
	return b.add(SettingsControl{Name: "core.settings-tab.choice", Key: text(key), Value: value, Command: command, Options: values, kind: controlSelect, param: param, labels: labels,
		prompt: prompt})
}

// syncPluginChoices shows the error that asks for a choice of each plugin setting that has no value, and withdraws it when the setting
// has one (docs/spec/plugins.md#settings-declarations).
// syncMissingPlugins shows the load error of each plugin setting whose stored value names no loaded plugin, and withdraws the error of a
// setting that is no longer missing. Each error is shown under the key (docs/spec/plugins.md#settings-declarations).
func (s *Shell) syncMissingPlugins() {
	for _, definition := range s.settings.Definitions {
		if definition.Type != "plugin" {
			continue
		}
		source := "settings " + definition.Key
		if _, missing := s.settings.Missing(definition.Key); missing {
			s.errors.ShowFrom(workbenchErrorPlace, source, s.settings.MissingError(definition.Key), "")
		} else {
			s.errors.HideFrom(workbenchErrorPlace, source)
		}
	}
}

func (s *Shell) syncPluginChoices() {
	for _, definition := range s.settings.Definitions {
		if definition.Type != "plugin" {
			continue
		}
		// A stored value that names no loaded plugin is shown by its own error, not by the choice (docs/spec/plugins.md#settings-declarations).
		if _, missing := s.settings.Missing(definition.Key); missing {
			continue
		}
		source := "plugin choice " + definition.Key
		if s.settings.Value(definition.Key) != nil {
			s.errors.HideFrom(workbenchErrorPlace, source)
		} else if !s.errors.ShownFrom(workbenchErrorPlace, source) {
			s.errors.ShowFrom(workbenchErrorPlace, source, definition.Key+": choose a "+definition.Category+" plugin", "")
		}
	}
}

func (s *Shell) toggle(b *settingsBuilder, key string) *SettingsControl {
	on, _ := s.value(key).(bool) // silent: the settings store checks the type of the value.
	command, param := s.setting(key)
	return b.add(SettingsControl{Name: "core.settings-tab.set", Key: text(key), On: &on, Value: text(strconv.FormatBool(on)), Command: command, kind: controlSwitch, param: param})
}

func (s *Shell) slide(b *settingsBuilder, key string, bounds [2]float64, unit string) *SettingsControl {
	return s.slideStep(b, key, bounds, unit, 1)
}

// slideStep is a slider of a setting in steps of step, which a drag and a change snap to (docs/spec/settings.md#controls).
// The range is the element core.settings-tab.set, as exposure.json lists the sliders.
func (s *Shell) slideStep(b *settingsBuilder, key string, bounds [2]float64, unit string, step float64) *SettingsControl {
	now := valueText(s.value(key))
	command, param := s.setting(key)
	return b.add(SettingsControl{Name: "core.settings-tab.set", Key: text(key), Value: text(now), Command: command, kind: controlSlider, param: param, lo: bounds[0], hi: bounds[1], step: step, unit: unit})
}

// stepper is a stepper of a small bounded integer: its element is core.settings-tab.step, and its buttons change the value by the step.
func (s *Shell) stepper(b *settingsBuilder, key string, bounds [2]float64, unit string, step int) *SettingsControl {
	now := valueText(s.value(key))
	command, param := s.setting(key)
	return b.add(SettingsControl{Name: "core.settings-tab.step", Key: text(key), Value: text(now), Command: command, kind: controlStepper, param: param, lo: bounds[0], hi: bounds[1], step: float64(step), unit: unit})
}

func (s *Shell) textField(b *settingsBuilder, key string, maxLength int) *SettingsControl {
	command, param := s.setting(key)
	return b.add(SettingsControl{Name: "core.settings-tab.text", Key: text(key), Value: text(valueText(s.value(key))), Command: command, kind: controlText, param: param, maxLength: maxLength})
}

// sectionNames are the names of the section ids.
func (s *Shell) sectionNames(ids []string) []string {
	names := make([]string, len(ids))
	for i, id := range ids {
		names[i] = id
		for _, plugin := range s.plugins {
			for _, section := range plugin.Sections {
				if section.ID == id {
					names[i] = section.Name
				}
			}
		}
	}
	return names
}

// joinedOr joins names, or gives none for an empty list.
func joinedOr(names []string, separator, none string) string {
	if len(names) == 0 {
		return none
	}
	return strings.Join(names, separator)
}

// setOptions are the choices of a sidebar: not used and every set by its title (docs/spec/settings.md#pages).
func (s *Shell) setOptions(sets []StoredSet) [][2]string {
	options := [][2]string{{"off", "사용 안 함"}}
	for _, set := range sets {
		options = append(options, [2]string{set.ID, set.Title})
	}
	return options
}

// setHints are the hints of the set options: the layout of each set and its number of sections, `<list label> · n` or `<tab label> · n`, keyed by the
// set id (docs/spec/settings.md#order-rows).
func setHints(sets []StoredSet) map[string]string {
	hints := make(map[string]string, len(sets))
	for _, set := range sets {
		layout := "목록"
		if set.Layout == "tabs" {
			layout = "탭"
		}
		hints[set.ID] = fmt.Sprintf("%s · %d", layout, len(set.Sections))
	}
	return hints
}

// linked is the choice of a place: a set id, or off.
func linked(links []StoredLink, place, plugin string) string {
	for _, link := range links {
		if link.Place == place && link.pluginID() == plugin {
			return link.Set
		}
	}
	return "off"
}

// linkChoice is the select box of a sidebar choice.
func (s *Shell) linkChoice(b *settingsBuilder, name, place, plugin string, sets []StoredSet, links []StoredLink) (settingsRow, error) {
	control, err := s.choose(b, "link:"+place+":"+plugin, s.setOptions(sets), linked(links, place, plugin), controlSelect)
	if err != nil {
		return settingsRow{}, err
	}
	control.hints = setHints(sets)
	return s.row(b, name, control), nil
}

// pluginMenuItems returns the installed plugins by id: each has an item of the menu group, and its own page whether or not it
// declares settings (docs/spec/settings.md#menu).
// menuPlugins are the plugins of the group of plugins with settings: the loaded and enabled plugins that declare settings or accounts, by id
// (docs/spec/settings.md#menu).
func (s *Shell) menuPlugins() []PluginRow {
	var items []PluginRow
	for _, plugin := range s.pluginMenuItems() {
		if plugin.Installed.Enabled && s.loadedPlugin(plugin.ID) != nil && s.declaresSettings(plugin.ID) {
			items = append(items, plugin)
		}
	}
	return items
}

// declaresSettings reports whether the plugin declares an account or a setting (docs/spec/settings.md#menu).
func (s *Shell) declaresSettings(id string) bool {
	if declared := s.units[id]; declared != nil && declared.Accounts != nil {
		return true
	}
	for _, definition := range s.settings.Definitions {
		if definition.Plugin == id {
			return true
		}
	}
	return false
}

func (s *Shell) pluginMenuItems() []PluginRow {
	items := []PluginRow{}
	for _, row := range s.pluginRowsOf(s.pluginOperations.Status()) {
		if row.Installed != nil {
			items = append(items, row)
		}
	}
	slices.SortFunc(items, func(a, b PluginRow) int { return strings.Compare(a.ID, b.ID) })
	return items
}

func (s *Shell) loadedPlugin(id string) *LoadedPlugin {
	for i := range s.plugins {
		if s.plugins[i].ID == id {
			return &s.plugins[i]
		}
	}
	return nil
}

// accountKindTip is the tooltip of the kind value of an account row: the label of its kind (docs/spec/settings.md#plugin-page).
func accountKindTip(row *accountRow) string {
	return row.kindLabel
}

// accountBadge is the login badge of an account: the running text (acc) while its login runs, the logged-in text (ok), the logged-out text (neutral) and - (neutral)
// for a kind without a login state (docs/spec/settings.md#plugin-page).
func accountBadge(account AccountView) *SettingsControl {
	text, tone := "-", "neutral"
	switch {
	case account.Running:
		text, tone = "로그인 중", "acc"
	case account.Login != nil && *account.Login:
		text, tone = "로그인됨", "ok"
	case account.Login != nil:
		text, tone = "로그인 안 됨", "neutral"
	}
	return &SettingsControl{Name: "core.settings-tab.account-state", Label: text, tone: tone, kind: controlBadge}
}

// accountIDLine is the error of the identifier of the new account row, or "" for an empty identifier and an identifier that no account
// holds, as accountIdError of packages/workbench/settings-account-list.js gives it.
func accountIDLine(id string, accounts []AccountView) string {
	switch {
	case id == "":
		return ""
	case !accountID.MatchString(id):
		return accountIDForm
	case slices.ContainsFunc(accounts, func(account AccountView) bool { return account.ID == id }):
		return accountIDUsed
	}
	return ""
}

// keyBadge is the key badge of an account of a custom provider in place of its login: the key-set badge (ok) for a stored key and the no-key badge
// (neutral) otherwise (docs/spec/plugins.md#accounts).
func keyBadge(account AccountView) *SettingsControl {
	text, tone := "키 없음", "neutral"
	if account.Key != nil && *account.Key == "set" {
		text, tone = "키 설정됨", "ok"
	}
	return &SettingsControl{Name: "core.settings-tab.account-state", Label: text, tone: tone, kind: controlBadge}
}

// providerParts adds the key and the model rows of an account of a custom provider to content (docs/spec/plugins.md#accounts): the
// masked key field labelled the API key label of the account, whose Enter runs core.accounts.key-set with the typed text as the Set button does, and the Clear button; one line per
// row of the mapping with the alias select of the claude aliases or the alias field of another interface, the model field, the remove
// button and the error line; and the add model button.
func providerParts(b *settingsBuilder, content *accountRow, account AccountView, provider accountProvider, params map[string]any) {
	own := func(extra map[string]any) map[string]any {
		merged := make(map[string]any, len(params)+len(extra))
		for key, value := range params {
			merged[key] = value
		}
		for key, value := range extra {
			merged[key] = value
		}
		return merged
	}
	key := "account-key:" + account.ID
	field := b.add(SettingsControl{Name: "core.settings-tab.account-key", Key: text(key), Label: account.ID + " API 키", Value: text(""), kind: controlText, masked: true,
		Command: settingCommand("core.accounts.key-set", own(nil)), param: "value"})
	set := b.add(SettingsControl{Name: "core.settings-tab.account-key-set", Key: text(key), Label: "설정", kind: controlButton, Primary: true, small: true, draftValue: true,
		Command: settingCommand("core.accounts.key-set", own(nil))})
	clear := b.add(SettingsControl{Name: "core.settings-tab.account-key-clear", Key: text(key), Label: "지우기", kind: controlButton, small: true,
		Command: settingCommand("core.accounts.key-clear", own(nil))})
	content.key = []*SettingsControl{field, set, clear}
	models := &accountModels{}
	// default: a record of a provider holds models, which recordsReason checked.
	var rows []AccountModelRow
	if account.Models != nil {
		rows = *account.Models
	}
	for index, line := range rows {
		row := index + 1
		item := fmt.Sprintf("account-model:%s:%d", account.ID, row)
		label := fmt.Sprintf("%d번 줄", row)
		element := b.add(SettingsControl{Name: "core.settings-tab.account-model", Key: text(item), Label: label, kind: controlElement, elementItem: strconv.Itoa(row)})
		var alias *SettingsControl
		if provider.Interface == "claude" {
			// The select lists the four aliases; an alias outside them, which a record may keep, is listed too, so its row shows it with its
			// error line (packages/workbench/settings-account-list.js).
			options := slices.Clone(claudeAliases)
			now := line.Alias
			if now == "" {
				now = claudeAliases[0]
			} else if !slices.Contains(options, now) {
				options = append(options, now)
			}
			labels := make(map[string]string, len(options))
			for _, option := range options {
				labels[option] = option
			}
			alias = b.add(SettingsControl{Name: "core.settings-tab.account-model-alias", Key: text(item), Label: label + " 별칭", Value: text(now), Options: options, labels: labels,
				kind: controlSelect, param: "alias", accountKind: true, Command: settingCommand("core.accounts.model-set", own(map[string]any{"row": row, "model": line.Model}))})
		} else {
			alias = b.add(SettingsControl{Name: "core.settings-tab.account-model-alias", Key: text(item), Label: "별칭", Value: text(line.Alias), kind: controlText, mono: true,
				param: "alias", Command: settingCommand("core.accounts.model-set", own(map[string]any{"row": row, "model": line.Model}))})
		}
		name := b.add(SettingsControl{Name: "core.settings-tab.account-model-name", Key: text(item + ":model"), Label: "모델", Value: text(line.Model), kind: controlText, mono: true,
			param: "model", Command: settingCommand("core.accounts.model-set", own(map[string]any{"row": row, "alias": line.Alias}))})
		remove := iconControl(b.button(item, "core.settings-tab.account-model-remove", label+" 제거", "core.accounts.model-remove", own(map[string]any{"row": row})), "settings-close")
		modelLine := accountModelLine{row: element, alias: alias, model: name, remove: remove, errorKey: item}
		if line.Error != nil {
			modelLine.error = *line.Error
		}
		models.rows = append(models.rows, modelLine)
	}
	models.add = b.small("account-model-add:"+account.ID, "core.settings-tab.account-model-add", "+ 모델", "core.accounts.model-add", own(nil))
	models.add.Icon = "settings-plus"
	content.models = models
}

// accountDraft is the draft of the group Accounts of one plugin: the identifier and the kind of its new account.
type accountDraft struct {
	id, kind string
}

// accountDraftOf returns the draft of plugin, which is empty until one of its fields changes.
func (s *Shell) accountDraftOf(plugin string) accountDraft {
	if draft := s.settingsState.accountDrafts[plugin]; draft != nil {
		return *draft
	}
	return accountDraft{}
}

// changeAccountDraft applies change to the draft of plugin and advances the version of the drafts.
func (s *Shell) changeAccountDraft(plugin string, change func(draft *accountDraft)) {
	w := &s.settingsState
	if w.accountDrafts == nil {
		w.accountDrafts = map[string]*accountDraft{}
	}
	draft := w.accountDrafts[plugin]
	if draft == nil {
		draft = &accountDraft{}
		w.accountDrafts[plugin] = draft
	}
	change(draft)
	w.accountDraftsVersion++
}

// accountRemove is the close control of an account row: an icon-only ghost button whose label is its accessible name, which names the account
// (docs/spec/settings.md#plugin-page).
func accountRemove(b *settingsBuilder, account AccountView, params map[string]any) *SettingsControl {
	return iconControl(b.button("account-remove:"+account.ID, "core.settings-tab.account-remove", account.ID+" 계정 제거", "core.accounts.remove", params),
		"settings-close")
}

// iconControl makes the button the icon-only button of a row: the small ghost icon-only Button with the design icon, whose label is its
// name and tip, as the design draws UI.button with an empty label, the ghost variant, the size sm and the icon (docs/spec/settings.md#controls).
func iconControl(control *SettingsControl, icon string) *SettingsControl {
	control.iconOnly, control.small, control.variant, control.Icon = true, true, "ghost", icon
	return control
}

// buildAccounts adds the group Accounts of a plugin page: the account rows of the plugin and the row of core.settings-tab.account-add.
func (s *Shell) buildAccounts(b *settingsBuilder, plugin *LoadedPlugin, declared *accountsDeclaration) {
	b.group("계정", s.settings.Catalog.Rows.Accounts.Description, s.accountRows(b, plugin, declared)...)
}

// accountRows returns the rows of the group Accounts of a plugin that declares accounts: a row per account and the row of
// core.settings-tab.account-add. The caller adds them to a group.
func (s *Shell) accountRows(b *settingsBuilder, plugin *LoadedPlugin, declared *accountsDeclaration) []settingsRow {
	draft := s.accountDraftOf(plugin.ID)
	// default: docs/spec/settings.md#plugins, the new account form selects the first declared kind until the person chooses one.
	newKind := draft.kind
	if newKind == "" {
		newKind = declared.Kinds[0].Value
	}
	accounts, err := s.accounts.List(plugin.ID)
	if err != nil {
		// A record of another form fails the page through the error display, and the group shows no account.
		s.accounts.fail(plugin.ID, err)
		accounts = []AccountView{}
	}
	rows := make([]settingsRow, 0, len(accounts)+1)
	for _, account := range accounts {
		kind := ""
		for _, item := range declared.Kinds {
			if item.Value == account.Kind {
				kind = item.Label
			}
		}
		// An account of a custom provider shows its provider label as the tooltip of its kind value and the key badge in place of the login.
		var provider *accountProvider
		for index := range declared.Providers {
			if declared.Providers[index].ID == account.Kind {
				provider = &declared.Providers[index]
				kind = provider.Label
			}
		}
		badge := accountBadge(account)
		if provider != nil {
			badge = keyBadge(account)
		}
		content := &accountRow{id: account.ID, kind: account.Kind, kindLabel: kind, login: b.add(*badge)}
		if account.Login != nil && *account.Login && account.Until != nil {
			content.detail = append(content.detail, instantText(*account.Until, time.Local)+"까지")
		}
		if account.Source != nil {
			content.source = b.add(SettingsControl{Name: "core.settings-tab.account-source", Label: *account.Source, kind: controlCaption})
		}
		if account.Error != nil {
			content.error = *account.Error
		}
		for _, usage := range account.Usage {
			line := fmt.Sprintf("%s %s%%", usage.Label, sok.JSNumber(usage.Used))
			if usage.Resets != nil {
				line += " · " + instantText(*usage.Resets, time.Local) + " 초기화"
			}
			content.usage = append(content.usage, line)
		}
		// The row stands before its controls in document order, as the element of the page holds them.
		row := b.add(SettingsControl{Name: "core.settings-tab.account", kind: controlAccount, account: content})
		params := map[string]any{"plugin": plugin.ID, "id": account.ID}
		switch {
		case provider != nil:
			// An account of a custom provider has no login: its key field and its model rows stand in place of the login and logout buttons.
			providerParts(b, content, account, *provider, params)
		case account.Running:
			content.controls = append(content.controls, b.button("account-login-cancel:"+account.ID, "core.settings-tab.account-login-cancel", "취소", "core.accounts.login-cancel", params))
		case account.Login != nil && !*account.Login:
			login := b.button("account-login:"+account.ID, "core.settings-tab.account-login", "로그인", "core.accounts.login", params)
			login.small = true
			content.controls = append(content.controls, login)
		case account.Login != nil && *account.Login:
			content.controls = append(content.controls, b.button("account-logout:"+account.ID, "core.settings-tab.account-logout", "로그아웃", "core.accounts.logout", params))
		}
		content.controls = append(content.controls, accountRemove(b, account, params))
		// The label is the text of the row in document order, as the page reports the textContent of its row.
		sourceLabel := ""
		if content.source != nil {
			sourceLabel = content.source.Label
		}
		row.Label = content.id + " " + content.kind + " " + content.login.Label + strings.Join(content.detail, "") + sourceLabel + content.error + strings.Join(content.usage, "")
		for _, control := range content.key {
			if control.kind == controlButton {
				row.Label += control.Label
			}
		}
		if content.models != nil {
			for _, line := range content.models.rows {
				row.Label += line.error
			}
			row.Label += content.models.add.Label
		}
		for _, control := range content.controls {
			if control.kind == controlButton {
				row.Label += control.Label
			}
		}
		rows = append(rows, settingsRow{controls: []*SettingsControl{row}})
	}
	// The select lists the kinds and then the providers, by their labels (docs/spec/plugins.md#accounts).
	values := make([]string, 0, len(declared.Kinds)+len(declared.Providers))
	labels := make(map[string]string, len(declared.Kinds)+len(declared.Providers))
	for _, item := range declared.Kinds {
		values, labels[item.Value] = append(values, item.Value), item.Label
	}
	for _, item := range declared.Providers {
		values, labels[item.ID] = append(values, item.ID), item.Label
	}
	// The identifier is in the mono font, the kind select has the declared width, and core.settings-tab.account-add is the primary button with the plus icon
	// (docs/spec/settings.md#plugin-page).
	// The field runs core.settings-tab.account-id with every text, so the draft holds what the person typed; its label is its placeholder.
	field := b.add(SettingsControl{Name: "core.settings-tab.account-id", Key: text("account-id"), Label: "새 계정 식별자", Value: text(draft.id),
		Command: settingCommand("core.settings-tab.account-id", map[string]any{"plugin": plugin.ID}), kind: controlText, param: "id", maxLength: 40, mono: true})
	kind := b.add(SettingsControl{Name: "core.settings-tab.account-kind", Key: text("account-kind"), Value: text(newKind), Command: settingCommand("core.settings-tab.account-kind", map[string]any{"plugin": plugin.ID}),
		Options: values, kind: controlSelect, param: "kind", labels: labels, accountKind: true})
	add := b.button("account-add", "core.settings-tab.account-add", "추가", "core.accounts.add", map[string]any{"plugin": plugin.ID, "id": draft.id, "kind": newKind})
	add.Primary, add.Icon = true, "settings-plus"
	// A provider takes its key in the row: the masked field core.settings-tab.account-new-key, shown only while the select names a provider,
	// whose typed text is the key of the add; an empty field sends no key, and the account stays unset (docs/spec/plugins.md#accounts).
	newControls := []*SettingsControl{field, kind}
	var newKeyField *SettingsControl
	if slices.ContainsFunc(declared.Providers, func(item accountProvider) bool { return item.ID == newKind }) {
		newKey := "account-new-key:" + plugin.ID
		// Enter in the field runs the add as the Add button does, with the typed text as key.
		newKeyField = b.add(SettingsControl{Name: "core.settings-tab.account-new-key", Key: text(newKey), Label: "API 키", Value: text(""),
			kind: controlText, masked: true, draftKey: true, keyDraft: newKey, Command: add.Command})
		newControls = append(newControls, newKeyField)
		add.keyDraft = newKey
	}
	// The add button takes no press while the identifier is empty or has an error (packages/workbench/settings-account-list.js).
	line := accountIDLine(draft.id, accounts)
	add.Disabled = draft.id == "" || line != ""
	if newKeyField != nil {
		newKeyField.blocked = add.Disabled
	}
	// The error of the identifier goes through the error display path, which records it once when it appears (docs/spec/settings.md#controls).
	where := "settings account-id:" + plugin.ID
	if line != "" {
		s.errors.Record(where, line)
	} else {
		s.errors.ClearRecord(where)
	}
	rows = append(rows, settingsRow{name: "새 계정", accountNew: true, controls: append(newControls, add), help: line, helpKey: "account-id:" + plugin.ID})
	// The rows of the accounts and the row New account are the account rows of the plugin, which stand in the column
	// settingsAccountList of the spec (docs/spec/settings.md#plugin-page).
	for at := range rows {
		rows[at].account = true
	}
	return rows
}

// registeredSections are the section ids in the order of the plugins and their declarations.
func (s *Shell) registeredSections() []string {
	var ids []string
	for _, plugin := range s.plugins {
		for _, section := range plugin.Sections {
			ids = append(ids, section.ID)
		}
	}
	return ids
}

// sectionSelect is the select box of one section row, grouped by plugin. A section of a plugin that is not loaded stands in a
// group of its own as the current value.
// settingsTabStatus is the value of core.settings-tab while the tab is in front; every field is present (docs/spec/settings.md#status).
type settingsTabStatus struct {
	Page     string                 `json:"page"`
	Scope    string                 `json:"scope"`
	Find     string                 `json:"find"`
	Query    string                 `json:"query"`
	Filter   string                 `json:"filter"`
	Browse   settingsBrowseStatus   `json:"browse"`
	Listed   []string               `json:"listed"`
	Actions  []settingsActionStatus `json:"actions"`
	Plugin   *string                `json:"plugin"`
	Back     string                 `json:"back"`
	Editing  *string                `json:"editing"`
	Rows     []settingsRowValue     `json:"rows"`
	Controls []*SettingsControl     `json:"controls"`
	Scroll   float64                `json:"scroll"`
	Undo     *settingsUndoStatus    `json:"undo"`
	Confirm  *settingsConfirmStatus `json:"confirm"`
	Errors   []settingsErrorStatus  `json:"errors"`
	Results  *settingsResultsStatus `json:"results"`
	Missing  []string               `json:"missing"`
}

type settingsRowValue struct {
	Key         string  `json:"key"`
	Name        string  `json:"name"`
	Description *string `json:"description"`
}

func optional(value string) *string {
	if value == "" {
		return nil
	}
	return &value
}

// settingsStatus is the value of core.settings-tab: nil while the tab is not in front. The model is read through the key of the frame,
// so a command that changed the state reports the state at once, without a frame.
func (s *Shell) settingsStatus() (any, error) {
	w := &s.settingsState
	if !w.open {
		return nil, nil
	}
	model, err := s.settingsModelNow()
	if err != nil {
		return nil, err
	}
	rows := make([]settingsRowValue, len(model.declaredRows))
	for i, row := range model.declaredRows {
		rows[i] = settingsRowValue{Key: row.key, Name: row.name, Description: optional(row.description)}
	}
	status := settingsTabStatus{Page: w.page, Scope: w.scope, Find: w.find, Query: w.query, Filter: w.filter, Back: w.back,
		Browse:   settingsBrowseStatus{Query: w.browse.query, HideInstalled: w.browse.hideInstalled, Maker: w.browse.maker, Category: w.browse.category, Sort: w.browse.sort, Shown: model.shown},
		Listed:   settingsList(model.listed),
		Actions:  settingsList(model.actions),
		Rows:     settingsList(rows),
		Controls: namedControls(model.controls),
		Scroll:   float64(w.scroll.Y),
		Errors:   settingsErrors(s.errors),
		Results:  model.results,
		Missing:  settingsList(s.settings.MissingKeys()),
	}
	if w.page == "plugin" {
		status.Plugin = optional(w.chosen)
	}
	status.Editing = optional(w.editing)
	if w.undo != nil {
		status.Undo = &settingsUndoStatus{Key: w.undo.key, Label: w.undo.label, Old: w.undo.old, New: w.undo.new}
	}
	if w.confirm.kind != "" {
		status.Confirm = &settingsConfirmStatus{Kind: w.confirm.kind, ID: w.confirm.id}
	}
	return status, nil
}

// settingsErrors returns the error lines of the settings tab: the lines of the plugin pages and of the core update, which the tab
// shows through the error display (docs/spec/settings.md#status).
func settingsErrors(shown *ShownErrors) []settingsErrorStatus {
	lines := shown.Lines(func(where string) bool {
		return strings.HasPrefix(where, "plugin ") || strings.HasPrefix(where, "settings ")
	})
	list := make([]settingsErrorStatus, 0, len(lines))
	for _, line := range lines {
		list = append(list, settingsErrorStatus{Key: line.Where, Text: line.Text})
	}
	return list
}

// namedControls are the controls of the status: the controls with an element name, as the page lists its exposed elements. A caption or a
// line that a row draws without a name is no element of the status (docs/spec/settings.md#status).
//
// A component draws parts of its control as elements of their own, and each part follows its control in the status with the key, the
// state and the value of the control: the box core.settings-tab.stepper and the field core.settings-tab.number-value of a Number, the field
// core.settings-tab.number-value of a Slider, and the text core.settings-tab.select-value of a Select (docs/spec/settings.md#controls).
func namedControls(controls []*SettingsControl) []*SettingsControl {
	named := []*SettingsControl{}
	counts := map[string]int{}
	part := func(of *SettingsControl, name, label string, command bool) {
		control := &SettingsControl{Name: name, Index: counts[name], Key: of.Key, Label: label, Disabled: of.Disabled, kind: controlElement}
		if command {
			control.Command, control.Value = of.Command, of.Value
		}
		counts[name]++
		named = append(named, control)
	}
	for _, control := range controls {
		if control.Name == "" {
			continue
		}
		if control.prompt != "" {
			listed := *control
			listed.Options = append([]string{""}, control.Options...)
			control = &listed
		}
		// A box that a component draws around its control is an element before it, as the page lists the box before the field that it
		// holds: the box core.settings-tab.search-box of a Search, keyed by the element name of the menu search or by the command of a
		// plugin Search; the box core.settings-tab.number-box of the value of a Slider; and the radio group
		// core.settings-tab.browse-categories of the category chips (docs/spec/settings.md#controls).
		switch {
		case control.kind == controlText && control.searchable:
			box := &SettingsControl{Name: "core.settings-tab.search-box", Index: counts["core.settings-tab.search-box"], Key: text(control.Name),
				Label: control.kbd, kind: controlElement}
			if control.Name == "core.settings-tab.item-search" {
				box.Key = control.Key
			}
			counts[box.Name]++
			named = append(named, box)
		case control.kind == controlSlider:
			part(control, "core.settings-tab.number-box", control.unit, false)
		case control.kind == controlChips:
			part(control, "core.settings-tab.browse-categories", "", false)
		}
		named = append(named, control)
		switch control.kind {
		case controlStepper:
			part(control, "core.settings-tab.stepper", "", false)
			part(control, "core.settings-tab.number-value", "", true)
		case controlSlider:
			part(control, "core.settings-tab.number-value", "", true)
		case controlSelect:
			// The text is the one that controlsSelect shows: the label of the chosen value, the prompt of the empty value, and the label of
			// the first option while nothing is chosen (docs/spec/host-parity.md).
			shown := ""
			switch {
			case control.prompt != "" && (control.Value == nil || *control.Value == ""):
				shown = control.prompt
			case control.Value != nil:
				shown = control.labels[*control.Value]
			case len(control.Options) > 0:
				shown = control.labels[control.Options[0]]
			}
			part(control, "core.settings-tab.select-value", shown, false)
		}
	}
	return named
}

// settingsList returns the list, or an empty list for a nil one, so the status reports a list and not null.
func settingsList[T any](list []T) []T {
	if list == nil {
		return []T{}
	}
	return list
}

// requireSettings refuses a command of the content of the tab while the window has no settings tab, so a closed tab keeps no state
// that nobody sees; the params check of the registry refuses before it (docs/spec/settings.md#opening-and-closing).
func (s *Shell) requireSettings() error {
	if !s.settingsState.open {
		return Refuse(Failed, "the settings tab is not open")
	}
	return nil
}

// settingsSave writes a change of the settings in the order of the writes.
func (s *Shell) settingsSave(project string, patch map[string]any, remove []string, restore func()) {
	var id any
	if project != "" {
		id = project
	}
	scope := "common"
	if project != "" {
		scope = "project"
	}
	keys := slices.Concat(slices.Sorted(maps.Keys(patch)), remove)
	cids := s.events.BeginOperation("workbench.settings.change", map[string]any{"scope": scope, "actor": s.settingsActor, "keys": strings.Join(keys, ",")})
	s.settings.BeginSave()
	write := s.settingsIssued
	s.settingsIssued++
	s.calls.Caused(cids).CallInOrder("workspace", "workspace", map[string]any{"kind": "settings", "id": id, "patch": patch, "remove": remove}, func(_ any, err error) {
		s.settings.EndSave()
		if err != nil {
			// The host refused the write: the stored value comes back in the store and in the model, and the error is shown once.
			restore()
			s.settingsInputsChanged()
		}
		s.settingsAnswered(write, err)
		if err != nil {
			s.fail(err)
			return
		}
		// The observer has queued the real workspace completion before this
		// answer. Only the final pending write may request the latest policy;
		// followDiagnostics drains those records before closing either gate.
		if err := s.followDiagnostics(); err != nil {
			s.fail(err)
		}
		s.options.Invalidate()
	})
}

// settingsWait is a command that waits for the settings writes from to before to, with the first failure among them.
type settingsWait struct {
	from, to int
	err      error
	done     func(err error)
}

// afterSettingsWrites runs done once the host answered every settings write that the shell made since it had made from writes, with
// the first failure among the writes that it waited for: a command that changes the settings answers when they are written, as the
// page answers after its store wrote them.
func (s *Shell) afterSettingsWrites(from int, done func(err error)) {
	if s.settingsWritten >= s.settingsIssued || s.settingsIssued == from {
		done(nil)
		return
	}
	s.settingsWaits = append(s.settingsWaits, &settingsWait{from: from, to: s.settingsIssued, done: done})
}

// settingsAnswered records the answer of the settings write and runs each command whose writes are all answered.
func (s *Shell) settingsAnswered(write int, err error) {
	s.settingsWritten++
	waiting := s.settingsWaits[:0]
	var ready []*settingsWait
	for _, wait := range s.settingsWaits {
		if err != nil && wait.err == nil && wait.from <= write && write < wait.to {
			wait.err = err
		}
		if s.settingsWritten >= wait.to {
			ready = append(ready, wait)
		} else {
			waiting = append(waiting, wait)
		}
	}
	s.settingsWaits = waiting
	for _, wait := range ready {
		wait.done(wait.err)
	}
}

// settingsChanged applies the settings after a change.
func (s *Shell) settingsChanged() error {
	if err := s.applySettings(); err != nil {
		return err
	}
	s.followScale()
	if err := s.followSettings(); err != nil {
		return err
	}
	if err := s.followDiagnostics(); err != nil {
		return err
	}
	if s.plane != nil {
		s.settle()
	}
	s.options.Invalidate()
	return nil
}

// applySettings takes what the settings hold for the screens: the colors and the shape, and the sets and the links of the sidebars.
func (s *Shell) applySettings() error {
	s.settingsState.inputs++
	if err := s.applyPalette(); err != nil {
		return err
	}
	sets, err := decode[[]SidebarSet](s.settings.Value("sets"))
	if err != nil {
		return err
	}
	links, err := decode[[]SidebarLink](s.settings.Value("links"))
	if err != nil {
		return err
	}
	s.sidebars.Adopt(sets, links)
	// The toast deadline follows the automatic-dismissal settings on every load and change of the settings.
	auto, ok := s.settings.Value("autoDismissProblemToasts").(bool)
	if !ok {
		text, err := jsonText(s.settings.Value("autoDismissProblemToasts"))
		if err != nil {
			return fmt.Errorf("settings: autoDismissProblemToasts: %w", err)
		}
		return fmt.Errorf("settings: autoDismissProblemToasts is %s, not a switch", text)
	}
	seconds, ok := s.settings.Value("problemToastDismissSeconds").(float64)
	if !ok {
		text, err := jsonText(s.settings.Value("problemToastDismissSeconds"))
		if err != nil {
			return fmt.Errorf("settings: problemToastDismissSeconds: %w", err)
		}
		return fmt.Errorf("settings: problemToastDismissSeconds is %s, not a number", text)
	}
	s.errors.ConfigureToastDeadline(auto, int64(seconds)*1000)
	quiet, ok := s.settings.Value("quietToasts").(bool)
	if !ok {
		text, err := jsonText(s.settings.Value("quietToasts"))
		if err != nil {
			return fmt.Errorf("settings: quietToasts: %w", err)
		}
		return fmt.Errorf("settings: quietToasts is %s, not a switch", text)
	}
	s.errors.ConfigureQuietToasts(quiet)
	s.syncPluginChoices()
	s.syncMissingPlugins()
	return nil
}

// applyPalette takes the colors and the shape of the settings.
func (s *Shell) applyPalette() error {
	palette, err := s.settings.Palette()
	if err != nil {
		return err
	}
	s.palette = palette
	// The plane of the shown space takes the gap of the settings at once; the settle after the change stores and draws it.
	if s.plane != nil {
		if err := s.plane.SetGap(palette.PlaneGap()); err != nil {
			return err
		}
		s.planes.SetSeam(palette.Seam())
	}
	s.tellTheme()
	return nil
}

// pageTheme is the theme that a page of the host reads, as the page workbench sends it: the mode and the token values.
func (s *SettingsStore) pageTheme() (map[string]any, error) {
	values := s.effective(s.common, s.overrides)
	name, _ := values["theme"].(string) // silent: the settings store checks the type of the value.
	theme, err := s.Catalog.Theme(name)
	if err != nil {
		return nil, err
	}
	colors := theme.Dark
	if s.SchemeOf(values["mode"]) == "light" {
		colors = theme.Light
	}
	// The values of every theme token, as tokensOf of packages/workbench/theme-tokens.js computes them; the names that the page and the
	// views receive are themeTokens of workbench.json, and a name without a value is refused.
	computed := map[string]string{}
	for key, color := range colors {
		computed["--"+key] = color
	}
	// --acc-fg is the text on the accent, accentForeground of the rail token.
	declared, err := Declared()
	if err != nil {
		return nil, err
	}
	computed["--acc-fg"] = declared.AccentForegroundText(colors["rail"])
	// --half-gap is half the gap setting, and half the border width at the seam (halfGap of packages/workbench/settings.js).
	gap, _ := values["gap"].(float64) // silent: the settings store checks the type of the value.
	gap /= 2
	if gap == 0 {
		width, err := strconv.ParseFloat(strings.TrimSuffix(theme.Shape["bw"], "px"), 64)
		if err != nil {
			return nil, fmt.Errorf("theme %s: shape bw: %w", theme.Name, err)
		}
		gap = width / 2
	}
	stack := func(id string) (string, error) {
		found, ok := s.Catalog.FontStack(id)
		if !ok {
			return "", fmt.Errorf("unknown font: %s", id)
		}
		return found, nil
	}
	font, _ := values["font"].(string) // silent: the settings store checks the type of the value.
	preview := "mono-system"
	if strings.HasPrefix(font, "mono-") {
		preview = font
	}
	for name, id := range map[string]string{
		"--font": font, "--font-mono": "mono-system", "--set-preview-font": preview,
		"--order-badge-font-stack": declared.ChromeValue("order-badge-font"), "--sidebar-head-font-stack": declared.ChromeValue("sidebar-head-font"),
		"--sidebar-section-font-stack": declared.ChromeValue("sidebar-section-font"), "--bar-tab-font-stack": declared.ChromeValue("bar-tab-font"),
		"--card-tab-font-stack": declared.ChromeValue("card-tab-font"),
	} {
		value, err := stack(id)
		if err != nil {
			return nil, fmt.Errorf("theme token %s: %w", name, err)
		}
		computed[name] = value
	}
	computed["--r"] = valueText(values["radius"]) + "px"
	computed["--half-gap"] = valueText(gap) + "px"
	computed["--bw"] = theme.Shape["bw"]
	computed["--size"] = valueText(values["size"]) + "px"
	tokens := make(map[string]string, len(declared.ThemeTokens))
	for _, name := range declared.ThemeTokens {
		value := computed[name]
		if value == "" {
			return nil, fmt.Errorf("theme %s: the theme token %s has no value", theme.Name, name)
		}
		tokens[name] = value
	}
	return map[string]any{"scheme": values["mode"], "tokens": tokens}, nil
}

// tellTheme sends the theme to the pages of the host.
func (s *Shell) tellTheme() {
	theme, err := s.settings.pageTheme()
	if err != nil {
		s.fail(err)
		return
	}
	if err := s.options.Backdrop(theme["tokens"].(map[string]string)["--card"]); err != nil {
		s.fail(fmt.Errorf("window backdrop: %w", err))
		return
	}
	s.sendTheme(theme)
}

// viewTheme is the theme of the views that the shell sent last with setTheme, the number of its setTheme calls that the host has not
// answered, and the refusal of the latest answered call, which a placement with a view reads (docs/spec/native-surfaces.md#view-surfaces).
type viewTheme struct {
	values  map[string]any
	pending int
	refused error
}

// sendTheme sends theme to the host with setTheme. A view reads the theme when it starts, so the theme keeps its place among the
// placements of the surfaces. A refused theme is not held: the shell shows the refusal, and the next placement with a view sends it again.
func (s *Shell) sendTheme(theme map[string]any) {
	s.theme.values = theme
	s.theme.pending++
	s.calls.CallInOrder(surfaceOrder, "setTheme", theme, func(_ any, err error) {
		s.theme.pending--
		s.theme.refused = err
		if err != nil {
			s.fail(fmt.Errorf("setTheme: %w", err))
		}
	})
}

// menuLanguage is the language of the application menu: the setting, or for auto the language of the locale, which is the
// default language when the menu has no such language.
func (s *SettingsStore) menuLanguage(locale string) string {
	chosen, _ := s.Value("language").(string) // silent: the settings store checks the type of the value.
	if chosen != "auto" {
		return chosen
	}
	tag := firstPart(strings.ToLower(locale), "-")
	for _, language := range s.Catalog.MenuLanguages {
		if language.ID == tag {
			return tag
		}
	}
	return s.Catalog.Default
}

// tellLanguage sends the language of the application menu when it changed.
func (s *Shell) tellLanguage(locale string) {
	if !s.settings.begun {
		return
	}
	language := s.settings.menuLanguage(locale)
	if language == s.menuLanguage {
		return
	}
	s.menuLanguage = language
	s.calls.CallInOrder("appearance", "setMenuLanguage", language, func(_ any, err error) {
		if err != nil {
			s.fail(err)
		}
	})
}

// Scheme is the color scheme of the effective mode. The stored mode is one that the settings choose, so a mode without a scheme
// is a broken settings store, and Scheme stops with the error that names it.
func (s *SettingsStore) Scheme() string { return s.SchemeOf(s.Value("mode")) }

// SchemeOf is the color scheme of mode, which is a stored mode of the settings. It stops with the error of a mode without a scheme,
// as Scheme does.
func (s *SettingsStore) SchemeOf(mode any) string {
	scheme, err := effectiveScheme(fmt.Sprint(mode), s.systemDark.Load())
	if err != nil {
		panic(err)
	}
	return scheme
}

// effectiveScheme is the color scheme of mode: dark and light are the schemes themselves, and the mode system takes the system
// appearance, dark when systemDark is set. Any other mode is an error that names it.
func effectiveScheme(mode string, systemDark bool) (string, error) {
	switch mode {
	case "dark", "light":
		return mode, nil
	case "system":
		if systemDark {
			return "dark", nil
		}
		return "light", nil
	}
	return "", fmt.Errorf("unknown mode %q", mode)
}

// SystemAppearance is the appearance of the system, dark or light, that the status core.appearance reports.
func (s *SettingsStore) SystemAppearance() string {
	if s.systemDark.Load() {
		return "dark"
	}
	return "light"
}

// SetSystemDark records the dark flag of the system appearance, which the mode system follows. The host reports the flag at start and
// after each change of it.
func (s *SettingsStore) SetSystemDark(dark bool) {
	s.systemDark.Store(dark)
}

// Palette is the palette of the effective theme, mode, gap and radius, built by the one palette builder of the declarations.
func (s *SettingsStore) Palette() (Palette, error) {
	name, _ := s.Value("theme").(string) // silent: the settings store checks the type of the value.
	theme, err := s.Catalog.Theme(name)
	if err != nil {
		return Palette{}, err
	}
	declared, err := Declared()
	if err != nil {
		return Palette{}, err
	}
	radius, _ := s.Value("radius").(float64) // silent: the settings store checks the type of the value.
	gap, _ := s.Value("gap").(float64)       // silent: the settings store checks the type of the value.
	return declared.PaletteOf(*theme, s.Scheme(), radius, gap)
}

// settingsParam is the parameter of a change of the settings.
type settingsParam struct {
	Key     string          `json:"key"`
	Keys    []string        `json:"keys"`
	Value   json.RawMessage `json:"value"`
	Scope   string          `json:"scope"`
	Name    string          `json:"name"`
	Mode    string          `json:"mode"`
	Patch   map[string]any  `json:"patch"`
	On      bool            `json:"on"`
	Place   string          `json:"place"`
	Plugin  *string         `json:"plugin"`
	Set     string          `json:"set"`
	ID      string          `json:"id"`
	Title   *string         `json:"title"`
	Layout  *string         `json:"layout"`
	Action  string          `json:"action"`
	Index   int             `json:"index"`
	Section string          `json:"section"`
}

// inScope is scope, or the common scope when it is empty.
func inScope(scope string) string {
	if scope == "" {
		return "common"
	}
	return scope
}

// changing runs a change of the settings that actor makes and applies its result.
func (s *Shell) changing(actor string, change func() error) error {
	if err := s.settingsChange(actor, change); err != nil {
		return err
	}
	return s.settingsChanged()
}

// settingsChange runs a change of the settings that actor, the command that asks for it, makes (docs/spec/logging.md#operation-chains),
// and shows the toast of the values that the change makes the tab show (docs/spec/settings.md#saving-and-undo).
func (s *Shell) settingsChange(actor string, change func() error) error {
	s.settingsActor = actor
	before := s.shownBefore()
	if err := change(); err != nil {
		return err
	}
	s.recordChanges(before)
	return nil
}

// registerSettings adds the commands and the statuses of the settings.
func (s *Shell) registerSettings() {
	s.registry.Status("core.settings", func() any { return s.settings.Status() })
	s.registerSecretCommands(func(name string, argument any, answer func(value any, err error)) {
		s.options.Calls.Call(name, argument, answer)
	})
	// The source of the debug switch: the switch of the page Diagnostics shows the same rule (docs/spec/settings.md#diagnostic-switch).
	s.registry.Status("core.diagnostics", func() any { return s.settings.DebugOn() })
	s.registry.Status("core.settings-tab", func() any {
		status, err := s.settingsStatus()
		if err != nil {
			s.fail(err)
			return nil
		}
		return status
	})
	s.registerSettingsValues()
	s.registerSettingsSets()
	s.registerSettingsTab()
	s.registerSettingsTabCommands()
}

func (s *Shell) registerSettingsValues() {
	act(s, "core.settings.set", func(value settingsParam) error {
		return invalidSetting(s.changing("core.settings.set", func() error { return s.settings.Set(value.Patch, value.Scope) }))
	})
	act(s, "core.settings.reset", func(value settingsParam) error {
		return s.changing("core.settings.reset", func() error { return s.settings.Reset(value.Keys) })
	})
	act(s, "core.settings.debug", func(value settingsParam) error {
		return s.changing("core.settings.debug", func() error { return s.settings.Debug(value.On) })
	})
	act(s, "core.settings.change", func(value settingsParam) error {
		var input any
		if err := json.Unmarshal(value.Value, &input); err != nil {
			return invalidSetting(fmt.Errorf("core.settings.change: %w", err))
		}
		return invalidSetting(s.changing("core.settings.change", func() error { return s.settings.Change(value.Key, input, value.Scope) }))
	})
	act(s, "core.settings.theme", func(value settingsParam) error {
		return s.changing("core.settings.theme", func() error { return s.settings.Theme(value.Name, value.Mode, value.Scope) })
	})
	// The folder of a setting: the system folder dialog gives the folder, and a cancelled dialog changes nothing.
	later(s, "core.settings.choose-folder", func(value settingsParam, answer func(any, error)) {
		s.calls.Call("folderChoose", nil, func(got any, err error) {
			if err != nil {
				answer(nil, err)
				return
			}
			chosen, err := decode[string](got)
			if err != nil {
				answer(nil, err)
				return
			}
			if chosen == "" {
				answer(nil, nil)
				return
			}
			answer(nil, invalidSetting(s.changing("core.settings.choose-folder", func() error { return s.settings.Change(value.Key, chosen, value.Scope) })))
		})
	})
	act(s, "core.settings.link", func(value settingsParam) error { return invalidSetting(s.linkSet(value)) })
}

// linkSet runs core.settings.link. A set that is neither off, inherit nor a set of the scope is refused before the place, the plugin
// and inherit, as docs/spec/settings.md#sidebar-choices orders the refusals.
func (s *Shell) linkSet(value settingsParam) error {
	scope := inScope(value.Scope)
	plugin := ""
	if value.Plugin != nil {
		plugin = *value.Plugin
	}
	if value.Set != "off" && value.Set != "inherit" {
		sets, err := s.settings.Sets(scope)
		if err != nil {
			return err
		}
		if _, err := setIndex(sets, value.Set); err != nil {
			return err
		}
	}
	links, err := s.settings.Links(scope)
	if err != nil {
		return err
	}
	next, err := ChooseLink(links, value.Place, plugin, value.Set)
	if err != nil {
		return err
	}
	return s.changing("core.settings.link", func() error { return s.settings.Set(map[string]any{"links": next}, scope) })
}

// invalidSetting answers a refused change of the settings as an invalid argument of the command, as invalid of
// packages/workbench/core-exposure.js does (docs/spec/settings.md).
func invalidSetting(err error) error {
	var refused *Refusal
	if err == nil || errors.As(err, &refused) {
		return err
	}
	return Refuse(InvalidParams, "%s", err)
}

func (s *Shell) registerSettingsSets() {
	command(s, "core.settings.sets.create", func(value settingsParam) (any, error) {
		scope := inScope(value.Scope)
		sets, err := s.settings.Sets(scope)
		if err != nil {
			return nil, err
		}
		chosen, err := s.chosenSets()
		if err != nil {
			return nil, err
		}
		next := CreateSet(sets, chosen)
		id := next[len(next)-1].ID
		if err := s.changing("core.settings.link", func() error { return s.settings.Set(map[string]any{"sets": next}, scope) }); err != nil {
			return nil, err
		}
		if s.settingsState.open {
			s.settingsState.editing = id
		}
		return map[string]string{"id": id}, nil
	})
	change := func(value settingsParam, change func(sets []StoredSet) ([]StoredSet, error)) error {
		scope := inScope(value.Scope)
		sets, err := s.settings.Sets(scope)
		if err != nil {
			return err
		}
		next, err := change(sets)
		if err != nil {
			return err
		}
		return s.changing("core.settings.link", func() error { return s.settings.Set(map[string]any{"sets": next}, scope) })
	}
	act(s, "core.settings.sets.update", func(value settingsParam) error {
		return invalidSetting(change(value, func(sets []StoredSet) ([]StoredSet, error) {
			return UpdateSet(sets, value.ID, value.Title, value.Layout)
		}))
	})
	act(s, "core.settings.sets.row", func(value settingsParam) error {
		return invalidSetting(change(value, func(sets []StoredSet) ([]StoredSet, error) {
			return ChangeRow(sets, value.ID, value.Action, value.Index, value.Section, s.registeredSections())
		}))
	})
	act(s, "core.settings.sets.delete", func(value settingsParam) error {
		scope := inScope(value.Scope)
		sets, err := s.settings.Sets(scope)
		if err != nil {
			return err
		}
		links, err := s.settings.Links(scope)
		if err != nil {
			return err
		}
		remaining, kept, err := DeleteSet(sets, links, value.ID)
		if err != nil {
			return err
		}
		return s.changing("core.settings.sets.delete", func() error { return s.settings.Set(map[string]any{"sets": remaining, "links": kept}, scope) })
	})
}

// windowParam is the parameter of a command of the window.
type windowParam struct {
	// The members that a command does not declare are omitted, so a run of the workbench gives a command only its own members.
	Page   string `json:"page,omitempty"`
	Group  string `json:"group,omitempty"`
	Answer string `json:"answer,omitempty"`
	// HideInstalled is the switch of Browse, and More asks for the next rows of Browse.
	HideInstalled *bool `json:"hideInstalled,omitempty"`
	// Maker is the choice of the segment core.settings-tab.browse-maker of Browse.
	Maker *string `json:"maker,omitempty"`
	// Sort is the choice of the select core.settings-tab.browse-sort of Browse.
	Sort *string `json:"sort,omitempty"`
	// Category is the choice of the chip core.settings-tab.browse-category of Browse.
	Category *string `json:"category,omitempty"`
	// More is absent, or true for the next rows; false is refused (docs/spec/settings.md#browse).
	More   *bool   `json:"more,omitempty"`
	Filter string  `json:"filter,omitempty"`
	Scope  string  `json:"scope,omitempty"`
	Plugin *string `json:"plugin,omitempty"`
	Query  *string `json:"query,omitempty"`
	Set    *string `json:"set,omitempty"`
	Name   *string `json:"name,omitempty"`
	Kind   *string `json:"kind,omitempty"`
	ID     *string `json:"id,omitempty"`
}

// windowAct is a command of the open window.
func windowAct(s *Shell, name string, run func(value windowParam) error) {
	act(s, name, func(value windowParam) error {
		if err := s.requireSettings(); err != nil {
			return err
		}
		if err := run(value); err != nil {
			return err
		}
		s.options.Invalidate()
		return nil
	})
}

func (s *Shell) registerSettingsTab() {
	w := &s.settingsState
	act(s, "core.settings.open", func(struct{}) error {
		if err := s.dialogRefusal(); err != nil {
			return err
		}
		s.closeDebug()
		s.closePicker()
		w.open, w.front = true, true
		// The page reads the stored state of each declared secret key when it opens (docs/spec/settings.md#secret-settings).
		s.loadSecretStates()
		s.options.Invalidate()
		return nil
	})
	act(s, "core.settings.close", func(struct{}) error { s.closeSettings(); return nil })
	// The page is shown from the notice center too, where the tab may be closed, so the command does not require the open tab; it opens
	// the tab as core.settings.open does.
	act(s, "core.settings-tab.nav", func(value windowParam) error {
		// The page is a page of the declared menu; the plugin page is opened by core.settings-tab.plugin (docs/spec/settings.md#menu).
		if _, err := s.settings.Catalog.menuPageOf(value.Page); err != nil {
			return err
		}
		w.page = value.Page
		w.chosen = ""
		w.scroll = ui.ScrollState{}
		// The page comes to the front, as core.settings.open brings the tab forward (docs/spec/settings.md#opening-and-closing).
		w.open, w.front = true, true
		w.revealGroup = ""
		if value.Group != "" {
			// The group is named by its id in the rows declaration; the page scrolls it into view when it draws it.
			group, ok := s.settings.Catalog.Rows.groupByID(value.Page, value.Group)
			if !ok {
				return Refuse(InvalidParams, "unknown group %q of page %q", value.Group, value.Page)
			}
			w.revealGroup, w.revealDrawn = group.Name, false
		}
		if value.Page == "installed" {
			// The installed page reads the plugin state and the application update of the host when it is shown, as the plugin page did
			// before the library was removed (docs/spec/settings.md#plugins).
			s.pluginOperations.Refresh(func() {})
			s.appUpdates.Refresh(func() {})
		}
		s.options.Invalidate()
		return nil
	})
	windowAct(s, "core.settings-tab.scope", func(value windowParam) error {
		// The project scope exists only while a project is selected; every workbench refuses it with one text
		// (docs/spec/settings.md#page-head).
		switch {
		case value.Scope == "project" && s.settings.Project() == "":
			return Refuse(InvalidParams, "no project is selected")
		case value.Scope != "common" && value.Scope != "project":
			return Refuse(InvalidParams, "scope must be one of common, project")
		}
		w.scope = value.Scope
		return nil
	})
	windowAct(s, "core.settings-tab.plugin", func(value windowParam) error {
		if value.Plugin == nil {
			// A plugin page without a plugin is not drawn, so the null plugin leaves the plugin page for its back page.
			if w.page == "plugin" {
				w.page = w.back
			}
			w.chosen = ""
			return nil
		}
		// A plugin page opens for each plugin of the plugin state, loaded or not (docs/spec/settings.md#plugin-page).
		if !slices.ContainsFunc(s.pluginRowsOf(s.pluginOperations.Status()), func(row PluginRow) bool { return row.ID == *value.Plugin }) {
			return Refuse(InvalidParams, "plugin %s is not listed", *value.Plugin)
		}
		w.chosen = *value.Plugin
		// The back link returns to the page that opened the plugin page: Browse when it was shown, else Installed.
		w.back = "installed"
		if w.page == "browse" {
			w.back = "browse"
		}
		w.page = "plugin"
		return nil
	})
	windowAct(s, "core.settings-tab.back", func(value windowParam) error {
		w.page, w.chosen = w.back, ""
		return nil
	})
	windowAct(s, "core.settings-tab.find", func(value windowParam) error {
		if value.Query == nil {
			return errors.New("query must be a string")
		}
		w.find = strings.TrimSpace(*value.Query)
		return nil
	})
	// Cmd+F focuses the menu search field, which is drawn only while the tab is in front (docs/spec/exposure.md#keyboard-shortcuts).
	act(s, "core.settings-tab.find.focus", func(struct{}) error {
		if !s.settingsTabInFront() {
			return fmt.Errorf("the settings tab is not shown")
		}
		return s.exposedFocus.Set("core.settings-tab.find", 0)
	})
	windowAct(s, "core.settings-tab.filter", func(value windowParam) error {
		if !slices.Contains([]string{"all", "active", "disabled", "updates", "problems"}, value.Filter) {
			return fmt.Errorf("unknown filter %s", value.Filter)
		}
		w.filter = value.Filter
		return nil
	})
	windowAct(s, "core.settings-tab.edit", func(value windowParam) error {
		if value.Set == nil {
			w.editing = ""
			return nil
		}
		sets, err := s.settings.Sets(s.controlScope("sets"))
		if err != nil {
			return err
		}
		if !slices.ContainsFunc(sets, func(set StoredSet) bool { return set.ID == *value.Set }) {
			return fmt.Errorf("unknown set %s", *value.Set)
		}
		w.editing = *value.Set
		return nil
	})
	windowAct(s, "core.settings-tab.account-id", func(value windowParam) error {
		plugin, err := s.accountPlugin(value)
		if err != nil {
			return err
		}
		if value.ID == nil {
			return errors.New("id must be a string")
		}
		s.changeAccountDraft(plugin, func(draft *accountDraft) { draft.id = *value.ID })
		return nil
	})
	windowAct(s, "core.settings-tab.account-kind", func(value windowParam) error {
		plugin, err := s.accountPlugin(value)
		if err != nil {
			return err
		}
		declared := s.units[plugin].Accounts
		if value.Kind == nil || (!slices.ContainsFunc(declared.Kinds, func(item accountKind) bool { return item.Value == *value.Kind }) &&
			!slices.ContainsFunc(declared.Providers, func(item accountProvider) bool { return item.ID == *value.Kind })) {
			kind := ""
			if value.Kind != nil {
				kind = *value.Kind
			}
			return fmt.Errorf("account kind %s is not declared by %s", kind, plugin)
		}
		s.changeAccountDraft(plugin, func(draft *accountDraft) { draft.kind = *value.Kind })
		return nil
	})
}

// accountPlugin returns the plugin that a field command of the group Accounts names. Its accounts must show in the settings tab.
func (s *Shell) accountPlugin(value windowParam) (string, error) {
	if value.Plugin == nil || !slices.Contains(s.accounts.shown, *value.Plugin) || !s.accounts.Declares(*value.Plugin) {
		return "", errors.New("no page of a plugin with accounts shows")
	}
	return *value.Plugin, nil
}

// accountFinished clears the identifier of the row of core.settings-tab.account-add after a finished add, in the draft of the plugin
// (docs/spec/plugins.md#accounts).
func (s *Shell) accountFinished(plugin string) {
	s.changeAccountDraft(plugin, func(draft *accountDraft) { draft.id = "" })
	s.options.Invalidate()
}

// beginSettings takes the common settings and the stored settings of the project of the window. The library selects no project, so it
// shows the common settings (browse of packages/workbench/projects.js selects the project null).
func (s *Shell) beginSettings(common map[string]any) error {
	var overrides map[string]any
	project := s.opened()
	id := ""
	if project != nil && !s.browsing {
		id = project.ID
		if err := member(project.Rest, "settings", &overrides); err != nil {
			return err
		}
	}
	if err := s.settings.Begin(common, overrides, id); err != nil {
		return err
	}
	if err := s.followDiagnostics(); err != nil {
		return err
	}
	return s.applySettings()
}

// closeSettings closes the card.
func (s *Shell) closeSettings() {
	s.settingsState.open = false
	s.observeSources(nil)
	s.options.Invalidate()
}

// followDiagnostics puts the settings of the diagnostics in force: the host stores the policy of diagnostics.log and sets the switch
// of the performance trace. The same value is not sent again; a value that the host refused is sent again by the next change.
func (s *Shell) followDiagnostics() error {
	setting, err := decode[map[string]string](s.settings.Value("diagnostics.log"))
	if err != nil {
		return fmt.Errorf("diagnostics.log: %w", err)
	}
	classes := map[string]string{}
	for _, name := range eventClasses {
		classes[name] = "error" // default: a class that the setting does not name stores the errors.
		if level, named := setting[name]; named {
			classes[name] = level
		}
	}
	text, err := jsonText(classes)
	if err != nil {
		return fmt.Errorf("diagnostics.log: %w", err)
	}
	if text != s.diagnostics.policy && s.settings.saving == 0 {
		s.diagnostics.policy = text
		// A settings operation changes this policy itself. Its completed
		// workspace call must reach the host before either producer or writer
		// gate changes. Flush acknowledges the actual batches, without making
		// up a completion or allowing an event through a closed gate.
		s.events.Flush(func() {
			if s.events.ended || s.calls.ended.Load() || text != s.diagnostics.policy {
				return
			}
			if s.settings.saving != 0 {
				// A newer write arrived while the batch was in flight. Its
				// answer will request the newest effective policy again.
				s.diagnostics.policy = ""
				return
			}
			s.events.Follow(map[string]any{"classes": classes})
			s.calls.Call("log", map[string]any{"action": "policy", "classes": classes}, func(_ any, err error) {
				if err != nil {
					if text == s.diagnostics.policy {
						s.diagnostics.policy = ""
					}
					s.fail(err)
				}
			})
		})
	}
	action := "off"
	if s.settings.Value("diagnostics.performance") == true {
		action = "on"
	}
	if action != s.diagnostics.trace {
		s.switchTrace(action)
	}
	return nil
}

// switchTrace asks the host to switch the trace (docs/spec/performance-trace.md#the-switch). The trace stops at once and
// starts again only when the host acknowledged on; the requests leave in their order, and an off waits until the trace events
// that were accepted left, as setEnabled of packages/workbench/performance.js does.
func (s *Shell) switchTrace(action string) {
	s.diagnostics.trace = action
	flush := action == "off" && s.events.Traced()
	s.events.Tracing(false)
	s.diagnostics.switches = append(s.diagnostics.switches, traceSwitch{action: action, flush: flush})
	if len(s.diagnostics.switches) == 1 {
		s.sendTraceSwitch()
	}
}

// traceSwitch is a request of the switch of the trace that waits for its turn.
type traceSwitch struct {
	action string
	// flush tells that the request waits until the accepted trace events left.
	flush bool
}

// sendTraceSwitch sends the first waiting request of the switch, and the next one when the host answered it.
func (s *Shell) sendTraceSwitch() {
	request := s.diagnostics.switches[0]
	send := func() {
		s.calls.Call("performance", map[string]string{"action": request.action}, func(_ any, err error) {
			s.diagnostics.switches = s.diagnostics.switches[1:]
			last := len(s.diagnostics.switches) == 0
			switch {
			case err != nil:
				if last {
					s.diagnostics.trace = ""
				}
				s.fail(err)
			case last && request.action == s.diagnostics.trace:
				s.events.Tracing(request.action == "on")
			}
			if !last {
				s.sendTraceSwitch()
			}
		})
	}
	if request.flush {
		s.events.Flush(send)
		return
	}
	send()
}

// hasProjectOverride reports whether a row of the page is a setting that a project can override.
func (s *Shell) hasProjectOverride(model *settingsModel) bool {
	for _, group := range model.groups {
		for _, row := range group.rows {
			for _, control := range row.controls {
				if control.Key != nil && !isGlobal(s.settings.Catalog.GlobalKeys, *control.Key) {
					return true
				}
			}
		}
	}
	return false
}

// isGlobal reports whether key is one of the global settings.
func isGlobal(keys []string, key string) bool {
	for _, item := range keys {
		if item == key {
			return true
		}
	}
	return false
}
