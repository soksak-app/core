# 플러그인 UI 프로토콜

[English](plugin-ui.md)

*스펙 surface*는 플러그인이 선언한 트리를 호스트가 자기 렌더러로 그리는 플러그인 surface다. wailsv3와 tauriv2에서는 워크벤치 문서가, mygo에서는 `ui.*`가, gpuikit에서는 GPUI 요소가 그린다. 플러그인은 트리를 데이터(surface 스펙)로 갖고, 트리의 상태는 자기 [서비스](plugins.ko.md#services)에서 계산한다. 코어는 스펙 surface마다 현재 상태를 갖고 배치하고 그리며, 텍스트 입력, 스크롤, hover, 포커스를 로컬에서 처리한다. 코어에서는 플러그인 코드가 돌지 않고, 스펙 surface를 그리는 web view는 없다. 이 문서는 선언, 서비스와 코어 사이의 메시지, 그 리비전 규칙과 상한, 관측 가능한 부하를 정한다. 트리를 그리는 렌더러는 스펙 렌더러(`spec-renderer.ko.md`)가 정한다.

프로토콜의 값 집합은 하나이며, 어휘 버전과 상한은 `docs/spec/plugin-ui.json`에 있다. `@soksak/plugin-api`(`ui-protocol.js`), Go `sok`(`ui_protocol.go`), Rust `sok`(`ui_protocol.rs`)의 리더는 같은 값을 갖고, 각 테스트가 그 파일과 비교한다. 메시지의 공유 케이스는 `docs/spec/cases/plugin-ui-protocol.json`이다. 각 리더는 모든 케이스를 재생해서 같은 응답, 같은 surface 상태, 같은 거부 문구를 낸다.

모델의 이유: 플러그인은 그리기 코드를 호스트에 넣을 수 없다(코드 주입 없음, 다른 서명자의 네이티브 코드 없음). 그래서 호스트의 컴포넌트가 그리는 데이터를 보낸다. 무엇이 바뀌었는지는 플러그인이 알기 때문에, 코어가 트리를 비교하는 대신 플러그인이 변경을 보낸다. surface마다 web view를 두면 surface마다 프로세스가 하나씩 들지만, 스펙 surface는 그렇지 않다.

## 선언

`plugin.json`은 `ui`에 스펙 surface를 선언하고, 그중 하나를 `spec` 종류의 composition에서 이름으로 가리킨다.

```json
{
  "ui": {
    "vocabulary": "1.0",
    "components": "ui/components.json",
    "surfaces": {
      "room": { "spec": "ui/room.json", "state": { "maxBytes": 1048576 } },
      "list": { "spec": "ui/list.json" }
    }
  },
  "service": { "page": "service.html" },
  "surface": { "composition": { "kind": "spec", "ui": "room" } },
  "sections": [ { "id": "probe.list", "name": "List", "height": "fill", "composition": { "kind": "spec", "ui": "list" } } ]
}
```

- `ui`는 멤버 `vocabulary`, `surfaces`와 선택 멤버 `components`만 갖는 객체다: `plugin <id>: ui must be {vocabulary, surfaces, components?}`.
- `vocabulary`는 스펙을 쓸 때 기준으로 삼은 어휘 버전이며, 앞자리 0이 없는 두 십진 정수로 된 `<major>.<minor>` 텍스트다: `plugin <id>: ui vocabulary must be <major>.<minor>`. major가 코어와 다르거나 minor가 코어보다 높은 버전은 `plugin <id>: ui vocabulary <v> is not supported by core <w>`로 거부한다. 같은 major의 낮은 minor는 받는다. minor 버전은 종류와 prop을 더하기만 하고, major 버전은 그것들을 바꾸기 때문이다. 코어의 버전은 `plugin-ui.json`의 `vocabulary`다.
- `components`는 플러그인 릴리스 안의 `.json`으로 끝나는 경로이며, 플러그인 자체 합성 종류의 파일이다. 형식은 `docs/spec/components/<family>.json`과 같다: `plugin <id>: ui components must be a path inside the plugin release that ends in .json`.
- `surfaces`는 비어 있지 않은 객체이고 이름은 `^[a-z][a-z0-9-]{0,63}$`에 맞는다: `plugin <id>: ui surfaces must be a non-empty object`, `plugin <id>: ui surface name <name> must match ^[a-z][a-z0-9-]{0,63}$`. 각 항목은 `{spec, state?}`다: `plugin <id>: ui surface <name> must be {spec, state?}`. `spec`은 플러그인 릴리스 안의 `.json`으로 끝나는 경로다: `plugin <id>: ui surface <name> spec must be a path inside the plugin release that ends in .json`. `state`는 `{maxBytes?}`다: `plugin <id>: ui surface <name> state must be {maxBytes?}`. `maxBytes`는 상한 `stateBytes`를 넘지 않는 양의 정수다: `plugin <id>: ui surface <name> state maxBytes must be a positive integer up to <cap>`.
- `spec` 종류의 composition은 `{kind: "spec", ui}`이고 그 밖의 멤버는 없다: `plugin <id> <where> composition: spec composition must be {kind, ui}`. `<where>`는 `view` composition과 같은 composition의 자리다(`surface`, `section <id>`, `tab overlay <id>`). `ui`는 `ui.surfaces`의 항목을 가리킨다: `plugin <id> <where> composition: ui <name> is not a surface of ui.surfaces`. 다른 종류는 `plugin <id> <where> composition: composition kind must be view or spec`으로 거부한다. 1단계에서 스펙 composition은 `page`, `regions`, `overlays`를 갖지 않는다. 스펙 트리 안의 영역은 스펙 렌더러(`spec-renderer.ko.md`)의 `region` 노드다. 대화상자는 창의 top layer가 스펙 대화상자를 그릴 때까지 view로 남는다.
- 스펙 composition을 가진 플러그인은 `service`를 선언한다. surface의 로직이 거기서 돌기 때문이다: `plugin <id>: a spec composition requires a service`. `ui`를 가진 플러그인은 각 surface를 composition 하나 이상에서 가리킨다: `plugin <id>: ui surface <name> is named by no composition`. 스펙 composition을 가진 플러그인은 `ui`를 선언한다: `plugin <id>: a spec composition requires ui`.
- 설치기는 선언된 파일이 없는 릴리스를 페이지가 없을 때처럼 `plugin.json: ui spec <path> is not in the release`와 `plugin.json: ui components <path> is not in the release`로 거부한다.

`@soksak/plugin-api`, Go `sok`, Rust `sok`의 리더는 위의 각 경우를 같은 문구로 거부한다. 그 행은 `docs/spec/cases/manifest-validation.json`에 있다. 리더가 검사하는 순서는 `ui` 멤버, `vocabulary`, `components`, 정렬 순서의 surface들, 기존 composition 검사 순서의 composition들(스펙 composition의 `ui`는 `ui`가 선언됐을 때만 `ui.surfaces`와 대조한다), 마지막으로 교차 검사 `requires ui`, `requires a service`, `named by no composition`(surface는 정렬 순서) 순서다.

## surface 스펙

surface 스펙(`ui/<surface>.json`)은 노드 하나다. 노드는 `kind`와 다음 선택 멤버만 갖는 객체다. `props`(그 종류의 prop 객체), `children`(노드 배열), `id`(`List`의 목록 이름), `item`(`List`의 각 행에 그리는 노드), `on`, `cases`, `default`(`Switch`의 멤버), `when`, `expose`, `press`, `commit`, `select`, `region`, `virtual`, `stick`, `suggest`, `keys`, `autoFocus`, `slot`. 렌더러는 다른 멤버를 `ui <surface>: node at <path> has no member <name>`으로 거부한다. `<path>`는 스펙 안 노드의 JSON 포인터다.

*값*(prop, 이벤트 슬롯의 param, 검사의 피연산자, format의 값)은 다음 중 하나다.

| 값 | 읽는 것 |
| --- | --- |
| `/`로 시작하는 텍스트 | 그 JSON 포인터의 surface 상태. 값이 없으면 `null`을 읽는다 |
| `item:/`로 시작하는 텍스트 | 가장 가까운 `List`나 `Each`의 현재 행 값에서 그 포인터(`item:`에 빈 포인터가 이어지면 값 전체를 읽는다) |
| `{"text": "<text>"}` | 슬롯으로 읽힐 텍스트를 위한 리터럴 텍스트 |
| `{"format": "<template>", "values": {"<name>": <value>}}` | 템플릿의 각 `{name}`을 그 값의 텍스트로 바꾼 텍스트 |
| 그 밖의 JSON 값 | 그 자체 |

`format`: `{{`와 `}}`는 중괄호 하나를 쓴다. 이름이 `values`의 멤버가 아닌 `{name}`은 `ui <surface>: format at <path> names no value <name>`으로, 짝 없는 중괄호는 `ui <surface>: format at <path> has an unclosed brace`로 거부한다. 값의 텍스트는 텍스트 자체, 같은 수로 다시 읽히는 가장 짧은 형태의 수(JSON이 쓰는 형태), `true`나 `false`, `null`이면 빈 텍스트다. 수는 JSON.parse가 읽는 IEEE 배정밀도다. 그래서 `-0`은 `0`, `0.000001`은 `0.000001`이고, 2^53을 넘는 정수는 가장 가까운 배정밀도 수로 쓴다. 배열이나 객체는 그릴 때 `ui <surface>: format at <path> value <name> is not a text, number, boolean or null`로 거부하고, 스펙 경로와 행 key가 같은 노드는 마지막 텍스트를, 새 행은 빈 텍스트를 보인다. `format`은 유일한 텍스트 연산이다.

`when`은 검사다. 검사가 거짓인 노드는 그리지 않는다(호스트 노드도 요소 항목도 없다). 검사는 멤버가 정확히 하나인 객체다.

| 검사 | 참인 경우 |
| --- | --- |
| `{"eq": [a, b]}` | 값 `a`와 `b`가 같은 JSON 값(수는 값으로, 객체는 멤버로 비교) |
| `{"ne": [a, b]}` | 같지 않음 |
| `{"in": [a, [b, c, ...]]}` | `a`가 배열의 한 원소와 같음. 배열은 리터럴 배열이거나 배열을 읽는 값 |
| `{"empty": a}` | `a`가 `null`, `""`, `[]`, `{}` |
| `{"not": test}` | 그 검사가 거짓 |

다른 형태는 `ui <surface>: when at <path> must be one of eq, ne, in, empty, not`으로 거부한다. `Switch {on, cases, default?}`는 이름이 값 `on`의 텍스트(텍스트, JSON 형태의 수, `true`, `false`)와 같은 `cases`의 노드를 그리고, 없으면 `default`를, 그것도 없으면 아무것도 그리지 않는다. `when`, `Switch`, 반복 `Each`만이 제어 흐름이다. 그 밖의 것은 모두 플러그인이 상태에 계산해 넣는다.

노드의 JSON Schema는 `docs/spec/plugin-ui-node.schema.json`이다.

### 트리, 슬롯, 자리

이 절의 문법은 하나뿐인 리졸버 `packages/resolve`(F2190)가 읽는다. 호스트의 렌더러는 이 리졸버로 그리기 전까지 `slot`, `Region`, `Seat`를 읽지 않는다.

**반복.** `Each`는 배열 `items`의 원소마다 `item`을 한 번 그린다. prop `key`는 필수다. 원소를 행으로 읽는 값이고, 그 텍스트가 원소의 이름이다. 노드의 이름과 입력한 글은 원소의 위치가 아니라 key를 따른다. 그래서 행을 넣거나 빼거나 옮겨도 다른 행의 글, 누르기, 초안을 받지 않는다. `key`가 없는 `Each`는 마운트에서 `ui <surface>: Each at <path> needs a key`로 거부한다. 그릴 때의 거부는 테마 토큰이 아닌 색처럼 그 프레임의 메시지를 이유 `shape`로 거부하고, surface는 마지막 트리를 유지한다. 비었거나 배열이나 객체인 key는 그릴 때 `ui <surface>: Each at <path> element <i> has no key`로, 두 원소가 가진 key는 `ui <surface>: Each at <path> holds the key <key> twice`로 거부한다.

**이름 하나에 입력란 하나.** 입력란에 친 글은 요소 이름 `expose`와 행 key에 속한다. 그래서 입력란과 이름과 key가 같은 노드를 하나 더 그리면 `ui <surface>: element <name> of row <key> is drawn twice`(행이 없으면 `element <name> is drawn twice`)로 거부한다. 그래서 행 안의 `Each`는 `{"format": "{account} {model}", "values": {...}}`처럼 둘을 합쳐 key를 만들고, 상태는 key에 필요한 멤버를 원소에 넣는다. 입력란이 아닌 노드는 레이어의 여덟 모서리처럼 이름을 함께 쓸 수 있다. 이벤트는 이름이 아니라 사람이 누른 노드에서 실행한다. 한 `id`의 `List`는 한 번만 그린다. 어기면 `ui <surface>: list <list> is drawn twice`다.

**슬롯.** 컴포넌트는 자식이 들어갈 곳을 둘 이상 가질 수 있다. 컴포넌트 스펙에서 종류가 `children`인 param 하나하나가 그 param 이름의 *슬롯*이다. 자식의 멤버 `slot`은 자기를 받을 부모의 슬롯을 가리키고, `slot`이 없는 자식은 `children`에, 슬롯이 하나뿐인 컴포넌트에서는 그 슬롯에 들어간다. `Each`, `Switch`, `Region`은 요소를 그리지 않으므로 자기 `slot`을 자기가 그리는 노드에 넘긴다. 자기 `slot`이 있는 노드는 그것을 지킨다. 부모의 종류에 없는 이름, 트리의 루트나 `List`의 행에 쓴 `slot`은 마운트에서 `ui <surface>: node at <path> names no slot <slot> of <kind>`로 거부한다.

**Region.** `{"kind": "Region", "props": {"name": "<tree>", "state": <state>}}`는 그 자리에 트리 `<tree>`를 그린다. `name`은 리터럴 텍스트다. `state`는 값이거나 값의 객체이고, 트리 안의 포인터 `/...`는 그것만 읽는다. `state`가 없으면 `null`을 읽는다. 트리 안의 `item:`은 그 트리의 반복이 행을 주기 전까지 `null`을 읽는다. 그래서 트리는 필요한 것을 모두 `state`로 받는다. 놓인 곳의 행 key는 트리 노드의 행 key로 남는다. 여러 트리가 함께 쓰는 부품도 똑같은 트리이며 따로 둔 규칙은 없다. 트리가 없는 이름은 마운트에서 `ui <surface>: Region at <path> names no tree <name>`으로 거부한다. 트리는 자기 자신을 담을 수 있고, 끝나지 않는 트리는 상한 `depth`가 막는다. 트리 안의 경로는 `<tree>#<pointer>`로 쓴다. 트리는 호스트가 리졸버에 주는 것이다. 워크벤치에는 워크벤치의 region(`docs/spec/regions`)이고, 플러그인의 surface에는 없다.

**Seat.** `{"kind": "Seat", "props": {"name": "<seat>"}}`는 대화 상자의 본문이나 네이티브 뷰처럼 호스트가 직접 그리는 본문의 자리다. 자기 상자를 가진 노드 하나이고 자식이 없다. 이름과 행 key가 같은 자리는 한 번만 그린다. 어기면 `ui <surface>: seat <name> is drawn twice`다.

**명령.** `press`, `select`, `commit`, `suggest`의 `command`는 값이다. 텍스트가 빈 명령은 노드에 이벤트를 주지 않고, 배열이나 객체인 명령은 그릴 때 `ui <surface>: command at <path> is no text`로 거부한다.

**모양.** 스키마와 다른 모양의 멤버는 마운트에서 `ui <surface>: node at <path> member <member> must be <form>`으로 거부한다. 입력란, 곧 field kind이거나 `commit`이 있는 노드에는 `expose`가 있어야 한다. 친 글이 그 이름에 속하기 때문이다.

### 리졸버

`packages/resolve`는 호스트의 이름을 모르는 Rust crate 하나다. gpuikit은 이것을 링크하고, 페이지와 mygo는 같은 바이트를 주는 wasm32 모듈로 실행한다. JSON을 받아 JSON을 준다.

- **마운트** `{surface, spec, trees?, kinds, tokens, caps, maxBytes?}`는 surface나 거부를 준다. `kinds`와 `tokens`는 `scripts/generate-components.mjs`가 컴포넌트 스펙에서 쓰는 표 `packages/resolve/kinds.json`이고, `caps`는 `plugin-ui.json`의 `caps`와 `treeCaps`를 합친 객체다.
- **갱신**은 요청의 배열을 받아 순서대로 실행하고 그 뒤 한 번 그린다. 요청은 `message {call, params}`, `view {list, first, visible}`, `hide {list}`, `scroll {list, to}`, `type {name, row, text}`, `press {path, event, value?}`(`path` 대신 `name`과 `row`), `commit {name, row, on, composing?}`, 초안을 읽은 이벤트의 명령이 성공한 뒤의 `clear {names, row}`, `suggest {name, row, caret, key?, mark?}`, `suggested {name, row, answer}`, 서비스가 끝났을 때의 `end`, `elements`, `tree`다.
- **답** `{replies, revision, inert, nodes, root?, set?, gone?, rows?, scrolled?, scrolls?, refused?, problems?}`에서 알릴 것이 없는 멤버는 빠진다. `set`은 바뀐 노드 전부, `gone`은 끝난 경로다. 호스트는 경로에서 노드로 가는 표를 두고 `root`부터 그린다. `rows`와 `scrolled`는 `ui.rows`와 `ui.scrolled`의 본문이고, `scrolls`는 호스트가 스크롤할 목록이다.
- **노드** `{path, kind, row?, name?, slot?, props, events?, draft?, commit?, suggest?, context?, list?, children?}`에서 `children`은 경로다. 행의 경로는 번호가 아니라 key로 끝난다. 그래서 넣기, 빼기, 옮기기가 다른 행을 바꾸지 않는다. 코어가 갖지 않은 행은 `#<index>`에 있는 종류 `ListEmptyRow`다. 이벤트는 `command`와 `params`를, `reads` 아래에는 실행할 때 친 글이 param으로 들어가는 입력란을 적는다. 트리는 친 글을 그 입력란 밖에 담지 않는다.

마운트나 갱신의 JSON 텍스트는 배열과 객체를 128겹 미만으로 중첩한다. `children`으로 63단계인 트리다. 더 깊게 그리는 트리는 트리 안의 트리(`Region`)로 만든다. 이를 넘는 마운트는 `mount: <reason>`으로 거부한다. 이 이유든 다른 이유든 읽을 수 없는 갱신은 `{"error": "requests: <reason>"}`를 주고, 그 요청은 하나도 실행하지 않는다.

공유 case는 `docs/spec/cases/resolve.json`이다.

## surface 상태

코어는 마운트된 스펙 surface마다 *surface 상태*를 하나 갖는다.

| 멤버 | 뜻 |
| --- | --- |
| `revision` | 적용된 상태의 리비전이며 0부터 2^53 − 1까지의 정수다. surface는 리비전 0으로 마운트되고, 첫 `ui.state`가 적용될 때까지 빈 자리표시를 그린다 |
| `state` | 스펙의 슬롯이 읽는 데이터인 JSON 객체(`/...` 포인터) |
| `lists` | 각 목록 이름에서 그 *창* `{length, from, rows}`로 가는 객체 |
| `inert` | 플러그인의 서비스가 돌지 않는 동안 `true`([서비스 종료](#서비스-종료) 참고) |

*목록*은 `id`를 가진 스펙의 `List` 노드이며, 그 행은 `state`에 들어가지 않는다. 코어는 목록마다 창 하나만 갖는다. `length`는 목록 전체의 행 수, `from`은 가진 첫 행의 인덱스, `rows`는 가진 행들의 순서이며, 따라서 `from + rows.length <= length`다. 행은 `{key, value}`다. `key`는 그 목록이 가진 행 사이에서 유일한 텍스트이고, `value`는 그 행의 `item:/...` 슬롯이 읽는 JSON 값이다. 코어는 적용을 거쳐도 행의 호스트 노드를 key로 유지한다.

이유: 코어가 모든 목록을 창으로 나눈다(목록 방식은 하나). 그래서 코어가 갖지 않은 행은 `state` 안에서 가리킬 수 없다. key가 행과 함께 오므로 코어는 key를 찾으려고 포인터를 평가하지 않고, 리더는 스펙 없이도 key의 유일성을 검사한다.

## 메시지

메시지는 서비스의 view 채널로 오간다([view call](native-surfaces.ko.md#view-표면)). 서비스는 `ui.on`, `ui.state`, `ui.patch`, `ui.rows.reply`를 view call로 보낸다. 코어는 `ui.mounted`, `ui.unmounted`, `ui.rows`, `ui.scrolled`를 `ui.on` 구독의 view 이벤트 `{sok: 1, event, data}`로 보낸다. 서비스의 SDK는 이 각 이벤트를 그 이름의 `runtime.native.on` listener에 넘기므로, 서비스는 `ui.on`을 보내기 전에 `runtime.native.on("ui.mounted", listener)`와 다른 세 이름으로 듣는다. 이 네 이름은 `packages/plugin-api/view-answer.js`의 `SPEC_EVENTS`다. 모든 host는 서비스가 보낸 이 이름의 view call `runtime.native.on`에 `null`로 답하고 자신의 구독을 등록하지 않는다. `ui.on`이 구독이기 때문이다. 서비스가 아닌 view는 `native event <name> is served only to a service`로 거부한다. 이 호출은 서비스에만 응한다. 다른 view의 호출은 `view call <command> is served only to a service`로 거부한다. 창에 마운트된, 서비스 플러그인의 스펙 surface가 아닌 surface를 가리키는 호출은 `ui <surface>: not a mounted spec surface of <plugin>`으로 거부한다.

| 메시지 | 방향 | 본문 | 응답 |
| --- | --- | --- | --- |
| `ui.on` | 서비스 → 코어 | `{}` | `null`. 이어서 코어가 창에 마운트된 그 플러그인의 모든 스펙 surface에 `ui.mounted`를 보낸다 |
| `ui.mounted` | 코어 → 서비스 | `{surface, ui, start, revision}` | 없음. 서비스는 `ui.state`로 답한다 |
| `ui.unmounted` | 코어 → 서비스 | `{surface}` | 없음 |
| `ui.state` | 서비스 → 코어 | `{surface, revision, state, lists?}` | `{outcome, current}` |
| `ui.patch` | 서비스 → 코어 | `{surface, base, revision, ops}` | `{outcome, current}` |
| `ui.rows` | 코어 → 서비스 | `{surface, list, from, count, revision}` | 없음. 서비스는 `ui.rows.reply`로 답한다 |
| `ui.rows.reply` | 서비스 → 코어 | `{surface, list, revision, from, rows}` | `{outcome, current}` |
| `ui.scrolled` | 코어 → 서비스 | `{surface, list, first, visible, length, atEnd}` | 없음 |
| `ui.scroll` | 서비스 → 코어 | `{surface, list, to}` | `null` |

- `ui.mounted`는 스펙 surface `surface`, 그 composition이 가리키는 `ui.surfaces`의 key `ui`, surface의 시작 값 `start`(그 surface의 view가 받을 값: `params`, `origin`, `project`, `section`, `dialog`), 그리고 surface의 현재 리비전 `revision`을 담는다. 서비스는 그보다 높은 리비전으로 첫 `ui.state`를 보낸다. 코어는 서비스가 구독 중일 때 스펙 surface가 마운트되면, 서비스가 `ui.on`으로 구독하면, [메모리 절약](plugins.ko.md#메모리-절약)가 복원한 surface가 다시 마운트되면 `ui.mounted`를 보낸다.
- `ui.unmounted`는 닫혔거나, 언로드됐거나, 창 밖으로 옮겨진 surface를 가리킨다. 서비스는 그 surface를 더 서비스하지 않는다. `ui.unmounted` 뒤에 그 surface에 관한 메시지는 마운트되지 않은 surface처럼 거부한다.
- `ui.scrolled`는 호스트가 보여 주는 리스트 `list`의 행을 알린다. `first`는 처음 보이는 행의 인덱스, `visible`은 보이는 행의 수, `length`는 리스트의 길이, `atEnd`는 리스트의 마지막 행이 보이는지(`first + visible >= length`, 빈 리스트도 참)다. 코어는 호스트가 리스트를 처음 그린 뒤와 이 값 중 하나가 바뀔 때마다 프레임과 리스트마다 한 번 보낸다. 그래서 서비스는 코어가 로컬에서 스크롤하는 리스트의 스크롤을 안다. 호스트가 그리지 않는 리스트(거짓인 `when` 안이거나 언마운트됨)는 다시 그려질 때까지 아무것도 보내지 않고, 다시 그려지면 그 보기를 다시 보낸다.
- `ui.scroll`은 그려진 리스트 `list`의 처음(`to: "start"`)이나 끝(`to: "end"`)을 다음 프레임에 보여 달라고 호스트에 요청한다. 그 뒤에 `ui.scrolled`가 따른다. 다른 모양의 params는 `view call ui.scroll params must be {surface, list, to} with to start or end`로, surface가 그리지 않는 리스트는 `ui <surface>: list <list> is not drawn`으로 거부한다.
- `stick: "end"`인 `List`는 끝에 있는 동안 끝에 머문다. 행이 추가되거나 행 높이가 바뀔 때 리스트가 마지막 행을 보이고 있었으면 호스트가 마지막 행을 다시 보여 준다. 사람이 끝에서 스크롤해 벗어나면 호스트는 위치를 유지하고 `ui.scrolled`가 `atEnd: false`를 알린다. 서비스는 따라가기 모드와 보지 않은 행의 수(`length - first - visible`)를 `ui.scrolled`만으로 정한다. 코어는 자기 따라가기 상태를 두지 않는다.
- `outcome`은 `applied`(메시지가 surface 상태를 바꿈), `unchanged`(리비전이 현재보다 높지 않은 `ui.state`의 재전송. 아무것도 바뀌지 않음), `need-state`(패치나 행 응답이 현재 리비전을 잇지 않음. 아무것도 바뀌지 않고 코어가 전체 `ui.state`를 요청함), `stale`(더 오래된 리비전의 행 응답. 버림) 중 하나다. `current`는 메시지를 처리한 뒤 surface의 리비전이다.

### 모양

아래의 각 거부는 view call의 오류이며, 아무것도 적용하지 않는다. 리비전, base, 길이, 인덱스, 개수는 0부터 2^53 − 1까지의 정수다. 목록 이름은 `^[a-z0-9][a-z0-9-]{0,63}$`에 맞는다.

- `ui.state`의 params는 멤버 `surface`(비어 있지 않은 텍스트), `revision`, `state`(객체), 선택 멤버 `lists`(창들의 객체)만 갖는 객체다: `view call ui.state params must be {surface, revision, state, lists?}`.
- `ui.patch`의 params는 `ops`가 배열인 `{surface, base, revision, ops}`다: `view call ui.patch params must be {surface, base, revision, ops}`.
- `ui.rows.reply`의 params는 `rows`가 행의 배열인 `{surface, list, revision, from, rows}`다: `view call ui.rows.reply params must be {surface, list, revision, from, rows}`.
- 창은 `from <= length`인 `{length, from, rows}`다: `ui <surface>: list <list> window must be {length, from, rows}`. 행은 텍스트 `key`를 가진 `{key, value}`다: `ui <surface>: list <list> row <i> must be {key, value}`. 창이 같은 key를 두 번 가지면 `ui <surface>: list <list> holds the key <key> twice`, 행이 길이 뒤에서 끝나면 `ui <surface>: list <list> rows <from>..<end> exceed the length <length>`다. 다른 모양의 목록 이름은 `ui <surface>: list name <list> must match ^[a-z0-9][a-z0-9-]{0,63}$`다.
- 패치 op는 아래 객체 중 하나이고 정확히 그 멤버만 갖는다. `<i>`는 `ops` 안의 인덱스다: `view call ui.patch op <i> must be one of add, remove, replace, move, rows.insert, rows.remove, rows.set with their members`.

| `op` | 멤버 | 효과 |
| --- | --- | --- |
| `add` | `path`, `value` | `state`에 RFC 6902 add |
| `remove` | `path` | `state`에서 RFC 6902 remove |
| `replace` | `path`, `value` | `state`에서 RFC 6902 replace |
| `move` | `from`, `path` | `state` 안에서 RFC 6902 move |
| `rows.insert` | `list`, `at`, `rows` | 목록 전체의 인덱스 `at` 앞에 `rows`를 넣는다 |
| `rows.remove` | `list`, `at`, `count` | 목록 전체의 인덱스 `at`부터 `count`개 행을 지운다. `count >= 1` |
| `rows.set` | `list`, `key`, `value` | 가진 행 `key`의 값을 바꾼다. 코어가 갖지 않은 행이면 아무것도 바꾸지 않는다 |

목록 op는 키 경로가 아니라 플러그인이 아는 목록 전체의 인덱스로 행을 가리킨다. 코어는 창 하나만 가지므로 갖지 않은 행의 자리를 정할 수 없기 때문이다. `rows.set`은 가진 행만 바꾸므로 key로 가리킨다.

### 리비전 규칙

모든 메시지는 멱등이다. 다시 보내도 아무것도 바뀌지 않는다.

1. `revision <= current`인 `ui.state`는 `{outcome: "unchanged", current}`로 답한다. 그렇지 않으면 그 상태와 목록이 surface 상태를 대신하고(이름이 없는 목록의 창은 `{length: 0, from: 0, rows: []}`), `current`는 `revision`이 되며, `inert`는 false가 되고, `applied`로 답한다.
2. `revision <= base`인 `ui.patch`는 `ui <surface>: patch revision <revision> must be above its base <base>`로 거부한다. `base`가 `current`와 다른 패치, 그리고 surface가 inert인 동안의 모든 패치는 `{outcome: "need-state", current}`로 답하고 아무것도 적용하지 않는다. 그 밖에는 op를 순서대로 사본에 적용한다. 모든 op가 적용되면 사본이 surface 상태가 되고, `current`는 `revision`이 되며, `applied`로 답한다. op 하나가 실패하면 그 문구로 호출을 거부하고 아무것도 적용하지 않는다. 서비스의 다음 패치는 현재가 아닌 base를 가리키게 되어 `need-state`로 답을 받는다.
3. `revision < current`인 `ui.rows.reply`는 `{outcome: "stale", current}`로, `revision > current`이면 `need-state`로 답한다. 같으면 목록이 있어야 하고(`ui <surface>: no list <list>`) 응답의 창이 길이 안에 있어야 한다. 목록의 창은 길이는 그대로인 채 응답의 `{length, from, rows}`가 되고, `current`는 그대로이며, `applied`로 답한다.
4. 코어는 `ui.rows {surface, list, from, count, revision}`로 행을 요청한다. `revision`은 현재 리비전이고 `[from, from + count)`는 길이 안에 있다. 서비스는 그 리비전의 그 범위 행으로 답한다. 코어는 목록마다 가장 최근의 요청 하나만 유지한다. `from`과 행 수가 그 목록의 최근 `ui.rows`와 다른 응답(목록 끝이 짧은 경우는 예외)은 창이 그 사이 움직였으므로 규칙 3 전에 `stale`로 답하고 버린다. 범위가 오가는 동안 코어는 가진 행을 그리고, 없는 행은 추정 높이의 빈 행으로 그린다. 타이머는 없다.

`state`에 대한 op는 RFC 6902와 RFC 6901을 따르며 거부는 다음과 같다. `<i>`는 op의 인덱스다.

- 비어 있거나 JSON 포인터가 아닌 `path`나 `from`(`/`로 시작하고, `~` 뒤에는 `0`이나 `1`이 온다): `ui <surface>: op <i>: <path> is not a JSON pointer`
- 값이 없는 자리의 `remove`, `replace`, `move`의 `from`: `ui <surface>: op <i>: no value at <path>`
- 부모가 객체나 배열이 아닌 `add`나 `move`의 대상: `ui <surface>: op <i>: no container for <path>`
- `0`이나 앞자리 0이 없는 십진수가 아닌 배열 인덱스, 또는 범위를 벗어난 인덱스(`add`에서는 `-`와 길이가 범위 안): `ui <surface>: op <i>: index out of range at <path>`
- `path`가 `from` 안에 있는 `move`: `ui <surface>: op <i>: cannot move <from> into itself`

목록 op의 효과와 거부는 다음과 같다. `[from, end)`는 op 앞에 가진 범위다.

- surface가 갖지 않은 목록에 대한 op: `ui <surface>: op <i>: no list <list>`
- `at > length`인 `rows.insert`, `at + count > length`인 `rows.remove`: `ui <surface>: op <i>: index <at> out of range of list <list>`. 그 결과 창이 같은 key를 두 번 갖게 되면 `ui <surface>: op <i>: list <list> holds the key <key> twice`다.
- `n`개 행의 `rows.insert`는 `length`에 `n`을 더한다. `at < from`이면 `from`이 `n`만큼 커진다. `from <= at <= end`이면 행을 그 자리에 갖는다. 그러면서 창이 상한 `windowRows`보다 많은 행을 갖게 되면, `at - from >= end - at`일 때는 상한을 넘는 행을 창의 앞에서 버리고(`from`은 그 수만큼 커진다), 아니면 창의 끝에서 버린다. `at > end`이면 가진 행은 바뀌지 않는다.
- `rows.remove`는 `length`에서 `count`를 빼고, 인덱스가 `[at, at + count)`에 드는 가진 행을 버리며, `from`을 지운 인덱스 가운데 `from`보다 작은 것의 수만큼 낮춘다.
- `rows.set`은 key가 `key`인 가진 행의 `value`를 바꾼다.

### 상한

상한을 넘는 메시지는 그 문구로 거부한다. surface는 마지막으로 적용된 상태와 트리를 유지하고, 거부는 `core.ui.load`에 집계된다. 값은 `plugin-ui.json`의 `caps`이고, `depth`와 `steps`의 값은 리졸버만 읽는 `treeCaps`다.

| 상한 | 이름 | 거부 |
| --- | --- | --- |
| 창으로 나눈 뒤 surface당 그리는 노드 | `nodes` | `ui <surface>: <n> nodes exceed the cap <cap>`(렌더러가 트리를 만들 때 검사) |
| 노드 안의 노드의 깊이(`Region`의 트리 포함) | `depth` | `ui <surface>: the tree is deeper than the cap <cap>` |
| 트리 하나를 위해 읽는 스펙 노드(아무것도 그리지 않는 것 포함) | `steps` | `ui <surface>: the tree takes more than <cap> steps` |
| surface 상태의 바이트 | `stateBytes` | `ui <surface>: state of <n> bytes exceeds <cap>` |
| 패치당 op | `patchOps` | `ui <surface>: patch of <n> ops exceeds <cap>` |
| `ui.state`와 행 응답의 창 하나의 행 | `windowRows` | `ui <surface>: list <list> window of <n> rows exceeds <cap>`, `ui <surface>: rows reply of <n> exceeds <cap>` |
| surface당 적용 | — | 없음. 호스트의 다음 프레임 전에 도착한 메시지는 순서대로 함께, 프레임당 한 번 적용한다 |

surface의 바이트 상한은 선언에 `maxBytes`가 있으면 그것이고, 없으면 `stateBytes`다. 검사 순서는 모양, 리비전, op 수, op, 창의 행, 바이트다.

surface 상태의 바이트는 인코딩하지 않고 센다. 그래야 모든 리더가 디코딩된 값에서 같은 수를 센다. `null`과 `true`의 크기는 4, `false`는 5, 수는 8, 텍스트는 2에 그 문자의 UTF-8 바이트 수를 더한 값, 배열은 2에 원소 크기와 구분자마다 1을 더한 값, 객체는 2에 멤버마다 key의 텍스트 크기, 1, 값의 크기를 더하고 구분자마다 1을 더한 값이다. surface 상태의 바이트는 `state`의 크기에, 모든 목록의 가진 행마다 key의 텍스트 크기와 값의 크기를 더한 값이다.

### 서비스 종료

서비스 프로세스가 끝나거나 그 서비스가 다시 로드되면, 그것이 서비스하던 스펙 surface만 정확히 마지막 트리를 그린 채 inert가 된다. 누르기, 키, 커밋은 명령을 실행하지 않고 `workbench.ui.inert {surface, plugin}`으로 기록된다. surface의 요소 항목은 [창 snapshot](exposure.ko.md#창-snapshot)에서 `inert: true`를 보고한다. 그 요소에 대한 `element.act`는 `element <name> of <surface> is inert: the service of <plugin> is not running`으로 거부한다. 오류 표시는 자리 `ui <plugin>`에 `the service of <plugin> ended; its screens wait for it to start again`을 보여 준다. 서비스는 [서비스](plugins.ko.md#services)의 규칙대로 다시 시작한다. 다시 시작한 서비스는 `ui.on`으로 구독하고, 각 surface의 현재 리비전이 담긴 `ui.mounted`를 받으며, 다음에 적용되는 `ui.state`가 surface를 다시 살린다. 재시작 한도에 이르면 오류 표시는 서비스의 실패 문구를 보여 주고, surface는 `core.service.reload`가 돌 때까지 inert로 남는다.

이유: 사람은 화면이 보여 주던 것을 계속 읽을 수 있어야 하고, 화면의 어떤 것도 아무 프로세스도 갖지 않은 상태에 작용해서는 안 된다. 서비스 프로세스가 어느 surface를 서비스하는지는 설정 `viewProcess`를 따른다([view 프로세스](plugin-processes.ko.md#view-프로세스)). `plugin`이면 창에 있는 그 플러그인의 모든 스펙 surface, `view`이면 surface 하나다. 이것은 새 동작이다. 오늘의 view surface는 다시 만들어지고, 복원할 때까지 예전 내용을 전혀 그리지 않는다.

### 트리의 이벤트

이벤트 슬롯(`press`, `commit`, `select`)을 가진 노드는 그 슬롯이 가리키는 명령을 실행한다. 그 명령은 `exposes.commands`에 선언되고 서비스가 등록한 플러그인의 명령이며, 플러그인의 서비스에서 명령 레지스트리를 거쳐, 슬롯을 읽은 뒤의 params로 돈다. `caller`는 스펙 surface를 담은 `{kind: "surface", surface}`이고, 요청은 그려진 리비전 `ui: {surface, revision}`을 실어 보내며, 처리기는 그것을 컨텍스트의 `ui`로 받는다. 기록은 `workbench.command`다. 서비스가 등록하지 않은 명령은 다른 명령처럼 거부하고, 누르기는 그 거부와 함께 기록된다.

`commit` 슬롯은 `{command, params?, valueName?, on?}`이고 다른 멤버는 없다. 필드의 초안은 params의 `valueName`(기본값 `"value"`) 아래로 들어가고, `on`은 커밋하는 때를 `"enter"`, `"blur"`, 글이 바뀔 때마다인 `"input"`의 배열(기본값 `["enter", "blur"]`)로 정하므로, 커밋의 모양 전체를 슬롯이 선언하고 렌더러는 스스로 더하는 것이 없다.

`select` 슬롯은 `{command, params?, valueName?}`이다. 고른 값은 params의 `valueName`(기본값 `"value"`) 아래로 들어간다.

`press`나 `select`의 param은 `{"draft": "<expose>"}`일 수 있다. 같은 행에서 그 요소 이름을 가진 필드에 친 글이다. 글이 없는 필드는 그 param을 넣지 않는다. 글이 비밀일 수 있으므로 렌더러는 이벤트가 돌 때 그것을 읽고 그려진 트리에는 쓰지 않는다. 스펙의 어떤 노드도 노출하지 않는 이름은 마운트에서 `ui <surface>: draft at <path> names no element <name>`으로 거부한다. 공유 케이스는 `docs/spec/cases/spec-events.json`이다.

### 스펙 surface의 요소와 상태

코어가 스펙 surface의 요소를 직접 등록한다. 그려진 트리의 `expose` 이름으로, surface id와 그 플러그인의 소유자 아래에 등록한다. 에이전트는 스펙 surface마다 요소 그룹 하나를 본다. 서비스는 여전히 요소를 등록하지 않는다([표시 없음](plugins.ko.md#services)).

플러그인이 스펙 surface마다 두는 상태는 서비스가 `{kind: "status", name, surface}` 등록으로 등록한다. `surface`는 그 플러그인의 마운트된 스펙 surface다. 그 surface를 가리키는 요청은 그 등록에서 상태를 읽는다. 다른 surface는 `view call registered status <name> surface <surface> is not a spec surface of <plugin>`으로 거부한다.

메인 페이지는 그 등록을 `exposureRegister {surface: <service>, kind: "status", name, served: <spec surface>}`로 전달한다. 호스트는 그것을 서비스에 기록하므로 서비스가 끝나면 함께 끝나고, `served`와 함께 알리므로 다시 읽은 메인 페이지는 그것을 서비스가 아니라 스펙 surface에 다시 등록한다. 워크벤치는 스펙 surface를 가리키는 요청을 `{id, surface: <service>, served: <spec surface>, method, params}`로 서비스에 전달하고, 서비스는 그 watch의 값마다 `changed {name, surface: <spec surface>, value, version}`을 보낸다. `served`는 서비스에서, status에만 받는다. 그 밖의 등록은 `only a service registers a status on a served surface`로 거부한다.

서비스는 `tab.state.read {surface}`, `tab.state.write {surface, state}`, `tab.params {surface, params}`로 스펙 surface의 탭 상태와 탭 파라미터를 읽고 쓰고, `tab.title {surface, title}`로 제목을 정하고, `tab.keep {surface, reason, on}`으로 탭을 유지하고, `tab.error {surface, text}`로 스펙 surface의 실패한 작업의 오류를 보이고 `tab.error {surface, text: null}`로 그것을 지우고, `tab.notify {surface, kind, title, text, action, system}`으로 그 카드에 알림을 준다. 이것들은 원래 서비스에 거부하는 표시 호출이지만, 자기 플러그인의 스펙 surface에 대해서는 응한다. 스펙 surface에는 그것을 호출할 자기 view가 없기 때문이다. 각 호출은 `surface` 옆에 view 호출의 멤버를 받는다(`tab.title`은 값을 `title`로, `tab.keep`은 `reason`과 `on`, `tab.error`는 값을 `text`로). 다른 멤버가 있는 호출은 `view call <command> takes only surface and <members>`로 거부한다. `tab.notify`는 `surface` 옆에 알림 필드를 받고, 그중 `text`, `action`, `system`은 생략할 수 있으며, view 호출이 거부하는 것과 같이 거부한다. 각 호출은 같은 view 호출이 자기 탭에 하는 일을 그 surface의 탭에 한다([탭 보고](plugins.ko.md#탭-알림)): `tab.error`는 텍스트를 탭의 오류로 보이고, `core.grid`가 그것을 `error`로 보고하고, 카드 상태 줄과 자리에 따라 토스트가 그것을 보이며, 오류가 나타날 때 애플리케이션 로그가 그 오류 줄을 기록하고, null은 그것을 지운다. `tab.notify`는 알림을 카드 상태 줄과 자리에 따라 토스트로 보이고, 알림 센터에 두고, 그 `id`로 답한다. 그래서 서비스에서 도는 스펙 surface의 로직의 실패는 로그에만 적히지 않고 그 탭에서 사람에게 보인다. 자기 플러그인의 마운트된 스펙 surface가 아닌 `surface`는 `ui <surface>: not a mounted spec surface of <plugin>`으로 거부한다. `docs/spec/cases/service-tab-reports.json`은 서비스의 이 두 호출의 답과 거부, 그리고 각 호출 뒤 스펙 탭의 오류와 알림을 적고, `packages/workbench/test/view-calls.test.mjs`, `packages/workbench-mygo/tests/service_tab_reports_cases_test.go`, `packages/workbench-gpuikit/tests/shell_test.rs`가 그 case를 돌린다.

스펙 surface의 [tab 파일](native-surfaces.ko.md#data-files)은 그 서비스에 제공된다. `surface`가 자기 플러그인의 마운트된 스펙 surface인 `runtime.dataFile.append {name, text, tab: true, surface}`, `runtime.dataFile.read {name, from, to, tab: true, surface}`, `runtime.dataFile.remove {name, tab: true, surface}`는 view의 같은 호출이 자기 surface의 tab 파일을 가리키듯 그 surface의 tab 파일 `name`을 가리키고, workbench는 그 surface로 host 명령을 보낸다. 스펙 surface의 tab 파일은 view의 것처럼 그 tab state만큼 산다. `tab: true` 없이 `surface`를 지정한 호출은 plugin의 파일이 어느 surface에도 속하지 않으므로 `view call <command> takes surface only with tab true`로 거부되고, 플러그인의 마운트된 스펙 surface가 아닌 `surface`는 `ui <surface>: not a mounted spec surface of <plugin>`으로, `surface.unload`를 선언하지 않은 플러그인의 스펙 surface는 `view call <command>: plugin <plugin> declares no surface.unload, so its view keeps no tab files`로 거부된다. page, mygo workbench, gpuikit workbench는 이 호출을 똑같이 제공한다.

서비스의 [프로젝트 데이터](plugins.ko.md#프로젝트-데이터) 호출 `runtime.data.get`, `runtime.data.set`, `runtime.data.replace`, `runtime.data.on`은 서비스 시작 값의 프로젝트, 곧 서비스가 시작할 때 창이 보여 주는 프로젝트를 읽고 쓴다. 자기 플러그인의 마운트된 스펙 surface를 `surface`로 지정한 호출은 대신 그 surface 시작 값의 프로젝트(그 `ui.mounted`의 `project`)를 읽고 쓴다. 창이 더 보여 주지 않는 프로젝트의 스펙 탭은 view처럼 자기 프로젝트를 유지하기 때문이다. `runtime.data.on {surface}`는 그 프로젝트 데이터가 바뀔 때마다 이벤트 `data` `{key, surface}`를 보낸다. 플러그인의 마운트된 스펙 surface가 아닌 `surface`는 `ui <surface>: not a mounted spec surface of <plugin>`으로 거부한다. 서비스의 SDK(`@soksak/plugin-api`의 `createExpose`)는 `status.register(name, {surface})`로 스펙 surface에 상태를 등록하고, 그 요청에는 다른 상태와 같은 처리기로 답한다.

## 부하

`core.ui.load`는 코어의 상태이며 `{plugins: [{plugin, processes: [{surfaces: [<surface>], updatesPerSecond, appliedPerSecond}], surfaces, updatesPerSecond, appliedPerSecond, refused: {<reason>: <count>}, nodes, stateBytes, applyMs: {p50, p95, max}, layoutMs: {p50, p95}}]}`이고 플러그인 순서로 정렬한다. 그래서 과부하는 `sok status core.ui.load --watch`로 보인다. `processes`는 플러그인의 서비스 프로세스마다 로직 부하와 그것이 서비스하는 surface를 보고한다. 상한은 surface마다 적용한다. `surfaces`는 그 플러그인의 마운트된 스펙 surface 수, `updatesPerSecond`는 지난 1초에 받은 메시지 수, `appliedPerSecond`는 지난 1초에 적용한 메시지 수, `refused`는 시작 이후의 거부를 상한 이름이나 `shape`, `revision`, `op`별로 센 값, `nodes`와 `stateBytes`는 그 플러그인 surface들의 합이다. 시간은 최근 256번의 적용과 배치로 잰다. 상태는 호스트 프레임당 많아야 한 번 바뀐다.

코어는 메시지를 적용하면 `workbench.ui.applied {surface, revision}`을, 그것을 그린 프레임이 표시되면 `workbench.ui.presented {surface, revision}`을 기록한다.

## 메모리 절약

스펙 탭에는 언로드할 프로세스가 없다. `surface.unload`를 선언한 플러그인의 스펙 탭은 [메모리 절약](plugins.ko.md#메모리-절약)가 view 탭처럼 언로드한다. 코어는 트리와 surface 상태를 풀고 `ui.unmounted`를 보낸다. 복원은 다시 마운트하고 리비전 0의 `ui.mounted`를 보내며, 서비스는 `tab.state.write {surface, state}`로 써 둔 탭 상태로 만든 `ui.state`를 보낸다.

## 작성

플러그인은 surface 스펙을 JSON으로 직접 쓰거나 `@soksak/plugin-api/ui-builder`의 빌더로 쓴다. 빌더는 `Column(...children)`, `List({id, item})`, `Text({text: "/title"})`처럼 노드를 돌려주는 평범한 함수이며, 상태도 생명주기도 DOM도 없다. 플러그인 빌드가 그 결과를 `ui/<surface>.json`에 쓰고, 릴리스는 JSON만 담는다. `<List ...>`를 같은 호출로 바꾸는 JSX나 TSX 팩토리는 빌드 때만 쓸 수 있다. 트리를 위해 코어나 서비스에서 도는 런타임과 reconciler는 없다. 패치는 서비스가 직접 계산한다.
