package workbench

import (
	"encoding/json"
	"fmt"
	"time"

	"github.com/egoist/mygo/ui"

	"github.com/soksak-app/core/packages/workbench-mygo/src/layout"
)

// The drawing of the project home (docs/spec/projects.md#project-home): the logo and the line of the start, the search, the two form
// buttons, the rows of the projects in two groups, the path row or the no-results line, and the key hint line.

// drawHome draws the project home in the room of width by height below the title bar.
func (s *Shell) drawHome(c *ui.Context, width, height float32) {
	s.surfaces.drawnHome = true
	s.checkFolders()
	s.showLayoutErrors()
	// The screen of the home fills the room of width by height below the title bar.
	ui.Column(c).Size(width, height).Children(func() {
		s.homeScreen(c, func() {
			s.homePad(c, func() {
				s.homePanel(c, func() {
					// The logo is the soksak logo of the title bar in the brand text colour of the mode (docs/spec/projects.md#project-home).
					s.homeBrand(c, func() {
						s.homeLogo(c, "brand-logo", "soksak")
						s.homeQuestion(c, "어디서 시작할까?")
					})
					s.drawHomeSearch(c)
					s.drawHomeButtons(c)
					s.homeList(c, "core.home.list", "프로젝트", func() {
						s.drawHomeRows(c)
					})
					s.drawHomeFoot(c)
				})
			})
			// The home hides on the work screen, as the page hides it under body[data-screen=workspace]: the settings tab in front or a
			// project opened out of browsing (screenOfWindow of settings-chip.js).
		}, !s.inHome() || s.settingsTabInFront())
	})
}

// askRemoval runs core.home.confirm with answer ask for the selected row, the command of cmd+Backspace.
func (s *Shell) askRemoval() error {
	raw, err := json.Marshal(map[string]string{"answer": "ask"})
	if err != nil {
		return err
	}
	_, err = s.registry.Run("core.home.confirm", raw)
	return err
}

// drawHomeRows draws the rows of the projects in the groups Pinned and Recent; the group Recent is shown only while a pinned row exists. With a
// query that starts with / or ~ and matches no project, it draws the row that opens the path. While a clone runs, the progress line follows.
func (s *Shell) drawHomeRows(c *ui.Context) {
	s.drawHomeGroups(c)
	if line, ok := s.cloneProgress(); ok {
		s.homeCloneProgress(c, "core.home.clone-progress", line)
	}
}

// drawHomeGroups draws the rows of the projects in their groups, or the line that stands in for them.
func (s *Shell) drawHomeGroups(c *ui.Context) {
	rows := s.homeRows()
	if len(rows) == 0 {
		s.drawHomeNoRows(c)
		return
	}
	selected := s.selectedRow(rows)
	pinned := rows[0].Pinned
	for i, row := range rows {
		titled := (i == 0 && pinned) || (i > 0 && rows[i-1].Pinned && !row.Pinned)
		if i == 0 && pinned {
			s.homeGroupTitle(c, "고정")
		}
		if i > 0 && rows[i-1].Pinned && !row.Pinned {
			s.homeGroupTitle(c, "최근")
		}
		s.drawHomeRow(c, row, row.ID == selected, i > 0 && !titled)
	}
}

// homeDay names the day of an opened project: Today, Yesterday, <n> days ago within the last week, and <M>/<D> for older days.
func (s *Shell) homeDay(when time.Time) string {
	now := time.Now()
	days := int(now.Sub(when).Hours() / 24)
	switch {
	case sameDay(when, now):
		return "오늘"
	case sameDay(when, now.AddDate(0, 0, -1)):
		return "어제"
	case days < 7:
		return fmt.Sprintf("%d일 전", days)
	}
	return fmt.Sprintf("%d월 %d일", when.Month(), when.Day())
}

func sameDay(a, b time.Time) bool {
	ay, am, ad := a.Date()
	by, bm, bd := b.Date()
	return ay == by && am == bm && ad == bd
}

// storedLayoutFailure returns the reason that the stored layout of the active space of project cannot be opened, or "" when it can.
func (s *Shell) storedLayoutFailure(project *projectRecord) string {
	space, err := layout.SpaceIn(&project.Project, project.ActiveSpaceID)
	if err != nil {
		return ""
	}
	if err := checkStoredSpace(space, s.pluginUnits()); err != nil {
		return fmt.Sprintf("projects.json: project %s space %s: %s", project.Root, project.ActiveSpaceID, err)
	}
	var stored storedLayout
	if err := json.Unmarshal(space.Layout, &stored); err != nil {
		return err.Error()
	}
	if _, err := s.readStoredTree(stored); err != nil {
		return fmt.Sprintf("projects.json: project %s space %s: %s", project.Root, project.ActiveSpaceID, err)
	}
	return ""
}

// readStoredTree reads the stored layout of stored on a grid of its own, as loadSpace reads it.
func (s *Shell) readStoredTree(stored storedLayout) (*layout.GroupTree, error) {
	gap := s.palette.PlaneGap()
	grid, err := layout.New(nil, layout.Options{Gap: &gap})
	if err != nil {
		return nil, err
	}
	return layout.ReadTree(stored.State, stored.Groups, stored.Leader, stored.LastCard, s.groupOptions(), grid)
}

// drawHomeFoot draws the key hints of the footer of the home: each bound key in its key cap and its label after it. The keys of
// core.home.confirm and core.settings.open are in the key text of the platform, and a pair whose key is empty is left out
// (docs/spec/projects.md#project-home).
func (s *Shell) drawHomeFoot(c *ui.Context) {
	pairs := []struct{ key, label string }{{"↑↓", "이동"}, {"Enter", "열기"}, {s.hintKeys["core.home.confirm"], "목록에서 빼기"}, {s.hintKeys["core.settings.open"], "설정 · 플러그인"}}
	s.homeFoot(c, func() {
		for _, pair := range pairs {
			if pair.key == "" {
				continue
			}
			s.homeFootKey(c, func() {
				s.homeFootCap(c, pair.key)
				s.homeFootLabel(c, pair.label)
			})
		}
	})
}
