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
// drawHome draws the project home in the room of width by height below the title bar.
func (s *Shell) drawHome(c *ui.Context, width, height float32) {
	s.surfaces.drawnHome = true
	s.checkFolders()
	s.drawHomeFrame(c, width, height, func() {
		s.drawHomeStart(c)
		s.drawHomeSearch(c)
		s.drawHomeButtons(c)
		s.drawHomeList(c)
	}, func() {
		s.drawHomeKeyLine(c)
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
// query that starts with / or ~ and matches no project, it draws the row that opens the path.
func (s *Shell) drawHomeRows(c *ui.Context) {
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
			s.drawHomeGroup(c, "고정")
		}
		if i > 0 && rows[i-1].Pinned && !row.Pinned {
			s.drawHomeGroup(c, "최근")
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
	if err := layout.CheckStoredLayout(space.Layout, s.pluginUnits()); err != nil {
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

// drawnTextField gives a bare text input the look of .text-field: the border follows the pointer and the focus.
func (s *Shell) drawnTextField(field ui.Element) ui.Element {
	m := s.metrics
	edge := s.palette.Edge
	switch {
	case field.Focused():
		edge = s.palette.Focus
	case field.Hovered():
		edge = s.palette.Rail
	}
	return field.Padding(m.fieldPadY, m.space2, m.fieldPadY, m.space2).Border(s.palette.BorderWidth, edge).Radius(s.radiusSmall()).
		Background(s.palette.Bg).TextColor(s.palette.Fg).LineHeight(s.metrics.lineHeight).FontSize(s.textControl())
}
