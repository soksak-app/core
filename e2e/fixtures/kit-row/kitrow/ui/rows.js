// The rows of the kit row fixture and their measure, shared by the page of the fixture and its checks: each width holds one Section of
// rows whose values are a path, a caption, a value, a badge, a text, a select and a toggle (docs/spec/plugins.md#view-component-kit).

/** The widths of the boxes, in points: narrow enough to stack, narrow, and the width of the settings rows. */
export const WIDTHS = [280, 400, 760];

/** The path of the path row, long enough to be elided at every width. */
export const PATH = "/Users/person/Projects/workspace/clients/example-project/src";

/** The text of the field of several lines: more lines than its three rows. */
export const LINES = Array.from({ length: 8 }, (_, index) => `줄 ${index + 1}`).join("\n");

/** Draws one Section per width into body with the components of ui, each inside a block of that width. */
export function drawRows(ui, doc) {
  const blocks = WIDTHS.map((width) => {
    const rows = [
      ui.Row({ label: "작업 폴더", control: ui.Path({ text: PATH }) }),
      ui.Row({ label: "모델", control: ui.Caption({ text: "claude-haiku-5-5" }) }),
      ui.Row({ label: "브랜치", control: ui.Value({ text: "feature/a-very-long-branch-name-of-the-kit-row-check", mono: true }) }),
      ui.Row({ label: "상태", control: ui.Badge({ text: "연결됨", tone: "ok" }) }),
      ui.Row({ label: "이름", control: ui.Text({ now: "프로젝트", label: "이름", command: "kitrow.name", expose: "kitrow.text" }) }),
      ui.Row({ label: "모드", control: ui.Select({ options: [["auto", "자동 모드"], ["ask", "묻기"]], now: "auto", label: "모드", command: "kitrow.choose", expose: "kitrow.select" }) }),
      ui.Row({ label: "아주 긴 이름을 가진 설정 항목의 라벨", control: ui.Toggle({ now: true, label: "켜기", command: "kitrow.switch", expose: "kitrow.toggle" }) }),
    ];
    const choices = [
      ui.Choice({ text: "claude-opus-5-5", current: true, description: "가장 깊이 생각하는 모델", command: "kitrow.pick", params: { id: "opus" }, expose: "kitrow.pick" }),
      ui.Choice({ text: "an-unbroken-model-identifier-that-is-longer-than-any-box-of-this-check", current: false, command: "kitrow.pick", params: { id: "long" }, expose: "kitrow.pick" }),
      ui.Choice({ text: "여러 낱말로 된 아주 긴 선택지의 글은 낱말 사이에서 줄을 바꾸고 잘리지 않는다", current: false, label: "이것 쓰기", command: "kitrow.pick", params: { id: "words" }, expose: "kitrow.pick" }),
    ];
    const notes = ui.Text({ now: LINES, multiline: true, rows: 3, label: "메모", command: "kitrow.name", expose: "kitrow.text" });
    const block = doc.createElement("div");
    block.dataset.width = String(width);
    block.style.width = `${width}px`;
    block.style.marginBottom = "16px";
    block.append(ui.Section({ label: `${width}`, rows }), ui.Section({ label: `${width} 선택`, rows: choices }), notes);
    return block;
  });
  doc.body.append(ui.Surface({ children: blocks }));
}

const rect = (el) => {
  const r = el.getBoundingClientRect();
  return { left: r.left, right: r.right, top: r.top, bottom: r.bottom, width: r.width, height: r.height };
};

/** The layout of the rows of each width: {width: [{label, height, name, value, clipped, box}]} with the boxes in window points. */
export function measureRows(doc) {
  const layout = {};
  for (const block of doc.querySelectorAll("[data-width]")) {
    const box = block.querySelector(".set-box");
    const inner = rect(box);
    layout[block.dataset.width] = [...box.querySelectorAll(":scope > .set-row")].map((row) => {
      const name = row.querySelector(".set-row__name");
      const value = row.querySelector(".set-row__control > *");
      const at = rect(value);
      return {
        label: name.textContent,
        height: rect(row).height,
        box: inner,
        name: rect(name),
        nameElided: name.scrollWidth > name.clientWidth,
        value: at,
        // A value is clipped when it reaches past the box, or when its text is cut without an ellipsis that a path draws.
        clipped: at.right > inner.right + 0.5 || at.left < inner.left - 0.5 || at.width <= 0,
      };
    });
  }
  return layout;
}

/** The layout of the Choices of each width: {width: [{text, body, button, box, textCut, buttonCut}]}, and the field of several lines. */
export function measureChoices(doc) {
  const layout = {};
  for (const block of doc.querySelectorAll("[data-width]")) {
    const [, box] = block.querySelectorAll(".set-box");
    const inner = rect(box);
    const field = block.querySelector("textarea");
    layout[block.dataset.width] = {
      choices: [...box.querySelectorAll(":scope > .set-choice")].map((choice) => {
        const text = choice.querySelector(".set-choice__text");
        const button = choice.querySelector(".set-btn");
        return {
          text: text.textContent, box: inner, body: rect(text), button: rect(button),
          // A text is cut when a line of it reaches past its own box or past the box of the rows.
          textCut: text.scrollWidth > text.clientWidth + 0.5 || rect(text).right > inner.right + 0.5,
          // A button is cut when its label does not fit it or when it reaches past the box of the rows.
          buttonCut: button.scrollWidth > button.clientWidth + 0.5 || rect(button).right > inner.right + 0.5,
        };
      }),
      field: { scrolls: field.scrollHeight > field.clientHeight + 0.5, overflow: doc.defaultView.getComputedStyle(field).overflowY },
    };
  }
  return layout;
}

/** Opens the Select of the row of width and returns the box of its list, and whether the list is drawn over what lies below it. */
export function openSelect(doc, width) {
  const select = doc.querySelector(`[data-width="${width}"] .set-select`);
  // The list is read where the window shows it, so the Select stands at the top of the window first.
  select.scrollIntoView({ block: "start" });
  select.click();
  const list = doc.querySelector(`[data-width="${width}"] .set-pop`);
  const at = rect(list);
  const top = doc.elementFromPoint(at.left + at.width / 2, at.top + at.height / 2);
  const result = { select: rect(select), list: at, onTop: list.contains(top) };
  select.click();
  return result;
}
