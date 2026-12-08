package workbench

import (
	"errors"
	"fmt"
	"math"
	"sort"
	"strconv"

	"github.com/egoist/mygo/ui"
)

// ScaleRules are the rules of the scale of workbench.json, from which every step of space, radius, text, line, mix, alpha, weight and
// ratio follows for a text size and a radius (docs/spec/host-parity.md#the-scale). scaleOf of packages/workbench/scale.js gives the same
// steps to the page.
type ScaleRules struct {
	Unit  float64 `json:"unit"`
	Space []int   `json:"space"`
	Inset []int   `json:"inset"`
	Text  struct {
		Ratio float64        `json:"ratio"`
		Round float64        `json:"round"`
		Steps map[string]int `json:"steps"`
	} `json:"text"`
	Line   float64            `json:"line"`
	Mix    []float64          `json:"mix"`
	Alpha  []float64          `json:"alpha"`
	Weight map[string]float64 `json:"weight"`
	Ratio  map[string]float64 `json:"ratio"`
	// RoleStep is the step in units of which a width and a breakpoint are a multiple.
	RoleStep   int                `json:"roleStep"`
	Width      map[string]float64 `json:"width"`
	Breakpoint map[string]float64 `json:"breakpoint"`
}

// roleLengths calls each with the step name and the length of each width (w-<role>) and each breakpoint (bp-<role>) of the rules.
func (r ScaleRules) roleLengths(each func(kind, role, name string, value float64)) {
	for role, value := range r.Width {
		each("width", role, "w-"+role, value)
	}
	for role, value := range r.Breakpoint {
		each("breakpoint", role, "bp-"+role, value)
	}
}

// Check refuses a width or a breakpoint that is no multiple of the role step, the message of scaleOf of packages/workbench/scale.js.
// The first refusal in the order of the names is returned, so the same rules give the same error.
func (r ScaleRules) Check() error {
	step := float64(r.RoleStep) * r.Unit
	var refused []string
	r.roleLengths(func(kind, role, _ string, value float64) {
		if value <= 0 || math.Mod(value, step) != 0 {
			refused = append(refused, fmt.Sprintf("workbench.json: scale %s %s %s is no multiple of %s", kind, role, strconv.FormatFloat(value, 'f', -1, 64), strconv.FormatFloat(step, 'f', -1, 64)))
		}
	})
	if len(refused) == 0 {
		return nil
	}
	sort.Strings(refused)
	return errors.New(refused[0])
}

// roundTo rounds value to a multiple of step with round, after an error of the floating point below 1e-9 is dropped.
func roundTo(value, step float64, round func(float64) float64) float64 {
	return round(math.Round(value/step*1e9)/1e9) * step
}

// Steps are the steps of the scale at the text size and the radius in points, by the names of scaleOf: u-k, r-k, size-<text>,
// line-<text>, mix-k, alpha-k, weight-<name>, ratio-<name>, w-<role> and bp-<role>.
func (r ScaleRules) Steps(size, radius float64) map[string]float64 {
	steps := map[string]float64{}
	for _, k := range r.Space {
		steps[fmt.Sprintf("u-%d", k)] = float64(k) * r.Unit
	}
	for _, k := range r.Inset {
		steps[fmt.Sprintf("r-%d", k)] = math.Max(0, radius-float64(k)*r.Unit)
	}
	for name, n := range r.Text.Steps {
		text := roundTo(size*math.Pow(r.Text.Ratio, float64(n)), r.Text.Round, math.Round)
		steps["size-"+name] = text
		steps["line-"+name] = roundTo(text*r.Line, r.Unit, math.Ceil)
	}
	for at, value := range r.Mix {
		steps[fmt.Sprintf("mix-%d", at+1)] = value
	}
	for at, value := range r.Alpha {
		steps[fmt.Sprintf("alpha-%d", at+1)] = value
	}
	for name, value := range r.Weight {
		steps["weight-"+name] = value
	}
	for name, value := range r.Ratio {
		steps["ratio-"+name] = value
	}
	r.roleLengths(func(_, _, name string, value float64) { steps[name] = value })
	return steps
}

// scaleSteps keeps the steps of the scale for the text size and the radius that it computed them for, so a frame reads a step without
// computing the scale again until a token changes.
type scaleSteps struct {
	size, radius float64
	steps        map[string]float64
}

// of returns the steps at size and radius, computed again only when one of them differs from the last call.
func (c *scaleSteps) of(rules ScaleRules, size, radius float64) map[string]float64 {
	if c.steps == nil || c.size != size || c.radius != radius {
		c.size, c.radius, c.steps = size, radius, rules.Steps(size, radius)
	}
	return c.steps
}

// steps returns the steps of the scale at the text size and the radius settings, computed once for each of them.
func (s *Shell) steps() map[string]float64 {
	return s.scaleSteps.of(s.options.Declared.Scale, s.settings.Value("size").(float64), s.settings.Value("radius").(float64))
}

// step returns the step name of the scale at the text size and the radius settings. A generated component names only a step that the
// build declares, so an unknown name is a defect of the build.
func (s *Shell) step(name string) float32 {
	value, ok := s.steps()[name]
	if !ok {
		panic(fmt.Sprintf("the scale has no step %s", name))
	}
	return float32(value)
}

// stepBox returns the step name as the four sides of a box, top, right, bottom and left.
func (s *Shell) stepBox(name string) [4]float32 {
	value := s.step(name)
	return [4]float32{value, value, value, value}
}

// weight returns the step name of the scale as a font weight.
func (s *Shell) weight(name string) int {
	return int(s.step(name))
}

// stepMix is color-mix in srgb of color at the percent of the mix step name of steps with base, as the page draws a color of a mix step.
func stepMix(steps map[string]float64, color ui.Color, name string, base ui.Color) ui.Color {
	share, ok := steps[name]
	if !ok {
		panic(fmt.Sprintf("the scale has no step %s", name))
	}
	return mixed(color, base, float32(share/100))
}

// stepAlpha is color at the opacity of the alpha step name of steps, as the page draws a color of an alpha step.
func stepAlpha(steps map[string]float64, color ui.Color, name string) ui.Color {
	share, ok := steps[name]
	if !ok {
		panic(fmt.Sprintf("the scale has no step %s", name))
	}
	return faded(color, float32(share))
}

// mix returns color mixed with base at the mix step name of the scale.
func (s *Shell) mix(color ui.Color, name string, base ui.Color) ui.Color {
	return stepMix(s.steps(), color, name, base)
}

// alpha returns color at the alpha step name of the scale.
func (s *Shell) alpha(color ui.Color, name string) ui.Color {
	return stepAlpha(s.steps(), color, name)
}
