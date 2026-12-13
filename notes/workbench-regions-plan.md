# Workbench regions on the one layout engine (F2190)

[한국어](workbench-regions-plan.ko.md)

Goal: every region of the workbench is drawn from one tree and placed by `packages/layout` on the page, mygo and gpuikit. The count is
kept by `scripts/check-workbench-regions.mjs` (25 regions, `docs/spec/workbench-regions.json`).

## 1. What differs today

Measured at 5d42ddc042: layout by hand has 35 calls on the page, 214 on mygo and 225 on gpuikit; generated components have 2416, 1853 and
2470. So two things remain in each host:

- The layout calls outside the generated components, which the record counts.
- The composition: which component holds which, in which order and with which text. The record does not count it. An account row is
  composed by `accountRow` of `settings-account-list.js`, `drawAccountRow` of `components_settings.go` and `account_row` of
  `components_settings.rs`. In the r15 captures this gives a row padding of 14 points on gpuikit and none on the page, and a second `+` in
  the add model button of both natives.

A region is done when both are gone.

## 2. The definition of a region

`docs/spec/regions/<region>.json` is a surface spec (`docs/spec/plugin-ui.md#surface-spec`): one node of kinds of `docs/spec/components`.
The renderer of each host already resolves such a tree and draws it with the generated components, and its dispatcher already holds the
workbench kinds (`settingsAccount`, `controlsButton`), so no second renderer is written.

- Numbers: gap, padding, size, grow and anchor stand in the look of each component as tokens; the generator writes them to `kinds.json`.
  The region tree holds no length of its own.
- State: the host gives the region one JSON value from its model. Texts that depend on a state stand in the tree (`Switch`), so no host
  writes a label.
- Commands: a press, a select and a commit name a command of core with its params, which the host runs in its own registry. No plugin
  and no service take part.
- Seats: a terminal card, a native view and a plugin surface are one leaf whose rect the engine gives; the host puts the view there.

Additions to the surface spec, for regions and plugins alike:

| Addition | Reason |
| --- | --- |
| `Each` takes the prop `key`, the row key of the nodes under it | an element of a row is addressed by its item (an account id, a model row) |
| the value `{"draft": "<expose>"}` reads the typed text of a field of the same row | the Set button sends what the key field holds |
| `commit.on` takes `input` | the identifier field reports its error while the person types |
| a field kind of the controls family takes a draft that starts at `now` | `controlsTextInput` shows a stored value |
| `settingsAccountKind` takes `tip` | the kind value shows its label as a tooltip, which each host now wraps by hand |

## 3. Cases

`docs/spec/cases/regions/<region>.json` holds the state, the seat, the token lengths, the leaf boxes, and the rect and the item of the
drawn nodes. Every host resolves the tree with its own renderer and must get the same rects exactly. The leaf boxes are given, so a case
compares tree and placement and no font; equal fonts are F2181. The apps are then measured by `scripts/measure-host-screens.mjs`.

## 4. What the engine needs (asked of F2183)

For settings-accounts: the tokens of `width` and `height` sent by the hosts, `wrap: true` of a row look, and a seat of content height.
For the later regions, look keys that the table drops today: margin, justify, push, fixed, shrink, maximum sizes, padding by axis or side,
grid columns, breakpoints, `place` anchors and heights of a text and a space.

## 5. Order

| Step | Regions | Why there |
| --- | --- | --- |
| 1 | settings-accounts | its screen has the most position findings (61 on mygo, 53 on gpuikit); no native view; three engine keys |
| 2 | settings-rows, settings-frame, settings-look, settings-plugins, setup | the rest of the same page, so the page then has one seat; breakpoints |
| 3 | sidebar, status-bar, space-row, project-column, title-bar | the bars around the plane; padding by axis, push |
| 4 | work-empty, home, toasts, notice-center, picker, dialogs, layers, debug | overlays and screens; grids and anchors |
| 5 | card, group, plane, work-area, document | the seats of native views |

Each region: the case first and red on the three renderers, then the tree drawn by each host, then its hand composition and layout deleted
and the record lowered (`--write`), then `engine` set true. `engine` is set only when all hosts place the region.

## 6. Decisions

- The account rows and the new account stand in the padding of a settings row (`settingsRowPad`), as `docs/spec/settings.md` says of wide
  controls. The page, the reference of r15, draws the account rows without it; the page changes.
- The add model button has the icon `settings-plus` and the label `모델`, as the button `추가` has its icon and label.
