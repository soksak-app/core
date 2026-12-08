/**
 * Reads the current stored registry at the window consumer boundary. A registry of format 4 reads as format 5, as the hosts read it
 * (docs/spec/installation.md#stored-data-formats).
 */
export function projectRecords(value, file) {
  if (value === null || typeof value !== "object" || Array.isArray(value) || (value.format !== 5 && value.format !== 4)) {
    throw new TypeError(`${file}: expected projects format 5, found format ${value?.format ?? "absent"}`);
  }
  if (!Array.isArray(value.projects)) {
    throw new TypeError(`${file}: projects must be an array`);
  }
  return value.projects;
}
