// 설정 모달.
//
// 640px 카드. 헤더에 제목과 닫기 버튼, 왼쪽에 절 목록, 오른쪽에 범위 탭과 절의 폼이 들어간다. 절의 폼은
// settings-form.js 의 컨트롤 정의로만 조립한다. 폼은 묶음으로 나뉘고 묶음마다 이름과 설명을 가지며, 행은 「이름
// 칸 + 컨트롤」 한 줄이다.
//
// 설정의 형식마다 컨트롤은 하나다(docs/spec/settings.md 의 Controls). 켜고 끄는 값은
// 스위치, 나열된 값 중 하나는 선택 상자, 테마는 견본 격자, 경계가 있는 정수는 슬라이더,
// 문자열과 주소는 글자 입력, 세트 참조는 선택 상자다.
//
// [data-native-modal] 요소다. DOM 은 네이티브 표면 위에 그릴 수 없으므로 호스트가
// 이 요소를 별도 뷰에 렌더링한다. 그 뷰는 사본이므로 여기서 등록한 리스너가 동작하지
// 않는다. 모든 컨트롤에 data-key 또는 data-set 을 붙이고 응답을 answer() 하나로
// 받는다. 각 컨트롤은 data-command 로 실행할 코어 명령을 가리키고, answer() 는 그
// 명령을 실행한다.
import { standIn } from "./compositor.js";
import { native, overlay } from "./host.js";
import { active } from "./projects.js";
import { icon } from "./icons.js";
import { onGripDrag, showValue } from "./card.js";
import { commandOf, delegate, mark, run } from "./commands.js";
import { bound, button, line, note, renderSection, select, slider, swatches, text, toggle, withRow } from "./settings-form.js";
import { pluginUnits } from "./environment.js";
import { matchPlugins } from "./plugin-search.js";
import { restoreScroll, scrollPositions } from "./scroll-keep.js";
import { hasSection, section, sectionNames } from "./registry.js";
import {
  CHOICES, FONTS, LAYOUT_RANGES, MENU_LANGUAGES, SHAPE_RANGES, THEMES, scopedValue, settingProject, overridden,
  settingDefinitions,
} from "./settings.js";

/* 열려 있는 동안에만 존재한다. 숨겨 두면 표시 여부를 CSS 가 결정하게 되고,
   [hidden] 은 display 를 정하는 규칙을 이기지 못한다. */
let scrim = null;
let card = null;
let nav = null;
let body = null;

/** 현재 절. 닫아도 유지하고 다시 열 때 같은 절을 표시한다. */
let here = "general";
let scope = "common";
/** 플러그인 절에서 페이지를 연 플러그인 id. null 이면 목록을 보인다. */
let chosen = null;
/** 플러그인 목록의 검색어. */
let query = "";
/** 사이드바 절에서 편집 중인 세트 id. 없으면 null. */
let editing = null;
const value = (key) => scopedValue(key, scope);
const themeName = () => value("theme");
const modeName = () => value("mode");
const gapSetting = () => value("gap");

/** 값을 입력하는 컨트롤의 속성. 설정 이름이면 core.settings.change, 사이드바 연결(link:<자리>:<플러그인>)이면 core.settings.link 다. */
function valueAttributes(key) {
  const [kind, place, plugin] = key.split(":");
  const own = { "data-set": key, "data-expose": "core.settings-modal.set" };
  // 기본값: link:left: 처럼 플러그인 부분이 빈 키는 일반 선택이므로 plugin 은 null 이다(docs/spec/settings.md).
  if (kind === "link") return bound("core.settings.link", { place, plugin: plugin || null, scope }, "set", own);
  return bound("core.settings.change", { key, scope }, undefined, own);
}

/** 범위의 값을 전역 값으로 되돌리는 버튼. */
function resetButton(key, content) {
  return button("", content, bound("core.settings.reset", { key }, undefined,
    { "data-key": `reset:${key}`, "data-expose": "core.settings-modal.reset" }));
}

/**
 * 설정 하나의 행. make(label) 이 컨트롤 정의를 만든다. 프로젝트 범위에서 그 설정을 재정의했으면 컨트롤 옆에 전역값
 * 사용 버튼을 둔다. 이름은 행에 한 번 쓴다.
 */
function settingRow(key, label, make) {
  if (!(scope === "project" && overridden(key))) return make(label);
  return line(label, [make(""), resetButton(key, "전역값 사용")]);
}

/** 설정의 선택 상자. */
function choose(key, label, options, now) {
  return settingRow(key, label, (name) => select(name, options, now, valueAttributes(key)));
}

/** 설정의 슬라이더. */
function slide(key, label, [min, max], unit) {
  return settingRow(key, label, (name) => slider(name, [min, max], value(key), unit, valueAttributes(key)));
}

/** 설정의 스위치. */
function flip(key, label) {
  return settingRow(key, label, (name) => toggle(name, value(key), valueAttributes(key)));
}

/** 설정의 선택지에 이름을 붙인다. 선택지와 순서는 settings.js 의 CHOICES 가 정한다. */
function named(key, labels) {
  return CHOICES[key].map((choice) => {
    if (!Object.hasOwn(labels, choice)) throw new Error(`settings choice ${choice} of ${key} has no label`);
    return [choice, labels[choice]];
  });
}

/**
 * 범위 탭. 설정이 아니라 보이는 범위를 고르는 버튼을 한 줄에 늘어놓는다. 버튼이므로 select 와 달리 change 가
 * 아니라 click 으로 도착하고, key 에 값을 함께 실어 보낸다.
 */
function scopeTabs(options, now) {
  const el = document.createElement("span");
  el.className = "set-scope-tabs";
  for (const [v, label] of options) {
    const b = document.createElement("button");
    b.type = "button";
    b.dataset.key = `pick:scope:${v}`;
    b.dataset.expose = "core.settings-modal.scope";
    mark(b, "core.settings-modal.scope", { scope: v });
    b.dataset.on = String(v === now);
    b.textContent = label;
    el.appendChild(b);
  }
  return el;
}

/**
 * 테마 견본 선택지. 바탕, 카드, 테두리, 레일, 포커스, 통로를 CSS 사용자 속성으로 넘기고 app.css 의 .th 가 그린다.
 * 두 칸만 칠하면 테마 사이의 차이가 보이지 않는다. 모서리도 그 테마의 값으로 그린다.
 */
function themeChoice(theme) {
  const c = theme[modeName()];
  const gap = parseFloat(theme.shape.gap);
  // 견본은 42px 이므로 실제 값을 그대로 쓰면 통로가 상자를 채운다. 절반으로 줄이되 통로가 0 인 테마는 1px 을 남기고
  // 그 자리를 경계선 색으로 칠한다. 그 1px 이 두 카드가 공유하는 선이다.
  const slit = gap === 0 ? 1 : Math.max(2, Math.round(gap / 2));
  const style = [
    `--th-bg:${c.bg}`, `--th-edge:${c.edge}`, `--th-rail:${c.rail}`, `--th-card:${c.card}`, `--th-focus:${c.focus}`,
    `--th-between:${gap === 0 ? c.rule : c.bg}`, `--th-slit:${slit}px`, `--th-radius:${Math.min(parseFloat(theme.shape.r) / 2, 5)}px`,
  ].join(";");
  return {
    value: theme.name, label: theme.name, class: "th", style,
    attributes: bound("core.settings.theme", { scope }, "name",
      { "data-set": "theme", "data-expose": "core.settings-modal.theme", "data-on": String(theme.name === themeName()) }),
  };
}

function drawGeneral() {
  const theme = [swatches("", THEMES.map(themeChoice), themeName(), "th-grid")];
  if (scope === "project" && overridden("theme")) theme.push(resetButton("theme", "전역 테마 사용"));
  const groups = [];
  if (scope === "common") groups.push({ name: "프로젝트", caption: "프로젝트를 여는 방식은 모든 프로젝트에 적용됩니다. 이미 열린 창은 유지됩니다.", rows: [
    choose("projectOpening", "열기 방식", named("projectOpening", { tabs: "현재 창", windows: "별도 창" }), value("projectOpening")),
  ] });
  groups.push(
    { name: "테마", caption: "테마가 색과 형태의 기본값을 정하고, 모드는 그 테마의 밝은 쪽과 어두운 쪽을 고른다.", rows: [
      ...theme,
      choose("mode", "모드", named("mode", { dark: "어두움", light: "밝음" }), modeName()),
    ] },
    { name: "형태", caption: "테마가 준 값에서 시작한다. 통로를 0 으로 내리면 카드가 선 하나를 공유한다.", rows: [
      slide("gap", "통로", SHAPE_RANGES.gap, "px"),
      slide("radius", "모서리", SHAPE_RANGES.radius, "px"),
      choose("font", "폰트", FONTS.map((f) => [f.id, f.name]), value("font")),
      slide("size", "글자 크기", SHAPE_RANGES.size, "px"),
    ] },
    { name: "위치", caption: "프로젝트 탭이 놓이는 위치. 바꾸면 카드 배치도 함께 바뀐다.", rows: [
      choose("projectTabs", "프로젝트 탭 위치", named("projectTabs", { top: "위", left: "왼쪽" }), value("projectTabs")),
    ] },
    { name: "사이드바", caption: "표시 스위치는 해당 변의 모든 창 사이드바에 적용된다. 일반 세트와 플러그인 창 세트는 각각 독립된 열에 표시된다.", rows: [
      flip("left", "왼쪽 사이드바 보이기"),
      flip("right", "오른쪽 사이드바 보이기"),
      linkRow("left", null, "왼쪽 사이드바 세트"),
      linkRow("right", null, "오른쪽 사이드바 세트"),
      ...(scope === "project" && overridden("links") ? [resetButton("links", "전역 연결 사용")] : []),
    ] },
    { name: "사이드바 크기", caption: "사이드바의 폭(pt). 처음 폭은 카드 안 사이드바와 새 창 사이드바 열이 여는 폭이며 최소 폭과 최대 폭 사이여야 한다.",
      rows: Object.entries(LAYOUT_RANGES).map(([key, range]) => slide(key, SIZE_LABELS[key], range, "pt")) },
    { name: "표시", caption: "배치는 그대로 두고 보이는 모습만 바꾼다.", rows: [
      choose("focusInd", "포커스 표시", named("focusInd", { border: "테두리", corner: "꺽쇠" }), value("focusInd")),
      choose("fullRule", "경계선", named("fullRule", { under: "가림", over: "보임", none: "숨김" }), value("fullRule")),
      flip("dim", "포커스 밖 흐리게"),
    ] },
    { name: "언어", caption: "애플리케이션 메뉴가 이 언어를 따른다. 자동은 시스템 언어이고 목록에 없으면 영어다.", rows: [
      choose("language", "언어", [["auto", "자동"], ...MENU_LANGUAGES.map(({ id, label }) => [id, label])], value("language")),
    ] },
  );
  body.insertAdjacentHTML("beforeend", renderSection(groups));
}

/** 버튼 하나. key 로 응답을 찾고 name 으로 공개하며 명령을 가리킨다. */
function action(label, key, name, content, command, params, on = null, extra = {}) {
  const own = { "data-key": key, "data-expose": name, ...extra };
  if (on !== null) own["data-on"] = String(on);
  return button(label, content, bound(command, params, undefined, own));
}

/** 세트 선택 상자의 세트 항목. 값은 세트 id 다. */
// 기본값: 섹션이 없는 세트는 섹션 없음으로 보인다.
const setItems = () => value("sets").map((s) => [s.id, `${s.title} — ${sectionNames(s.sections).join(" · ") || "섹션 없음"}`]);
/** 일반 선택의 항목: 사용 안 함과 모든 세트. */
const generalOptions = () => [["off", "사용 안 함"], ...setItems()];
/** 선택 상자에 보일 현재 선택. 세트 id 또는 off 다. */
function choiceOf(place, plugin) {
  const found = value("links").find((l) => l.place === place && l.plugin === plugin);
  if (!found) return "off";
  return found.set;
}
/** 사이드바 자리 하나의 세트 선택 행. */
function linkRow(place, plugin, label) {
  // 기본값: 일반 선택(plugin 이 null)의 키는 플러그인 부분이 비어 있다(link:left:, docs/spec/settings.md).
  const key = `link:${place}:${plugin ?? ""}`;
  return select(label, generalOptions(), choiceOf(place, plugin), valueAttributes(key));
}

/** 플러그인 설정 형식의 컨트롤(docs/spec/settings.md 의 Controls). 형식마다 하나다. */
const DECLARED_CONTROLS = {
  enum: (label, key, definition, now) => select(label, definition.values.map((item) => [item, item]), now, valueAttributes(key)),
  integer: (label, key, definition, now) => slider(label, [definition.minimum, definition.maximum], now, "", valueAttributes(key)),
  string: (label, key, definition, now) => text(label, now, valueAttributes(key)),
  address: (label, key, definition, now) => text(label, now, valueAttributes(key)),
};

/** 선언된 설정 한 행. 선언된 형식의 컨트롤이고, 설명은 컨트롤 아래에 쓴다. 상태는 data-row 로 행을 찾는다. */
function declaredRow(key, definition) {
  if (!Object.hasOwn(DECLARED_CONTROLS, definition.type)) throw new Error(`setting ${key} has no control for type ${definition.type}`);
  const item = settingRow(key, definition.label, (label) => {
    const made = DECLARED_CONTROLS[definition.type](label, key, definition, value(key));
    if (definition.description && label !== "") made.spec.description = definition.description;
    return made;
  });
  if (definition.description && item.spec.type === "group") item.spec.description = definition.description;
  return withRow(item, key);
}

/** 세트 한 행의 설명. 배치와 섹션 이름이다. 제목은 행의 이름 칸에 쓴다. */
// 기본값: 섹션이 없는 세트는 섹션 없음으로 보인다.
const setLine = (s) => `${s.layout === "tabs" ? "탭" : "목록"} · ${sectionNames(s.sections).join(", ") || "섹션 없음"}`;

/** 플러그인 목록. 플러그인 관리 버튼, 검색 칸, 검색어에 맞는 불러온 플러그인의 행이다. 행은 이름만 보인다. */
function drawPluginList() {
  // 설치, 제거, 설명은 라이브러리의 플러그인 페이지가 보인다(docs/spec/installation.md 의 Plugin screen).
  const units = pluginUnits().toSorted((a, b) => a.id.localeCompare(b.id));
  const listed = matchPlugins(units, query).map((unit) =>
    action("", `plugin:${unit.id}`, "core.settings-modal.plugin", unit.name, "core.settings-modal.plugin", { plugin: unit.id }, null,
      { "data-listed": unit.id }));
  const search = text("찾기", query, bound("core.settings-modal.search", {}, "query",
    { "data-set": "plugin-search", "data-expose": "core.settings-modal.search" }));
  search.spec.placeholder = "이름, id, 설명으로 찾기";
  body.insertAdjacentHTML("beforeend", renderSection([{
    name: "플러그인", caption: "창이 불러온 플러그인의 설정. 설치, 업데이트, 제거와 플러그인 설명은 플러그인 관리에서 본다.",
    rows: [
      action("", "plugins:manage", "core.settings-modal.manage", "플러그인 관리", "core.plugins.browse", {}),
      search,
      ...(listed.length ? listed : [note("찾는 플러그인이 없습니다.")]),
    ],
  }]));
}

/** 불러온 플러그인 한 개의 설정 페이지. 목록으로 돌아가는 버튼, 설정, 섹션, 사이드바 선택이다. */
function drawPluginPage(unit) {
  const declared = Object.entries(settingDefinitions()).filter(([, d]) => d.plugin === unit.id);
  const groups = [
    { name: unit.name, caption: unit.id, rows: [
      action("", "plugins:list", "core.settings-modal.back", "목록", "core.settings-modal.plugin", { plugin: null }),
    ] },
    { name: "설정", caption: `${unit.name} 플러그인이 선언한 설정.`,
      rows: declared.length ? declared.map(([key, d]) => declaredRow(key, d)) : [note("이 플러그인에는 설정이 없습니다.")] },
    { name: "섹션", caption: "이 플러그인이 사이드바에 제공하는 섹션.",
      rows: [note(unit.sections.length ? sectionNames(unit.sections).join(", ") : "이 플러그인에는 섹션이 없습니다.")] },
    { name: "창 사이드바", caption: "포커스와 무관하게 창 가장자리에 표시한다.", rows: [
      linkRow("window-left", unit.id, "창 왼쪽 사이드바"),
      linkRow("window-right", unit.id, "창 오른쪽 사이드바"),
    ] },
  ];
  if (unit.surface) groups.push({ name: "카드 사이드바", caption: "카드 내부의 네 변에 표시한다.",
    rows: [["left", "왼쪽"], ["right", "오른쪽"], ["top", "상단"], ["bottom", "하단"]].map(([side, label]) =>
      linkRow(`card-${side}`, unit.id, `카드 ${label} 사이드바`)) });
  body.insertAdjacentHTML("beforeend", renderSection(groups));
}

function drawPlugins() {
  const unit = pluginUnits().find((u) => u.id === chosen);
  if (unit) drawPluginPage(unit);
  else {
    chosen = null;
    drawPluginList();
  }
}

const SIZE_LABELS = {
  sidebarMinWidth: "최소 폭",
  sidebarMaxWidth: "최대 폭",
  sidebarWidth: "처음 폭",
};

/** 섹션 행 하나의 선택 상자. 등록된 모든 섹션을 플러그인마다 묶는다. */
function sectionSelect(s, index, now) {
  const groups = pluginUnits().filter((item) => item.sections.length)
    .map((u) => ({ label: u.name, choices: u.sections.map((id) => ({ value: id, label: section(id).name })) }));
  // 불러오지 않은 플러그인의 섹션은 선택지에 없으므로 현재 값으로만 보인다. 선택 상자가 다른 섹션을 고른 것처럼
  // 보이지 않도록 그 값을 따로 둔다(docs/spec/plugins.md).
  if (!hasSection(now)) groups.push({ label: "불러오지 않음", choices: [{ value: now, label: sectionNames([now])[0] }] });
  return { spec: { type: "select", items: groups, design: { attributes: bound("core.settings.sets.row",
    { id: s.id, action: "choose", index, scope }, "section", { "data-set": `row:${s.id}:${index}`, "data-expose": "core.settings-modal.row" }) } },
  value: now };
}

/** 세트 편집. 이름, 배치, 섹션 행(선택 상자와 ▲ ▼ −), 그리고 + 하나. */
function setEditor(s) {
  const rowAct = (actionName, content, index) => action("", `${actionName}:${s.id}:${index}`, "core.settings-modal.row-act", content,
    "core.settings.sets.row", { id: s.id, action: actionName, index, scope });
  const rows = [
    text("이름", s.title, bound("core.settings.sets.update", { id: s.id, scope }, "title",
      { "data-set": `title:${s.id}`, "data-expose": "core.settings-modal.set" })),
    select("배치", [["list", "목록"], ["tabs", "탭"]], s.layout, bound("core.settings.sets.update", { id: s.id, scope }, "layout",
      { "data-set": `layout:${s.id}`, "data-expose": "core.settings-modal.set" })),
  ];
  s.sections.forEach((id, index) => {
    rows.push(line(`섹션 ${index + 1}`, [
      sectionSelect(s, index, id),
      ...(index > 0 ? [rowAct("up", "▲", index)] : []),
      ...(index < s.sections.length - 1 ? [rowAct("down", "▼", index)] : []),
      rowAct("remove", "−", index),
    ]));
  });
  rows.push(action("", `add:${s.id}`, "core.settings-modal.add", "+", "core.settings.sets.row", { id: s.id, action: "add", scope }));
  rows.push(action("", "edit:", "core.settings-modal.edit", "완료", "core.settings-modal.edit", { set: null }));
  return { name: `세트 편집: ${s.title}`, caption: "바꾼 값은 바로 저장된다. 같은 섹션은 한 세트에 한 번만 들어간다.", rows };
}

function drawSidebars() {
  const sets = value("sets");
  if (!sets.some((s) => s.id === editing)) editing = null;
  const rows = sets.map((s) => {
    const caption = note(setLine(s));
    caption.spec.design = { wrapper: { attributes: { "data-expose": "core.settings-modal.set-caption" } } };
    return line(s.title, [
      caption,
      action("", `edit:${s.id}`, "core.settings-modal.edit", "편집", "core.settings-modal.edit", { set: s.id }, s.id === editing),
      action("", `delete:${s.id}`, "core.settings-modal.delete", "삭제", "core.settings.sets.delete", { id: s.id, scope }),
    ]);
  });
  rows.push(action("", "sets:create", "core.settings-modal.create", "새 세트", "core.settings.sets.create", { scope }));
  if (scope === "project" && overridden("sets")) rows.push(resetButton("sets", "전역 세트 사용"));
  const groups = [{ name: "세트", caption: "사이드바에 보여 줄 섹션 묶음. 어느 사이드바에 보일지는 일반과 플러그인 페이지에서 고른다.", rows }];
  const edited = sets.find((s) => s.id === editing);
  if (edited) groups.push(setEditor(edited));
  body.insertAdjacentHTML("beforeend", renderSection(groups));
}

const SECTIONS = [
  ["general", "일반", drawGeneral],
  ["plugins", "플러그인", drawPlugins],
  ["sidebars", "사이드바", drawSidebars],
];

/** 이 모달의 이름. 보이는 제목이자 호스트가 창에 붙이는 이름이다. */
const NAME = "설정";

/** 카드 요소를 만든다. 모달을 열 때 호출한다. */
function makeCard() {
  const el = document.createElement("div");
  el.className = "set-card";
  el.id = "settings";
  el.dataset.nativeModal = "dialog";
  el.dataset.expose = "core.settings-modal.card";
  el.setAttribute("role", "dialog");
  el.setAttribute("aria-modal", "true");
  el.setAttribute("aria-label", NAME);
  el.innerHTML =
    '<header class="set-card__head" data-grip data-expose="core.settings-modal.grip">' +
      `<span class="set-card__title">${NAME}</span>` +
      `<button class="act" type="button" data-key="close" data-expose="core.settings-modal.close" data-command="core.settings.close" title="닫는다">${icon("close")}</button>` +
    '</header>' +
    '<div class="set-card__body">' +
      '<nav class="set-card__nav"></nav>' +
      '<div class="set-card__pane"></div>' +
    '</div>';
  // 호스트가 없으면 이 문서의 카드가 입력을 받는다. 컨트롤이 가리키는 명령을 실행한다.
  delegate(el);
  // 호스트가 있으면 이 요소는 렌더링되지 않는다. 그립 드래그는 사본이 있는 뷰에서
  // 발생하고 그 결과가 answer() 로 전달된다.
  onGripDrag(el, (dx, dy) => run("core.settings-modal.move", { dx, dy }));
  showValue(el);
  return el;
}

/* 모달을 그리거나 닫을 때 호출할 함수. 공개 항목이 등록한다. */
let drawn = () => {};

/* 네이티브 모달이 보고한 보이는 내용의 스크롤 위치(포인트). 이 문서가 그리면 pane 에서 읽는다. */
let paneScroll = 0;

/** 보이는 내용의 키. 절, 범위, 플러그인 페이지, 편집하는 세트가 같으면 같은 내용이다(docs/spec/settings.md). */
const scrollKey = () => JSON.stringify([here, scope, here === "plugins" ? chosen : null, here === "sidebars" ? editing : null]);

/** 모달을 그리거나 닫을 때 호출할 함수를 등록한다. */
export function onSettingsDrawn(fn) {
  drawn = fn;
}

/**
 * 열린 모달의 공개 컨트롤. 이름마다 문서 순서의 번호를 붙인다. 네이티브 모달은 이
 * 요소의 사본을 그리므로 두 문서의 순서가 같다.
 */
export function settingsModalState() {
  if (!card) return { open: false, controls: [] };
  const counts = new Map();
  const controls = [...card.querySelectorAll("[data-expose]")].map((el) => {
    const name = el.dataset.expose;
    // 기본값: 이름이 처음 나온 컨트롤의 순번은 0 이다.
    const index = counts.get(name) ?? 0;
    counts.set(name, index + 1);
    // 기본값: data-on 이 없는 컨트롤은 체크 상자이면 체크 상태, 아니면 켬 상태가 없다(null).
    const on = el.dataset.on ?? (el.type === "checkbox" ? String(el.checked) : null);
    return {
      name, index,
      // 기본값: 키도 설정도 가리키지 않는 컨트롤은 key 가 null 이다.
      key: el.dataset.key ?? el.dataset.set ?? null,
      label: el.tagName === "SELECT" ? "" : el.textContent.trim(),
      on: on === null ? null : on === "true",
      value: "value" in el && el.tagName !== "BUTTON" ? String(el.value) : null,
      command: commandOf(el),
      // 선택 상자는 고를 수 있는 값을 문서 순서로 보고한다.
      options: el.tagName === "SELECT" ? [...el.querySelectorAll("option")].map((o) => o.value) : null,
      // 섹션 행의 선택 상자는 플러그인마다 optgroup 으로 묶는다. 묶음의 이름과 값을 보고한다.
      groups: el.tagName === "SELECT" && el.querySelector("optgroup")
        ? [...el.querySelectorAll("optgroup")].map((g) => ({ label: g.label, values: [...g.querySelectorAll("option")].map((o) => o.value) }))
        : null,
    };
  });
  // 선언된 설정의 행 이름과 설명. 플러그인 페이지가 manifest 의 label 과 description 으로 그린다.
  const rows = [...card.querySelectorAll("[data-row]")].map((el) => ({
    key: el.dataset.row,
    name: el.querySelector(":scope > .crudui-node__header .crudui-node__label").textContent,
    // 기본값: description 이 없는 설정 행은 설명이 null 이다.
    description: el.querySelector(":scope > .crudui-node__header .crudui-node__description")?.textContent ?? null,
  }));
  const r = card.getBoundingClientRect();
  const listed = [...card.querySelectorAll("[data-listed]")].map((el) => el.dataset.listed);
  return { open: true, rows, query, listed, section: here, scope, plugin: here === "plugins" ? chosen : null, editing,
    scroll: native ? paneScroll : body.scrollTop,
    card: { x: r.left, y: r.top, w: r.width, h: r.height }, controls };
}

/** 모달의 절을 바꾼다. */
export function showSection(id) {
  if (!card) throw new Error("settings are not open");
  if (!SECTIONS.some(([known]) => known === id)) throw new Error(`unknown settings section ${id}`);
  here = id;
  drawSettings();
}

/** 플러그인 절에서 불러온 플러그인 하나의 페이지를 연다. null 이면 목록으로 돌아간다. */
export function showPlugin(id) {
  if (!card) throw new Error("settings are not open");
  if (id !== null && !pluginUnits().some((unit) => unit.id === id)) throw new Error(`unknown plugin ${id}`);
  chosen = id;
  drawSettings();
}

/** 플러그인 목록의 검색어를 바꾼다. */
export function searchPlugins(text) {
  if (!card) throw new Error("settings are not open");
  if (typeof text !== "string") throw new Error("query must be a string");
  query = text;
  drawSettings();
}

/** 사이드바 절에서 세트 하나의 편집을 연다. null 이면 편집을 닫는다. */
export function editSet(id) {
  if (!card) throw new Error("settings are not open");
  if (id !== null && !value("sets").some((s) => s.id === id)) throw new Error(`unknown set ${id}`);
  editing = id;
  drawSettings();
}

/** 모달의 범위를 바꾼다. 프로젝트 범위는 프로젝트가 선택된 동안만 있다. */
export function showScope(next) {
  if (!card) throw new Error("settings are not open");
  if (next !== "common" && !(next === "project" && settingProject())) throw new Error(`scope ${next} is not available`);
  scope = next;
  drawSettings();
}

/** 모달 카드를 옮긴다. */
export function moveSettings(dx, dy) {
  if (!card) throw new Error("settings are not open");
  moveBy(dx, dy);
  queueMicrotask(() => drawn());
}

/** 카드를 다시 그리고, 열려 있으면 호스트 뷰의 내용도 갱신한다. */
export function drawSettings() {
  if (!card) return;
  queueMicrotask(() => drawn());
  if (!settingProject()) scope = "common";
  nav.textContent = "";
  for (const [id, name] of SECTIONS) {
    const b = document.createElement("button");
    b.className = "set-nav";
    b.type = "button";
    b.dataset.key = `nav:${id}`;
    b.dataset.expose = "core.settings-modal.nav";
    mark(b, "core.settings-modal.nav", { section: id });
    b.dataset.on = String(id === here);
    b.textContent = name;
    nav.appendChild(b);
  }
  // 같은 내용을 다시 그리면 그 스크롤 위치를 유지한다. 다른 내용은 data-scroll-key 가 달라 위에서 시작한다.
  const positions = scrollPositions(card);
  body.textContent = "";
  body.dataset.scrollKey = scrollKey();
  // 범위 탭은 모든 절의 컨트롤 위에 있다.
  const tabs = scopeTabs([["common", "전역"], ...(settingProject() ? [["project", "프로젝트"]] : [])], scope);
  tabs.setAttribute("role", "group");
  tabs.setAttribute("aria-label", "설정 범위");
  for (const tab of tabs.children) tab.setAttribute("aria-pressed", tab.dataset.on);
  body.append(tabs);
  if (scope === "project") {
    const folder = document.createElement("p");
    folder.className = "set-caption";
    const project = active();
    if (!project) throw new Error("the project settings scope has no active project");
    folder.textContent = project.root;
    body.append(folder);
  }
  SECTIONS.find(([id]) => id === here)[2]();
  overlay.update(card);
  // 내용이 바뀌면 카드의 크기도 바뀐다. 자리를 다시 알리지 않으면 뷰는 이전 크기를
  // 유지하고 그 안의 카드가 늘어나거나 잘린다.
  const rect = cardRect();
  if (native) overlay.place(card, rect);
  else standIn(true, rect);
  restoreScroll(card, positions);
}

/**
 * 카드의 응답 하나를 처리한다. key 가 대상, value 가 값이다.
 *
 * 컨트롤마다 리스너를 등록하지 않는다. 네이티브 뷰는 이 요소의 사본을 렌더링하므로
 * 거기 등록한 리스너가 동작하지 않는다. 응답한 컨트롤을 이 문서의 카드에서 찾아 그
 * 컨트롤의 명령을 실행한다. 누름은 value 가 비어 있고, 값 입력은 그 값을 더한다.
 */
function answer(key, val) {
  if (!card || key === "") return;
  // 사본의 머리를 끈 거리. 머리가 가리키는 이동 명령을 실행한다.
  if (key === "move") {
    const [dx, dy] = val.split(",").map(Number);
    return run("core.settings-modal.move", { dx, dy });
  }
  // 네이티브 모달이 보이는 내용의 스크롤 위치를 알린다. 위치는 상태로만 쓰며 명령이 아니다.
  if (key === "scroll") {
    const top = Number(val);
    if (!Number.isFinite(top) || top < 0) throw new Error(`settings scroll position is invalid: ${val}`);
    paneScroll = top;
    drawn();
    return;
  }
  const pressed = card.querySelector(`[data-key="${CSS.escape(key)}"]`);
  const field = pressed ? null : card.querySelector(`[data-set="${CSS.escape(key)}"]`);
  const found = pressed ? commandOf(pressed) : field ? commandOf(field, val) : null;
  if (!found) throw new Error(`settings control ${key} is not in the card`);
  return run(found.name, found.params);
}

/** 카드의 위치와 크기를 판 기준으로 측정해 반환한다. 호스트가 이 좌표로 뷰를 배치한다. */
function cardRect() {
  const plane = document.getElementById("plane").getBoundingClientRect();
  const r = card.getBoundingClientRect();
  return { x: r.left - plane.left, y: r.top - plane.top, w: r.width, h: r.height };
}

/**
 * 그립을 드래그한 거리만큼 카드를 이동한다. 창 안에 8px 을 남긴다.
 *
 * 현재 위치는 요소에서 읽는다. 별도 변수로 보관하면 두 값이 어긋난다.
 */
function moveBy(dx, dy) {
  const r = card.getBoundingClientRect();
  card.style.left = `${Math.max(8, Math.min(innerWidth - r.width - 8, r.left + dx))}px`;
  card.style.top = `${Math.max(8, Math.min(innerHeight - r.height - 8, r.top + dy))}px`;
  card.style.transform = "none";
  const rect = cardRect();
  if (native) overlay.place(card, rect);
  else standIn(true, rect);
}

/** 모달을 연다. 호스트가 있으면 네이티브 뷰가, 없으면 이 문서가 렌더링한다. */
export function openSettings() {
  if (card) return;
  // 오버레이가 모달이 열린 동안 판의 포인터 입력을 차단한다. 없으면 카드 옆 divider
  // 드래그가 동작한다. 호스트가 카드를 렌더링해도 오버레이는 이 문서에 남는다.
  scrim = document.createElement("div");
  scrim.className = "set-scrim";
  scrim.dataset.expose = "core.settings-modal.scrim";
  card = makeCard();
  scrim.appendChild(card);
  document.body.appendChild(scrim);
  nav = card.querySelector(".set-card__nav");
  body = card.querySelector(".set-card__pane");
  drawSettings();

  const rect = cardRect();
  if (native) {
    // 애플리케이션이 렌더링하므로 여기서는 표시하지 않는다. 위치와 크기는 이 요소에서
    // 읽어야 하므로 display 가 아니라 visibility 로 숨긴다.
    card.style.visibility = "hidden";
    overlay.show(card, rect, answer);
  } else {
    standIn(true, rect);
  }
}

/** 모달을 닫고 오버레이와 카드를 제거한다. */
export function closeSettings() {
  if (!card) return;
  queueMicrotask(() => drawn());
  if (native) overlay.hide(card);
  else standIn(false);
  scrim.remove();
  scrim = null;
  card = null;
  nav = null;
  body = null;
}

// 가장자리로 drag된 settings 카드는 크기가 바뀐 부모 창 안에 남아야 한다.
// 그 native webview는 같은 clamp된 DOM 사각형을 따른다.
addEventListener("resize", () => { if (card) moveBy(0, 0); });
