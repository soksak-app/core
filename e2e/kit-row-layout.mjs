// The rules of the layout of the rows of the kit row fixture (e2e/fixtures/kit-row/kitrow/ui/rows.js), which kit-row-layout.test.mjs
// applies to the layout that each host reports (docs/spec/plugins.md#view-component-kit, docs/spec/settings.md#rows).

const NEAR = 0.5;
const CONTROL = 260;
const GAP = 12;
// The labels that fit their width: every label but the long one, which may elide where its column ends.
const LONG = "아주 긴 이름을 가진 설정 항목의 라벨";

/** The lines of every rule that the layout of the rows of one width breaks. */
export function layoutFaults(width, rows, select) {
  const faults = [];
  const at = (row, text) => faults.push(`${width} ${row.label}: ${text}`);
  for (const row of rows) {
    if (!(row.name.width > 0)) at(row, `the label is not drawn (width ${row.name.width})`);
    if (row.clipped) at(row, `the value ${JSON.stringify(row.value)} reaches past the box ${JSON.stringify(row.box)}`);
    if (row.label !== LONG && row.nameElided) at(row, "the label is elided although it fits");
    if (width === 760) {
      if (row.value.top < row.name.top - 20 || row.value.left <= row.name.right) at(row, "the value does not stand beside the label");
      if (row.label === "이름" && Math.abs(row.value.width - CONTROL) > NEAR) at(row, `the field is ${row.value.width} wide, not the control column ${CONTROL}`);
    } else if (width === 400) {
      if (Math.abs(row.value.left - row.name.right - GAP) > 1 && row.label !== LONG) {
        at(row, `the value starts at ${row.value.left}, not ${GAP} after the label that ends at ${row.name.right}`);
      }
      if (row.height > 37 + NEAR) at(row, `the row is ${row.height} high, higher than one line of a field`);
    } else {
      if (row.value.top < row.name.bottom - NEAR) at(row, "the value does not stand below the label");
      if (Math.abs(row.value.left - row.name.left) > NEAR) at(row, "the value does not start where the label starts");
    }
  }
  if (Math.abs(select.list.left - select.select.left) > NEAR || select.list.top < select.select.bottom) {
    faults.push(`${width} Select: the list ${JSON.stringify(select.list)} is not under its box ${JSON.stringify(select.select)}`);
  }
  if (!select.onTop) faults.push(`${width} Select: the list is drawn under another element`);
  return faults;
}

/**
 * The lines of every rule that the Choices and the field of several lines of one width break: the text of each Choice is whole and the
 * Button is whole, the Button stands at the end of the row beside the text, or under the text below 320 points, and the field never
 * scrolls, so it hides its overflow and draws one resize handle.
 */
export function choiceFaults(width, { choices, field }) {
  const faults = [];
  for (const choice of choices) {
    const at = (text) => faults.push(`${width} Choice ${choice.text}: ${text}`);
    if (choice.textCut) at(`the text is cut: ${JSON.stringify(choice.body)} in the box ${JSON.stringify(choice.box)}`);
    if (choice.buttonCut) at(`the Button is cut: ${JSON.stringify(choice.button)} in the box ${JSON.stringify(choice.box)}`);
    if (width < 320) {
      if (choice.button.top < choice.body.bottom - NEAR) at("the Button does not stand under the text");
    } else if (choice.button.left < choice.body.right - NEAR) at("the Button does not stand after the text");
  }
  if (field.scrolls) faults.push(`${width} Text of several lines: the field scrolls its content`);
  if (field.overflow !== "hidden") faults.push(`${width} Text of several lines: the field shows its overflow ${field.overflow}`);
  return faults;
}
