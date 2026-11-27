# Texts and languages

[English](texts.md)

이 제안은 core와 plugin의 모든 보이는 text가 settings가 고른 language로, 선언된 text catalog에서 나오는 방법을 정한다(F1309). 승인된 내용이 specification에 들어가면 제거한다.

## Problem

설정 `language`를 따르는 것은 application menu뿐이다. host가 `titleOf(language, ko, en, ja)`로 language마다 title을 고른다. 그 밖의 보이는 text는 모두 source code의 한국어 literal(web workbench module 34개, mygo workbench file 42개, host file 4개)이거나, 선언 안의 language key 없는 한국어 값(`packages/workbench/workbench.json`, `exposure.json`과 그 사본, `plugin.json`의 label)이다. 한국어가 아닌 language를 고르면 menu만 바뀌고 나머지 application은 한국어로 남으며, web host와 mygo host는 같은 text를 각자 따로 가진다.

## Rule

- component는 text id와 그 parameter로만 text를 그린다. page, component, 선언은 보이는 text literal을 갖지 않는다. project 이름, path, plugin 이름, program 출력처럼 data인 값은 parameter나 data field이고 catalog text가 아니다.
- 설정 `language`가 language를 고른다. `auto`는 system 선호 language의 main tag가 catalog language에 있으면 그것이고, 없으면 `defaultLanguage`다. 다른 값은 catalog language 하나를 가리킨다. host마다 하나인 resolver가 text id, parameter, 고른 language로 text를 만든다. application menu도 같은 catalog를 읽고, language별 인자를 받는 `titleOf`는 제거한다.
- status `core.language`는 고른 language를 가진다. 설정이 바뀌면 이를 발행하고, 모든 view는 그 change event로 다시 그린다.
- catalog에 어떤 language의 text가 없거나, text가 이름 짓지 않은 parameter가 있거나, 어떤 catalog도 선언하지 않은 text id가 있으면 선언 검사와 load에서 오류다. text를 다른 language나 id로 바꾸어 보이지 않는다.

## Catalog format

core catalog는 `packages/workbench/texts.json`이다. host library 안의 사본은 `workbench.json`처럼 `make check-exposure`가 검사한다.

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

- `languages`는 catalog language 목록이고, `menuLanguages`와 같은 목록이다. `menuLanguages`는 `workbench.json`에서 제거하고 `defaultLanguage`는 남는다.
- text id는 `<owner>.<name>[.<name>...]`이고 각 부분은 `[a-z0-9-]`다. core text의 owner는 `core`, plugin text의 owner는 plugin id다.
- 값은 string이거나 plural object다. `plural`은 숫자 parameter의 이름이고, 나머지 member는 그 language의 CLDR plural category이며 `other`는 항상 있다. 각 language는 자기 CLDR category만 쓴다.
- placeholder는 `[a-z][a-zA-Z0-9]*` 형식의 `{name}`이다. 한 text의 모든 language는 같은 placeholder 집합을 쓴다. literal 중괄호는 허용하지 않는다.
- 선언은 보이는 값 대신 text id를 쓴다. `workbench.json`, `exposure.json`, `plugin.json`의 `label`, `description`, `placeholder`, `title`, caption member는 text id를 가진다. schema가 그런 member를 하나씩 밝힌다.

## Plugins

- `plugin.json`은 core catalog의 `texts`와 같은 모양으로 `texts`를 선언한다. id의 owner는 plugin id이고, 선언 member는 그 id로 text를 가리킨다.
- plugin은 core catalog의 모든 language를 제공한다. 하나라도 빠진 plugin은 그것만 거부되고, 오류는 plugin, text id, language를 밝힌다. core와 다른 plugin은 시작한다.
- plugin page는 `core.language`에서 고른 language를 읽고, plugin API가 주는 core와 같은 resolver로 자기 text를 만든다.

## Checks

- `make check-texts`: catalog 모양, 모든 language의 같은 placeholder 집합, 각 plural의 CLDR category, 참조된 모든 id의 선언, 선언된 모든 id의 참조를 검사한다.
- source 검사는 `packages/`의 source file 중 catalog 밖에 한글이나 가나 literal이 있으면 실패한다. test, fixture, 문서는 검사 대상이 아니다.
- window check는 catalog language마다 화면 하나를 실행한다.

## Libraries

- 숫자의 plural category는 `Intl.PluralRules`(web), `golang.org/x/text/feature/plural`(Go), `intl_pluralrules`(Rust)에서 얻는다.
- specification을 바꾸기 전에 adversarial review가 정할 남은 결정: 값 형식을 위의 형식으로 할지, maintained library를 쓰는 ICU MessageFormat이나 Fluent로 할지. 후보마다 JavaScript, Go, Rust에 같은 결과를 내는 maintained reader가 있어야 하고, review는 확인한 reader와 그 결과를 기록한다.

## Order

1. adversarial review가 값 형식을 정하고, text id, text catalog, selected language라는 용어를 kit term list에 넣는다.
2. specification이 rule, catalog, plugin member를 밝히고, `texts.json`, host별 resolver, `core.language`, 검사를 추가한다.
3. component가 text id를 받는다. 각 page는 literal을 catalog로 옮기고, object 하나마다 commit 하나다. 선언은 text id를 쓴다.
4. soksak repository의 plugin들이 자기 text를 `texts`로 옮긴다.
