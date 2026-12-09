import assert from "node:assert/strict";
import test from "node:test";
import { projectRecords } from "../projects-file.mjs";

test("project records read the current registry envelope without replacing it", { timeout: 1000 }, () => {
  const envelope = { format: 5, projects: [{ id: "project-one" }] };
  assert.equal(projectRecords(envelope, "projects.json").find((p) => p.id === "project-one"), envelope.projects[0]);
  projectRecords(envelope, "projects.json")[0].title = "Saved project";
  assert.deepEqual(envelope, { format: 5, projects: [{ id: "project-one", title: "Saved project" }] });
});

// A file of format 4 reads as format 5, as the hosts read it (docs/spec/installation.md#stored-data-formats).
test("project records read a registry of format 4 as format 5 with every project", { timeout: 1000 }, () => {
  const envelope = { format: 4, projects: [{ id: "project-one" }, { id: "project-two" }] };
  assert.deepEqual(projectRecords(envelope, "projects.json").map((p) => p.id), ["project-one", "project-two"]);
});

test("project records reject the obsolete bare array", { timeout: 1000 }, () => {
  assert.throws(() => projectRecords([], "fixture/projects.json"), /fixture\/projects\.json.*format/);
});

test("project records reject an unsupported format", { timeout: 1000 }, () => {
  assert.throws(() => projectRecords({ format: 3, projects: [] }, "projects.json"), /projects\.json: expected projects format 5, found format 3/);
});

test("project records reject a malformed current envelope", { timeout: 1000 }, () => {
  assert.throws(() => projectRecords({ format: 5, projects: {} }, "projects.json"), /projects\.json.*projects.*array/);
});
