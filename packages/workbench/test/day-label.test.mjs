// dayLabel names the day of a time as the project list does: 오늘, 어제, <n>일 전 within the last week, and <M>월 <D>일 for older days
// (docs/spec/settings.md#browse).
import assert from "node:assert/strict";
import test from "node:test";
import { dayLabel } from "../day-label.js";

const now = new Date(2026, 10, 28, 15, 0).getTime();
const at = (year, month, day) => new Date(year, month - 1, day, 9, 0).getTime();

test("a time on the current day is 오늘", () => {
  assert.equal(dayLabel(at(2026, 11, 28), now), "오늘");
});

test("a time on the day before is 어제", () => {
  assert.equal(dayLabel(at(2026, 11, 27), now), "어제");
});

test("a time 3 days back is 3일 전", () => {
  assert.equal(dayLabel(at(2026, 11, 25), now), "3일 전");
});

test("a time older than a week is M월 D일", () => {
  assert.equal(dayLabel(at(2026, 3, 1), now), "3월 1일");
});
