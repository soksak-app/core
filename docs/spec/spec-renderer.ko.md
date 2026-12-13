# Spec surface renderer

[English](spec-renderer.md)

이 명세는 workbench가 spec plugin의 surface를 그리는 방법을 정한다. spec plugin의 surface는 composition이 `{"kind": "spec"}`이고, 그 내용은 plugin이 데이터로 선언한 vocabulary kind의 tree다. workbench는 그 tree를 자기 renderer로, workbench를 그리는 것과 같은 generated component로 그린다([하나의 spec에서 만드는 component](host-parity.ko.md#하나의-spec에서-만드는-component)). web view, plugin code, plugin native code는 관여하지 않는다. plugin의 logic은 그 service에서 실행되고([service](plugins.ko.md#services)) renderer에는 state만 준다. state를 나르는 message는 spec surface protocol의 것이고, 이 문서는 renderer가 그 값으로 하는 일을 정한다. mygo와 gpuikit workbench가 먼저 구현하고 page workbench가 뒤따른다.

## Shadow tree

mount된 각 spec surface는 shadow tree 하나를 가진다. 그것은 surface spec, plugin UI protocol(`plugin-ui.ko.md`)의 surface state(`revision`, `state`, `lists`, `inert`), 로컬 입력 상태, 그린 tree다. 그린 tree는 spec, surface state, 로컬 입력 상태의 순수 함수다. 같은 세 값은 재시작, 다시 읽기, 복원 뒤에도 같은 tree를 그린다.

- renderer는 surface에 온 service의 message를 다음 host frame까지 들고 있다가, 도착한 순서대로 protocol의 reader로 적용하며, reader가 각 message의 reply를 준다. message가 몇 개든 renderer는 그 frame에 tree를 한 번 만든다.
- renderer는 두 tree를 diff하지 않는다. row는 적용을 거쳐도 그 key를 유지하므로 host는 그 key의 element를 유지한다.

## Node 해석

node는 그려지기 전에 state에 대해 해석된다.

- `/`로 시작하는 문자열 prop 값은 `state`를 가리키는 JSON Pointer이고, `item:/`로 시작하면 list의 현재 row의 `value`를 가리키는 pointer다. 아무것도 가리키지 않는 pointer는 값이 없다. 객체 `{"text": "..."}`는 그 글자 그대로다. 그 밖의 값은 literal이다.
- `when`은 그 test가 성립하는 동안만 node를 남기고, `Switch`는 `on` 값의 글자인 case를 그리며, 값은 state, row, literal 글자, `format`을 읽는다. 모두 [surface spec](plugin-ui.ko.md#surface-스펙)이 정한 대로다. renderer는 node에 다른 member가 있거나, `when`이 test 하나가 아니거나, `format`이 없는 값을 부르거나 짝 없는 중괄호를 가진 spec을 그 절의 글자로 surface가 mount될 때 거부한다.
- `Switch`는 `on`의 값이 이름 붙인 case를 그리고, 없으면 `default`를, 그것도 없으면 아무것도 그리지 않는다.
- 그릴 때 값이 배열이나 객체인 `format`은 그 절의 글자로 한 번 보고되고, format은 마지막 글자를 유지한다.
- event slot의 params도 node를 그릴 때 같은 방식으로 해석된다.

## Dispatcher

dispatcher는 해석된 각 node를 그 kind의 generated component, 곧 workbench가 그리는 code로 그린다. kind는 두 출처 중 하나가 dispatcher에 등록한다. 앱의 generated code(core kind와 번들 plugin의 kind), 또는 실행 중 설치된 plugin이면 plan interpreter다. 두 출처는 dispatcher에 같은 해석된 node를 주므로, kind는 어느 출처에서든 같게 그려진다. 어느 출처도 등록하지 않은 kind는 아무것도 그리지 않는다. dispatcher는 그것을 surface의 gap으로 기록하고 error `ui <surface>: kind <kind> has no component in <host>`를 kind마다 한 번 보고하며, surface는 다른 node를 계속 그린다. 어떤 workbench도 kind를 손으로 그리지 않는다. node가 빠뜨린 prop은 spec에 있는 component param의 default를 읽는다. 예를 들어 status bar의 윗선은 theme 길이 `bw`를, status button의 색은 token `fg2`를 읽는다. default가 없는 param은 flag(false), element, row의 item, optional param을 빼면 필수다. mount는 그것을 빠뜨린 node를 JSON pointer와 함께 `ui <surface>: node <kind> at <pointer> misses the prop <name>`로 거부하고, 어떤 reader도 값을 대신 채우지 않는다. color prop은 theme token을 가리킨다. mount는 token이 아닌 literal을 `ui <surface>: color <token> at <pointer> is no theme token`으로 거부하고, state나 row에서 읽은 token이 token이 아니면 apply를 같은 글과 reason `shape`로 거부하므로 surface는 마지막 tree를 지킨다. 모르는 token 대신 쓰이는 색은 없다. generator는 각 kind의 필수 prop과 color prop을 그 drawer와 함께 쓴다.

## View 없는 seat

spec surface에는 view가 없다. window가 tab, layer, tab overlay, section의 seat에 그 seat의 frame으로 tree를 직접 그린다. 어떤 host도 보이든 숨겨지든 spec surface를 `syncSurfaces`로 받지 않으므로, 어떤 host도 그 surface의 view를 만들거나 놓거나 붙잡거나 올리지 않는다. window는 seat를 잡을 때 surface를 mount하고 seat가 끝날 때 unmount한다. spec tab의 보이는 layer는 window가 다른 부분을 그리듯 layer의 frame에, card 위에, layer의 raise 순서대로 그린다. 이 layer는 그 card의 [최상위 층](native-surfaces.ko.md#최상위-층) 부분이므로 card의 native view 위에 놓이고 그 frame이 layer의 item이 된다. dialog surface가 덮는 동안에는 selection layer처럼 기본 층에 남는다.

## Spec surface의 element

renderer는 surface spec이 선언한 element 이름(`expose`)을 surface가 mount될 때 그 surface에 등록하고 unmount될 때 지운다. service는 아무것도 등록하지 않는다([service](plugins.ko.md#services)). Node 이름은 `expose`다. Generated kind가 이름 있는 part를 그리면 `<expose>.<suffix>` 이름도 그 surface에 등록한다. Generator는 모든 host가 공유하는 한 표를 component spec의 element param과 part에서 만든다.

| Kind | Part suffix |
| --- | --- |
| `Select` | `current`, `option` |
| `ChoiceGroup`, `noticeFilter`, `settingsBrowseCategory`, `controlsSegmented` | `choice` |
| `controlsSelect` | `current`, `option` |
| `TextArea` | node에 `suggest`가 있을 때만 `suggest` |

Spec surface의 element는 그 event slot의 선언된 command를 해석된 params로 command registry를 통해 실행한다. window snapshot은 spec surface의 element를 surface마다 한 group으로, 그려진 element만 나열한다. list의 window 밖 row는 item이 없다.

## 로컬 입력

field kind(`TextArea`, `controlsTextInput`처럼 `parts`가 `field`인 component)의 node는 host 자체의 글자 widget이다. 그래서 조합, 선택, 클립보드, 되돌리기는 설정 field처럼 host에 남는다. widget의 draft는 shadow tree 안에 surface, element 이름, row key로 있고, state 적용은 그것을 유지한다. draft는 node의 `commit {command, valueName, on}`으로만 plugin에 보내진다. `on`에 `enter`가 있으면 Enter가 commit하고, `blur`가 있으면 focus를 잃을 때 commit하며, 입력기 조합 중의 Enter는 아무것도 commit하지 않는다. `valueName`이 없으면 draft는 `value` 아래로 가고, `on`이 없으면 `enter`와 `blur`에서 commit한다. commit은 slot의 params와 `valueName` 아래의 draft로 command를 실행하고, 요청은 tree의 event처럼 그린 revision을 담으며(`plugin-ui.ko.md`), Enter는 draft를 보낸다. command가 성공하면 field는 빈다. `blur`와 글이 바뀔 때마다인 `input`의 commit은 draft를 남긴다. draft를 읽은 `press`나 `select`(`plugin-ui.ko.md`)는 command가 성공하면 그 draft를 지운다. 글 prop(`now`)이 있는 field는 그 값을 보인다. prop의 새 값은 field가 글을 받거나 보낸 뒤 사람이 친 것이 없을 때만 글을 바꾸고, commit은 그 글을 지우지 않으며, focus를 잃을 때는 사람이 바꾼 글만 commit한다. 공유 case는 `docs/spec/cases/spec-events.json`이다.

## Generic kind

Generic kind는 모든 host에서 family `generic`(`docs/spec/components/generic.json`)의 generated component가 그리고, plugin kit은 kind 이름의 함수(`@soksak/plugin-api/ui-kinds`)로 각 kind를 만듭니다. 공유 case는 `docs/spec/cases/spec-kinds.json`입니다. `Card`(props `tone`, `color`), `Avatar`(`text`), `Text`(`text`, `size`, `tone`, `weight`, `mono`, `wrap`, `onAccent`), `Divider`(`label`), `ElapsedText`(`start`, `prefix`, `form`, `lang`, `tone`, `onAccent`), `ChoiceGroup`(`options`, member `select`), `Button`(`label`, `tone`, `disabled`, member `press`), `Select`(`options`, `now`, `disabled`, `shrink`, member `select`), `TextArea`(`hint`, `rows`, `maxRows`, `disabled`, member `commit`, `suggest`, `autoFocus`), `Column`(`align`, `scroll`, `fill`), `RichText`(`blocks`, `onAccent`), `Row`(`wrap`), `List`(`layout`, member `id`, `item`, `virtual`, `stick`)는 element를 그립니다. `Each`(`items`, `key`, member `item`)는 배열의 원소마다 그 원소를 row `item:`으로 하여 item으로 한 번씩 해석되고, 자기 element는 그리지 않습니다. prop `key`는 그 원소 아래 node의 row key이며 행의 element를 이것으로 가리킵니다(글이 아닌 값은 빈 key입니다). 없으면 담는 쪽의 row key를 그대로 씁니다. kind가 정하지 않은 prop 값은 그 prop의 기본값으로 그립니다. `rows`가 있는 `TextArea`는 draft와 `hint`를 자기 폭에서 줄바꿈하고, 줄바꿈한 draft의 줄 수만큼, draft가 비었으면 줄바꿈한 hint의 줄 수만큼 높으며 `rows`부터 `maxRows`까지 자라고 그 뒤로는 스크롤한다. 그래서 rows보다 긴 hint도 어느 폭에서나 전부 보이고, 첫 입력에서 draft가 그 자리를 차지한다(F2150.1). `wrap`이 있는 `Row`는 자식을 자기 폭에서 여러 줄로 나눈다. components spec의 row modifier `flow` `wrap`이다. `shrink`가 있는 `Select`는 그 줄의 남은 폭에 최소 폭 없이 양보하며(row modifier `shrink` `width`) 고른 글은 말줄임표로 끝난다. `Badge`와 `Button`은 자기 폭을 지켜 잘리지 않고, `Text`는 줄보다 길면 말줄임표로 끝난다. 그래서 select, Badge, 버튼으로 된 머리줄은 어느 폭에서나 버튼을 온전히 지킨다(F2150.2). page는 field를 placeholder에 맞추고(`genericTextAreaFit`), mygo는 빈 text area에 줄바꿈한 hint의 줄 수를 주며(`fitHint`), gpuikit은 gpui-base의 여러 줄 Textarea를 그리고 빈 input 위 한 칸에 줄바꿈한 hint를 그린다.

`Card`는 children을 쌓는 테두리와 padding이 있는 상자입니다. `tone` `end`는 accent 채움을 쓰고 아래 node에 context `accent`를 주며, `warn`은 warn 테두리, `answering`은 accent 테두리, `none`은 점선 테두리를 그리고, 다른 tone은 기본 상자를 그립니다. member palette 번호 0부터 5인 `color`는 theme token `member-<k>` 위에 그 hue(rail, ok, focus, fail, warn, no)의 테두리로 서고, tone `end`가 그 위에 그립니다. `member-<k>`는 card 위에 acc-soft의 alpha로 놓은 hue이고(`scripts/generate-member-palette.mjs`), 그 위의 fg 대비는 4.5:1 이상입니다. accent 위 `RichText`의 code는 alpha step alpha-2의 acc-fg입니다. context `accent` 아래에 있거나 prop `onAccent`가 켜진 `Text`, `ElapsedText`, `RichText`는 accent 위의 글자색을 씁니다. `Divider`는 label을 두 선 사이에 그리고, label이 비면 선 하나를 그립니다. `ElapsedText`는 prefix와 `start` 이후의 시간(`5s`, `1m 5s`, `1h 2m`)을 그리고, start가 null이면 prefix만 그립니다. `form`이 `time`이면 첫 한 시간은 그 시간을, 그 뒤로는 room이 line의 시각을 보이듯(C199) system의 local time으로 `start`의 시각을 그립니다: 그리는 날이면 `HH:mm`, 같은 해의 다른 날이면 그 앞에 날짜(`Dec 7 23:59`, `12월 7일 23:59`), 다른 해이면 연도까지(`Jan 2, 2025 08:00`, `2025년 1월 2일 08:00`)입니다. `lang`이 `ko`이면 한국어, 아니면 영어입니다. 다음 변화는 그날의 시각이면 다음 local 자정, 그해의 날짜이면 다음 새해입니다. Host는 node를 그릴 때 frame clock을 읽고 label이 다음에 바뀌는 때에 다음 frame을 요청합니다. host의 timer 하나(모든 host에서 window마다; gpuikit의 top layer는 따로 window입니다)가 그린 label이 가장 먼저 바뀌는 때에 걸리고, start가 있는 elapsed text를 그리지 않은 frame은 그 timer를 멈춥니다. 어떤 node도 timer를 갖지 않고, service의 patch로 다시 그리지 않습니다. `select`와 `press`는 고른 값을 slot의 `valueName`(기본 `value`) 아래에 넣습니다. `TextArea`의 제안 목록은 caret 앞 단어가 `@`로 시작하는 동안 보입니다. 목록 `list`의 row 중 `name`이 단어의 나머지로 시작하는 것(대소문자 무시)을 `item`으로 그립니다. caret과 window 시작 가장자리 사이에 들어가면 caret 위에, 아니면 아래가 더 넓을 때 아래에, 그 밖에는 위에 둡니다. window와의 여백은 0입니다. 목록의 각 row는 text widget의 element `<expose>.suggest`이고 item은 그 row key입니다. surface는 suggest가 있는 text widget에 이 이름을 선언하고, 그 element를 누르면 그 row를 고릅니다. `stick: "end"`인 `List`는 view가 끝에 있는 동안 목록이 늘어나도 view를 끝에 둡니다. `List`는 window의 각 row를 generated component의 row box(`genericListRow`)에 담아 list box(`genericList`, layout `grid`는 row를 줄로 감쌉니다) 안에 그리고, 이를 자리를 채우고 scroll 위치를 지니는 scroll box(`genericListScroll`) 안에 둡니다. window 앞뒤 row의 공간은 지난 draw가 잰 row 높이(그린 높이를 그린 row 수로 나눈 값)의 box입니다. Host는 draw마다 지난 draw의 scroll로 list의 view를 잽니다(공유 case의 `List.view`). 처음 보이는 row는 offset의 row이고 보이는 row는 viewport를 채우는 row이며, row 높이를 아직 모르면 그린 row입니다. Host는 그 view를 알리고, service의 `ui.scroll`을 가져가며, 그렇지 않으면 view가 끝에 있던 `stick: "end"` list를 끝에 둡니다. draw가 빠뜨린 list는 view를 잊으므로 다음 draw가 다시 알립니다.

`RichText`는 `blocks`를 그립니다. 각 block은 `{block, runs}`이고, paragraph(`block`이 없거나 `paragraph`), bullet 뒤의 list item(`item`), 공백을 지키는 mono font의 code block(`code`)입니다. run은 `{text, bold, italic, code, mention, href}`이고 markup이 아닌 text로 그립니다. `href`가 `https://`, `http://`, `mailto:`로 시작하는 run은 그 주소를 여는 link이고, 다른 주소의 run은 보통 run입니다. object가 아닌 block과 run은 빼고 그립니다.

## Context

kind는 prop 하나가 어떤 값인 동안 그 아래 node에 context를 줄 수 있습니다. tone `end`인 `Card`가 accent 채움 위의 run에 `accent`를 주는 것이 그 예입니다. renderer가 tree를 해석한 뒤 각 node는 자기를 담은 node들의 context를 가집니다. context를 이름으로 가진 kind의 flag는 자기 prop으로, 또는 그 context를 주는 상위 node로 켜집니다. 그래서 tone `end`인 card 아래의 `RichText`는 prop 없이도 `onAccent`의 색(text, mention, link에 accent 위의 글자색)을 씁니다. kind가 주는 context는 component spec의 `provides`(`{param, value, context}`)이고, 모든 host가 generated drawer에서 읽습니다.

## Windowed list

`id`가 있는 모든 `List`는 windowed다. 짧은 list와 긴 list에 mechanism은 하나다. surface state는 list마다 window `{length, from, rows}` 하나를 가지고, 각 row `{key, value}`는 list의 `item`으로 그려지며 그 key가 row key다. renderer는 보이는 row 둘레의 window를 그린다. host가 처음 보이는 row와 보이는 row 수를 알리면, window는 보이는 row와 양쪽에 한 화면씩의 overscan이며, 길이 안이고 최대 512 row다. 마지막 화면 너머의 처음 보이는 row는 마지막 화면의 첫 row로 본다. host가 보기를 알리기 전에는 renderer는 들고 있는 window를 그린다. surface state가 갖지 않은 window의 row는 추정 높이의 빈 row로 그리며 spinner도 timer도 없다. 들고 있는 row가 window를 덮지 않으면 renderer는 `ui.rows`로 service에 그 window를 한 번 요청하고, 그 list의 reply가 적용된 뒤에만 다시 요청한다. renderer는 list마다 최근 요청 하나만 유지하고, `from`과 row 수가 그것과 다른 reply는, list 끝의 더 짧은 꼬리를 빼고, reader에 주기 전에 `stale`로 답한다.

## 한도와 부하

한도는 protocol의 것이다(`plugin-ui.json`). reader는 state byte, patch op, window row 한도를 넘는 message를 거부하고, renderer는 tree의 node가 한도 `nodes`보다 많은 frame을 거부한다: `ui <surface>: <n> nodes exceed the cap 5000`. 그러면 renderer는 reader가 message마다 돌려준 undo로 그 frame의 message를 역순으로 되돌려 frame 이전의 surface state와 tree를 유지하고, 그 frame의 각 message에 그 거부로 답한다. 각 거부는 `core.ui.load`에 한도 이름으로, reader의 다른 거부는 `shape`, `revision`, `op`로 세며, plugin마다 받은 message, 적용한 message, 그린 node, state byte와 함께 보인다. 받아들인 frame에서 적용한 각 message는 현재 revision으로 `workbench.ui.applied`를, 그린 revision이 처음 표시된 frame은 `workbench.ui.presented`를, inert surface에서 받은 press나 commit은 `workbench.ui.inert`를 기록한다(`events.json`).

## Service 종료

plugin의 service가 끝나면 그 surface의 tree는 그려진 채로 inert가 된다. 어떤 element도 command를 실행하지 않고, commit은 아무것도 실행하지 않으며, 그린 모든 node가 inert로 표시되어 그 element는 window snapshot에서 `inert: true`를 보고한다. error 표시는 `the service of <plugin> ended; its screens wait for it to start again`을 위치 `ui <plugin>`으로 보여 준다. tree는 다음에 적용되는 `ui.state`로 다시 살아난다.

## Page workbench

wailsv3와 tauriv2 workbench는 spec surface를 workbench 문서 안, 그 tab이나 section의 slot에 그린다. slot에는 native view가 없다. page가 mygo, gpuikit와 다른 점은 다음과 같다:

- spec은 mount할 때 page가 제공하는 plugin release의 주소, 곧 plugin module과 같은 곳에서 읽는다.
- host frame은 문서의 다음 animation frame이다. surface의 message는 그 frame을 기다리고, page에는 표시된 frame의 callback이 없으므로 `workbench.ui.presented`는 revision을 그린 frame 다음의 animation frame에서 기록한다.
- page는 tree를 생성된 factory(`spec-kinds.js`)의 element로 그리고, 적용된 frame마다 surface의 tree 전체를 다시 그리며 두 tree를 비교하지 않는다. focus를 가진 element는 element 이름과 row key로 다시 focus되므로, key가 있는 row는 적용 사이에 focus를 유지한다.
- element의 press는 page의 command registry를 거쳐 plugin의 service에서 그 event를 실행하고, 요청에 `ui {surface, revision}`을 싣는다. service의 view process가 끝나면 surface는 inert가 된다.

## 워크벤치의 region

워크벤치의 region은 plugin 없는 surface spec인 `docs/spec/regions/<region>.json`에서 이 renderer가 그린다(F2190). host는 region에 JSON 값 하나인 state를 주고, 값이 바뀌면 다시 그린다. root와 친 글과 focus는 남는다. `press`, `select`, `commit`은 slot의 params로 core의 명령 registry에서 command를 실행한다. region의 element는 core의 element다. spec surface의 어떤 group에도 없고, region은 `core.ui.load`의 항목이 아니다. page에서 이벤트의 element는 자기 command와 slot의 params를 이름으로 가지며, 친 글은 넣지 않는다. region은 자기 자리의 폭과 내용의 높이를 가지며, 워크벤치가 높이가 정해진 자리를 주면 그 높이를 가진다. `docs/spec/a2ui/<region>.json`에 source가 있는 region은 A2UI 1.0과 `docs/spec/a2ui/catalog.json`의 component로 쓰고, 그 tree는 생성된다. build가 source를 변환하며(`scripts/a2ui-region.mjs`), host는 A2UI를 읽지 않고, tree가 나타낼 수 없는 source는 거부된다. 반복은 행의 key를 `@metadata.extensions.soksak_key`에 적는다. `scripts/generate-regions.mjs`가 page와 mygo의 tree를 쓰고, gpuikit은 build에서 `docs/spec`의 파일을 넣는다. 공유 case는 `docs/spec/cases/regions`이다.
