# 프로그램 상태

[English](program-state.md)

탭의 프로그램 상태는 탭을 열지 않고도, 탭의 표면이 실행하는 프로그램이 유휴인지, 일하는 중인지, 사람을 기다리는지를 사람과 애플리케이션의 plugin들에게 알린다. agent CLI처럼 탭에서 프로그램을 실행하는 plugin은 자기 status 중 어느 것이 그 상태를 담는지 선언하고, 각 창은 그 status를 자기 project의 각 탭에서 따라가며 `core.grid`에 보고한다. core는 plugin의 이름을 쓰지 않는다.

프로그램 상태는 탭의 activity([activity](activity.ko.md))와 별개다. activity는 core가 그리는 icon을 위해 유도하는 표시 단계다. 그 값에는 프로그램의 상태가 아닌 `failed`가 있고, 각 holder마다 가장 높은 값을 고르므로 card의 activity로는 어느 탭이 기다리는지 알 수 없다. 프로그램 상태는 자기만의 세 값을 가지며 탭마다 읽는다.

## 선언

`surface.program`이 있으면 plugin.json의 `exposes.status` 중 같은 plugin의 status 하나를 가리킨다([plugin.json](plugins.ko.md#pluginjson)). 그 status가 plugin 탭들의 프로그램 상태의 유일한 출처다. manifest 검사는 다음 글로 선언을 거부하며, `<plugin>`은 `plugin <id>`다:

| 발견 | 글 |
| --- | --- |
| 문자열이 아닌 `surface.program` | `<plugin>: surface program must be a status name` |
| `exposes.status`가 선언하지 않은 이름 | `<plugin>: surface program <name> must name a status declared in exposes` |
| 아래 schema가 아닌 status | `<plugin>: surface program <name> must have a schema of type object and null whose state is one of idle, working, blocked, whose pid is an integer or null and whose app is a string or null` |

status의 schema는 `type`이 `object`와 `null`을 담는 list이고, `required`가 `state`를 담는 list이며, `properties.state`가 `{type: "string", enum}`이고 그 `enum`이 `idle`, `working`, `blocked` 세 값만 담으며, `properties.pid`가 `{type}`이고 그 `type` list가 `integer`와 `null`을 담으며, `properties.app`이 `{type}`이고 그 `type` list가 `string`과 `null`을 담는다. 각 언어의 reader는 같은 조건을 검사하며, `docs/spec/cases/manifest-validation.json`의 공유 case가 그것을 정한다.

## 값

status의 값은 탭에 프로그램 상태가 없을 때 `null`이고, 그렇지 않으면 member가 `state`, `pid`, `app`뿐인 객체다:

| `state` | 뜻 |
| --- | --- |
| `idle` | 프로그램이 자기 prompt에서 쉬며 처리할 작업이나 대기 중인 질문이 없다 |
| `working` | 프로그램이 작업을 실행한다 |
| `blocked` | 프로그램이 승인이나 답처럼 사람을 기다린다 |

`pid`는 탭의 foreground 프로그램의 process id로, 양의 정수이거나 탭이 프로그램을 실행하지 않으면 `null`이다. schema 검사는 `pid`의 부호를 보지 않으며, 워크벤치는 양의 정수가 아닌 `pid`를 값 오류로 거부한다.

`app`은 plugin이 탭에서 알아본 프로그램의 이름으로, `claude-code`나 `codex`처럼 1자에서 64자의 글이거나, plugin이 이름을 정하지 않으면 `null`이다. view는 사람이 shell에서 시작한 프로그램처럼 선언된 program 없이 탭이 실행하는 프로그램의 이름으로 그것을 보인다.

`null`도 아니고 member가 `state`(세 값 중 하나), `pid`(양의 정수 또는 `null`), `app`(1자에서 64자의 글 또는 `null`)뿐인 객체가 아닌 값은 plugin의 오류다. 그 탭은 프로그램 상태가 없고, 워크벤치는 창의 오류 banner에 오류 표시 경로로 `<plugin> exposes <status> on tab <tab>: program value <value> is not null or an object with only the members state, pid and app, where state is one of idle, working, blocked, pid is a positive integer or null and app is a text of 1 to 64 characters or null` 글을 원인 `program <tab>`과 함께 보인다. `<value>`는 각 객체의 member를 모든 단계에서 이름의 code point 순서로 두고 각 숫자와 각 글을 [값 글의 형식](#값-글의-형식)대로 쓴 값의 JSON 글이다. status가 다시 올바른 값을 보고하거나 탭이 창을 떠나면 오류가 사라진다. `docs/spec/cases/program-values.json`의 공유 case가 각 워크벤치가 값에서 얻는 프로그램 상태와 각 거부의 글을 정한다.

글이 member를 받은 순서가 아니라 이름으로 두는 것은 JSON이 member의 순서에 뜻을 주지 않기 때문이다: RFC 8259 section 1은 object를 순서 없는 name/value pair의 모음으로 정의하고, section 4는 parser마다 member의 순서를 보이는지가 다르며 그 순서에 동작이 기대지 않는 구현만 상호 운용된다고 밝히고, ECMA-404 section 6은 name/value pair의 순서에 의미를 두지 않는다. 받은 순서를 따르는 글은 각 워크벤치의 parser에 기댄다. 예를 들어 mygo의 Go decoder는 member의 순서를 남기지 않는다. code point 순서는 native 워크벤치들의 JSON library가 쓰는 순서다: Go `encoding/json`은 map의 key를 byte 순서로 정렬해 쓰고, serde_json `Value::sort_all_objects`는 member를 `str`의 순서로 두며, UTF-8 글의 byte 순서는 그 code point 순서다. 이름을 UTF-16 code unit으로 비교하는 RFC 8785의 순서는 택하지 않는다: 두 library 모두 그것을 쓰지 않고, 그것은 U+FFFF보다 큰 문자를 가진 이름에서만 code point 순서와 다르다.

terminal plugin과 terminal sidecar는 mount된 tab, background session, 소유 세션 모두에 같은 한 규칙인 [프로그램 상태 값](terminal-state.ko.md#프로그램-상태-값)으로 program의 record에서 값을 얻는다.

### 값 글의 형식

값 글은 각 숫자를 ECMAScript `JSON.stringify`가 쓰는 대로 쓴다: 숫자가 나타내는 double을 ECMA-262 Number::toString의 형식, 곧 그 double을 되돌려 주는 가장 짧은 십진수로 쓰고, 정수는 소수 부분 없이, 10^21부터는 `1e+21`, 10^-6 미만은 `1.5e-7` 같은 지수 형식으로, 음의 0은 `0`으로 쓴다. 그래서 `2.0`은 `2`로 쓰고, 2^53보다 큰 정수는 가장 가까운 double로 쓴다. 글 안에서는 따옴표, reverse solidus, control 문자 U+0000부터 U+001F만 escape하고, 짧은 형식이 있는 것은 `\b`, `\t`, `\n`, `\f`, `\r`로, 나머지는 `\u`와 소문자 16진수 네 자리로 쓰며, `<`, `>`, `&`, U+2028, U+2029를 포함한 다른 모든 문자는 그대로 쓴다.

이 형식은 JavaScript가 쓰는 형식이므로 page는 자기 writer 없이 `JSON.stringify`로 쓰고, RFC 8785 section 3.2.2.2와 3.2.2.3이 한 값에 한 글인 canonical JSON 글의 string과 number에 정하는 형식이다. `<`, `>`, `&`와 U+2028, U+2029의 escape는 HTML이나 JavaScript source에 넣는 JSON 글을 위한 것이고, 오류의 글은 그런 글이 아니다. serde_json은 정수를 담은 f64를 `.0`과 함께, 음의 0을 `-0.0`으로, 2^53보다 큰 정수를 정확히 쓰므로, gpuikit는 각 숫자를 `ryu-js`의 Number::toString으로 쓴다. Go `encoding/json`은 float64를 이 형식으로 쓰지만 음의 0을 `-0`으로 쓰고, Encoder가 끄지 않으면 `<`, `>`, `&`를 escape하며, U+2028과 U+2029는 늘 escape한다. 그것을 남기는 option이 있는 `encoding/json/v2`는 Go toolchain의 실험이므로, mygo는 음의 0을 `0`으로, U+2028과 U+2029를 그대로 쓴다. `docs/spec/cases/program-values.json`의 공유 case가 이 숫자들을 가진 값과 이 문자들을 가진 글을 담는다.

## 따라가기

워크벤치는 자기 창 project들의 각 탭 표면에서 그 status를 표면의 watch로 따라간다. activity status를 따라가는 방식과 같다([탭의 activity](activity.ko.md#tab의-activity)). 표면이 status를 등록하지 않았으면 값은 `null`이다. 워크벤치는 timer로 요청하지 않으며, watch가 값을 전할 때마다 프로그램 상태를 다시 구한다. `surface.program`을 선언하지 않은 plugin의 탭은 값이 `null`이고, 탭의 watch는 탭과 함께 시작하고 끝난다. 탭이 창을 떠났거나 plugin이 다른 program status를 선언하거나 선언하지 않아서 status의 follow가 끝난 뒤에 watch가 전한 값은 late이다. 워크벤치는 activity status와 같이 그 값을 event `workbench.status.late`와 함께 버리고 error를 보이지 않는다([탭의 activity](activity.ko.md#tab의-activity)).

## 보고

`core.grid`는 내용 카드의 각 탭에 대해 `cards[].tabs[]`의 `program`을 보고한다([group](groups.ko.md#모델)). 값은 탭의 status 값과 같은 `{state, pid, app}`이거나, 탭에 프로그램 상태가 없으면 `null`이다. 두 워크벤치에서 이 member의 뜻은 같다. plugin은 core status인 `core.grid`에서 어느 plugin 탭의 프로그램 상태든 읽으며, view는 그것을 읽으려고 선언을 두지 않는다.

## Background sessions

plugin이 `background`를 선언하고 surface가 mount되지 않은 tab은 [background session](plugins.ko.md#background-sessions)에서 program을 실행하고, 그 tab의 선언된 status를 보고하는 surface가 없다. 이때 workbench는 session의 sidecar가 보내는 event `program.state`에서 tab의 프로그램 상태를 가져오고([background session messages](persistent-services.ko.md#background-session-messages)), `core.grid`는 마지막 값을 tab의 `program`으로 보고한다. 값은 [값](#값)의 형식이고, workbench는 status 값을 확인하는 것과 같이 확인한다. 다른 형식의 값이면 tab에 프로그램 상태가 없고, error display 경로로 source `program <tab>`과 함께 text `<sidecar> reports program.state on tab <tab>: program value <value> is not null or an object with only the members state, pid and app, where state is one of idle, working, blocked, pid is a positive integer or null and app is a text of 1 to 64 characters or null`을 보인다. `<value>`는 [값](#값)에서처럼 쓴다. 이후의 올바른 값이나 background session의 끝이 그 오류를 거둔다. 첫 event 전까지 tab의 값은 `null`이고, 값은 tab의 surface가 mount되거나 tab이 창을 떠나 background session이 끝날 때 함께 끝난다. 그 뒤에는 mount된 surface의 status가 source다.
