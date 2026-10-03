// 설정 창의 컨트롤 정의와 조립.
//
// 설정 창의 모든 행은 이 파일의 컨트롤 정의로만 만든다. 컨트롤 정의 하나는 폼 라이브러리 crudui 의 필드 선언
// 하나이고, 절 하나는 그 선언들을 묶음(group)마다 모은 폼 하나다. crudui 가 행의 구조(이름 칸, 컨트롤, 설명)를
// 같은 규칙으로 렌더링하므로 절마다 행을 따로 조립하지 않는다. 컨트롤은 crudui 의 이벤트 연결을 쓰지 않고, 선언한
// data-* 속성(data-command, data-params, data-value, data-key 또는 data-set, data-expose)으로 공용 binder 와 설정
// 모달의 응답 처리에 연결된다(docs/spec/settings.md 의 Controls).
import { bindForm, compileForm, formMessages, renderFormView } from "./vendor/crudui.mjs";
import { mark } from "./commands.js";

/** 명령 연결 속성. mark 가 명령 이름을 검사하고 쓰는 data-* 속성을 그대로 옮긴다. */
export function bound(command, params, valueName, extra = {}) {
  const el = document.createElement("span");
  mark(el, command, params, valueName);
  const attributes = { ...extra };
  for (const [name, value] of Object.entries(el.dataset)) {
    attributes[`data-${name.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`)}`] = value;
  }
  return attributes;
}

/** 표시할 글을 HTML 로 바꾼다. crudui 의 표시 필드는 값을 HTML 로 쓴다. */
function escaped(text) {
  return String(text).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);
}

/*
 * 컨트롤 정의. 각 함수는 { spec, value } 를 돌려준다. spec 은 crudui 필드 선언이고 value 는 그 필드의 현재 값이다.
 * label 이 빈 문자열이면 이름 칸은 비고 컨트롤은 컨트롤 칸에서 시작한다. attributes 는 컨트롤 요소의 data-* 속성이다.
 */

/** 나열된 값 중 하나. options 는 [값, 이름] 목록이다. 현재 값이 목록에 없으면 예외를 던진다. */
export function select(label, options, now, attributes, description) {
  if (!options.some(([v]) => v === now)) throw new Error(`unknown settings choice ${String(now)} for ${label}`);
  return field({ type: "select", label, items: options.map(([value, text]) => ({ value, label: text })) },
    now, attributes, description);
}

/** 켜고 끄는 값. */
export function toggle(label, now, attributes, description) {
  return field({ type: "switcher", label }, now ? "1" : "", attributes, description);
}

/** 경계가 있는 정수. 값 뒤에 단위를 쓴다. */
export function slider(label, [min, max], now, unit, attributes, description) {
  return field({ type: "range", label, append: unit, validate: { range: [min, max], step: 1 } }, now, attributes, description);
}

/** 한 줄 문자열. */
export function text(label, now, attributes, description) {
  return field({ type: "text", label }, now, attributes, description);
}

/** 동작 하나. content 가 버튼의 글이다. */
export function button(label, content, attributes) {
  return field({ type: "button", label, content }, null, attributes);
}

/** 견본 격자에서 하나를 고르는 값. choices 는 { value, label, class, style, attributes } 목록이다. */
export function swatches(label, choices, now, gridClass) {
  return field({ type: "choice", label, items: choices, design: { group: { class: gridClass } } }, now, {});
}

/** 안내 문장 한 줄. */
export function note(content) {
  return { spec: { type: "static", default: escaped(content) }, value: undefined };
}

/** 한 행에 나란히 놓는 컨트롤들. 이름은 행에 한 번 쓰고 컨트롤에는 이름이 없다. */
export function line(label, controls, rowAttributes) {
  const properties = {};
  const value = {};
  controls.forEach((item, index) => {
    properties[`c${index}`] = item.spec;
    if (item.value !== undefined) value[`c${index}`] = item.value;
  });
  const spec = { type: "group", label, design: { layout: "line" }, properties };
  if (rowAttributes) spec.design.wrapper = { attributes: rowAttributes };
  return { spec, value };
}

function field(spec, now, attributes, description) {
  const declared = { ...spec };
  if (description) declared.description = description;
  if (attributes && Object.keys(attributes).length) declared.design = { ...declared.design, attributes };
  return { spec: declared, value: now === null ? undefined : now };
}

/** 행에 붙이는 속성. 상태가 행을 찾는 data-row 다. */
export function withRow(item, key) {
  // 기본값: 외형을 선언하지 않은 필드는 행 속성만 갖는다.
  const design = item.spec.design ?? {};
  return { ...item, spec: { ...item.spec, design: { ...design, wrapper: { attributes: { "data-row": key } } } } };
}

/**
 * 절 하나를 HTML 로 렌더링한다. groups 는 { name, caption, rows } 목록이고 rows 는 컨트롤 정의다. 묶음마다 이름과
 * 설명을 쓰고, 행은 이름 칸과 컨트롤 칸의 한 줄 배치(inline)로 놓는다.
 */
export function renderSection(groups) {
  const properties = {};
  const data = {};
  groups.forEach((group, g) => {
    const rows = {};
    const values = {};
    group.rows.forEach((item, r) => {
      rows[`r${r}`] = item.spec;
      if (item.value !== undefined) values[`r${r}`] = item.value;
    });
    properties[`g${g}`] = { type: "group", label: group.name, description: group.caption, design: { layout: "inline" }, properties: rows };
    data[`g${g}`] = values;
  });
  const template = compileForm({ type: "group", properties });
  return renderFormView(bindForm(template, data, { idPrefix: "settings", language: "ko" }), [], formMessages("ko"));
}
