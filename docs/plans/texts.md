# Texts and languages

[한국어](texts.ko.md)

This proposal states how every visible text of core and of plugins comes from declared text catalogs in the language that the settings select (F1309). It is removed after its approved content is in the specifications.

## Problem

Only the application menu follows the setting `language`: the hosts pick a title per language with `titleOf(language, ko, en, ja)`. Every other visible text is a Korean literal in source code (34 web workbench modules, 42 mygo workbench files, 4 host files) or a Korean value without a language key in a declaration (`packages/workbench/workbench.json`, `exposure.json` and their copies, `plugin.json` labels). A language other than Korean changes the menu and leaves the rest of the application in Korean, and the web and mygo hosts each hold their own copy of the same texts.

## Rule

- A component draws a text only from a text id and its parameters. A page, a component or a declaration holds no visible text literal. A value that is data, such as a project name, a path, a plugin name or the output of a program, is a parameter or a data field and is never a catalog text.
- The setting `language` selects the language: `auto` is the main tag of the system preferred language when the catalog languages contain it, else `defaultLanguage`; another value names a catalog language. One resolver per host turns a text id, its parameters and the selected language into the text; the application menu reads the same catalog, and `titleOf` with its per-language arguments is removed.
- The status `core.language` holds the selected language. A change of the setting publishes it, and every view redraws from that change event.
- A text that a catalog lacks for a language, a parameter that a text does not name, or a text id that no catalog declares is an error at the declaration check and at load; no text is replaced by another language or by its id.

## Catalog format

The core catalog is `packages/workbench/texts.json`. Its copies in the host libraries are checked by `make check-exposure` like `workbench.json`.

```json
{
  "languages": ["ko", "en", "ja"],
  "texts": {
    "core.settings.saved-note": { "ko": "바꾼 값은 바로 저장된다", "en": "Changes are saved at once", "ja": "変更はすぐに保存される" },
    "core.sidebar.missing-note": {
      "ko": "{plugin} 플러그인이 없어 섹션 {count}개를 못 보여 준다",
      "en": { "plural": "count", "one": "{plugin} is missing, so 1 section cannot be shown", "other": "{plugin} is missing, so {count} sections cannot be shown" },
      "ja": "{plugin} プラグインがないため、セクション {count} 個を表示できない"
    }
  }
}
```

- `languages` lists the catalog languages, the same list as `menuLanguages`, which is removed from `workbench.json`; `defaultLanguage` stays there.
- A text id is `<owner>.<name>[.<name>...]`, each part of `[a-z0-9-]`. The owner of a core text is `core`; the owner of a plugin text is the plugin id.
- A value is a string, or a plural object: `plural` names the numeric parameter, and the other members are the CLDR plural categories of that language, `other` always present. Each language takes only its own CLDR categories.
- A placeholder is `{name}` of `[a-z][a-zA-Z0-9]*`. Every language of one text names the same placeholder set. A literal brace is not allowed.
- Declarations name text ids in place of visible values: a `label`, `description`, `placeholder`, `title` or caption member of `workbench.json`, `exposure.json` and `plugin.json` holds a text id. The schema states each such member.

## Plugins

- `plugin.json` declares `texts` in the same shape as the `texts` of the core catalog, with ids owned by the plugin id, and names its declared members by those ids.
- A plugin provides every language of the core catalog. A plugin that lacks one is refused alone with an error that names the plugin, the text id and the language; core and the other plugins start.
- A plugin page reads the selected language from `core.language` and resolves its own texts through the plugin API, which gives the same resolver that core uses.

## Checks

- `make check-texts`: the catalog shape, the same placeholder set in every language, the CLDR categories of each plural, every referenced id declared, every declared id referenced.
- A source check fails on a Hangul or kana literal in a source file of `packages/` outside the catalogs; tests, fixtures and documents are outside the check.
- The window checks run one screen per catalog language.

## Libraries

- The plural category of a number comes from `Intl.PluralRules` (web), `golang.org/x/text/feature/plural` (Go) and `intl_pluralrules` (Rust).
- Open decision for the adversarial review before the specification changes: whether the value format above, or ICU MessageFormat or Fluent through maintained libraries, is the format. Each candidate must have a maintained reader for JavaScript, Go and Rust with the same results; the review records the readers it checked and their results.

## Order

1. The adversarial review decides the value format; the terms text id, text catalog and selected language enter the kit term list.
2. The specification states the rule, the catalog and the plugin member; `texts.json`, the resolver of each host, `core.language` and the checks are added.
3. The components take text ids; each page moves its literals into the catalog, one object per commit; the declarations name text ids.
4. The plugins of the soksak repositories move their texts into their `texts`.
