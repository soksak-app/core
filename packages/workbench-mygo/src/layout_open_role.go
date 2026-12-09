package workbench

import (
	"encoding/json"
	"fmt"
	"strings"

	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// roleOfParams returns the agent role that the start parameter role of the params names, or "" when the params name none: the member
// is absent or null (docs/spec/agent-roles.md#start-parameters). Another value is refused with the text of the host.
func roleOfParams(raw json.RawMessage) (string, error) {
	if len(raw) == 0 {
		return "", nil
	}
	var named struct {
		Role json.RawMessage `json:"role"`
	}
	if err := json.Unmarshal(raw, &named); err != nil {
		return "", fmt.Errorf("core.layout.open params: %w", err)
	}
	if len(named.Role) == 0 || string(named.Role) == "null" {
		return "", nil
	}
	var role string
	if err := json.Unmarshal(named.Role, &role); err != nil {
		return "", fmt.Errorf("role %s is not an agent role identifier", named.Role)
	}
	return role, nil
}

// layoutOpenWithRole opens the tab of core.layout.open and gives a tab that the open adds the role of its start parameter role
// (docs/spec/agent-roles.md#start-parameters). A role that roles.json does not define is refused before the layout changes. The
// layout of the added tab is stored first, so the role operation of the host finds the tab, and the open answers after the role
// file is written; a failed role operation is the answer and the error of the added tab, which stays. A tab that the open selects keeps its role,
// because the start parameter applies only to the start of a tab.
func (s *Shell) layoutOpenWithRole(value layoutOpenParam, answer func(any, error)) {
	role, err := roleOfParams(value.Params)
	if err != nil {
		answer(nil, err)
		return
	}
	if role == "" {
		result, err := s.layoutOpenWithSession(value)
		if err != nil {
			answer(nil, err)
			return
		}
		answer(openAnswer(result), nil)
		return
	}
	s.calls.CallInOrder("role", "workspace", map[string]any{"kind": "roles"}, func(definitions any, err error) {
		if err != nil {
			answer(nil, err)
			return
		}
		// The Go host answers its typed record of the definitions, so the definitions are read as their JSON value.
		var defined map[string]json.RawMessage
		data, err := json.Marshal(definitions)
		if err == nil {
			err = json.Unmarshal(data, &defined)
		}
		if err != nil {
			answer(nil, fmt.Errorf("roles.json: %w", err))
			return
		}
		if _, has := defined[role]; !has {
			answer(nil, fmt.Errorf("unknown agent role %s", role))
			return
		}
		before := s.shownTabIDs()
		result, err := s.layoutOpenWithSession(value)
		if err != nil {
			answer(nil, err)
			return
		}
		tab := result["tab"]
		if before[tab] {
			answer(openAnswer(result), nil)
			return
		}
		// The tab stays and shows the failure as its error, so the person sees on the tab that it has no role.
		fail := func(err error) {
			s.showRoleFailure(tab, role, err)
			answer(nil, err)
		}
		project := s.opened()
		if project == nil {
			fail(fmt.Errorf("no project is shown"))
			return
		}
		if err := s.keepPlane(project); err != nil {
			fail(err)
			return
		}
		s.storeSpacesDone(project, func(err error) {
			if err != nil {
				fail(err)
				return
			}
			s.calls.CallInOrder("role", "workspace", map[string]any{"kind": "rolePut", "tab": tab, "role": role}, func(status any, err error) {
				if err != nil {
					fail(err)
					return
				}
				s.clearRoleFailure(tab)
				s.roleAnswered(tab, status)
				answer(openAnswer(result), nil)
			})
		})
	})
}

// openAnswer is the answer of core.layout.open for the result of an open: a layer without a home names no card, so its card is null
// (docs/spec/plugins.md#layers).
func openAnswer(result map[string]string) any {
	if _, carded := result["card"]; carded {
		return result
	}
	return map[string]any{"card": nil, "tab": result["tab"]}
}

// shownTabIDs names the tabs of the content cards of the shown plane and of the layers without a home.
func (s *Shell) shownTabIDs() map[string]bool {
	ids := map[string]bool{}
	if s.plane == nil {
		return ids
	}
	for _, card := range s.contentCards() {
		data, err := layout.DecodeCardData(card.Data)
		if err != nil || data == nil {
			continue
		}
		for _, tab := range data.TabList() {
			ids[tab.ID] = true
		}
	}
	for _, tab := range s.looseLayers {
		ids[tab.ID] = true
	}
	return ids
}

// roleFailurePrefix starts the error of a tab whose role core could not assign.
const roleFailurePrefix = "역할을 지정하지 못했습니다 · "

// showRoleFailure shows that the role of tab could not be assigned: the error of the tab, which core.grid reports and its card shows
// and records, as a refused save shows (docs/spec/agent-roles.md#start-parameters). A tab that left the layout shows it in the error
// display of the window.
func (s *Shell) showRoleFailure(tab, role string, err error) {
	failure, detail := tabRefusal(roleFailurePrefix+role+": ", err.Error())
	if s.cardOfTab(tab) == "" {
		s.errors.Show(tab, failure, detail)
		s.settle()
		return
	}
	report := s.report(tab)
	report.Error, report.errorDetail = failure, detail
	s.options.Invalidate()
	s.settle()
}

// clearRoleFailure removes the error that showRoleFailure gave tab, when the role of the tab is assigned; an error of the surface
// itself stays.
func (s *Shell) clearRoleFailure(tab string) {
	report := s.surfaces.reports[tab]
	if report == nil || !strings.HasPrefix(report.Error, roleFailurePrefix) {
		return
	}
	report.Error, report.errorDetail = "", ""
	s.options.Invalidate()
}
