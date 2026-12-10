package workbench

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"maps"
	"math"
	"slices"

	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// Planning an arrangement (docs/spec/cli.md#planning-an-arrangement): core.layout.plan and core.layout.apply, as planInLayout and
// applyInLayout of packages/workbench/plane.js answer them for the page.

// layoutApplyParam is the parameters of core.layout.apply.
type layoutApplyParam struct {
	Tree  json.RawMessage `json:"tree"`
	Group json.RawMessage `json:"group,omitempty"`
	Close bool            `json:"close,omitempty"`
	Owner json.RawMessage `json:"owner,omitempty"`
}

// markOwned marks scope Owned when its group card is owned after a request whose owner is owner, or "": a group card of the space or a
// new group card with the owner of the request, or a group card of the space that records an owner.
func (s *Shell) markOwned(scope *planScope, owner string) {
	if scope != nil {
		scope.Owned = owner != "" || (scope.Box != "" && s.GroupOwner(scope.Box) != "")
	}
}

// planScope is the group card of a request with group (docs/spec/cli.md#a-group-of-the-plane): Box, a group card of the shown space, or
// Place, the content card in whose place a new group card named Name is made.
type planScope struct {
	Box   string
	Place string
	Name  string
	// Owned tells that Box is owned after the request, so its tree may be one card (docs/spec/groups.md#owned-groups).
	Owned bool
}

// readPlanScope reads group of a request: the identifier of a group card of the shown space, or {name, card} for a new group card in the
// place of the content card card, nil without group. A place that a group card of that name holds at any depth names the nearest such
// group card, so a repeated request makes no second group card.
func (s *Shell) readPlanScope(raw json.RawMessage) (*planScope, error) {
	if len(raw) == 0 {
		return nil, nil
	}
	decoder := json.NewDecoder(bytes.NewReader(raw))
	decoder.UseNumber()
	var value any
	if err := decoder.Decode(&value); err != nil {
		return nil, fmt.Errorf("group: %w", err)
	}
	form := errors.New("group must be a group card identifier or {name, card}")
	if id, ok := value.(string); ok {
		if s.plane == nil || s.planes == nil || !s.planes.IsGroup(id) {
			return nil, fmt.Errorf("group %s is not a group card of the active space", id)
		}
		return &planScope{Box: id, Name: s.planes.GroupName(id)}, nil
	}
	object, ok := value.(map[string]any)
	if !ok {
		return nil, form
	}
	if extra := unknownMember(object, "name", "card"); extra != "" {
		return nil, fmt.Errorf("group has the unknown member %s", extra)
	}
	given, named := object["name"]
	card, isCard := object["card"].(string)
	if !named || !isCard {
		return nil, form
	}
	// A name that is no text has no characters, and layout.GroupName refuses the empty name.
	// silent: a name that is no text is refused by layout.GroupName as empty.
	text, _ := given.(string)
	name, err := layout.GroupName(text)
	if err != nil {
		return nil, err
	}
	if s.planes != nil && s.planes.IsGroup(card) {
		return nil, fmt.Errorf("card %s is a group card; a new group card takes the place of a content card", card)
	}
	place, err := s.layoutCard(card)
	if err != nil {
		return nil, err
	}
	path := s.planes.Groups(place)
	for k := len(path) - 1; k >= 0; k-- {
		if s.planes.GroupName(path[k]) == name {
			return &planScope{Box: path[k], Name: name}, nil
		}
	}
	return &planScope{Place: place, Name: name}, nil
}

func (s *Shell) registerLayoutPlan() {
	// Both answer at once; they run as later commands so that they read their caller, whose tab owner true records
	// (docs/spec/groups.md#owned-groups).
	later(s, "core.layout.plan", func(value planRequest, answer func(any, error)) {
		answer(s.planLayout(value, s.registry.Caller()))
	})
	later(s, "core.layout.apply", func(value layoutApplyParam, answer func(any, error)) {
		answer(s.applyLayout(value, s.registry.Caller()))
	})
}

// planContent is the ids of the content cards of the plane in the order of the grid.
func (s *Shell) planContent() []string {
	ids := []string{}
	for _, card := range s.plane.Cards() {
		if !isPlace(card.ID) {
			ids = append(ids, card.ID)
		}
	}
	return ids
}

// planOperations are the operations of the size rule of the layout library on the content cards of the plane.
func (s *Shell) planOperations() planOperations {
	origin := s.planeOrigin()
	// The head of a group card is drawn as reframe of the group tree draws it: the head, and the corridor below it unless the seam takes none.
	options := s.groupOptions()
	head := options.Head
	if !options.Seam {
		head += s.plane.Gap()
	}
	return planOperations{
		cards:    s.planContent,
		withdraw: s.plane.Withdraw,
		insert: func(target, side string, node *layout.Node) error {
			_, err := s.plane.Insert(layout.Target{target}, side, node)
			return err
		},
		even:  s.plane.Even,
		weigh: s.plane.Weigh,
		frame: func(id string) planFrame {
			rect, _ := s.plane.Rect(id) // silent: buildPlanTree asks only for the cards that it built.
			return planFrame{X: origin.X + rect.X, Y: origin.Y + rect.Y, Width: rect.W, Height: rect.H}
		},
		boxes: func() []string {
			var out []string
			for _, id := range s.planes.Cards() {
				if s.planes.IsGroup(id) {
					out = append(out, id)
				}
			}
			return out
		},
		unwrap: s.plane.Unwrap,
		group: func(target, side string, node *layout.Node, box string) error {
			return s.plane.Group(target, side, node, layout.GroupInit{Box: box, Head: head})
		},
		wrap: func(target, box string) error {
			return s.plane.Wrap(target, layout.GroupInit{Box: box, Head: head})
		},
		inside: func(id string) ([]string, []string) {
			return planBoxInside(s.plane.ToJSON().Root, id)
		},
	}
}

// planBoxInside is the content cards and the boxes inside the box id of the stored tree n at every depth, each box before the boxes
// inside it, or none when n holds no box id.
func planBoxInside(n *layout.Node, id string) (cards, boxes []string) {
	var box func(n *layout.Node) *layout.Node
	box = func(n *layout.Node) *layout.Node {
		if n == nil {
			return nil
		}
		if n.Box == id {
			return n
		}
		if n.Box != "" {
			return box(n.Inner)
		}
		for _, kid := range n.Kids {
			if found := box(kid.Node); found != nil {
				return found
			}
		}
		return nil
	}
	var walk func(n *layout.Node)
	walk = func(n *layout.Node) {
		switch {
		case n.Box != "":
			boxes = append(boxes, n.Box)
			walk(n.Inner)
		case len(n.Kids) > 0:
			for _, kid := range n.Kids {
				walk(kid.Node)
			}
		case !isPlace(n.Card):
			cards = append(cards, n.Card)
		}
	}
	if found := box(n); found != nil {
		walk(found.Inner)
	}
	return cards, boxes
}

// planSpace is the active space as planArrangement reads it. With scope, the plane is the group card of the scope, or the card in whose
// place a new group card is made, and its tabs, cards and group cards are those inside it.
func (s *Shell) planSpace(scope *planScope) (planSpace, error) {
	if s.plane == nil || s.opened() == nil || s.browsing {
		return planSpace{refusal: fmt.Sprintf("window %s shows no space", s.options.Name)}, nil
	}
	minimum := &planSize{Width: s.plane.MinWidth(), Height: s.plane.MinHeight()}
	type placed struct {
		card layout.Card
		rect layout.Rect
	}
	var inside map[string]bool
	if scope != nil {
		inside = map[string]bool{scope.Place: scope.Place != ""}
		for _, id := range s.planes.ContentInside(scope.Box) {
			inside[id] = scope.Box != ""
		}
	}
	var content []placed
	everyTab := map[string]bool{}
	left, top, right, bottom := math.Inf(1), math.Inf(1), math.Inf(-1), math.Inf(-1)
	for _, card := range s.plane.Cards() {
		if isPlace(card.ID) {
			continue
		}
		if data, err := layout.DecodeCardData(card.Data); err == nil && data != nil {
			for _, tab := range data.TabList() {
				everyTab[tab.ID] = true
			}
		}
		if inside != nil && !inside[card.ID] {
			continue
		}
		rect, _ := s.plane.Rect(card.ID) // silent: a card of the grid has a rectangle.
		content = append(content, placed{card, rect})
		left, top = min(left, rect.X), min(top, rect.Y)
		right, bottom = max(right, rect.X+rect.W), max(bottom, rect.Y+rect.H)
	}
	size := &planSize{Width: right - left, Height: bottom - top}
	parent := s.planes.Parent
	if scope != nil {
		whole := scope.Box
		if whole == "" {
			whole = scope.Place
		}
		rect, _ := s.cardRect(whole) // silent: the group card or the card of a scope is in the layout.
		size = &planSize{Width: rect.W, Height: rect.H}
		// A group of a scope keeps only a group card inside the group card of the scope.
		parent = func(card string) string {
			if holder := s.planes.Parent(card); scope.Box != "" && holder != scope.Box {
				return holder
			}
			return ""
		}
	}
	space := planSpace{plane: size, minimum: minimum, tabs: []planTab{}, parent: parent, groupName: s.planes.GroupName}
	if scope != nil {
		space.scope = &planScopeSpace{group: scope.Box, owned: scope.Owned, outside: func(tab string) string {
			switch {
			case !everyTab[tab]:
				return fmt.Sprintf("tab %s is not a tab of the active space", tab)
			case scope.Box != "":
				return fmt.Sprintf("tab %s is not a tab of the group %s", tab, scope.Box)
			}
			return fmt.Sprintf("tab %s is not a tab of card %s", tab, scope.Place)
		}}
	}
	for _, id := range s.planes.Cards() {
		if s.planes.IsGroup(id) {
			space.taken = append(space.taken, s.planes.GroupName(id))
		}
	}
	if s.fullscreen != "" {
		space.refusal = fmt.Sprintf("the layout does not change while card %s is fullscreen; restore the arrangement first", s.fullscreen)
	}
	slices.SortStableFunc(content, func(a, b placed) int {
		if a.rect.Y != b.rect.Y {
			return cmpFloat(a.rect.Y, b.rect.Y)
		}
		return cmpFloat(a.rect.X, b.rect.X)
	})
	for _, entry := range content {
		data, err := layout.DecodeCardData(entry.card.Data)
		if err != nil {
			return planSpace{}, fmt.Errorf("card %s: %w", entry.card.ID, err)
		}
		if data == nil {
			continue
		}
		for _, tab := range data.TabList() {
			space.tabs = append(space.tabs, planTab{Tab: tab.ID, Card: entry.card.ID, Plugin: tab.Plugin, Params: tab.Rest["params"]})
		}
	}
	space.entry = func(plugin string, params json.RawMessage) (json.RawMessage, error) {
		known, err := s.knownPlugin(plugin)
		if err != nil {
			return nil, err
		}
		return checkTabParams(known, params)
	}
	space.unsaved = s.tabModified
	// The plan builds on a copy of the plane without the minimum, so it reads the size of every card and judges it by the minimum.
	space.measure = func(tree *planNode) ([]planFrame, error) {
		var frames []planFrame
		err := s.planes.Probe(func() (probed error) {
			keptWidth, keptHeight := s.plane.MinWidth(), s.plane.MinHeight()
			if err := errors.Join(s.plane.SetMinWidth(0), s.plane.SetMinHeight(0)); err != nil {
				return err
			}
			defer func() {
				probed = errors.Join(probed, s.plane.SetMinWidth(keptWidth), s.plane.SetMinHeight(keptHeight))
			}()
			return s.planes.Arrange(func(issue func() string) error {
				leaves := planLeaves(tree)
				ids := make([]string, len(leaves))
				first := s.planContent()[0]
				if scope != nil {
					first = content[0].card.ID
				}
				for k := range leaves {
					if k == 0 {
						ids[k] = first
					} else {
						ids[k] = issue()
					}
				}
				assignBoxes(tree, issue)
				if scope != nil {
					built, err := buildGroupPlanTree(s.planOperations(), scopeTree(scope, tree, issue), ids, scope.Place)
					frames = built
					return err
				}
				built, err := buildPlanTree(s.planOperations(), tree, ids)
				frames = built
				return err
			})
		})
		return frames, err
	}
	return space, nil
}

// scopeTree is tree, the members of the group card of scope, inside a group node of that group card: its box is the kept group card, or a
// new identifier of issue for a new group card.
func scopeTree(scope *planScope, tree *planNode, issue func() string) *planNode {
	box := scope.Box
	if box == "" {
		box = issue()
	}
	return &planNode{Group: &planGroup{Name: scope.Name, Card: scope.Box, Box: box, Tree: tree}}
}

// cmpFloat orders two numbers.
func cmpFloat(a, b float64) int {
	switch {
	case a < b:
		return -1
	case a > b:
		return 1
	}
	return 0
}

// planLayout is core.layout.plan: whether the arrangement can be built in the plane of the active space and what it would be.
func (s *Shell) planLayout(request planRequest, caller json.RawMessage) (planAnswer, error) {
	if err := requestOwnerValue(request.Owner, request.Group); err != nil {
		return planAnswer{}, err
	}
	scope, err := s.readPlanScope(request.Group)
	if err != nil {
		return planAnswer{}, err
	}
	owner, err := s.requestOwner(request.Owner, scope, caller)
	if err != nil {
		return planAnswer{}, err
	}
	s.markOwned(scope, owner)
	space, err := s.planSpace(scope)
	if err != nil {
		return planAnswer{}, err
	}
	return planArrangement(request, space)
}

// applyLayout is core.layout.apply: it builds the plan of its tree with the operations of the size rule on the plane, moves the
// existing tabs into their cards, opens the new tabs, closes the tabs of closed, builds the group cards of the tree and focuses the first
// content card in workbench order. A plan that is not feasible changes nothing and fails with its reason.
func (s *Shell) applyLayout(value layoutApplyParam, caller json.RawMessage) (map[string]any, error) {
	if err := requestOwnerValue(value.Owner, value.Group); err != nil {
		return nil, err
	}
	scope, err := s.readPlanScope(value.Group)
	if err != nil {
		return nil, err
	}
	owner, err := s.requestOwner(value.Owner, scope, caller)
	if err != nil {
		return nil, err
	}
	s.markOwned(scope, owner)
	space, err := s.planSpace(scope)
	if err != nil {
		return nil, err
	}
	planned, err := planArrangement(planRequest{Tree: value.Tree, Group: value.Group, Close: value.Close}, space)
	if err != nil {
		return nil, err
	}
	if !planned.Feasible {
		return nil, fmt.Errorf("%s", *planned.Reason)
	}
	// A new tab whose params name a session shows it, as a tab of core.layout.open does, so the session must be open before the layout
	// changes (docs/spec/plugins.md#owned-sessions).
	if err := s.checkPlannedSessions(planned.Tree); err != nil {
		return nil, err
	}
	var showing [][2]string
	held := map[string]layout.Tab{}
	for _, id := range s.planContent() {
		data, err := s.cardData(id)
		if err != nil {
			return nil, err
		}
		for _, tab := range data.TabList() {
			held[tab.ID] = tab
		}
	}
	// The leaders of the kept group cards and of the root level, before the apply changes them.
	oldLeaders := map[string]string{}
	for _, group := range collectGroups(planned.Tree) {
		if group.Group.Card != "" {
			if leader, ok := s.planes.Leader(group.Group.Card); ok {
				oldLeaders[group.Group.Card] = leader
			}
		}
	}
	// The members of the owners of the group cards, which a kept group card keeps (docs/spec/groups.md#storage).
	owned := s.planes.Owned()
	// silent: a root level without a leader yields the empty string, which groupLeaders reads as no leader.
	rootLeader, _ := s.planes.Leader("")
	// A new group card takes the place of its card, and the level that the card led is led by the new group card
	// (docs/spec/groups.md#leader).
	placeLevel, placeLed, placeName := "", false, ""
	if scope != nil && scope.Place != "" {
		placeLevel = s.planes.Parent(scope.Place)
		lead, _ := s.planes.Leader(placeLevel) // silent: a level without a leader is led by no card.
		placeLed, placeName = lead == scope.Place, s.planes.GroupName(placeLevel)
	}
	if scope != nil && scope.Box != "" {
		if leader, ok := s.planes.Leader(scope.Box); ok {
			oldLeaders[scope.Box] = leader
		}
	}
	before := s.planContent()
	var named *planNode
	built := planned.Tree
	ids := slices.Clone(planned.ids)
	err = s.planes.Arrange(func(issue func() string) error {
		for k, id := range ids {
			if id == "" {
				ids[k] = issue()
			}
		}
		assignBoxes(planned.Tree, issue)
		if scope != nil {
			// A request with group builds the group card of its scope around its tree and changes nothing outside it.
			built = scopeTree(scope, planned.Tree, issue)
			if _, err := buildGroupPlanTree(s.planOperations(), built, ids, scope.Place); err != nil {
				return err
			}
		} else if _, err := buildPlanTree(s.planOperations(), planned.Tree, ids); err != nil {
			return err
		}
		k := 0
		// The tree of the result names each tab by its identifier, the new tabs included, and each group by its name.
		var place func(node *planNode) (*planNode, error)
		place = func(node *planNode) (*planNode, error) {
			if node.Group != nil {
				inner, err := place(node.Group.Tree)
				if err != nil {
					return nil, err
				}
				return &planNode{Group: &planGroup{Name: node.Group.Name, Tree: inner}, Weight: node.Weight}, nil
			}
			if node.Direction != "" {
				out := &planNode{Direction: node.Direction, Weight: node.Weight}
				for _, child := range node.Children {
					inner, err := place(child)
					if err != nil {
						return nil, err
					}
					out.Children = append(out.Children, inner)
				}
				return out, nil
			}
			tabs := []layout.Tab{}
			for _, entry := range node.Tabs {
				if entry.Tab != "" {
					tabs = append(tabs, held[entry.Tab])
					continue
				}
				known, err := s.knownPlugin(entry.Plugin)
				if err != nil {
					return nil, err
				}
				tab, err := s.newTabOf(known, nil)
				if err != nil {
					return nil, err
				}
				if entry.Params != nil {
					tab.Rest["params"] = entry.Params
				}
				session, err := sessionOfParams(entry.Params)
				if err != nil {
					return nil, err
				}
				if session != "" {
					showing = append(showing, [2]string{tab.ID, session})
				}
				tabs = append(tabs, tab)
			}
			id := ids[k]
			k++
			// A kept card keeps the rest of its data, its text size and its sidebars; a new card has no data.
			data := &layout.CardData{}
			if card, _ := s.plane.Card(id); len(card.Data) > 0 { // silent: buildPlanTree placed every card of the tree.
				decoded, err := layout.DecodeCardData(card.Data)
				if err != nil {
					return nil, fmt.Errorf("card %s: %w", id, err)
				}
				if decoded != nil {
					data = decoded
				}
			}
			data.Tabs = tabs
			data.SelectTab(tabs[node.Active].ID)
			if err := s.storeCard(id, data); err != nil {
				return nil, err
			}
			out := &planNode{Active: node.Active, Weight: node.Weight}
			for _, tab := range tabs {
				out.Tabs = append(out.Tabs, planEntry{Tab: tab.ID})
			}
			return out, nil
		}
		result, err := place(planned.Tree)
		named = result
		return err
	})
	if err != nil {
		return nil, err
	}
	// The group card of a request with owner records the calling tab as its owner (docs/spec/groups.md#owned-groups).
	if owner != "" {
		recorded := maps.Clone(owned[built.Group.Box])
		if recorded == nil {
			recorded = map[string]json.RawMessage{}
		}
		text, err := json.Marshal(owner)
		if err != nil {
			return nil, err
		}
		recorded["owner"] = text
		owned[built.Group.Box] = recorded
	}
	// The boxes take their names and leaders, and the group tree is read from the grid as the stored layout is.
	leaders, rootNext := groupLeaders(built, ids, oldLeaders, rootLeader)
	if scope != nil {
		rootNext = rootLeader
		if placeLed && placeLevel == "" {
			rootNext = built.Group.Box
		}
		if placeLed && placeLevel != "" {
			data, err := groupData(placeName, built.Group.Box, owned[placeLevel])
			if err != nil {
				return nil, err
			}
			if !s.plane.SetData(placeLevel, data) {
				return nil, fmt.Errorf("group %s is not in the layout", placeLevel)
			}
		}
	}
	for _, group := range collectGroups(built) {
		data, err := groupData(group.Group.Name, leaders[group.Group.Box], owned[group.Group.Box])
		if err != nil {
			return nil, err
		}
		if !s.plane.SetData(group.Group.Box, data) {
			return nil, fmt.Errorf("group %s is not in the layout", group.Group.Box)
		}
	}
	leader := json.RawMessage("null")
	if rootNext != "" {
		leader, err = json.Marshal(rootNext)
		if err != nil {
			return nil, err
		}
	}
	last, err := json.Marshal(s.planes.LastCard())
	if err != nil {
		return nil, err
	}
	tree, err := layout.ReadTree(s.plane.ToJSON(), nil, leader, last, s.groupOptions(), s.plane)
	if err != nil {
		return nil, err
	}
	s.showPlane(tree)
	for _, pair := range showing {
		s.owned.Show(pair[0], pair[1], s.cardSizeOf(pair[0]), func(err error) {
			if err != nil {
				s.fail(err)
			}
		})
	}
	// The focus takes the first content card of the tree in workbench order, which is no window sidebar.
	for _, card := range s.contentCards() {
		if !isPlace(card.ID) && slices.Contains(ids, card.ID) {
			s.focusCard(card.ID)
			break
		}
	}
	for _, id := range before {
		if _, ok := s.plane.Card(id); !ok {
			delete(s.operated, id)
		}
	}
	s.settleThen(s.droppedTabs(planned.Closed))
	var after *planScope
	var group json.RawMessage
	if scope != nil {
		after = &planScope{Box: built.Group.Box, Name: built.Group.Name}
		// The answer reads the group card as it is now, owned when the apply recorded its owner (docs/spec/groups.md#owned-groups).
		s.markOwned(after, "")
		if group, err = json.Marshal(built.Group.Box); err != nil {
			return nil, err
		}
	}
	space, err = s.planSpace(after)
	if err != nil {
		return nil, err
	}
	tree2, err := json.Marshal(named)
	if err != nil {
		return nil, err
	}
	applied, err := planArrangement(planRequest{Tree: tree2, Group: group}, space)
	if err != nil {
		return nil, err
	}
	answer := map[string]any{"tree": applied.Tree, "cards": applied.Cards, "kept": planned.Kept, "closed": planned.Closed}
	if scope != nil {
		answer["group"] = built.Group.Box
	}
	return answer, nil
}

// checkPlannedSessions refuses a tree whose new tab names a session in its params that is not open.
func (s *Shell) checkPlannedSessions(node *planNode) error {
	if node.Group != nil {
		return s.checkPlannedSessions(node.Group.Tree)
	}
	for _, child := range node.Children {
		if err := s.checkPlannedSessions(child); err != nil {
			return err
		}
	}
	for _, entry := range node.Tabs {
		if entry.Tab != "" {
			continue
		}
		session, err := sessionOfParams(entry.Params)
		if err != nil {
			return err
		}
		if session != "" && !s.owned.IsOpen(session) {
			return fmt.Errorf("session %s is not open", session)
		}
	}
	return nil
}

// requestOwnerValue refuses a member owner of core.layout.plan or core.layout.apply other than true or a tab identifier, and owner
// without group (docs/spec/groups.md#owned-groups). The refusals come before the plan, so a refused request changes nothing.
func requestOwnerValue(owner, group json.RawMessage) error {
	if len(owner) == 0 {
		return nil
	}
	if _, err := ownerRequest(owner); err != nil {
		return err
	}
	if len(group) == 0 {
		return errors.New("owner needs group")
	}
	return nil
}

// ownerRequest reads the member owner: "" for true, which names the calling tab, or the tab identifier that it names.
func ownerRequest(owner json.RawMessage) (string, error) {
	if string(bytes.TrimSpace(owner)) == "true" {
		return "", nil
	}
	var named string
	if json.Unmarshal(owner, &named) != nil || named == "" {
		return "", errors.New("owner must be true or a tab identifier")
	}
	return named, nil
}

// requestOwner is the owner that a request with owner records for the group card of scope, and no other tab than the owner of a group
// card that one already owns; "" without owner (docs/spec/groups.md#owned-groups). owner true names the calling tab, which must be a
// tab of the layout; a tab identifier names a tab of the layout for a caller that is a surface of the plugin of that tab, such as its
// service, or the tab itself.
func (s *Shell) requestOwner(owner json.RawMessage, scope *planScope, caller json.RawMessage) (string, error) {
	if len(owner) == 0 {
		return "", nil
	}
	named, err := ownerRequest(owner)
	if err != nil {
		return "", err
	}
	var from struct {
		Kind    string `json:"kind"`
		Surface string `json:"surface"`
	}
	if err := json.Unmarshal(caller, &from); err != nil {
		return "", fmt.Errorf("owner: the caller does not decode: %w", err)
	}
	tabs := s.layoutTabPlugins()
	if named == "" {
		if _, held := tabs[from.Surface]; from.Kind != "surface" || !held {
			name := from.Kind
			if from.Kind == "surface" {
				name = from.Surface
			}
			return "", fmt.Errorf("owner needs a caller tab; %s is not a tab", name)
		}
		named = from.Surface
	} else {
		plugin, held := tabs[named]
		if !held {
			return "", fmt.Errorf("owner %s is not a tab", named)
		}
		// A caller that is no surface, or a surface that the window does not hold, is no surface of the plugin of the tab.
		caller := ""
		if from.Kind == "surface" {
			caller = tabs[from.Surface]
			if caller == "" {
				caller = s.surfacePlugin(from.Surface)
			}
		}
		if caller == "" {
			return "", fmt.Errorf("owner %s needs a caller surface of its plugin", named)
		}
		if from.Surface != named && caller != plugin {
			return "", fmt.Errorf("owner %s is a tab of plugin %s, not of the caller plugin %s", named, plugin, caller)
		}
	}
	if scope != nil && scope.Box != "" {
		if held := s.GroupOwner(scope.Box); held != "" && held != named {
			return "", fmt.Errorf("group %s is owned by %s", scope.Box, held)
		}
	}
	return named, nil
}

// layoutTabPlugins is the plugin of each tab of the content cards of the shown space, by tab.
func (s *Shell) layoutTabPlugins() map[string]string {
	out := map[string]string{}
	if s.plane == nil {
		return out
	}
	for _, id := range s.planContent() {
		data, err := s.cardData(id)
		if err != nil {
			continue // silent: a card whose data does not decode holds no tab that owns a group.
		}
		for _, tab := range data.TabList() {
			out[tab.ID] = tab.Plugin
		}
	}
	return out
}

// GroupOwner is the owner tab of the group card id, as the data of its box records it, or "" for a group of the person
// (docs/spec/groups.md#owned-groups).
func (s *Shell) GroupOwner(id string) string {
	if s.planes == nil {
		return ""
	}
	var owner string
	// The reader of the stored layout accepted only a text owner; an owner that does not decode is no owner.
	if raw, held := s.planes.Owned()[id]["owner"]; held && json.Unmarshal(raw, &owner) != nil {
		return ""
	}
	return owner
}

// releaseGroups releases each group of the shown space whose owner does not hold: its owner is no tab of the layout, or a tab whose
// plugin the window has not loaded. The box keeps its name and its leader and loses owner, tools, choices and choice
// (docs/spec/groups.md#owned-groups). It runs after each change of the layout and at the read of a stored layout, and changes nothing
// while every owner holds.
func (s *Shell) releaseGroups() {
	if s.planes == nil {
		return
	}
	tabs := s.layoutTabPlugins()
	for box, owned := range s.planes.Owned() {
		raw, held := owned["owner"]
		if !held {
			continue
		}
		// The reader of the stored layout accepted only a text owner; an owner that does not decode holds no tab and is released.
		var owner string
		if json.Unmarshal(raw, &owner) != nil {
			owner = ""
		}
		if plugin, ok := tabs[owner]; ok && s.loadedPlugin(plugin) != nil {
			continue
		}
		s.planes.SetOwned(box, nil)
		// A released group of one member is no group of the person, so its member takes its place (docs/spec/groups.md#owned-groups).
		if err := s.planes.Collapse(box); err != nil {
			s.fail(err)
		}
	}
}
