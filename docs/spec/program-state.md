# Program state

[한국어](program-state.ko.md)

The program state of a tab tells a person and the plugins of the application whether the program that the surface of the tab runs is idle, works or waits for the person, without opening the tab. A plugin whose tabs run programs, such as an agent CLI, declares which of its own statuses carries that state; each window follows that status on each tab of its projects and reports it in `core.grid`. Core names no plugin.

The program state is separate from the activity of a tab ([activity](activity.md)). An activity is a presentation phase that core derives for the icons of the holders: its values include `failed`, which names no state of a program, and its highest value is taken for each holder, so the activity of a card does not tell which of its tabs waits. A program state has its own three values and is read per tab.

## Declaration

`surface.program`, when present, names a status of `exposes.status` in the same plugin.json ([plugin.json](plugins.md#pluginjson)). The status is the only source of the program state of the plugin's tabs. The manifest check refuses the declaration with these texts, where `<plugin>` is `plugin <id>`:

| Found | Text |
| --- | --- |
| `surface.program` that is not a string | `<plugin>: surface program must be a status name` |
| a name that no status of `exposes.status` declares | `<plugin>: surface program <name> must name a status declared in exposes` |
| a status whose schema is not the schema below | `<plugin>: surface program <name> must have a schema of type object and null whose state is one of idle, working, blocked, whose pid is an integer or null and whose app is a string or null` |

The schema of the status has `type` as a list that contains `object` and `null`, `required` as a list that contains `state`, `properties.state` as `{type: "string", enum}` whose `enum` holds exactly the three values `idle`, `working` and `blocked`, `properties.pid` as `{type}` whose `type` list holds `integer` and `null`, and `properties.app` as `{type}` whose `type` list holds `string` and `null`. The reader of each language checks the same conditions, and the shared cases of `docs/spec/cases/manifest-validation.json` state them.

## Value

The value of the status is `null` when the tab has no program state, or an object whose only members are `state`, `pid` and `app`:

| `state` | Meaning |
| --- | --- |
| `idle` | The program rests at its own prompt and has no work or question pending |
| `working` | The program runs work |
| `blocked` | The program waits for the person, such as an approval or an answer |

`pid` is the process id of the foreground program of the tab, a positive integer, or `null` when the tab runs no program. The schema check does not read the sign of `pid`; the workbench refuses a `pid` that is not a positive integer as a value error.

`app` is the name of the program that the plugin recognizes in the tab, such as `claude-code` or `codex`, a text of 1 to 64 characters, or `null` when the plugin names none. A view shows it as the name of a program that the tab runs without a declared program, such as one that a person started in a shell.

A value that is neither `null` nor an object whose only members are `state`, one of the three values, `pid`, a positive integer or `null`, and `app`, a text of 1 to 64 characters or `null`, is an error of the plugin. The tab then has no program state, and the workbench shows the text `<plugin> exposes <status> on tab <tab>: program value <value> is not null or an object with only the members state, pid and app, where state is one of idle, working, blocked, pid is a positive integer or null and app is a text of 1 to 64 characters or null`, where `<value>` is the JSON text of the value with the members of each object in code point order of their names at every level, each number and each text written as the [form of the value text](#form-of-the-value-text) states, in the error banner of the window through the error display path with the source `program <tab>`. The error is withdrawn when the status reports a valid value again or the tab leaves the window. The shared cases of `docs/spec/cases/program-values.json` state the program state that each workbench takes from a value and the text of each refusal.

The text orders the members by their names and not by their received order because JSON gives the order of members no meaning: RFC 8259 section 1 defines an object as an unordered collection of name/value pairs, its section 4 states that parsers differ in whether they show the order of members and that only an implementation whose behavior does not depend on that order interoperates, and ECMA-404 section 6 assigns the order of name/value pairs no significance. A text that follows the received order depends on the parser of each workbench; the Go decoder of mygo, for one, keeps no order of members. Code point order is the order that the JSON libraries of the native workbenches write: Go `encoding/json` writes the keys of a map sorted by their bytes, and serde_json `Value::sort_all_objects` orders members by the order of `str`, and the byte order of UTF-8 text is its code point order. The order of RFC 8785, which compares names as UTF-16 code units, is not taken: neither library writes it, and it differs from code point order only for names that hold characters above U+FFFF.

A terminal plugin and a terminal sidecar derive the value from the records of the program by one rule, the [program state value](terminal-state.md#program-state-value), for a mounted tab, a background session and an owned session alike.

### Form of the value text

The value text writes each number as ECMAScript `JSON.stringify` writes it: the double that the number denotes in the form of Number::toString of ECMA-262, the shortest decimal that gives back that double, with no fraction part for a whole number, in exponent form such as `1e+21` from 10^21 and `1.5e-7` below 10^-6, and negative zero as `0`; so `2.0` is written `2`, and an integer above 2^53 is written as its nearest double. In a text it escapes only the quotation mark, the reverse solidus and the control characters U+0000 to U+001F, those with a short form as `\b`, `\t`, `\n`, `\f` and `\r` and the others as `\u` with four lowercase hexadecimal digits, and writes every other character, `<`, `>`, `&`, U+2028 and U+2029 among them, as itself.

The form is the form that JavaScript writes, so the page writes it with `JSON.stringify` and no writer of its own, and it is the form that RFC 8785 sections 3.2.2.2 and 3.2.2.3 state for the strings and the numbers of a canonical JSON text, one text for one value. The escapes of `<`, `>` and `&` and of U+2028 and U+2029 serve a JSON text that is put into HTML or into JavaScript source, which the text of an error is not. serde_json writes an f64 that holds a whole number with `.0`, negative zero as `-0.0` and an integer above 2^53 exactly, so gpuikit writes each number through the Number::toString of `ryu-js`. Go `encoding/json` writes a float64 in this form but negative zero as `-0`, escapes `<`, `>` and `&` unless its Encoder turns that off, and escapes U+2028 and U+2029 always; `encoding/json/v2`, whose option leaves them, is an experiment of the Go toolchain, so mygo writes negative zero as `0` and U+2028 and U+2029 as themselves. The shared cases of `docs/spec/cases/program-values.json` hold a value with each of these numbers and a text with each of these characters.

## Following

The workbench follows the status on the surface of each tab of the projects of its window by a watch of that surface, as it follows the activity statuses ([activity of a tab](activity.md#activity-of-a-tab)). A surface that has not registered the status has the value `null`. The workbench sends no request on a timer and derives the program state again at each value that a watch delivers. A tab whose plugin declares no `surface.program` has the value `null`, and the watch of a tab starts and ends with the tab. A value that the watch delivers after the follow of the status ended, because the tab left the window or its plugin declares another program status or none, is late, and the workbench drops it with the event `workbench.status.late` and shows no error, as for the activity statuses ([activity of a tab](activity.md#activity-of-a-tab)).

## Status

`core.grid` reports `program` for each tab of a content card, in `cards[].tabs[]` ([groups](groups.md#model)): the value of the status of the tab, `{state, pid, app}` with the state, the process id and the program name of the tab, or `null` when the tab has no program state. The member has the same meaning in both workbenches. A plugin reads the program state of the tabs of any plugin from `core.grid`, which is a core status, so a view needs no declaration to read it.

## Background sessions

A tab whose plugin declares `background` and whose surface is not mounted runs its program in a [background session](plugins.md#background-sessions), and no surface reports the declared status for it. The workbench then takes the program state of the tab from the event `program.state` that the sidecar of the session sends ([background session messages](persistent-services.md#background-session-messages)), and `core.grid` reports the last value as the `program` of the tab. The value has the form of the [value](#value), and the workbench checks it as it checks the value of the status: a value of another form gives the tab no program state and shows the text `<sidecar> reports program.state on tab <tab>: program value <value> is not null or an object with only the members state, pid and app, where state is one of idle, working, blocked, pid is a positive integer or null and app is a text of 1 to 64 characters or null`, with `<value>` written as in the [value](#value), through the error display path with the source `program <tab>`, which a later valid value or the end of the background session withdraws. The tab has the value `null` until the first event, and the value ends with the background session, when the surface of the tab mounts or the tab leaves the window; the status of the mounted surface is then the source.
