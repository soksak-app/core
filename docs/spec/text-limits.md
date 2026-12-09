# Text limits

[한국어](text-limits.ko.md)

This specification owns the unit in which every other specification counts the length of a text, and the list of the limits that they state. Each limit stays in the section of its field, with its value and its reason; this one states how the value counts.

## Unit

The specifications state a length of a text that a person reads or writes, of a limit or of a cut, in characters, and a character is a Unicode scalar value: a character outside the basic multilingual plane, such as an emoji, counts as one, as a person reads it, and a cut never splits it. Every host, the workbenches, the command line and the plugin SDK count the same way.

A limit that a platform or another program sets counts in the unit of that platform, and its sentence names that unit: a Windows path, application identifier or notification tag counts UTF-16 code units, as the Windows API does, and the folder name that Claude Code derives from a working directory counts the UTF-16 code units of a JavaScript string.

A limit on a form of ASCII characters, such as an identifier of `[a-z0-9-]`, counts characters that are each one byte, one UTF-16 code unit and one Unicode scalar value, so its unit makes no difference. A number of characters that states a fact or an example, such as an observed length or a fixed form of a generated identifier, is no limit.

## List

[`text-limits.json`](text-limits.json) lists each sentence of the specifications that states a number of characters, Unicode scalar values or UTF-16 code units, with its class: `observed` for a fact or an example, `ascii` for a form of ASCII characters, `platform` for a limit of a platform with its unit, and `text` for a limit or a cut of a text that a person reads. Each `text` limit has a case of [text lengths](cases/text-lengths.json) by its name: a limit accepts a text of its maximum and refuses one more, of the letter a and of a character outside the basic multilingual plane, and a cut keeps whole characters at such a character; each host that holds the limit replays its case. A limit of a manifest that the manifest readers check, the SDK and the sok readers in Go and Rust, has its cases in [manifest validation](cases/manifest-validation.json) instead (`manifest`): for each case name, a manifest whose text has the maximum count of a character outside the basic multilingual plane is accepted and one with one more is refused, and each reader replays the whole file. A sentence that restates the limit of another field, such as the cut of an error line that takes the title and text limits of a notice, names that limit and links its section in the same clause, and its entry names the file and case of that limit (`of`), so the two numbers do not change apart. `scripts/check-text-limits.mjs` checks that the list and the specifications name the same limits, that each entry with `of` has the number of its limit and the link in its clause, and that each `text` limit has its case and its replays (`--coverage`).
