// The heights of the sections of a vertical list set: one model with mygo SectionHeights and gpuikit section_heights,
// proven by docs/spec/cases/layout/section-heights.json (docs/spec/plugins.md#sections).
// A section is {height: points | "fill", caption: bool}; metrics are {least, caption}; room is the height of the set.
export function sectionHeights(sections, { least, caption }, room) {
  const cap = (section) => (section.caption ? caption : 0);
  const fixedOf = sections.filter((section) => section.height !== "fill");
  const fills = sections.filter((section) => section.height === "fill");
  const fixed = fixedOf.reduce((sum, section) => sum + cap(section) + section.height, 0);
  const fillCaps = fills.reduce((sum, section) => sum + cap(section), 0);
  const share = fills.length ? Math.max(least, (room - fixed - fillCaps) / fills.length) : least;
  const over = share > least && fills.length ? 0 : fixed + fillCaps + fills.length * least - room;
  const scale = over > 0 && fixed > 0 ? Math.max(0, 1 - over / fixed) : 1;
  return sections.map((section) =>
    section.height === "fill" ? share : Math.max(0, (cap(section) + section.height) * scale - cap(section)),
  );
}
