import { selectPageWire } from "@soksak/runtime";

// The helper selects the case of its name with the prefix of the folder.
export function open(name) {
  return selectPageWire(`helper-${name}`);
}
