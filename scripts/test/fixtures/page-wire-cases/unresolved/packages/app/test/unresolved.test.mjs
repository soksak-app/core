import { selectPageWire } from "@soksak/runtime";

const name = "unresolved-case";

test("a local variable names the case, which the checker cannot resolve", () => {
  selectPageWire(name);
});
