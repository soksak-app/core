/** The group of a character in the name order: ASCII characters that are no letters, then the Hangul syllables, then every other one. */
function groupOf(character) {
  if (/[\x00-\x7f]/.test(character) && !/[a-z]/.test(character)) return 0;
  return /[\uac00-\ud7a3]/.test(character) ? 1 : 2;
}

/** Compares two texts by their code points, the start of a longer text first. */
function compareCodePoints(a, b, groups) {
  const left = [...a];
  const right = [...b];
  for (let at = 0; at < Math.min(left.length, right.length); at += 1) {
    const order = (groups ? groupOf(left[at]) - groupOf(right[at]) : 0) || left[at].codePointAt(0) - right[at].codePointAt(0);
    if (order !== 0) return order;
  }
  return left.length - right.length;
}

/** Compares two plugin names for a list that is sorted by name: without letter case in the name order, then by code point
 * (docs/spec/settings.md#installed). */
export const compareNames = (a, b) => compareCodePoints(a.toLowerCase(), b.toLowerCase(), true) || compareCodePoints(a, b, false);
