# 노출: status, command, element

[English](exposure.md)

코어, 플러그인 API, 셸·브라우저 플러그인, macOS 호스트가 이 명세를 구현하며 [기능 상태](../features.ko.md)가 검증 결과를 기록한다.

코어(워크벤치와 네이티브 호스트)는 선언된 상태 값, 명령, 요소를 [로컬 엔드포인트](endpoint.ko.md)로 외부 클라이언트에 공개한다. 임의 코드를 실행하는 메서드는 없다.

## 선언

공개 작업이 만든 artifact의 소유권도 status 관찰로 전달한다. Debug 열기는 host가 실제 만든 정지 PNG 경로를 `core.debug.captures`로 공개하며 page와 native workbench가 같은 기록·초기화 계약을 따른다([debug](debug.ko.md)). 자동화는 private 파일로 경로를 추측하거나 실패 증거 감사를 끄는 대신 선언된 capture 디렉터리를 recording 생명주기에 등록한다.

플러그인은 `plugin.json`의 `exposes`에 항목을 선언한다([플러그인](plugins.ko.md)). 코어는 같은 형식으로 `packages/workbench/exposure.json`에 항목을 선언한다.

```json
{
  "exposes": {
    "status": [],
    "commands": [],
    "element": []
  }
}
```

선언되지 않은 이름의 등록은 실패한다. 선언되었지만 등록되지 않은 이름을 요청하면 오류를 반환한다.

### 이름

이름의 형식은 `<소유자>.<이름>`이다. 소유자는 `core`, `host`, 또는 플러그인 id다. 이름에는 소문자, 숫자, 점, 하이픈을 사용한다.

### 항목 필드

| 종류 | 필드 | 의미 |
| --- | --- | --- |
| status | `name` | 항목 이름 |
| status | `description` | 한 문장 설명 |
| status | `schema` | 값 스키마 |
| status | `summary` | 선택적 boolean. `true`이면 이 status를 탭 요약으로 표시한다. 값은 plugin이 선언한 각 탭의 [창 설명](cli.ko.md#창-설명) 탭 요약에 나타난다. `summary`가 없는 status는 전체 설명(`--full`)에만 나타난다. core는 값을 복사할 뿐 plugin을 이름으로 알지 않는다. 기본값은 `false`다. |
| status | `activity` | 값이 그 surface의 activity, 곧 `attention`, `failed`, `running`, `idle` 중 하나이거나 없음을 뜻하는 `null`인 status를 표시하는 선택적 `true`. core는 이것에서 각 tab, card, group card, space, project의 activity를 얻고 그 icon을 그리며([activity](activity.ko.md#선언)), 그 문서가 다른 형식과 다른 값의 거부를 정한다. core는 plugin을 이름으로 알지 않는다. |
| command | `name` | 항목 이름 |
| command | `description` | 한 문장 설명 |
| command | `params` | 매개변수 스키마 |
| command | `result` | 결과 스키마 |
| command | `timeout` | 명령 선언의 member가 아니다. manifest 검사와 registry는 그것을 가진 선언을 `<where>: timeout is not a member of a command declaration`로 거절한다. 명령에는 시간 제한이 없다. 명령은 그 답, 동기든 비동기든 예외를 던진 handler(자기 오류로), 또는 상대의 끝으로 끝난다. 상대의 끝은 그것을 실행하는 문서의 닫기, 그 페이지 WebContent 프로세스의 끝이나 다시 읽기, 그것이 기다리는 plugin 프로세스나 sidecar의 끝, 그것을 보낸 endpoint 연결의 끝이다([플러그인 프로세스](plugin-processes.ko.md) 규칙 3). 살아 있으면서 답하지 않는 handler는 아무 이벤트도 보내지 않으므로 그 호출은 열린 채 남고, `core.plugin.open-calls`가 그것을 알린다. core 명령은 그 뒤 배치 표시를 기다리며, 표시 경로의 각 단계는 자기 이벤트로 끝난다([네이티브 호스트](native-host.ko.md)) |
| element | `name` | 항목 이름 |
| element | `description` | 한 문장 설명 |
| element | `many` | 선택. 여러 요소가 같은 이름을 쓰면 `true`이며, 요청은 `index`로 요소 하나를 지정한다 |

스키마는 `type`, `properties`, `required`, `items`, `enum` 키워드와 속성을 secret 매개변수로 표시하는 boolean `secret` 키워드만 쓰는 JSON Schema 부분집합이다([매개변수](#command-parameters)). boolean이 아닌 `secret`은 거부된다. `type`은 `string`, `number`, `integer`, `boolean`, `object`, `array`, `null` 이름 가운데 하나이거나 그 이름들의 비어 있지 않은 목록이며, 그 밖의 값은 거부한다. `null`과 목록 안의 목록도 거부한다. `enum`은 비어 있지 않은 목록이고, 값은 같은 JSON 값일 때 항목과 일치하며, 객체의 member는 순서와 무관하게 비교한다. `required`는 서로 다른 member 이름의 비어 있지 않은 목록이고 각 이름은 같은 스키마의 `properties`의 key이며, 객체는 그 이름을 모두 가질 때만 일치한다. page의 reader, Go `sok`의 `MatchesSchemaText`, Rust `sok`의 `matches_schema`는 각 키워드를 JSON 값의 각 종류에 적용한 `docs/spec/cases/schema-subset.json`의 case를 재생한다.

<a id="command-parameters"></a>Command의 매개변수는 command가 실행되기 전에 그것을 실행하는 registry가 `params` 스키마와 대조한다. Wails와 Tauri에서 core와 plugin의 command는 page의 registry가, mygo에서는 mygo workbench의 registry가, gpuikit에서는 gpuikit workbench가, 각 host에서 `host.*` command는 host의 endpoint가 대조한다. 모든 실행이 이 대조를 거친다. client의 요청도, control 누르기나 key처럼 workbench 자신의 실행도 그렇고, workbench는 command에 그 스키마가 선언한 member만 준다. 스키마의 `properties`가 지정하지 않은 매개변수의 member는 `command <name>: unknown parameter <member>`로 거부하며, member는 그 이름의 code point 순서로 비교하므로 `properties`가 없는 스키마는 매개변수를 받지 않는다. 그다음 `required`가 지정하고 매개변수에 없는 member는 `required`의 순서로 `command <name>: parameter <member> is required`로 거부한다. 그다음 다른 점에서 스키마에 맞지 않는 매개변수는 `invalid params for <name>`로 거부한다. 각 거부는 code -32602를 가지며 모든 registry에서 같은 글이고, `docs/spec/cases/command-params.json`의 case가 이것을 담는다. 대조는 매개변수 객체의 member에 대해 하며, `core.layout.open`의 탭 `params`처럼 스키마가 `properties` 없는 객체인 member는 어떤 member든 받는다. 대조는 JSON Schema library에서 가져오지 않고 각 registry에 쓴다. 오류 글이 JavaScript, Go, Rust에서 같아야 하는데 세 언어의 library가 그것을 다르게 쓰기 때문이다.

`"secret": true`를 가진 `properties`의 속성은 secret 매개변수를 선언한다. command는 그 값을 받지만, 실행의 각 record는 값 대신 그 멤버를 `"<secret>"`로 보인다: event `workbench.command`, `params`를 가진 event `workbench.layout.change`, view call record, 진단 transcript. 이 표시는 schema 주석이며 매개변수 검사를 바꾸지 않는다.

element 항목의 요소는 `data-expose="<이름>"` 속성을 가지며, 그 이름이 element 이름이다. `many`가 없으면 그 이름을 가진 요소는 정확히 하나다. `exposes.dom`을 선언한 플러그인 manifest는 `plugin <id>: exposes.dom is removed; an exposed element is declared in exposes.element`로 거부한다.

## 사용자 인터페이스

사람과 외부 클라이언트는 같은 항목으로 문서를 조작한다.

- 문서의 모든 사용자 조작은 선언된 명령을 실행한다. 컨트롤은 `data-command="<이름>"`으로 명령을 가리키고, 고정 매개변수는 `data-params`에 JSON 객체로 적는다. 값을 입력하는 컨트롤은 그 값을 `data-value`가 가리키는 매개변수 이름(기본 `value`)으로 더한다. 명령을 먼저 선언하고(`exposure.json`, `plugin.json`), 문서는 `@soksak/plugin-api`의 `createBinder(run)`으로 선언된 명령에만 요소를 연결한다. `bind(요소, 이름, 매개변수, {event, when, stop, failed})`는 이벤트에서 명령을 실행하고, `mark(요소, 이름, 매개변수, 값 이름)`은 속성을 붙이며, `delegate(루트)`는 `bind`가 연결하지 않은 표시된 하위 요소의 누름과 값 변경을 실행한다. `bind`로 연결한 요소는 자기 이벤트에서만 명령을 실행하므로, Enter에 연결한 텍스트 필드는 같은 Enter가 일으키는 `change`에서 명령을 다시 실행하지 않는다. 선언되지 않은 이름을 연결하거나 표시하면 예외를 던진다. 워크벤치는 `packages/workbench/commands.js`(등록소 위의 연결기)를, 플러그인 페이지는 페이지가 등록한 명령을 실행하는 `expose.bind`, `expose.mark`, `expose.delegate`를 쓴다. 처리기는 모듈 함수를 직접 부르지 않는다. 탭 드래그 같은 연속 조작은 결과를 만드는 명령(`core.tab.move`)을 가지며, 키보드 단축키도 명령을 실행한다. `bind`의 `params`가 함수이면 실행마다 이벤트를 받아 그 실행의 매개변수가 되며, 그 요소에는 `data-params`가 없으므로 `mark`는 아무것도 쓰지 않는다.
- 문서에 보이는 모든 상태는 status로 읽을 수 있다.
- 모든 조작 요소(`button`, `input`, `select`, `textarea`, `role="button"`, `contenteditable`)는 명령에 연결되고(직접 연결되거나, 위임한 루트 안에서 `data-command`를 가짐) element 이름을 가진다.
- 다시 그리기는 문서에 남는 모든 컨트롤을 제자리에 두고, 순서가 틀린 컨트롤만 옮긴다. WebKit은 누름과 뗌 사이에 요소가 문서에서 빠진 누름에 `click`을 보내지 않고, `insertBefore`로 요소를 옮기면 요소가 먼저 문서에서 빠지므로, 컨트롤을 옮긴 다시 그리기는 그동안 누른 click을 잃었다. plugin page는 key마다 요소를 제자리에 두는 `@soksak/plugin-api`의 `drawList`로 컨트롤 목록을 그린다.
- 네이티브 모달은 요소의 사본을 그리고 컨트롤의 key로 답한다. 워크벤치는 자기 요소에서 그 컨트롤을 찾아 명령을 실행한다.

충족 여부는 실행 중인 문서에서 판단한다. 보이는 view 표면의 page가 `core.surface.document`를 노출하지 않으면 audit이 실패한다. view는 별도의 문서이므로 audit이 그렇지 않으면 그 조작을 판단할 수 없기 때문이다. 연결기의 `audit(루트)`는 inert subtree 밖에서 연결되지 않았거나 element 이름이 없는 조작 요소를 `{role, expose, command, text}`로 나열한다. `role`은 요소의 ARIA role이다: `role` 속성의 첫 token, 없으면 tag와 input type의 implicit role(`button`, `textbox`, `combobox`, `listbox`, `checkbox`, `radio`, `slider`, `spinbutton`, `searchbox`), `contenteditable` 요소는 `textbox`, role이 없는 input type은 `null`이다. 워크벤치는 이를 `core.workbench.audit`로, 모든 view surface document는 `core.surface.document`의 `unbound`로 공개한다. `e2e/audit.test.mjs`가 두 앱의 모든 화면, 모달 구역, 메뉴, 편집 상태, 보이는 플러그인 표면을 방문해 빈 목록을 요구한다. `scripts/check-exposure.mjs`(`make check-exposure`)는 `@soksak/plugin-api`의 `exposure-check.js`로 워크벤치 소스가 적은 것만 검사한다. 소스에 적은 이름은 모두 선언되고, 선언한 status와 명령은 등록되며, 선언한 element 이름은 공개 값으로 적혀 있다. view는 코어 status와 자기 plugin의 섹션 id를 적을 수 있고([섹션](plugins.ko.md#섹션)), 자기 plugin의 명령을 view bridge의 `commands.register`로 등록하며, `runtime.command`로 코어 명령이나 자기 plugin이 선언한 명령을 실행한다([view 표면](native-surfaces.ko.md#view-표면)). 코어 이름은 코어가 선언해야 한다. registry의 listed core 검사([registry](registry.ko.md))가 같은 module을 각 plugin release에 실행하며, 이 module은 package의 `core-exposure.json`에서 코어 이름을 읽는다. 그 파일이 워크벤치 선언과 다르면 `make check-exposure`가 실패하고, `node scripts/check-exposure.mjs --write`가 그 파일을 쓴다.

## 키보드 단축키

워크벤치의 모든 키보드 단축키는 소유자 하나와 명령 하나를 가진다. 기계가 읽는 표는 [shortcuts.json](../../packages/workbench/shortcuts.json)(`packages/workbench/shortcuts.json`)이며, 아래 표는 그 사본이다. `scripts/test/shortcut-table.test.mjs`는 두 표가 일치하는지, [애플리케이션 메뉴](host-contract.ko.md#애플리케이션-메뉴)의 모든 키 동등물이 `native menu` 행인지, 워크벤치 키 처리기의 모든 키 비교에 `workbench` 또는 `view` 행이 있는지 요구한다. 소유자는 [플러그인 프로세스](plugin-processes.ko.md)의 7번 규칙을 따른다.

- `native menu`: 애플리케이션 메뉴 항목의 키 동등물. 메뉴가 view보다 먼저 키를 받으므로 view의 기본 동작을 막지 않는다. 코어 명령이 있는 행은 메뉴를 거쳐 그 명령을 실행하고, `framework role`인 행은 항목의 role을 실행한다.
- `workbench`: 워크벤치 page 또는 그 네이티브 modal이 처리하고 기본 동작을 막는 키. 행은 그 키가 실행하는 명령을 적는다.
- `view`: view가 자기 안에서 처리하는 키, 또는 view가 넘기는 키에 대해 `runtime.command`로 실행하는 workbench 명령([plugin 프로세스](plugin-processes.ko.md) 규칙 7). view 행은 명령을 적지 않는다. view가 동기로 정하므로 바인딩이 아니라 규칙이다.

페이지는 이 표로 키를 처리한다. `cmd`를 가진 `workbench` 행마다, 키가 눌리고 행의 조건이 참이면 페이지는 행의 `command`를 `params`(행에 없으면 `{}`)와 함께 실행한다. `packages/workbench/shortcut-dispatch.js`가 그런 행 중 첫 행을 고른다. 행의 조건은 행의 `when` 문구를 키로 하는 [shortcut-conditions.js](../../packages/workbench/shortcut-conditions.js)의 함수다. `when` 문구에 함수가 없는 행이 있으면 페이지는 시작할 때 그 행의 이름을 든 오류로 멈춘다. 문자 키는 이벤트의 물리 키(`event.code`)와, 다른 키는 `event.key`와 맞춘다. `cmd`는 이벤트의 Command 키 또는 Control 키와, `shift`와 `opt`는 이벤트와 정확히 맞춘다. `cmd`가 없는 행은 그 키를 가진 컴포넌트가 실행하며 페이지는 실행하지 않는다. 그 행의 when 문구는 조건 맵에서 `never`를 가진다. 맵은 workbench 행의 when 문구마다 항목을 하나씩 가지며 다른 키는 없다.

키에서 `cmd`는 macOS에서 Command 키, 다른 host에서 Control 키다(`CmdOrCtrl`). `Enter`, `Escape`, `ArrowUp`, `ArrowDown`는 키 이름이다. shortcuts.json의 `workbench` 행은 그 command가 받는 인자 `params`를 줄 수 있으며, 행의 When 열이 그 인자를 적는다.

작업대의 힌트가 보이는 키의 key text는 작업대를 실행하는 platform의 키 이름을 쓰므로, 힌트는 그 platform에서 단축키를 실행하는 키를 가리킨다. macOS에서 수식 키는 기호 ⌃(`ctrl`), ⌥(`opt`), ⇧(`shift`), ⌘(`cmd`)를 이 순서로 쓰고 그 뒤에 키를 쓰며, 이름 있는 키는 ⌫(`Backspace`), ↩(`Enter`), ⎋(`Escape`), ⇥(`Tab`)와 화살표 ↑, ↓, ←, →다(예: `⌘,`, `⌥⌘B`). Linux와 Windows에서 수식 키는 이름 `Ctrl`(`cmd`와 `ctrl`), `Alt`(`opt`), `Shift`(`shift`)를 이 순서로 쓰고 각각 뒤에 `+`를 붙인 다음 키를 쓴다. 이름 있는 키 `Backspace`, `Enter`, `Escape`, `Tab`은 이름을 그대로 쓰고 화살표는 ↑, ↓, ←, →다(예: `Ctrl+,`, `Ctrl+Alt+B`). 글자 키는 모든 platform에서 대문자다. `cmd`와 `ctrl`을 함께 가진 키는 둘 다 Control 키인 Linux와 Windows에서 key text가 없으며, 그 key text를 묻는 것은 key text가 없는 수식 키나 이름 있는 키처럼 단축키를 가리키는 오류다. 페이지 작업대는 자기 키를 전하는 web view나 브라우저의 platform인 `navigator.platform`에서 platform을 읽으며, `Mac`으로 시작하는 값이 macOS다. 페이지는 자기 platform의 다른 사실을 받지 않는다. mygo 작업대는 mygo의 수식 키 `ui.Cmd`에서 읽는다. 그 값은 macOS에서 Command 키(`ui.Super`), 다른 platform에서 Control 키이며, 작업대의 단축키가 `cmd`에 묶는 수식 키다. shortcuts.json 키의 힌트는 그 command의 행에서 key text를 받고, 그 키가 비어 있는 동안 아무것도 보이지 않는다.

view는 넘길 수 있는 행을 view call `runtime.shortcuts.read`로 읽는다. 주인이 `workbench` 또는 `view`인 행이다([native surface](native-surfaces.ko.md#view-표면), 입력). view는 표를 등록하지 않는다.

| 키 | 소유자 | 명령 | 메뉴 항목 | 조건 |
|---|---|---|---|---|
| `cmd+h` | native menu | framework role | app/hide | 모든 포커스 |
| `opt+cmd+h` | native menu | framework role | app/hide-others | 모든 포커스 |
| `cmd+q` | native menu | framework role | app/quit | 모든 포커스 |
| `cmd+,` | native menu | core.settings.open | app/settings | 모든 포커스 |
| `cmd+w` | native menu | framework role | file/close-window | 모든 포커스 |
| `cmd+z` | native menu | framework role | edit/undo | 모든 포커스 |
| `shift+cmd+z` | native menu | framework role | edit/redo | 모든 포커스 |
| `cmd+x` | native menu | framework role | edit/cut | 모든 포커스 |
| `cmd+c` | native menu | framework role | edit/copy | 모든 포커스 |
| `cmd+v` | native menu | framework role | edit/paste | 모든 포커스 |
| `cmd+a` | native menu | framework role | edit/select-all | 모든 포커스 |
| `cmd+=` | native menu | core.text.larger | view/text-larger | 모든 포커스 |
| `cmd+-` | native menu | core.text.smaller | view/text-smaller | 모든 포커스 |
| `cmd+0` | native menu | core.text.reset | view/text-default | 모든 포커스 |
| `shift+cmd+n` | native menu | core.window.new | window/new-window | 모든 포커스 |
| `shift+cmd+n` | workbench | core.window.new | — | host 크롬이 없음(브라우저 빌드) |
| `cmd+o` | workbench | core.home.search.focus | — | 프로젝트 홈이 보임 |
| `cmd+f` | workbench | core.settings-tab.find.focus | — | 설정 탭이 보임 |
| `cmd+Backspace` | workbench | core.home.confirm | — | 프로젝트 홈이 보이고 줄이 선택되어 있음; 명령은 answer ask를 받는다 |
| `cmd+b` | workbench | core.sidebar.toggle | — | 작업 화면이 보이고 텍스트 입력에 포커스가 없음; 명령은 side left를 받는다 |
| `opt+cmd+b` | workbench | core.sidebar.toggle | — | 작업 화면이 보이고 텍스트 입력에 포커스가 없음; 명령은 side right를 받는다 |
| `shift+cmd+j` | workbench | core.sidebar.toggle | — | 작업 화면이 보이고 텍스트 입력에 포커스가 없음; 명령은 side top을 받는다 |
| `cmd+j` | workbench | core.sidebar.toggle | — | 작업 화면이 보이고 텍스트 입력에 포커스가 없음; 명령은 side bottom을 받는다 |
| `Enter` | workbench | core.rename.commit | — | 탭 이름 변경 필드에 포커스가 있음 |
| `Escape` | workbench | core.rename.cancel | — | 탭 이름 변경 필드에 포커스가 있음 |
| `ArrowUp` | workbench | core.home.select | — | 프로젝트 홈이 보임. command는 step -1을 받음 |
| `ArrowDown` | workbench | core.home.select | — | 프로젝트 홈이 보임. command는 step 1을 받음 |
| `Escape` | workbench | core.home.search | — | 프로젝트 홈 검색 필드에 빈 값이 아닌 검색어가 있음. command는 빈 검색어를 받음 |
| `Enter` | workbench | core.home.open | — | 프로젝트 홈이 보이고 행이 선택되어 있음 |
| `Escape` | workbench | core.picker.close | — | 선택 layer가 열려 있음 |
| `Tab` | workbench | core.picker.close | — | 선택 layer가 열려 있음 |
| `shift+Tab` | workbench | core.picker.close | — | 선택 layer가 열려 있음 |
| `ArrowUp` | workbench | core.picker.focus | — | 선택 layer가 열려 있음. command는 step -1을 받음 |
| `ArrowDown` | workbench | core.picker.focus | — | 선택 layer가 열려 있음. command는 step 1을 받음 |
| ` ` | workbench | core.settings.change | — | 설정 선택 layer가 열려 있고 선택지가 강조되어 있음: Space는 그 선택지를 고르고, 선택지를 누를 때 실행되는 명령을 실행한다. 설정 값이면 core.settings.change |
| `Escape` | workbench | core.toasts.list | — | toast 목록이 열려 있음. command는 open false를 받음 |
| `Escape` | workbench | core.notices.toggle | — | 알림 센터가 열려 있음 |
| `Escape` | workbench | core.modal.dismiss | — | 네이티브 modal 메뉴가 열려 있고 키보드 포커스가 있음 |
| `Escape` | view | none | — | 플러그인 view가 키보드 포커스를 가짐. view가 키를 직접 처리하며, 넘길 때만 열린 picker의 Escape 명령을 실행한다 |
| `text input keys` | view | none | — | 플러그인 view의 텍스트 입력에 포커스가 있음. view가 키를 직접 처리하며 기본 동작을 유지한다 |

네이티브 modal 메뉴는 mode가 `menu`인 modal web view이며([네이티브 modal](native-modals.ko.md)), Wails host와 Tauri host만 만든다. mygo workbench는 picker를 직접 그리고 키보드를 유지하므로, 그 host에서는 열린 picker의 Escape, Tab, Shift+Tab과 바깥 press가 registry를 거쳐 `core.picker.close`를 실행하고, `core.modal.dismiss`는 키의 답이 아니다. view surface, 곧 탭의 본문이나 사이드바의 section에 대한 press도 picker 바깥이다: view가 그 press를 받고, host는 그것을 창 이벤트 `surface-pressed`로 workbench에 전하며, workbench는 그 press가 포커스를 옮기기 전에 `core.picker.close`를 실행한다. Wails host와 Tauri host에서는 page가 그 press를 surface의 slot에 dispatch하므로, picker layer의 바깥 press가 같은 방식으로 그것을 닫는다.

선택 layer는 [WAI-ARIA menu pattern](https://www.w3.org/WAI/ARIA/apg/patterns/menu/)의 menu다. 열릴 때 그 active item이 layer의 키보드 focus를 가지며, active item이 없으면 첫 item이 가진다. ArrowDown과 ArrowUp은 step 1과 -1로 `core.picker.focus {step}`을 실행하고, 이 명령은 focus를 다음 item과 이전 item으로 옮기며 마지막 item에서 첫 item으로, 첫 item에서 마지막 item으로 돌아간다. 이는 pattern이 Down Arrow와 Up Arrow에 정한 동작이며, layer는 열린 채로 남는다. Escape, Tab과 Shift+Tab은 `core.picker.close`를 실행한다. pattern은 Escape에 menu를 닫고, Tab과 Shift+Tab에 똑같이 focus를 menu 밖으로 옮기기 때문이다. Enter와 Space는 pattern이 focus를 가진 item을 실행하듯 focus를 가진 item을 고른다. 그 item은 window의 키보드 focus를 가진 button이고, focus를 가진 button처럼 두 키를 받으므로 두 키에는 행이 없다. `core.picker`는 focus를 가진 item의 index를 `focused`에 보고하고, 열린 layer가 없거나 layer의 어떤 item도 focus를 갖지 않으면 null을 보고한다. 열린 layer가 없을 때 `core.picker.focus`는 `no menu is open`으로 실패한다. pattern이 선택 key로 두는 Home과 End에는 행이 없다. Wails host와 Tauri host의 네이티브 menu view는 그 layer의 키를 직접 받으므로, 그 view가 layer를 보이는 동안 page는 `core.picker.focus`를 `core.picker.focus: the native menu view takes the keys of the menu`로 거부하고 `focused`를 null로 보고한다.

`core.home.search.focus`는 인자 없이 프로젝트 홈의 검색 필드 `core.home.search`에 focus한다. 표시되지 않은 프로젝트 홈은 그 화면을 보이지 않고 명시적으로 거부한다. Main-page keyboard handler와 전달된 shortcut command는 같은 동작을 사용한다. `core.focus.set`은 이름으로 노출 DOM을 선택하는 일반 명령으로 유지한다.

## 키보드 포커스

status `core.focus`는 창의 first responder를 가진 문서에서 키보드 포커스를 가진 exposed element를 `{name, index, surface}`나 `null`로 알린다. 호스트는 각 창의 first responder를 `firstResponder`의 key-value observing으로 관찰하고, 워크벤치가 ready를 알릴 때와 그 뒤 바뀔 때마다 워크벤치에 창 event `window-responder {owner, surface, document}`를 보낸다. `owner`, `surface`, `document`는 `host.window`의 `responder`와 같은 값이다. ready를 알리지 않은 워크벤치는 event를 받지 않는다. 그 ready가 현재 값을 보내기 때문이다. view surface는 자기 문서를 가진다. 그 bridge는 문서의 포커스가 움직일 때마다 포커스를 가진 exposed element를 읽고, 값이 바뀌면 view call `tab.focus`로 `{name, index}`나 `null`을 알린다. 워크벤치는 다른 값을 `view call tab.focus requires {name, index} or null, not <value>`로 거부하고, view 문서가 끝나거나 surface가 닫히면 그 값을 잊는다. 워크벤치는 둘을 합친다:

| first responder의 `owner` | `core.focus` |
|---|---|
| `workbench` | 워크벤치(shadow root 안의 surface module 포함)에서 포커스를 가진 exposed element. `surface`는 shadow root의 surface이거나 `null`이다 |
| `surface` | `surface`의 view가 `tab.focus`로 마지막에 알린 값과 그 `surface`. 알린 것이 없으면 `null` |
| `document`, `modal`, `webview`, `native` | `null`. document region, native modal, 등록되지 않은 web view, native view는 exposed focus를 알리지 않는다 |

### 키보드는 focus ring을 따른다

창이 key이고 modal이 열려 있지 않은 동안 focus ring이 있는 card의 active surface가 키보드를 가지며, 둘은 어긋나지 않는다. ring을 옮기거나 그 card의 active surface를 바꾸는 모든 경로는 키보드도 옮긴다. 새 탭, 탭 press, `core.tab.select`, `core.card.focus`, card가 남는 동안 focus된 card의 탭 닫기, 프로젝트 열기, space 복원이 여기에 든다. 각 워크벤치는 ring을 한 함수에서 옮기고, 하나의 host call `surfaceFocus {surface}`([surface의 키보드](native-surfaces.ko.md#surface의-키보드))를 보낸다. 앞선 placement가 호스트에 준 surface는 보이든 숨겨졌든 그것을 보여 주는 placement보다 먼저 호출을 보낸다. 그래서 호스트는 ring을 옮긴 press의 release에서 키보드를 주고, release 뒤의 키는 surface에 전달된다. 호스트가 아직 갖지 않은 surface는 그것을 보여 주는 placement 뒤에 호출을 받아, 준비되는 때에 키보드를 받는다. ring을 옮긴 명령은 그 이동을 보여 주는 placement와, 그 뒤 키보드 호출에 대한 호스트의 응답이 끝난 뒤에 답한다. 그래서 호출자가 응답 뒤에 보낸 키는 surface에 전달된다. surface가 키보드를 가져야 하는 동안 first responder가 워크벤치에 들어오면 surface로 돌아간다. 워크벤치 위 left press의 release는 각각 워크벤치에 decided 호출 `surfaceFocus {surface, decided: true}`를 요청하고, 워크벤치는 press의 handler들이 실행된 뒤, page는 그 release를 dispatch하는 턴에, mygo 워크벤치는 click을 실행하는 pass에, gpuikit 워크벤치는 release의 dispatch 다음 턴에, press가 바꾼 것을 반영해 그 호출을 보낸다. 대상이 그대로이거나 워크벤치가 키보드를 가질 때도 보낸다([surface의 키보드](native-surfaces.ko.md#surface의-키보드)). 빈 곳, scroll bar, divider 등 워크벤치의 어떤 element에 대한 press도 press로 센다. 반면 surface가 담지 않는 app의 child web view, 곧 native modal 문서 위의 press는 press로 세지 않는다. 그 문서는 키보드 결정에 응답하지 않으므로 그 release는 결정을 요청하지 않고 어떤 키도 기다리지 않는다.

- modal이 열려 있는 동안 키보드는 modal에 머물고, modal이 닫히면 surface로 돌아간다. 이 규칙에서 [dialog surface](plugins.ko.md#dialogs)는 종류가 `dialog`인 modal이다. 열려 있는 동안 ring이 움직여도 키보드는 움직이지 않고, 닫히면 focus ring을 가진 card의 active surface가 키보드를 받는다.
- surface가 없는 card(빈 card, 설치되지 않은 플러그인의 placeholder)와 프로젝트 홈은 키보드를 워크벤치에 둔다(`surface: null`). `Tab` 키는 빈 card의 body의 button 탭 추가([빈 카드](example-model.ko.md#빈-카드))에 서고, `Return`이나 `Space`가 그것을 누른다.
- 워크벤치의 편집 가능한 element(이름 변경 필드)는 포커스가 있는 동안 키보드를 가진다. [키보드 단축키](#키보드-단축키)에서 그 필드를 조건으로 하는 단축키가 이를 요구하기 때문이다. 필드가 포커스를 잃거나 닫히면 키보드는 surface로 돌아간다.
- 탭 pointer press는 element focus를 남기지 않는다. `Tab` 키는 여전히 탭에 멈추고, 키보드가 워크벤치에 있는 동안 그 멈춤을 유지한다.
- 사용자가 press한 sidebar의 section view는 키보드를 유지한다. ring이 그 위에 있지 않기 때문이다.
- ring은 어느 level의 content card에도 서며, group card는 ring을 받지 않는다([group card의 focus](groups.ko.md#focus)).
- 어느 content card에도 속하지 않은 pointer 누르기는 [group card의 focus](groups.ko.md#focus)가 말하듯 ring을 지운다. ring이 없으면 card가 다시 focus될 때까지 keyboard는 workbench에 남는다(`surface: null`).
- focus된 card를 닫으면 ring이 지워진다. 닫기 control, `core.card.close`, `core.layout.close`, 마지막 탭의 닫기로 닫을 때와, focus된 card를 plane에서 없애는 다른 변경이 모두 여기에 든다. 이것은 content card가 아닌 곳을 누를 때와 같다. workbench는 ring을 받을 다른 card를 고르지 않는다. 사람이 고른 card는 닫힌 card이고, workbench가 고른 card는 사람이 어느 card에도 보내지 않은 key를 받기 때문이다. ring이 없는 card나 탭을 닫으면 ring과 keyboard는 그대로 있다.

첫 `window-responder` event 전과 호스트가 없는 runtime에서는 워크벤치가 포커스를 가진다. member가 문자열이나 `null`인 `{owner, surface, document}`가 아닌 `window-responder` event는 `error: window responder: invalid window-responder event <value>`로 알린다.

## 워크벤치 status

워크벤치 선언의 각 status와 명령은 페이지가 아니라 창의 워크벤치에 대해 정의된다. 위치는 창 point로 주고, plane 좌표의 위치는 plane 좌표로 남는다. Wails와 Tauri 호스트에서는 메인 페이지가 워크벤치를 그리고, mygo 호스트는 native UI로 그린다. 목록의 워크벤치 순서는 워크벤치의 element tree에서 그 요소들이 놓인 순서이며, Wails와 Tauri 호스트에서는 메인 페이지의 문서 순서다.

| Status | 값 |
| --- | --- |
| `core.window.workbench` | `{start, startedAt, readyState, visibility, scheme, background, scale, width, height}`. `start`는 워크벤치의 시작 하나를 식별하고 `startedAt`은 그 시작 시각을 epoch 이후 millisecond로 나타낸다. Wails와 Tauri 호스트에서는 메인 페이지의 page identity와 time origin이고, mygo 호스트에서는 워크벤치를 만들 때마다 새 값이다. `readyState`는 `loading`, `interactive`, `complete` 중 하나이며, mygo 호스트는 워크벤치의 첫 표시 프레임 전까지 `loading`, 그 뒤 `complete`를 알린다. `visibility`는 창이 최소화되었거나 보이지 않는 동안 `hidden`, 그 밖에는 `visible`이다. `scheme`은 워크벤치의 color scheme(`dark` 또는 `light`)이다. `background`는 열린 모달의 배경 blur로 워크벤치를 그리는지 알린다. `scale`은 창의 backing scale이다. `width`와 `height`는 창 콘텐츠 크기를 point로 나타낸다 |
| `core.appearance` | `{mode}`: 시스템 외형, `dark` 또는 `light`. host는 시작할 때와 시스템 외형이 바뀔 때마다 값을 발행하며, 어떤 reader도 주기적으로 읽지 않는다. 워크벤치는 이 값으로 설정의 모드 `system`을 실제 모드로 정한다 ([설정](settings.md#pages)). |
| `core.window.close` | `{step, commands}`: host가 `project-close-request`로 요청했고 워크벤치가 아직 `windowClose`나 `windowCloseKept`로 끝내지 않은 창의 close. 기다리는 close가 없으면 `step`은 `null`이고, 그 밖에는 close가 기다리는 단계다. `registry`는 창이 요청 전에 시작한 registry read(Wails와 Tauri), `tabs`는 수정된 각 탭에 대한 답, `save`는 settings, geometry, tab state의 저장, `commands`는 close를 정하기 전에 시작한 command의 답(mygo), `close`는 `windowClose`나 `windowCloseKept`에 대한 host의 답이다. `commands`는 `commands` 단계가 기다리는 command의 이름을 시작 순서로 나열하고, 다른 단계에서는 비어 있다. 끝나지 않는 close는 이 status에서 읽는다 |
| `core.workbench.audit` | `{unbound}`: audit이 나열한 워크벤치의 조작 요소([사용자 인터페이스](#사용자-인터페이스)) |
| `core.activity` | `{projects, tabs}`: 창이 연 각 project, 그 각 space, content card, group card, 각 tab의 activity로, activity가 있는 것만 나열한다([activity](activity.ko.md#status)) |
| `core.pointer` | `{sequence, down, up, pressedConnected, click}`: workbench가 받은 마지막 pointer sequence다. press는 `sequence`를 늘리고 나머지 member를 새로 시작한다. `down`, `up`, `click`은 대상을 가리킨다. 대상을 둘러싼 가장 가까운 exposed element의 이름이고, 없으면 tag다. Wails와 Tauri host에서 대상은 page의 element이고 tag는 tag name이다. mygo host에는 tag가 없다. 대상은 마지막 frame의 element tree에서 pointer 위치의 가장 안쪽 element이고, tag는 그 ARIA role이며, tree의 어떤 element도 없는 자리는 `unknown`이고 `pressedConnected`는 `null`이다. 빈 자리에는 document와 workbench 모두 이름을 선언하지 않는다. tab 옆의 space 줄과 plane의 여백은 여기서 `unknown`이고 page에서는 일반 tag이며, 프로젝트 홈 본문은 여기서 scroll 영역의 role `region`이고 page에서는 일반 tag다. status bar는 exposed element이므로 item 옆의 status bar를 누르면 양쪽 모두 `core.statusbar` 또는 `core.home.status`다. release는 press와 release를 둘러싼 가장 가까운 element를 click하고, primary button만 click하며, press한 element가 release 전에 workbench를 떠나면 click이 없다. 버튼을 누르는 key나 assistive technology action은 press 없이 `click`을 기록한다. sequence는 workbench와 그것이 그리는 overlay를 다룬다. native view와 native modal은 별개의 document다. 이 값은 관찰을 식별할 뿐 판정에 쓰지 않는다 |

mygo host에서는 워크벤치의 step이 native window가 닫힌 뒤에 실행될 수 있다. 그런 step의 `core.verify`와 `core.window.workbench` read는 native code를 부르지 않고 워크벤치 오류도 표시하지 않는다. 그 밖의 read 실패는 오류 notice([알림 기록](notifications.ko.md#알림-기록))로 표시한다.

`host.window.reload`는 창의 워크벤치를 다시 시작하고, `plugins-changed`를 받거나 `core.plugins.apply`를 실행한 창도 같은 방식으로 다시 시작한다([설치](installation.ko.md#변경-적용)). 워크벤치의 새 시작을 기다리는 window check와 측정 대상은 새 page process가 아니라 `core.window.workbench`의 새 `start`를 기다린다.

### 오류 표시

사용자에게 표시하는 애플리케이션 실패는 [알림 path](notifications.ko.md)의 오류 notice다. Workbench, 프로젝트 홈, 설정 탭, card, sidebar, modal view는 같은 notice component를 쓴다. 활성 document 또는 native view는 창의 오른쪽, 종 아래에 toast를 표시하며 하단 중앙에 두지 않는다([토스트](notifications.ko.md#토스트)). Toast는 layout 공간을 차지하지 않고 기존 focus를 유지하며, 닫기 control은 `core.notices.close`를 실행한다. 보이는 toast는 status `core.toasts`가 나열한다([명령과 status](notifications.ko.md#명령과-status)). 경고나 오류 toast는 `autoDismissProblemToasts`를 켜면 `problemToastDismissSeconds`의 지연 뒤 스스로 닫힌다([표시 자리](notifications.ko.md#표시-자리)). 다시 그리거나 modal로 옮겨도 표시 시간은 다시 시작하지 않는다. Plugin surface는 선언된 애플리케이션 인터페이스로 작업 실패를 보고하고, host는 이를 오류 notice로 표시한다. Terminal program 출력과 document 콘텐츠는 각각의 표시 방식을 유지한다.

알림 path가 오류 style과 닫기 동작을 맡는다. 오류를 보고한 작업의 출처는 log, status, 철회에 유지한다. Toast를 닫으면 보이는 오류가 닫히고 애플리케이션 log 기록과 알림 센터 항목은 남는다. 실패한 작업의 control은 label과 복구 동작을 계속 제공한다. 오류 글은 알림 path의 notice, 곧 toast, card 상태줄, 알림 센터에 나타난다. 설정 행은 상태 label을 보인다. 이유가 `absent`인 누락된 setup part의 설정 행은 오류를 오류 표시 경로의 inline 형태로 그린다. 행에서 오류 색의 상태 label `없음`을 보이며 toast는 없다. Inline 형태는 `error: <where>: <text>` 기록을 나타날 때 애플리케이션 log에 한 번 쓴다. Card, 프로젝트 카드, plugin card, surface 상태 행, placeholder, debug view는 `실패`, `표면 오류`, `열 수 없음` 같은 짧은 상태 label을 muted 색으로 보인다. 알림 path와 inline 형태 밖의 어떤 element(toast, card 상태줄, 종, 알림 센터)도 오류 색을 쓰지 않는다.

| 출처 | 표시 소유자 |
| --- | --- |
| 시작, workspace 또는 layout 실패 | Workbench view |
| 프로젝트 홈 동작, project 폴더 또는 미리보기 실패 | 프로젝트 홈 |
| 플러그인 registry, 설치 또는 업데이트 실패 | 설정 탭 |
| 설정 변경, setup 또는 debug 동작 실패 | 활성 modal document 또는 native modal |
| Card, tab, sidebar 또는 plugin surface 실패와 읽을 수 없는 plugin 또는 session | Surface를 소유한 workbench view |

활성 view는 전면 focus 범위 안에 toast component를 배치한다. 프로젝트 홈과 workbench는 창 경계 안에 toast를 배치한다. Modal은 modal focus 순서 안에 닫기 control을 둔다.

표시는 각 오류의 출처를 기록한다. 처음 성공한 배치는 모든 surface가 present 된 뒤 직전 배치의 실패를 거두고, 다른 출처의 오류는 남는다. 그 present 기다림이 실패하면 아무것도 거두지 않고, 다음에 성공한 배치가 다시 묻는다. 타이머로 다시 묻지 않는다.

진행 중이거나 복구된 애플리케이션 상태는 자신이 소유한 오류만 제거한다. Tab을 닫으면 그 tab을 가리키는 오류, 곧 tab의 작업 오류, 복원된 session의 오류, 멈춘 surface의 오류, program과 activity 오류를 철회한다. 각 오류가 설명하는 상태가 tab과 함께 끝났기 때문이다. 다른 tab과 workbench의 오류는 유지한다. 한 tab의 tab state나 tab session 쓰기가 실패하면 그것은 그 tab의 그 store의 오류이고, 같은 tab의 같은 store에 대한 다음 쓰기가 성공하면 그 오류를 거둔다. 그 오류가 말하는 실패가 끝났기 때문이다. 계속 유지되는 각 오류 발생에는 안정적인 출처가 있다. 같은 kind와 title의 발생은 notice 하나로 합치고, 합쳐진 notice는 가장 최근 발생의 출처를 가진다([알림 기록](notifications.ko.md#알림-기록)). Toast의 닫기 조작은 그 notice를 `core.notices.close`로 닫고, 닫힌 발생을 다시 그려도 닫힌 채로 유지된다. 상태가 변하거나 복구된 출처에서 다음 오류가 발생하면 toast를 다시 열고 알림 센터에 새 항목을 추가하며 그 애플리케이션 log 기록을 쓴다.

## 등록

워크벤치는 코어 항목을 자기 등록소에 등록한다. 플러그인 표면 페이지는 `@soksak/plugin-api/page`로 항목을 등록한다. 코어 명령은 handler가 시작한 비동기 작업까지 handler가 끝나고, 판이 가장 새 배치를 그린 뒤 답한다. 배치를 바꾸는 명령 뒤에 배치를 읽는 쪽은 그려진 배치를 읽는다. 그려진 배치는 composition 을 아직 선언하지 않은 view 의 자리를 비워 두므로([view 표면](native-surfaces.ko.md#view-표면)), 답은 그런 선언을 기다리지 않는다. 진행 중인 선언에 대한 host 의 답만 기다리고, 그려진 배치가 가리키는 표면의 mount 실패는 그 답의 오류다. mygo 호스트는 워크벤치를 native 로 그린다. 실행 중에 frame 을 요청한 명령은, focus ring 의 이동을 포함해, 다음 frame 의 placement 가 끝나고, 그 뒤의 keyboard 호출에 호스트가 응답하고, watcher 가 그 frame 의 status 를 받은 뒤 답하므로, 답 뒤의 요청은 그 frame 의 요소를 찾는다. frame 을 요청하지 않은 실행은 바로 답한다. mygo 의 요소 요청(`element.rect`, `element.act`)은 마지막 frame 을 읽으므로, status 를 바꾼 host 의 답 뒤처럼 그려야 할 frame 이 남아 있으면 그 frame 뒤에 답하고, status 변화 뒤의 요청은 그 변화를 보이는 요소를 찾는다. 명령은 한 번 답한다. 같은 실행의 두 번째 답은 그 명령의 결함이며, workbench 는 그것을 오류 `command <name> answered a second time` 로 보이고 넘기지 않는다. mygo 창의 닫기와 워크벤치의 새 시작은 그것이 정해질 때 실행 중인 명령과 요청의 답을 기다리고, 그 뒤에 시작한 것은 기다리지 않는다: 뒤에 시작한 것은 닫기나 새 시작을 늦추지 않으며, 워크벤치의 끝이 그것을 끝낸다. 창의 표면이 처리하는 명령은 닫기가 기다리는 답이 아니다: 닫기가 그 표면을 끝내고 표면의 끝이 그 명령을 `surface-closed`로 끝내므로, 대화의 relay처럼 몇 시간을 기다리는 플러그인 명령도 닫기와 종료를 붙잡지 않는다([page 끝](hosts.ko.md#프로세스-생명주기)). mygo 워크벤치는 frame 의 status 를 frame 다음 step 에서 보낸다. 그 step 에서는 frame 의 element tree 를 읽을 수 있으므로, status 는 페이지가 render 뒤의 배치를 읽듯이 frame 이 보여 준 것을 말한다. main page 를 가진 호스트에서 명령은 그 뒤 페이지가 보낸 순서 있는 호출 모두에 호스트가 응답할 때까지 기다리므로, 명령이 연 modal 은 명령이 답할 때 창의 input 을 붙잡고 있다([native modals](native-modals.ko.md#키보드)). 기다림은 가장 새 배치를 기다리고, 기다리는 동안 더 새 배치가 예약되면 다시 기다린다. 더 새 배치가 대신한 배치는 그리지 않고 끝나기 때문이다. 그 뒤 그 그리기의 표면 slot을 읽고, slot이 가리키는 각 표면의 선언된 composition을 기다린다. 같은 표면의 이전 dispose를 기다리기 전에 mount 요청을 composition wait에 등록한다. replacement mount가 대기 중인 표면을 slot이 가리키면 그 mount를 기다리며 mount 실패를 그대로 보고한다. 이 명령이나 뒤의 명령이 제거한 표면은 기다림이 slot을 읽을 때 slot이 없다. 가장 새 그리기 뒤에 mount되지도 않고 mount 중도 아닌 표면을 가리키는 slot은 결함이며, 기다림은 `surface <id> is not mounted`로 실패한다. replacement가 없는 dispose는 mount된 상태나 대기 상태를 남기지 않는다. mounted surface entry에서 시작한 composition wait는 mount 등록이 pending이어도 해당 entry를 따른다. entry가 composition을 선언하기 전에 dispose가 시작되면 wait는 `surface <id> was disposed before declaring composition`으로 끝나며, mount 실패는 원래 오류를 반환한다. replacement mount를 기다리는 wait는 replacement entry를 따른다. 가장 새 배치가 실패하면 배치 대기열이 그 실패를 보이고, 그 배치는 표시되지 않았으므로 기다림은 slot을 읽지 않고 끝난다. 기다림 자체의 실패는 `exposure settled failed: <text>`로 쓴다. 두 경우 모두 명령은 handler의 결과로 답하며, 그 실패는 [애플리케이션 로그](hosts.ko.md#애플리케이션-로그)에 한 줄을 가진다.


Native listener 등록은 그 외에는 ready가 될 view mount나 composition wait를 지연하지 않는다. Ready 전에 등록이 reject되면 mount와 composition wait는 해당 오류로 reject된다. 워크벤치는 등록에 성공한 모든 listener를 해제하고 view-command layer를 닫으며 실패한 mounted entry를 제거한다. 이 실패 관측은 native-surface authorization에 의존하지 않는다. Ready 뒤 등록이 reject되면 workbench는 surface status로 오류를 보고하고 view를 정리해 mounted entry를 제거한다. 이미 resolve된 mount나 composition wait의 결과는 유지한다.

Listener 등록이 끝나기 전에 dispose가 시작되면 mount 작업은 기존 dispose 결과를 유지한다. 워크벤치는 이미 등록된 listener를 즉시 해제하고 나중에 등록되는 listener도 해제하며, 이후 발생한 등록 또는 cleanup 실패를 애플리케이션 오류 경로로 보고한다.
Surface별 mount registration은 이전 entry의 dispose를 기다리기 전에 예약하여 composition wait가 replacement를 따르도록 한다. Reservation에는 `mountSurfaceNow`가 새 entry를 만들 때까지 attempt 번호가 없다. Mounted entry 또는 pending reservation 재사용은 attempt를 늘리지 않는다. 새 entry는 page-local 증가 attempt 번호를 받고, entry가 desired plane에 있는 동안 registration outcome과 함께 보존된다. Registration은 entry가 mount되거나 실패할 때까지 pending이다. Composition readiness 후 listener registration이 실패하면 entry를 해제하기 전에 outcome을 실패로 바꾼다. 새로 만든 entry가 실패하면 해당 plugin, surface, attempt, failure phase, 원래 이유를 담은 error event `workbench.surface.mount.failed`를 보낸다. Release 후 시작한 composition wait는 `surface <id> is not mounted`만 보고하지 않고 보존된 attempt와 이유를 보고하며, composition readiness에서 이미 완료한 wait는 완료 상태를 유지한다. Retry reservation은 앞선 실패 outcome을 대체하고 오래된 entry의 늦은 실패는 새 record를 덮지 않는다. 따라서 성공한 retry는 앞선 실패를 상속하지 않는다. 정상 dispose는 entry record를 지우고 desired plane에서 빠진 surface는 보존된 실패도 지운다. 정상 dispose는 mount 실패가 아니며 이 event를 보내지 않는다. 실패 phase는 composition readiness를 막는 실패(ready 전 listener registration 실패 포함)에 `mount`, readiness 후 native listener registration 실패에 `listener-registration`을 사용한다. 같은 surface별 registration record가 pending wait와 보존된 실패 outcome에 함께 쓰이므로 별도 failure map은 필요하지 않다. 구조화 error event는 진단용이며 error display를 호출하지 않는다. 기존 surface status와 settled-error 보고가 계속 실패를 표시한다. `surface.registration` trace는 exposure registration을 설명하며 mount attempt나 실패 outcome은 담지 않는다.

| 함수 | 등록 대상 |
| --- | --- |
| `expose.status(name, read, subscribe)` | `read()`는 현재 값을 반환하고, `subscribe(fn)`은 값이 바뀔 때마다 `fn(value)`를 호출한다 |
| `expose.command(name, run)` | `run(params, context)`는 결과 또는 결과의 Promise를 반환한다. `context`는 `caller`([명령의 caller](#명령의-caller)), 요청이 가지면 `cids`, 요청이 표면을 지정하면 `surface`를 담는다 |
| `expose.element(name, element)` | element 항목의 요소. exposure가 그 요소에 이름을 표시한다 |
| `expose.element(name, provide)` | `many`인 element 항목에서 현재 요소들을 돌려주는 함수. 요청마다 다시 읽으므로, 행 요소를 바꾸는 목록은 지운 요소를 들고 있지 않는다. 페이지는 각 요소를 그릴 때 이름(`dataset.expose`)을 표시한다 |

네이티브 호스트는 [사이드카](sidecars.ko.md) 메시지를 전달하는 방식과 같은 방식으로 표면 페이지와 워크벤치 등록소 사이에서 등록과 요청을 전달한다. 표면 페이지가 닫히면 등록소는 그 페이지의 등록을 제거한다.

페이지는 자신을 식별하는 key, 즉 그 등록의 owner key 아래에서 등록한다. 표면 페이지는 자기 surface id 아래에서 자기 plugin을 owner로 하여 등록한다.

### 표면 문서

core view bridge는 surface start values가 있는 실제 view document에 다음 항목을 등록한다. plugin은 이를 구현하지 않는다. core는 선언을 surface start values와 함께 전달하고 `exposure.json`에 선언한다. surface page가 등록하는 core 항목은 이 네 이름과 modal view frame의 element `core.modal.place`, `core.modal.places`, `core.modal.close`([모달 문서](#모달-문서))뿐이며, `core.surface.menu`와 command로서의 `core.modal.place`, `core.modal.close`는 main document의 것이다. core document 요청은 bridge가 한 번 답하며 plugin exposure listener로 전달하지 않는다. main-page placeholder는 view의 document나 input 상태를 보고하지 않는다.

document audit는 open shadow tree를 포함하여 그 document의 모든 shared binder가 실제 연결한 항목을 집계하며, 각 binder의 `audit(root)`는 자기 binding 범위를 유지한다. binder를 dispose하면 document audit에서도 그 연결을 제거한다. document read는 현재 open shadow tree를 순회하고, document·viewport·관찰 중인 DOM·binding 변경은 watcher에 알린다. 발견한 shadow root는 각각 관찰한다. 기존 host에 binding 변경이나 관찰 중인 DOM 변경 없이 만든 unbound shadow root는 mutation notification을 만들지 않지만, 다음 document read에는 포함된다. page exit는 input listener, observer, binding subscription, exposure watch를 해제한다.

| 종류 | 이름 | 의미 |
| --- | --- | --- |
| status | `core.surface.document` | `{url, timeOrigin, readyState, themed, scale, body, viewport, filter, unbound, params}`: 문서 주소, 시간 원점, 준비 상태, 첫 테마 적용 여부, 기기 픽셀 비율, 표면 내용의 크기인 `body`(표면 요소의 상자에 그 밖으로 넘치거나 스크롤되는 내용을 더한 크기)와 표면 요소의 보이는 상자 크기인 `viewport`(모두 CSS 픽셀이며, 내용이 들어맞지 않을 때만 `body`가 `viewport`보다 크다), 루트 요소의 계산된 `filter`, 조작 요소의 audit(`core.workbench.audit`와 같은 형식), view bridge 시작 시 읽은 정확한 `window.sokSurface.params` 값의 snapshot인 `params`(`null` 포함). 값이 없거나 object 또는 null이 아니면 관측 시작을 거부하고 필드명을 보고함 |
| status | `core.surface.input` | 문서의 최근 입력 이벤트 32개(신뢰 여부 포함)를 순서대로 담는다. `pointerdown`, `pointerup`, `pointermove`, `click`, `wheel`, `keydown`에 대한 `{sequence, type, trusted, x, y, key, modifiers}`. `modifiers`는 이벤트가 담은 수정 키(`shift`, `alt`, `control`, `command`)의 목록이다. `sequence`는 1부터 기록한 이벤트마다 1씩 증가한다 |
| command | `core.surface.hit` | CSS 픽셀 단위 `{x, y}`. 그 점에 문서의 요소가 있으면 `true`를 반환한다 |
| command | `core.surface.clock` | `{}`. `{page, timeOrigin, now}`을 반환한다: view start가 설치한 문서의 page identity와, 문서의 time origin과 `performance.now()`(밀리초)이며, check가 두 native clock 읽기 사이에서 읽어 문서 시각을 native clock에 대응시킨다. WebKit은 읽을 때마다 wall clock에서 time origin을 구해 밀리초 단위로 줄이므로, 문서를 밝히는 것은 time origin이 아니라 page identity다 |

mount된 view는 애플리케이션 문서에서 자기 exposure를 소유한다: `runtime.command.register`로 등록한 명령의 요청 콜백과, main page가 그 view 대신 전달한 status·element·command 등록이다. view의 dispose는 같은 논리 표면 식별자로 다시 mount하기 전에 그 콜백과 등록을 제거한다. view가 명령을 등록하지 않았을 때와 view process가 아직 살아 있을 때도 그렇다. 호스트는 place가 그 표면을 뺄 때, 표면이 다른 문서를 읽을 때, main page가 다시 읽힐 때 표면의 close를 알리고, 제거된 project의 탭 해제처럼 place가 앞서지 않은 dispose는 그중 어느 것도 일으키지 않는다. 따라서 닫히거나 unload된 탭은 항목 이름으로 선택되지 않고, `exposure.list`는 그 등록을 세지 않는다. 반복 dispose는 그 식별자의 이후 소유자에게 영향을 주지 않는다. dispose 후 요청은 dispose된 view에 전달되지 않는다.

view는 그 표면의 네이티브 승인이 완료된 뒤에 코어·플러그인 항목을 등록한다. 호스트는 승인된 표면이 composition을 선언할 때 view를 만들기 때문이다. 승인 대기 중 받은 종료 알림이 이후 마운트의 코어 항목만 제거할 수 없어야 한다.

### 모달 문서

네이티브 모달 문서는 렌더, 배치, 테마 변경, 내용의 스크롤마다 모달 응답 경로로 키 `document`를 사용해 자기 상태를 메인 페이지에 보고하므로 요소 사각형이 press가 도달하는 자리를 이름 짓는다. 워크벤치는 이를 status `core.modal`로 공개한다. 열린 모달이 없으면 `null`이고, 있으면 `{id, mode, document, plugin}`이며, native modal의 `plugin`은 `null`이다. 열린 [dialog surface](plugins.ko.md#dialogs)는 dialog surface를 `id`로, 그 plugin을 `plugin`으로 가진 `{id, mode: "dialog", document: null, plugin}`이다. `document`는 모달 web view를 만드는 호스트에서만 알리며, 첫 보고 전에는 `null`이며 이후 `{mode, filter, htmlBackground, bodyBackground, scrimBackground, loaded, rect}`다: 렌더한 요소의 `data-native-modal`, 루트의 계산된 `filter`, 루트와 body의 계산된 배경색, 대화상자 scrim에 사용하는 `body::before`의 계산된 배경색, 문서가 첫 내용 요청의 응답을 처리했는지(적용한 변경보다 오래되어 버린 경우도 포함), CSS 픽셀 단위 요소 사각형, 그리고 문서의 이름 있는 요소를 문서 순서로 담은 `elements`: `[{name, x, y, width, height}]`.

모달 문서에는 status watch 경로가 없다. 메인 페이지는 status watch를 surface에만 전달한다. 그래서 모달 문서의 exposure port는 watch된 값을 `status <name> of document <id> cannot be sent: a modal document has no status watch route`로 거부한다. 따라서 page API는 문서 시작에서 그 port를 받아들이고, 값은 보고 없이 문서를 떠나지 않는다.

네이티브 메뉴 모달에서 Escape는 키 `core.modal.dismiss`로 응답하며, 이 키는 메뉴를 닫는 선언된 명령의 이름이다. 응답 값은 비어 있다. 메인 페이지는 그 명령을 registry로 실행하며, 네이티브 뷰는 명령을 스스로 실행하지 않는다.

모달 문서의 응답은 그 모달이 열린 모달일 때만 메인 페이지에 전달된다. host는 모달 id와 instance가 열린 모달의 것이 아닌 응답을 버리고 `host.overlay.dropped` `{id, instance, key, open}`을 기록한다. 메인 페이지는 보이지 않는 모달이나 받는 곳이 없는 모달의 응답을 버리고 `workbench.overlay.dropped` `{id, shown, key}`를 기록한다. 닫히는 모달도 마지막 상태 보고를 보내므로 버림은 오류가 아니라 `info` event이며, 기록 없이 버리는 응답은 없다.

### 표면 선택

여러 표면 페이지가 같은 이름을 등록할 수 있다. 이런 이름에 대한 `status.get`, `status.watch`, `status.unwatch`, `command.run`, `element.rect`, `element.act` 요청은 `core.surfaces`의 식별자인 `surface`를 포함할 수 있다. `surface`가 없으면 워크벤치가 포커스된 카드의 활성 탭의 보이는 [탭 오버레이](plugins.ko.md#탭-오버레이), 그 탭, 최근 배치의 보이는 표면, 마지막 등록 순서로 고른다. 그 이름을 등록하지 않은 `surface`는 1002를 반환한다. [service](plugins.ko.md#services)는 자기 plugin의 이름에 대한 `surface` 없는 요청에 먼저 답한다. 그 이름을 선언한 plugin의 service가 그 이름을 등록했으면 service를 고르고, 그다음 위의 표면을 고르므로 service가 있는 plugin의 command와 status는 layout에 기대지 않는다. plugin 자신의 view가 실행하는 view call은 여전히 호출한 view가 등록한 이름을 호출한 view에서 실행한다. service를 빼면 `surface` 없이 고르는 경우는 탭 표면과 탭 오버레이만 고른다. section 표면은 그 이름을 적은 요청과 자기 view가 실행하는 명령([view call](native-surfaces.ko.md#view-표면))에만 답한다. 한 plugin의 여러 section이 같은 이름을 등록하고, section은 `core.sidebars`가 알리는 탭을 따르기 때문이다. `surface` 없이 section을 고르는 경우는 하나다. 다른 plugin의 view가 의존 plugin과 같이 다루는 plugin([view call](native-surfaces.ko.md#view-표면))의 선언된 command를 `runtime.command`로 실행하거나 선언된 status를 `runtime.status.watch`로 따를 때, 그 주인의 service도 탭 표면도 그 이름을 등록하지 않은 동안에는 그 이름을 가장 먼저 등록한 주인의 section 표면을 고른다. plugin은 command와 status를 section만으로 제공할 수 있고, section은 숨겨져도 계속 실행되므로([section](plugins.ko.md#섹션)) 숨겨진 section도 고른다. drawing이나 place가 빼 놓은 section은 고르지 않는다. 주인의 탭 표면이 그 이름을 등록하면 watch는 `surface` 없는 다른 watch처럼 그 탭으로 옮겨 간다. 워크벤치가 자기 자신이나 view를 위해 따르는 status는 창이 더 이상 갖지 않는 표면을 고르지 않는다. 닫힌 탭은 drawing이나 place가 빼 놓은 section처럼 host가 그 view를 끝낼 때까지 등록을 유지하므로, 그동안 등록이 바뀌면 창이 갖는 표면 가운데서 다시 고르고, 그런 표면을 적은 watch는 아무 표면도 따르지 않는다.

### 명령의 caller

모든 명령의 handler, 즉 core 명령, 모듈 표면이나 state 모듈이 등록한 명령, view가 `runtime.command.register`로 등록한 명령의 handler는 context의 멤버 `caller`로 누가 요청했는지를 받는다. core는 이 값을 요청이 들어온 채널에서 정하며, 요청에서 읽지 않는다. 요청의 `surface`는 요청에 답하는 표면, 또는 core 명령이 다루는 표면을 가리키며 caller를 바꾸지 않는다. `caller`의 형태는 세 가지다:

| 형태 | 요청 |
| --- | --- |
| `{kind: "surface", surface}` | 표면이 요청했다. 그 view, section, dialog, [service](plugins.ko.md#services)가 view 호출(`runtime.command`, `runtime.command.run`)로, 모듈 표면이 표면 context의 호출로 명령을 실행했거나, 그 표면이 시작한 process가 endpoint로 보냈다. process의 표면은 `agent.surface`가 그 process에 답하는 표면이며, 호스트는 이를 연결의 socket에서 읽는다([process identity](sidecars.ko.md#프로세스-identity)) |
| `{kind: "core"}` | core가 요청했다. 누름, 키, 메뉴 항목, 다른 명령을 실행하는 core 명령 같은 workbench의 단계, 또는 `host.window.reload` 전의 project flush 같은 host의 단계다 |
| `{kind: "outside"}` | 어떤 표면도 시작하지 않은 process의 endpoint 연결이다. 그 process에는 `agent.surface`가 1014로 실패한다. 또는 애플리케이션이 열도록 요청받은 link다([딥링크](native-host.ko.md#딥링크)) |

호스트는 endpoint에서 main page나 mygo workbench로 전달하는 모든 `command.run`에 `caller`를 더하며, 요청에 `caller` 멤버가 있는 endpoint의 `command.run`은 -32602 `command.run takes no caller: the application sets it`로 거부한다. 유효한 `caller`가 없는 전달된 `command.run`은 페이지의 registry와 mygo workbench가 -32602 `command.run for <name> requires a caller`로 거부한다. view의 명령은 view 요청으로 caller를 받는다([view 명령](native-surfaces.ko.md#view-표면)). 이유는 caller를 위해 동작하는 명령, 예를 들어 session을 그 view의 탭에 보여 주는 session view가 요청이 지정한 표면을 믿지 않게 하려는 것이다. 그런 parameter는 어떤 caller든 다른 표면을 대신해 동작하게 한다. `host.*` 명령은 handler context가 없는 호스트에서 실행된다.

`@soksak/plugin-api` 0.0.73 이후의 registry는 caller 없는 전달된 실행을 거부하고, 0.0.73 이전의 core는 caller를 보내지 않는다. 그래서 0.0.73 `@soksak/plugin-api`를 쓰는 plugin은 `engines.soksak`을 `^0.0.73`으로 선언한다([repository](plugins.ko.md#repository)). 이전 `@soksak/plugin-api`를 쓰는 plugin은 그 멤버를 무시하고 0.0.73에서 전과 같이 동작한다.

## Tab memory

메인 페이지의 [메모리 절약](plugins.ko.md#메모리-절약)에는 다음 항목이 있다.

- Status `core.tab.memory`: `{enabled, delay, pressure: {level, seq}, tabs: [{tab, kind, plugin, state, reasons, hiddenAt, unloadAt, checkedAt}]}`이며 바뀔 때마다 알린다. `enabled`는 설정 `memorySaver`, `delay`는 분 단위 설정 `memorySaverDelay`, `pressure`는 마지막 [memory pressure](hosts.ko.md#memory-pressure) 보고다. `kind`는 `tab` 또는 `section`이며, section 항목의 `tab`은 그 section 표면의 id다([메모리 절약](plugins.ko.md#메모리-절약)). `state`는 `loaded`, `unloaded`, `restoring` 중 하나다. `reasons`는 탭을 보호하는 이유를 하나의 열거 `shown`, `recent`, `keep:modified`, `keep:busy`, `media`, `media-unknown`, `capture`, `form`, `kept`, `off`, `undeclared`, `background`에서 나열한다. `hiddenAt`은 탭이 숨겨진 시각이나 `null`, `unloadAt`은 다음 지연 기한이나 `null`, `checkedAt`은 `media`, `media-unknown`, `capture`를 읽은 마지막 결정의 시각이나 `null`이다. `core.surfaces`는 탭마다 같은 `state`를 알리고, unload된 표면에 대한 요청은 `tab <id> is unloaded`로 실패한다.
- Command `core.tab.unload {tab}`은 숨겨진 탭을 지금 unload한다. 사람이 직접 정한 것이므로 `recent`, `media`, `media-unknown`, `capture`, `form`을 기다리지 않는다. 남은 이유(`shown`, `keep:modified`, `keep:busy`, `kept`, `off`, `undeclared`, `background`)와 시도를 끝낸 이유에는 오류 `tab <id> is protected: <reasons>`로, 알 수 없는 탭에는 -32602(invalid params)로 실패한다.
- Command `core.tab.keep {tab, keep}`은 사람의 표시 `kept`를 정하거나(`true`) 지우고(`false`) `tab-state.json`에 저장한다. 멱등이며 바뀔 때마다 `workbench.tab.keep.changed`를 하나 낸다. 알 수 없는 탭이나 boolean이 아닌 `keep`에는 -32602로, 절대 unload될 수 없는 탭에는 이유 `undeclared`나 `background`를 담은 `tab <id> can never be unloaded: <reason>`로 실패한다.
- Command `core.service.reload {plugin}`은 창에 있는 그 plugin의 [service](plugins.ko.md#services)를 다시 시작한다. host에 `viewReload {surface}`를 보내고 `{surface}`를 답한다. 창에 service가 없는 plugin에는 `plugin <plugin> has no service in this window`로 실패한다.
- Command `core.tab.reload {tab}`은 탭의 view를 다시 시작한다(docs/spec/native-surfaces.md#view-surfaces, 항목 7). `viewReload {surface: tab}`을 호스트에 보내고 `{tab}`으로 답한다. 실패한 surface는 element `core.tab.reload`를 `다시 불러오기` control로 보이며, 이 control은 이 명령을 실행한다. 탭에 view 기록이 없으면 탭 id를 밝힌 오류로 실패한다.
- 각 탭 단추는 자기 `state`(`loaded`, `unloaded`, `restoring`)를 담은 `data-tab-state`를 가진다. 보호는 `reasons`로만 보인다.
- 명령 `core.tab.menu {tab, x, y}`는 탭 context menu를 창의 `x`, `y`에 선택 layer로 연다. 탭 버튼의 오른쪽 클릭은 menu에 항목이 있을 때 이를 실행한다. 알 수 없는 탭에는 -32602로, 절대 unload될 수 없는 탭에는 `tab <id> has no menu items`로 실패한다.
- element 이름 `core.tab.menu-keep`인 탭 context menu 항목은 binder로 `core.picker.pick`을 거쳐 골라지고 표시를 뒤집은 값으로 `core.tab.keep`을 실행한다. `core.tab.memory`의 reasons에 `kept`가 있는 동안 `core.picker`에서 `active`이며, 절대 unload될 수 없는 탭에는 없다. exposure 검사는 접두사 `core.`가 있는 이름만 읽으므로, 이 이름은 core가 선언하는 모든 element 이름처럼 그 접두사를 갖는다.

## Tab overlays

플러그인이 선언한 [탭 오버레이](plugins.ko.md#탭-오버레이)는 메인 페이지와 mygo workbench에 다음 항목을 가진다.

- Command `core.tab.overlay {tab, overlay, shown}`은 `shown`이 true면 탭 위에 오버레이 `<plugin>.<id>`를 보이고 false면 숨기며, 카드의 active 탭과 focus 카드를 지키고, 오버레이 표면 id `overlay/<tab id>/<overlay>`로 `{tab, overlay, shown, surface}`를 답한다. 아무것도 바꾸지 않는 적용도 같은 것을 답한다. 탭의 오버레이가 아닌 오버레이는 `tab overlay <overlay> does not match tab <tab>`으로 거부한다.
- Element `core.tab.overlay`: 각 카드 머리에서 보이는 탭의 오버레이 토글이며, tab strip 뒤, 카드 도구 앞에 카드 순서와 오버레이 순서로 선다. 각각 오버레이가 보이는 동안 눌린 상태(`aria-pressed`)이고, 자기가 실행하는 명령의 parameter `{tab, overlay, shown}`을 가진다. `shown`은 보이는 상태의 반대다.
- Status `core.grid`는 content card의 각 탭에 대해 `overlays` `[{overlay, label, shown}]`을 알린다.

## Modals

창의 [모달](plugins.ko.md#presentations)은 메인 페이지와 mygo workbench에서 아래 항목을 가진다.

- Command `core.url.open {url, target?}`은 `http`나 `https` 주소를 caller의 창에 있는 웹 plugin에서 `target`이 고르는 모달이나 탭으로 열고 `{target, plugin, card, tab}`을 답한다([주소 열기](cli.ko.md#주소-열기)).
- Command `core.modal.place {tab, card?, side?}`는 모달 `tab`을 그 params와 마지막 tab state를 가진 plugin의 탭으로 바꾼다. `card`가 없으면 그 자리에, 있으면 `card`에, 또는 `card`의 `side` 쪽 이웃에 놓으며 이웃이 없으면 `card`를 나누어 만든다. 모달을 끝내고 새 탭으로 `{card, tab}`을 답한다. 창의 모달이 아닌 `tab`은 `tab <tab> is no modal of window <name>`으로 거부된다.
- Command `core.modal.close {tab}`은 보이거나 기다리는 모달 `tab`을 끝내고 `{closed: true}`로 답하며, 이미 끝난 모달에도 그렇게 답한다. 창의 모달이었던 적이 없는 `tab`은 `tab <tab> is no modal of window <name>`으로 거부된다.
- Status `core.modals`: `[{tab, plugin, params, title, place: {card, side, neighbour}, opener, shown}]`. 보이는 모달이 먼저, 그 다음 기다리는 모달이 열린 순서로 오며, 없으면 `[]`이다.
- Element `core.modal.place`, `core.modal.places`(여럿), `core.modal.close`: 보이는 모달 틀의 탭으로 열기, 다른 자리 줄의 버튼, 닫기이며 view bridge가 모달 문서에 등록한다. 요청은 `surface`로 모달을 지정한다.
- Status `core.surfaces`는 보이는 모달을 `kind` `modal`로 나열한다.

## Plugin processes

메인 페이지는 [plugin process 설계](plugin-processes.ko.md#메시지와-event)의 status 네 개를 게시한다. 각 status는 plugin id를 담은 record의 목록이다. plugin process가 상태를 메인 페이지에 보고하기 전까지 각 목록은 `[]`이다.

- status `core.plugin.open-calls`: `[{plugin, count, oldestStartedAt}]`, 열린 call이 있는 각 plugin의 값이다. `oldestStartedAt`은 가장 오래된 열린 call의 시작 시각이고, 없으면 `null`이다.
- status `core.plugin.losses`: `[{plugin, abandoned, lateReplies, peerLost}]`, 각 plugin의 손실 횟수다. 응용 프로그램이 끝날 때까지 유지한다.
- status `core.plugin.views`: `[{plugin, surface, responsive}]`, 각 plugin view surface의 응답 상태다.
- status `core.surfaces`: 각 표면 항목은 `kind`를 가진다. `kind`는 탭 표면이면 `tab`, [section 표면](plugins.ko.md#섹션)이면 `section`이며, section 표면 항목은 `sidebar`도 가진다. [dialog surface](plugins.ko.md#dialogs)는 `dialog`, [service](plugins.ko.md#services)는 `service`이며 service는 `visible: false`로 나열된다. [탭 오버레이](plugins.ko.md#탭-오버레이)는 `overlay`이며, 자기 탭의 자리를 차지하는 동안 보인다. 보이는 [모달](plugins.ko.md#presentations)은 `modal`이며 보인다. 각 표면 항목은 선언된 합성의 종류인 `composition`(`view`)을 가진다. plugin이 그 표면을 선언하지 않으면 `null`이다. compositor record가 가지지 않은 mount된 view는 retained view이며([native surfaces](native-surfaces.ko.md)), `visible: false`, `dim`, `declared`와 `applied`가 `null`인 항목으로 나열되고, `exposes`, 자신의 mount의 `status`(`{phase, error}`), `composition`, `state`를 가진다. retained view는 배치가 아니다. 배치된 표면의 `declared`와 `applied`는 선언된 frame과 적용된 frame `{x, y, w, h}`이며, workbench status의 모든 위치처럼 창 point다. main page는 이것을 자기 page의 좌표로 계산하고, Linux에서 main web view가 창의 menu bar 아래에 있으므로 호스트는 `status.get`의 답, 각 `status.changed`, [창 snapshot](#창-snapshot)에서 main document group의 status 항목에서 그 `x`와 `y`에 native window facts의 main web view 자리를 더한다. `surface`를 적은 status 읽기는 page가 답한 대로 둔다(contract `exposure.surfaces.main-web-view-origin`). main page가 없는 workbench는 스스로 창 point로 알린다. placeholder에는 `declared`와 `applied`가 없다. `exposes`는 그 표면이 등록한 항목을 `<kind> <name>`으로 정렬된 순서로 나열하므로, 순서는 등록의 시점을 따르지 않는다. mount가 시작되거나, status가 바뀌거나, dispose될 때와 그 표면의 등록이 바뀔 때 알린다.

## 창

애플리케이션에는 창이 하나 이상 있고, 창마다 워크벤치와 등록소가 따로 있다. `windows.list`, `log.query`, `surface.window`, `agent.surface`를 제외한 모든 메서드는 `window`를 받는다. 이 값은 `windows.list`가 반환하는 식별자다. 더 이상 없는 창을 요청하면 오류 1003 `window "<name>" does not exist`를 반환한다. host가 요청을 받은 뒤 닫힌 창도 같다. host는 native 창을 native code에 넘기는 main thread 단계에서 읽고, 그 단계 전에 닫힌 창은 native code에 넘어가지 않고 요청을 1003으로 실패시킨다. 그런 창의 `host.window` 변경은 아무것도 알리지 않는다. 닫기는 `host.windows`에서 창이 빠지는 것으로 알려진다.

## 호스트 항목

네이티브 호스트는 같은 형식으로 소유자가 `host`인 항목을 선언하고 직접 처리한다.

화면 좌표는 주 디스플레이의 왼쪽 위를 원점으로 하고 y가 아래로 증가하는 포인트 값이다. `shown`은 모달 웹뷰가 보이고 키보드 초점을 받은 뒤 참이 된다. `order`는 창 안 웹뷰의 그리기 순서다. 메인 페이지가 0이며 값이 클수록 위에 그려진다. `background`는 `{draws, alpha}`이며 모달 웹뷰가 자기 배경을 칠하는지와 페이지 아래 배경색의 알파다.

| 종류 | 이름 | 의미 |
| --- | --- | --- |
| status | `host.window` | `{frame, pointer, content, scale, refreshRate, maximized, key, virtualKey, cursor, active, occluded, display, order, children, sheet, pageProcess, pagelessProcesses, quitting, controls, webviews, surfaces, documents, regions, modal, responder, frames, commandBuffers, settled}`: 창 프레임, 상태를 읽은 때의 화면 좌표 시스템 포인터 위치 `{x, y}`(virtual key window는 마지막 합성 입력이 있으면 그 위치), 또는 시스템이 위치를 주지 않는 까닭을 대는 글 `{unknown}`(Windows는 화면 보호기의 데스크톱이나 잠금 화면의 데스크톱 Winlogon처럼 창의 데스크톱이 아닌 다른 데스크톱이 입력을 받는 동안 위치를 주지 않으며, `unknown`은 그 데스크톱을 댄다), 콘텐츠 크기, 백킹 배율, 창이 놓인 화면의 최대 재생률(어느 화면에도 없으면 `null`), 프레임이 최대화 프레임인지, 시스템의 키 창 여부, 창이 [virtual key window](#virtual-key-window)인지, 창이 virtual key window인 동안 애플리케이션이 그 창에 정한 cursor(`cursor`: arrow, pointingHand, iBeam, openHand, closedHand, crosshair, resizeLeftRight, resizeUpDown, columnResize, rowResize, operationNotAllowed 또는 `other`. 창이 virtual key window가 아니거나 애플리케이션이 cursor를 정하지 않았으면, 그리고 Windows에서는 `null`이며, 바뀌면 호스트가 `host.window` watcher에 알린다), 애플리케이션이 실제로 활성인지, 메인 페이지를 그리는 WebContent process의 process 식별자(`pageProcess`, 그 process가 시작되기 전에는 0, 메인 페이지가 없는 호스트에서는 `null`), 애플리케이션의 page를 가졌다가 지금은 갖지 않은 채 살아 있는 WebContent process(`pagelessProcesses`, `pid` 순서의 `{pid, ending}` 행. `ending`은 그 process에 마지막으로 page를 둔 web view의 process pool(host가 그때 읽은 것)이 process cache를 두지 않아 WebKit이 마지막 page가 없어진 process를 끝낼 때 true이고, 그 cache가 process를 남길 수 있을 때 false다. 그것을 보고하지 않는 platform에서는 `null`), 다른 창이 창 전체를 가리는지(AppKit 의 가림 상태로, 창이나 그 그림자의 일부라도 보이면 보이는 창이므로 같은 자리의 두 창은 서로를 가리지 않는다. 이 값이 바뀌면 호스트가 `host.window` 감시자에게 알린다. 가려진 창의 pixel 을 재는 check 는 창 자체를 녹화하고 녹화하는 동안 `diagnostics.window.draw-covered` 를 유지하므로 다른 애플리케이션의 창은 잰 값을 바꾸지 않는다), 창의 display(`display`, 창의 가장 큰 부분을 담은 display 의 `host.screens` 안 index, 어느 display 에도 없으면 `null`), 화면의 창들 사이에서 창의 자리(`order`, `{index, count, otherInFront}`: `index` 는 모든 애플리케이션의 같은 창 level 의 창 가운데 그 창 앞에 있는 창 수로 0 이 그 level 의 맨 앞이고, `count` 는 화면에 있는 그 level 의 창 수, `otherInFront` 는 다른 process 의 창이 그 level 에서 창 앞에 창 frame 의 일부를 덮고 서 있는지다. 아무것도 보이지 않는 창은 빼며, 창이 화면에 없는 동안 `order` 는 `null` 이다. macOS 호스트는 `order` 를 다른 값을 읽은 뒤 main thread 밖에서 window server 에서 읽으므로, main thread 는 window server 를 기다리지 않는다. `display` 나 `order` 만 바뀌면 감시자에게 알리지 않으므로, client 는 창의 순서를 바꾼 뒤 상태를 읽는다), 자식 OS 창 수, 창에 붙은 sheet(`sheet`, `{kind, frame}`: `kind` 는 open panel 이면 `open`, save panel 이면 `save`, alert 의 창이면 `alert`, 그 밖의 sheet 이면 `other` 이고, `frame` 은 screen 좌표의 frame 이다. panel 은 사람의 것이고, check 는 창의 dialog 에 [`host.dialog`](#dialog) 로 답한다. sheet 는 자식 창이 아니다. sheet 가 없을 때와 Windows 에서는 `null` 이다. host 는 sheet 가 시작될 때 AppKit 이 붙인 뒤에, 그리고 끝날 때 `host.window` 감시자에게 알리므로, check 는 panel 이나 alert 가 열렸음을 `sheet` 로 기다린다), `hidden`을 포함한 창 단추 프레임, 창 좌표계의 웹뷰 프레임 `{frame, main, document, visible, focused, order}`, 네이티브 표면 `{id, frame, visible, order}`, [문서 영역](native-surfaces.ko.md#문서-영역) `{surface, document, frame, visible, focused, order, process}`, [그림 영역](native-surfaces.ko.md#그림-영역) `{surface, name, frame, visible, drawing, focused, blurred, presented, presentedFrames, error}`. `drawing`은 호스트가 공급자에게 마지막으로 보낸 [그리기](native-surfaces.ko.md#그림-영역) 상태다. `presented`는 표시 중인 그림의 `{width, height, scale, generation, raster, sequence}`이며, `generation`, `raster`, `sequence`는 호스트가 표시됨으로 기록한 프레임을 식별한다. 현재 래스터의 프레임이 표시되지 않은 동안 `presented`는 `null`이다. `presentedFrames`는 region이 attach된 뒤 호스트가 표시됨으로 기록한 그 region의 프레임 수이며, 래스터가 바뀌어도 0으로 돌아가지 않는다. 열린 네이티브 모달 `{id, mode, shown, frame, order, background}` 또는 `null`, 창의 첫 응답자 `{class, owner, surface, document}`. `owner`는 `workbench`(워크벤치를 그리는 뷰: Wails와 Tauri 호스트에서는 메인 페이지, mygo 호스트에서는 워크벤치의 surface 뷰), `surface`(surface 웹뷰, 또는 `documents`가 그 surface의 document `""`로 나열하는 view surface의 view), `document`(document region), `modal`, `webview`(등록되지 않은 웹뷰), `native`(이미지 영역이나, mygo 호스트에서도 workbench가 아닌 [input reference](endpoint.ko.md#진단-빌드)처럼 모든 웹뷰 밖의 뷰) 중 하나다. `frames`, `commandBuffers`, `settled`는 workbench의 프레임 수, commit된 command buffer 수, 창이 마지막 프레임 뒤에 settle했는지이며, Wails와 Tauri host에서는 WebKit이 workbench를 그리고 호스트가 그 프레임도 command buffer도 세지 않으므로 `null`이다. watcher는 프레임이 창을 settle 상태로 남길 때와 settle 상태를 끝낼 때 알림을 받으며, animation의 프레임마다 받지 않는다. 호스트는 한 창의 값을 한 번에 하나만 읽는다. 읽는 동안 들어온 변경은 다음 읽기 하나로 합쳐지므로, 구독은 새 값 뒤에 옛 값을 받지 않고 마지막 값은 마지막 변경 뒤에 읽은 값이다 |
| status | `host.windows` | `windows.list` 결과. 창이 열리거나 닫힐 때와 창의 제목, 프로젝트, 키 상태, 페이지 준비 상태가 바뀔 때 바뀐다 |
| status | `host.screens` | `[{x, y, width, height, scale, visible}]`: 화면 좌표의 디스플레이와 백킹 배율, 그리고 메뉴 막대와 Dock 을 뺀 영역 `visible`(최대화한 창의 프레임) |
| status | `host.dock` | 애플리케이션 Dock 메뉴 항목 제목의 순서 목록 |
| status | `host.log` | `{path, size, notices, coalesced}`: event log의 변경에 대한 가장 최근 알림([따라가기](debug.ko.md#파일)). `path`는 설정 폴더 아래의 event 파일(`logs/<name>`), `size`는 바이트 크기이고, `notices`는 시작 이후 발행한 알림 수로 250 ms에 하나까지이며, `coalesced`는 뒤의 알림에 합쳐진 알림 수다. 첫 알림 전의 값은 `{path: "", size: 0, notices: 0, coalesced: 0}`다. host는 알림마다 `host.log` 감시자에게 알린다. log만 읽는 호출의 기록을 뺀 모든 줄이 변경을 알리므로 알림 뒤 `log.query`를 요청하는 client가 다음 알림을 일으키지 않는다 |
| status | `host.buttons` | `{mask}`: AppKit이 눌렸다고 보고하는 mouse 버튼(`+[NSEvent pressedMouseButtons]`: bit 0 왼쪽, bit 1 오른쪽, 그 위 bit는 다른 버튼). 호스트는 AppKit이 mouse 버튼의 누름이나 뗌을 애플리케이션에 전달할 때(local event monitor)와 다른 애플리케이션에 전달할 때(global event monitor) 마스크를 읽고, 마스크가 바뀌면 `host.buttons` 감시자에게 알린다. 그래서 다른 애플리케이션이 최전면인 동안의 사람의 버튼도 값을 바꾼다. 합성 `input.pointer` 누름과 뗌은 AppKit의 event 전달을 거치지 않고 뷰로 가므로 값을 바꾸지 않는다 |
| status | `host.dialog` | `{pending: [{id, kind, suggestedName, directory, multiple, directories, url}]}`: client 가 이 status 를 watch 하는 동안 창이 요청한 [dialog](#dialog) |
| status | `host.sidecars` | `{closing: [{sidecar, surface}], outdated: [{sidecar, running, installed, sessions, surfaces}]}`: 호스트가 `closed`를 보냈고 사이드카가 아직 답하지 않은 표면([사이드카](sidecars.ko.md#메시지))과, 서비스가 설치된 것과 다른 version으로 도는 persistent 사이드카([persistent services](persistent-services.ko.md#updates)) |
| command | `host.menu.select` | 애플리케이션 메뉴 항목 `{menu, title}`을 실행한다. 제목이 `menu`인 하위 메뉴에서 제목이 `title`인 항목이다 |
| command | `host.menu.open` | 애플리케이션 메뉴에서 제목이 `menu`인 하위 메뉴를 창 main page 좌표의 점 `{x, y}`에 system의 popup menu로 보이고, popup이 닫히면 답한다. 항목을 고르면 그 항목이 `host.menu.select`처럼 실행된 뒤 그 제목으로 `{item}`을, 고르지 않고 닫히면 `{item: null}`을 답한다 |
| status | `host.menu` | 애플리케이션 메뉴. 구분선을 뺀 하위 메뉴마다 `[{title, items: [{title, key}]}]`이며, `key`는 수정 키 `ctrl`, `opt`, `shift`, `cmd`를 이 순서로 `+`로 이은 뒤 키를 붙인 단축키이거나 빈 문자열이다 |
| command | `host.window.close` | 창의 일반 닫기 동작으로 창을 닫는다 |
| command | `host.window.move` | 창 프레임 원점을 화면 좌표 `{x, y}`로 옮긴다 |
| command | `host.window.raise` | 창을 이 애플리케이션과 다른 애플리케이션의 같은 창 level 의 모든 창 앞으로 놓으므로 `order.index` 가 0 이 된다. 애플리케이션을 활성화하지 않고 창을 key 나 main 으로 만들지 않으므로, 사람은 쓰던 애플리케이션과 창을 그대로 쓴다. 화면에 놓이지 않은 창(닫혔거나 최소화됐거나 한 번도 보이지 않은 창)은 -32603 으로 거부하고 그대로 둔다. AI 가 사람처럼 애플리케이션을 쓰는 기능으로, 예를 들어 작업하는 창을 보이게 할 때 쓴다. window check 는 이것을 쓰지 않는다: check 는 사람의 창 뒤에서 돌고 가려진 창을 잰다([창의 순서](#창의-순서)) |
| command | `host.window.lower` | 창을 이 애플리케이션과 다른 애플리케이션의 같은 창 level 의 모든 창 뒤로 놓으므로 `order.index` 가 `order.count - 1` 이 된다. 활성 애플리케이션, key 창, main 창을 바꾸지 않는다. 화면에 놓이지 않은 창은 -32603 으로 거부한다. `host.window.raise` 처럼 AI 의 애플리케이션 사용을 위한 것이고 window check 를 위한 것이 아니다 |
| command | `host.window.maximize` | 창을 최대화한다. `{on: false}`이면 원래 크기로 되돌린다 |
| command | `host.window.fullscreen` | 전체 화면으로 바꾸거나 `on`이 false 이면 되돌린다. 전환이 끝난 뒤에 답한다. macOS 는 전환 중의 요청을 무시하므로 호스트가 그 전환이 끝난 뒤에 적용한다. macOS는 최소화되었거나, 보이지 않거나, sheet를 보이는 창의 요청도 무시하므로 호스트는 그런 요청을 곧바로 1006으로 거절한다. 그런 원인 없이 macOS가 그 turn에 무시한 요청은 1006 `macOS did not start the full screen transition`로 실패한다. 창 닫힘은 기다리는 요청을 1003으로 실패시키고, 마지막 요청의 상태가 목표이므로 뒤의 요청은 기다리는 요청을 1006 `a later full screen request replaced the request`로 실패시킨다. AppKit은 시작한 뒤 실패한 전환을 framework가 소유한 창의 delegate에 `windowDidFailToEnterFullScreen:`이나 `windowDidFailToExitFullScreen:`으로 알린다. 호스트는 그 delegate에서 둘 다 받고, 그 실패는 요청을 1005 `macOS failed the full screen transition`로 실패시킨다. 요청에는 한도가 없다 |
| command | `host.window.resize` | 콘텐츠 영역 크기를 point 단위 `{width, height}`로 바꾼다. 1보다 작은 너비나 높이는 `width and height must be at least 1`로 거부한다(`docs/spec/cases/window-resize.json`) |
| command | `host.window.reload` | 창의 워크벤치를 저장된 상태에서 다시 시작하고 워크벤치가 준비를 알린 뒤 완료한다. 그 준비 전의 창 닫힘과 페이지 프로세스 끝은 1003으로 실패시킨다([page 다시 읽기](native-host.ko.md#page-다시-읽기)). Wails와 Tauri 호스트는 메인 페이지를 다시 로드하고, mygo 호스트는 native 워크벤치를 다시 만든다 |
| command | `host.window.presented` | 메인 페이지와 표시 중인 modal이 현재 배치를 화면에 표시하고, 표시 중인 모든 그림 영역이 정확한 현재 래스터를 표시한 뒤 완료된다. 먼저 창의 workbench에 마지막 배치(`workbench.placement.last`)를 묻는다. 이 method는 workbench가 만들었거나 들고 있는 배치가 끝나면 답하고, 그 배치가 실패하면 그 실패로 답한다. 그다음 연속 갱신이 끝나기를 기다린다. 창의 열린 표면 배치 트랜잭션이 먼저 커밋되기를 기다린다([네이티브 표면](native-surfaces.ko.md), [표면 합성](surface-composition.ko.md)). 각 단계는 자기 이벤트로 끝나며 자기 한도가 없다. workbench의 답, 연속 갱신의 끝, 표시 중인 modal의 첫 paint, 숨김, 닫힘, 교체 또는 WebContent 프로세스 끝, 창의 settled 표시, 보이는 각 그림 영역의 현재 래스터의 표시나 실패이며, 그 공급자 연결의 끝이나 영역 닫힘은 래스터 기다림을 실패시킨다. 창 닫힘이나 메인 페이지 프로세스의 끝은 명령을 1003으로 실패시키고, 요청을 보낸 endpoint 연결의 끝은 답 없이 요청을 끝내며, 실패한 단계는 그 실패로 답한다. 그 상태를 보여 주는 화면 갱신 시각(ms, 녹화 프레임 시각과 같은 시계) `{displayed}`를 반환한다(표시 뒤 창이 있는 화면의 다음 갱신이며, 첫 load 뒤 드러나기를 기다리는 창([page start](native-host.ko.md#page-시작))은 그때까지 아무것도 보이지 않으므로 드러난 뒤의 갱신. 창이 어느 화면에도 없으면 호출 시각) |
| command | `host.hit` | 창 좌표의 점 `{x, y}`를 소유한 대상을 반환한다: 워크벤치면 `{kind: "workbench"}`(Wails와 Tauri 호스트에서는 그림 영역이 DOM 입력을 받으므로 여기에 속하고, 각 boundary의 grab area를 포함한 window overlay도 여기에 속한다, [표면 합성](surface-composition.ko.md). mygo 호스트에서는 web view와 surface host를 담는 native view 바깥의 모든 점이며, boundary의 grab area처럼 워크벤치가 native view 위에 pointer를 받는 element를 그린 점도 여기에 든다, [surface host container](native-surfaces.ko.md#surface-host-container)), 문서 영역이면 `{kind: "document", surface, document}`, 네이티브 hit 이면 `{kind: "native", identifier, view}`다. 네이티브 뷰가 없으면 `view`는 `null`, 있으면 hit-test 된 실제 leaf 뷰의 창 콘텐츠 좌표 프레임과 클래스 `{class, frame}`를 담는다 |
| command | `host.dock.select` | 제목이 `{title}`인 Dock 메뉴 항목을 실행한다 |
| command | `host.quit` | 대기 중인 저장을 포함한 일반 애플리케이션 종료를 요청한다 |

### 창의 순서

`host.window` 의 `display` 와 `order`, `host.window.raise`, `host.window.lower` 는 사람처럼 애플리케이션을 쓰는 AI 가 창이 화면에서 어디에 있는지 알고, 사람이 창을 누르거나 시스템의 창 목록으로 하듯 창을 앞으로 가져오거나 뒤로 보내게 한다. 다만 사람에게서 활성 애플리케이션이나 key 창을 빼앗지 않는다. 모든 호스트의 제품 항목이고, `sok` 는 선언된 command 로(`sok host.window.raise [window]`), MCP server 는 tool `command_run_host_window_raise` 와 `command_run_host_window_lower` 로, `@soksak/window-check` 의 session 은 `raise()` 와 `lower()` 로 실행한다. Windows 호스트는 `host.window.raise` 와 `host.window.lower` 에 `host.window.raise is not implemented on this platform` 과 `host.window.lower is not implemented on this platform` 으로 답한다.

window check 는 이것을 쓰지 않는다. check 는 사람의 창 뒤에서 돌고 가려진 창을 창 자체로 재므로(`diagnostics.window.draw-covered`) 창의 순서는 측정의 조건이 아니다. 창의 순서를 바꾸는 e2e check 나 `@soksak/window-check` 의 함수는 그것을 지키는 `packages/window-check` 의 test 에서 실패한다.

### Dialog

`host.dialog` 는 창이 요청한 dialog 에 사람이 panel 에 답하듯 client 가 답하게 한다. 그래서 파일을 저장하거나 여는 check 는 자기 폴더에서 그 일을 하고, 사람에게 panel 을 띄우거나 사람의 폴더에 쓰지 않는다.

- client 가 하나라도 창의 `host.dialog` 를 watch 하는 동안, 창이 요청한 dialog 는 panel 을 띄우지 않는다. 그 요청은 `pending` 에서 `{id, kind, suggestedName, directory, multiple, directories, url}` 로 기다리고, watcher 는 새 값을 받는다. `kind` 는 host 의 save panel 과 folder panel(debug view 의 저장, project 안 파일 배치, project 폴더 선택)에 대해 `save` 나 `folder`, page 의 file input(`<input type=file>`)의 open panel 에 대해 `open`, page 의 다운로드 위치에 대해 `download` 다. `suggestedName` 은 panel 이 제안하는 이름, `directory` 는 panel 이 여는 폴더, `multiple` 과 `directories` 는 file input 이 받는 것, `url` 은 다운로드의 주소이며, 그 kind 에 없는 것은 `null` 이다.
- `input.dialog.answer` 는 `paths` 로 고르고 `cancel: true` 로 취소한다. 호출자는 panel 의 선택이나 취소를 받듯 그 답을 받으므로, panel 뒤의 검사(파일이 project 안에 놓이는지 등)가 그대로 적용된다. 답은 사람의 panel 과 같은 검사를 거친다. `save` 와 `download` 는 있는 폴더 안의 절대 경로 하나를 받는다. 그 이름은 비지 않고 `:` 를 담지 않으며 `.` 로 시작하지 않고, 폴더를 가리키지 않으며, `replace` 가 true 가 아니면 있는 파일을 가리키지 않는다. `folder` 는 있는 폴더 하나를 받는다. `open` 은 있는 경로를 하나 이상 받고, `multiple` 이 아니면 하나만, `directories` 가 아니면 파일만 받는다. file input 의 `accept` type 은 답을 제한하지 않는다. WebKit 은 그것을 private interface 로만 panel 에 주기 때문이다. 거부된 답은 규칙과 경로를 말하고, 요청은 그대로 기다린다. `download` 의 답은 다운로드가 끝날 때 돌아오고, 실패한 다운로드는 그 오류와 함께 돌아온다.
- 마지막 watch 의 끝(`status.unwatch` 또는 연결의 닫힘)과 창의 닫힘은 그 창에서 기다리는 모든 요청에 cancel 로 답한다. Wails 와 mygo host 에서는 요청한 page call 의 끝도 그 요청을 지운다.
- watch 가 없으면 panel 은 사람에게 뜨고 사람의 것이다. 흉내 입력은 그것을 움직이지 않는다([virtual key window](#virtual-key-window)). watch 가 없는 page 의 다운로드는 framework 가 두는 곳에 가고, framework 가 두지 않는 web view 에서는 사람의 다운로드 폴더에 그 폴더의 어떤 파일도 갖지 않은 이름으로 간다(`report.txt` 다음은 `report 2.txt`). 세 host 의 모든 web view 가 다운로드한다.

## 메서드

클라이언트는 다음 JSON-RPC 2.0 메서드를 호출한다.

| 메서드 | 매개변수 | 결과 |
| --- | --- | --- |
| `windows.list` | 없음 | `[{window, title, project, key, ready}]`. `project`는 창에 마지막으로 열린 프로젝트의 루트 디렉터리이며, 창에 열린 프로젝트가 없으면 `null`이다. 창의 마지막 프로젝트를 해제하면 창 제목도 프로젝트 홈의 제목으로 돌아간다. `ready`는 창의 메인 페이지가 준비를 알린 뒤 참이고 로드하는 동안 거짓이다. 페이지가 로드 중인 창에 대한 요청은 1003으로 실패한다 |
| `log.query` | 질의 매개변수, `window` 없음 | `{rows, next, tail, scanned, rejected}`: 설정 폴더의 event 파일의 event page 하나([endpoint](endpoint.ko.md#log-query), [logging](logging.ko.md#질의)) |
| `exposure.list` | `{window, owner?}` | `{status, commands, element}`: 코어, 호스트, 로드된 플러그인의 선언 항목을 선언 형식으로 반환한다. 각 항목에 `registered`가 있다. `owner`가 `host`이면 호스트 항목만 반환하며, 호스트가 main page 없이 답하므로 page가 시작하지 않은 동안에도 목록이 나온다. 다른 `owner`는 `exposure.list owner must be host`로 거부한다. `sok command`는 `host.` 명령을 호스트 항목으로 검사한다 |
| `exposure.snapshot` | `{window, surface?}` | [창 snapshot](#창-snapshot): 창의 모든 선언 항목을 owner와 그것을 등록한 surface로 묶고, 등록된 각 status의 현재 값과 각 element 항목의 element를 함께 담는다 |
| `surface.window` | `{surface}` | `{window, space}`: 지금 그 tab surface를 layout에 가진 창과 그 layout의 space, 또는 그 section surface를 sidebar에 그리는 창과 `null`인 `space`. section은 sidebar에 속하고 어느 space의 layout에도 속하지 않기 때문이다. Host는 `ready`인 창마다 `windows.list`의 순서로 main page에 `surface.window {surface}`를 묻고, page 또는 mygo host의 workbench는 창이 연 project들의 space 가운데 그 tab을 layout에 가진 space를 `{space}`로 답하며, 보이는 space는 현재 layout에서, 다른 space는 저장된 layout에서 찾는다. 창의 sidebar가 그리는 section surface에는 숨겨졌거나 memory saver가 unload했어도 `{space: null}`로 답하고, 없으면 `null`로 답한다. Space를 답한 첫 창이 결과가 된다. 그런 창이 없을 때 `ready`가 아니거나 목록 뒤에 page가 끝난 창은 그 surface를 가질 수 있으므로, 요청은 그런 첫 창에 대해 1003 `window "<id>" is not ready`를 반환하고, 그런 창도 없으면 1012 `surface <id> is in no window`를 반환한다. `surface`가 없거나 비어 있으면 -32602 `surface must be a non-empty string`을 반환하고, `null`, `{space}`, `{space: null}`이 아닌 page의 답은 그 답의 글과 함께 -32603을 반환한다 |
| `agent.surface` | 없음, 또는 `{}` | `{surface}`: 연결을 만든 프로세스의 surface. 호스트는 그 프로세스를 요청이 아니라 socket에서 읽는다. 그 프로세스의 조상 가운데 parent가 sidecar인 가장 가까운 조상을 그 sidecar가 시작한 surface다([프로세스 identity](sidecars.ko.md#프로세스-identity)). 어느 surface에도 속하지 않는 프로세스는 1014로 실패한다 |
| `status.get` | `{window, name, surface?}` | 현재 값 |
| `status.watch` | `{window, name, surface?}` | `null`. 이후 `status.unwatch`를 받거나, 연결이 닫히거나, 값의 producer가 끝날 때까지 값이 바뀔 때마다 호스트가 `status.changed` 알림 `{window, name, surface?, value}`를 보낸다. page가 현재 값을 보내고 나서 답한다. 호스트는 plugin에 reply를 먼저 쓰고, 그다음 기다리던 값을 쓴다. 연결의 `status.watch`가 답을 받지 못한 동안 도착한 그 status의 `status.changed` 알림은 reply 뒤에 쓰므로, page가 status의 첫 감시에 답하기 전에 보내는 현재 값([전달](#전달))은 reply 뒤의 첫 알림이다. 호스트는 모든 연결을 통틀어 status의 첫 감시에만 page에 `status.watch`를 보내므로, 다른 연결이 이미 감시하는 status를 감시하는 연결은 현재 값을 받지 않고 그 첫 알림은 다음 변경이다. `surface` 값이 다른 감시는 서로 별개다. `surface`가 있는 감시의 producer는 그 surface가 닫히거나 그 document가 바뀔 때 끝나고, 창의 모든 감시의 producer는 창이 닫힐 때 끝난다. 그 끝의 차례에 호스트는 감시를 가진 각 연결에 앞서 보낸 `status.changed` 알림 뒤로 종결 알림 `status.ended {window, name, surface?, reason}`를 한 번 보내고(`reason`은 `surface-closed` 또는 `window-closed`), page에 `status.unwatch`를 보내지 않고 감시를 지우므로, 뒤의 같은 이름과 surface의 `status.watch`는 새로 시작한다. `sok status --watch`는 종료 상태 1과 오류 `status <name> ended: <reason>`으로 끝나고, `@soksak/client`의 `watch`는 그 오류와 code `ENDED`로 reject한다. 감시의 값을 기다리는 client는 그것을 결정하는 이벤트(호출자를 만족시키는 값, 종결 알림 `status.ended`, `status.watch`나 `status.get`의 실패한 답, predicate의 오류, 연결 닫힘)의 turn에 호출자를 settle하고, 그 뒤에 끝나지 않은 감시를 `status.unwatch`로 끝낸다. 그래서 어떤 호출자도 unwatch의 답을 기다리지 않는다. 그 기다림에는 시간 제한이 없고, MCP server의 `status_watch_once` 도구도 같이 기다린다. 그 `status.unwatch`의 거절도 code가 무엇이든 host의 감시를 끝내므로, client는 연결을 유지하고 어떤 호출자도 실패시키지 않는다. 감시의 호출자는 모두 unwatch를 보내기 전에 settle했고 그 결과를 지킨다. 연결이 열려 있는데 host의 거절이 아닌 이유로 실패한 unwatch는 연결을 실패시킨다 |
| `status.unwatch` | `{window, name, surface?}` | `null` |
| `command.run` | `{window, name, params, surface?, cids?}` | 명령 결과. `cids`는 실행의 원인인 상관 식별자이며, view의 명령이 받는다([view 표면](native-surfaces.ko.md#view-표면)). 요청은 `caller`를 받지 않는다. 호스트가 연결의 [caller](#명령의-caller)를 더한다 |
| `element.rect` | `{window, name, index?}` | `{x, y, width, height}`: 소유 문서의 CSS 픽셀로 나타낸 요소의 `getBoundingClientRect()`, `zoom`: 요소의 유효 CSS zoom으로, 요소와 flat tree의 각 ancestor의 computed `zoom`을 곱한 값, `role`: 요소의 ARIA role, 그리고 창 좌표로 나타낸 문서 원점 `{document}`. 묶거나 글자만 담는 요소의 `role`은 null이고 모든 host가 null로 답한다. 페이지에서는 `div`, `span`, `role="group"`이고 mygo workbench에서는 element tree의 group과 text이다. 그 밖에는 페이지에서 role 속성의 첫 토큰, 없으면 태그와 input type의 암묵 role, 그것도 없으면 contenteditable 요소의 `textbox`이고, mygo workbench에서는 element tree에 있는 요소 role의 ARIA 이름이다. CSS `zoom` subtree 안에서 WebKit 7624 이후는 CSS Viewport zoom object model이 정의하는 대로 zoom을 적용한 rectangle을 보고하고, 그 이전 WebKit은 `zoom`으로 나눈 rectangle을 보고한다 |
| `element.act` | `{window, name, index?, action, value?, event?}` | `null`. `action`은 `click`, `input`, `dispatch` 중 하나다. 페이지는 `isTrusted`가 false인 합성 DOM 이벤트를 받는다 |
| `input.pointer` | `{window, pointer?, x, y, phase, button?, deltaX?, deltaY?, clicks?, activate?}` | `null`. `pointer`는 입력의 pointer 이름으로, `a-z`, `0-9`, `-`로 된 1~32자이며 기본값은 `main`이다. 다른 값은 -32602를 반환한다([named pointers](#named-pointers)). 창 좌표를 쓴다. `phase`는 `move`, `down`, `drag`, `up`, `scroll` 중 하나다. `button`은 `left`(기본값) 또는 `right`다. `deltaX`, `deltaY`는 포인트 단위 스크롤 거리다. `clicks`는 `down`과 `up`에 적용하며 event의 click count로, 1(기본값)부터 3까지의 정수다. double click은 1로 `down`, `up`을 보낸 뒤 2로 `down`, `up`을 보낸다. `activate`는 `move`에 적용한다. 그 밖의 field는 -32602를 반환한다 |
| `input.text` | `{window, phase, text?, selection?, replacement?}` | `null`. 조합의 한 단계를 창의 key responder의 text input client, 곧 first responder부터 위로 올라가며 marked text를 받는 가장 가까운 view에, 시스템 입력기가 활성 애플리케이션의 키 창에 주듯 준다. `mark`는 marked text `text`와 그 안의 선택 범위 `selection` `{start, length}`를 정하고(`setMarkedText:selectedRange:replacementRange:`, `selection`이 없으면 caret은 text 끝에 선다), `insert`는 `text`를 넣고 조합을 끝내며(`insertText:replacementRange:`), `unmark`는 marked text를 그대로 확정하고(`unmarkText`) `text`, `selection`, `replacement`를 받지 않는다. `replacement` `{start, length}`는 `mark`나 `insert`가 바꾸는 문서 text의 범위이고, 없으면 입력기처럼 marked text나 선택을 바꾼다. 범위는 UTF-16 code unit으로 센다. `selection`은 `mark`에만 쓰고 `text` 안에 있어야 한다. 창은 `input.key`처럼 키보드를 받는다: 실제로 활성이 아닌 애플리케이션에서는 [virtual key window](#virtual-key-window)가 된다. 그런 client가 없는 창은 -32602 `the window has no text input client that takes the text`를, 다른 잘못된 parameter는 -32602를 반환한다. Windows에서는 host가 어느 창에서든 web view의 DevTools protocol로 page의 focus된 요소에 단계를 준다. `mark`는 `Input.imeSetComposition`, `insert`는 `replacement`가 주어지면 그 범위에 text를 놓는 `Input.imeSetComposition` 뒤의 `Input.insertText`, `unmark`는 마지막 `mark`의 text를 담은 `Input.insertText`다 |
| `input.dialog.answer` | `{window, id, paths?, cancel?, replace?}` | `null`. 창의 `host.dialog` 요청 `id` 에 문자열 배열 `paths` 로 답하고(save 와 download 는 `replace` 를 함께 받는다), `cancel: true` 로 취소한다([dialog](#dialog)). 비지 않은 `id` 가 없는 답, `paths` 와 `cancel` 을 함께 가진 답, 둘 다 없는 답, cancel 의 `replace`, 더 기다리지 않는 요청의 답, 요청이 받지 않는 답은 -32602 를 돌려준다 |
| `input.key` | `{window, key, text?, modifiers?, phase}` | `null`. `key`는 키 이름(`Enter`, `Tab`, `Escape`, `Backspace`, `Delete`, `Space`, `ArrowLeft`, `ArrowRight`, `ArrowUp`, `ArrowDown`, `Home`, `End`, `PageUp`, `PageDown`) 또는 문자 하나다. `text`는 키가 입력하는 문자열이며, 없거나 비어 있으면 키 이름이 event의 문자를 정한다. `modifiers`는 `shift`, `control`, `option`, `command`의 배열이다. `phase`는 `down` 또는 `up`이다 |
| `input.virtual.end` | `{window, reason}` | `null`. 가상 key window를 reason과 함께 끝낸다. 멱등이고 가상 key window가 아닌 창은 null로 답하며, 끝은 `native.input.virtual` 기록 한 건에 `reason`을 남긴다([virtual key window](#virtual-key-window)). `reason`이 없거나 비면 -32602다. Windows에서는 DevTools protocol이 활성으로 보이게 한 web view의 focus emulation, 즉 Windows의 virtual key window를 끝낸다 |

`index`는 0 이상의 정수이며, 타입이 다른 `index`를 준 요청은 -32602로 거부한다.

열린 dialog 는 그 바깥의 모든 element 를 inert 로 만든다. dialog 는 종류가 `dialog` 인 modal, 곧 debug view, 또는 [dialog surface](plugins.ko.md#dialogs) 이고, 종류가 `menu` 인 modal 인 picker 는 어떤 element 도 inert 로 만들지 않는다. main page의 error toast는 창의 가장 위 layer이므로 dialog surface 뒤에서 inert가 아니다([toast overlay](native-modals.ko.md#toast-overlay)). inert element 는 layout 을 유지하므로 dialog 가 덮고 있어도 `element.rect` 는 그 사각형을 답하고, 어떤 점이 무엇을 가리키는지는 `host.hit` 이 답한다. inert element 에 대한 `element.act` 는 어느 document 에서든 1010 과 메시지 `element <name> is behind the open dialog and takes no action` 을 돌려준다.

네이티브 포인터 주입은 pointer와 버튼별로 누름을 받은 뷰를 누름의 창과 함께 유지한다. 포인터가 다른 뷰를 가로질러도 끌기와 뗌을 그 뷰에 전달하며 뗌의 수신 확인은 누름을 받은 문서를 기다린다. 그 창에서 pointer의 일치하는 누름 없는 끌기·뗌, pointer가 같은 버튼을 누른 상태에서의 추가 누름, 제거된 누름 대상 뷰는 명시적 입력 거부를 반환한다. 스크롤과 버튼 없는 이동은 현재 포인터 위치를 사용한다.

workbench page와 card 요소는 app DOM document를 공유하고 view surface는 자기 document를 가진다. main registry는 선택된 surface가 답할 때 view 내부 `element.rect`에 현재 applied view 원점을 한 번 더한다. view의 native page zoom은 1이고 CSS sizing은 이미 element rectangle에 반영되므로 text-size나 capture scale을 곱하지 않는다. 반환된 rectangle은 app-document 좌표, 곧 main web view의 page 좌표이고, main page는 그 `document` 원점을 `{x: 0, y: 0}`으로 답한다. applied frame이 없으면 surface 식별자를 담아 실패하며 zero origin으로 대체하지 않는다. hidden 또는 zero-size view도 자기 applied origin을 사용한다. native modal은 별도 document이므로 rectangle은 modal-local 좌표를 유지하고, main page는 그 `document` 원점을 실제 modal frame 원점으로 답한다. page는 이 원점을 자기 page 좌표로 둔다. native modal 루트 안의 모든 요소는 이렇게 답한다. native modal이 사람이 보는 사본을 그리고 그 사본은 main document와 따로 굴러가고 다시 그려지기 때문이다. modal document가 자기 상태의 `elements`로 이름 있는 요소의 rectangle을 보고하고, 그 보고 전이나 보고에 없는 요소를 요청하면 실패한다. 숨겨진 요소의 빈 상자나 사본의 스크롤이 옮겨 버린 자리는 답하지 않는다. modal 루트 자체는 main document의 rectangle을 유지한다. main document가 그 배치를 가지고 있기 때문이다. 사본은 루트의 자식들을 담을 뿐 그 이름의 요소는 없다. 호스트는 main page가 답한 각 `element.rect`의 `document` 원점에 창 안의 main web view 원점을 한 번 더하므로, 답의 `document`는 창 좌표, 곧 `input.pointer`의 좌표다. 이 원점은 native window facts에서 main web view의 자리, 곧 `host.window`가 `webviews`에서 main web view에 보고하는 frame이다. page는 창 안에서 자기 web view의 자리를 읽을 수 없기 때문이다. Linux에서 Wails, Tauri, gpuikit 호스트는 main web view를 창의 `GtkMenuBar` 아래에 배치하므로, page 좌표의 rectangle을 누르면 menu bar를 누른다. 유한한 `document` 원점이 없는 main page의 답과, facts에 main web view가 없는 창은 빠진 값을 밝히는 오류로 요청을 실패시킨다. client는 보고된 document origin을 정확히 한 번 더하며 surface kind나 card placement에 따라 보정하지 않는다. mygo 호스트에서 워크벤치의 요소에 대한 `element.rect`는 창 point로 나타낸 요소의 frame을 `zoom` 1, `document` `{x: 0, y: 0}`으로 반환하고, `element.act`는 `click`과 `input`을 받는다. `dispatch`는 `the mygo workbench has no DOM events`로 실패한다. view 페이지의 요소는 모든 호스트에서 모든 동작을 유지한다.

호스트는 `input.pointer`와 `input.key`를 네이티브 이벤트로 전달하며 페이지는 신뢰 이벤트를 받는다. 애플리케이션은 활성화하지 않는다. `move`의 `activate: true`는 활성화를 흉내 낸다. 입력은 창이 앞에 있든, 다른 창에 가려졌든, 어느 display에도 없든, 애플리케이션이 활성이든 아니든, 시스템 포인터가 어디에 있든 같게 동작한다: 창 좌표로 창의 view에 가고 시스템 cursor를 움직이지 않는다. macOS에서는 다음과 같다.

- 실제로 활성인 애플리케이션에서 키 창으로 보내는 키는 사람의 키처럼 창 번호를 담아 `-[NSApplication sendEvent:]`로 보내므로 Command+C와 Command+V 같은 key equivalent는 AppKit이 판단한다. 다른 창이 키 창인 동안 어떤 창으로 보낸 키는 사람의 키가 그 창에 전달될 수 없으므로 전달하지 않고 1006을 반환한다. 비활성 애플리케이션에서 키는 창을 [virtual key window](#virtual-key-window)로 만든다. 이 창은 Command나 Control이 있는 key down을 먼저 key equivalent로 제시하고, 받는 곳이 없는 키는 사람의 키처럼 `-[NSApplication sendEvent:]`로 가므로 local event monitor가 본다. 스크롤은 `-[NSWindow sendEvent:]`로 보낸다. virtual key window의 누름은 그 창에서 다른 pointer가 누름을 쥐지 않은 동안 사람의 누름처럼 `-[NSApplication sendEvent:]`로 가므로 local event monitor가 보고 끌기와 뗌도 그 길을 따른다. 비활성 창의 다른 누름은 AppKit이 비활성 창의 누름을 뷰에 전달하지 않으므로 좌표의 뷰에 직접 보내고 이후 끌기와 뗌은 그 누름 대상을 유지한다. 그 뷰는 content view의 뷰다. 제목 표시줄의 버튼은 그 밖에 있는 창 frame의 뷰이고 자기 event loop 에서 누름을 추적하므로, 누름은 그 버튼에 전달되지 않는다.
- 웹뷰에 대한 `down`과 `up`은 그 웹뷰의 문서가 신뢰 `pointerdown` 또는 `pointerup`을 받은 뒤 반환한다. 페이지가 볼 수 없는 별도 WebKit content world의 스크립트가 수신을 알린다. 수신이 입력의 끝이며, WebKit의 뒤 단계가 그 답을 늦추지 않는다. 요청은 WebKit이 그 view에 앞서 넘긴 모든 마우스 이벤트를 처리한 뒤 자기 이벤트를 넘기며, 그 전에 도착한 수신, 예컨대 요청이 기다리는 동안 WebKit이 처리한 사람의 누름의 수신은 앞선 이벤트의 수신이므로 어떤 요청에도 답하지 않는다. 기다림은 시간이 아니라 다음 이벤트 중 먼저 오는 것으로 끝나며, 각각 한 번 답한다. 수신 알림, 그 이벤트까지 WebKit에 넘긴 마우스 이벤트의 처리 끝(이때 이벤트를 받은 문서는 이미 수신을 알렸으므로, 수신 알림이 없으면 요청은 1005 `the document did not receive the input`를 반환한다), 웹뷰가 아닌 다른 view에 전달된 누름이나 뗌(보낸 turn에 그 1005를 반환한다), 웹뷰의 입력 등록 끝(웹뷰를 닫으면 끝난다), 창 닫힘, 웹 프로세스가 응답을 멈췄다는 WebKit의 알림, WebKit의 웹 프로세스 suspend(그 뒤 프로세스는 resume될 때까지 입력을 처리하지 않는다)이며, 각각 그 1005로 답한다. 입력의 native 기록은 기다림을 끝낸 이벤트를 적는다. 기다림은 이벤트를 보내기 전, 요청이 시작될 때 시작하므로, 요청이 시작된 뒤 이벤트를 보내기 전에 온 끝도 같은 1005로 답한다: 이벤트를 보내지 않았으니 문서가 받지 않았고, 창과 점과 press는 거부되지 않았다. 요청의 차례 전에 닫힌 창만 -32602 `the window closed before the turn of the request`로 거부한다. 웹뷰의 입력 칸에 초점이 있으면 WebKit은 마우스 이벤트를 먼저 입력기에 비동기로 넘기므로, 이렇게 하지 않으면 이어서 보낸 누름과 뗌이 문서에 반대 순서로 도착할 수 있다. 이 경로에서는 WebKit 처리의 끝이 기다림을 끝내지 않는다. 입력기가 아직 이벤트를 쥐고 있을 수 있기 때문이다. 입력기는 이벤트를 소비할 수도 있고 AppKit은 그 사실을 WebKit에만 알리므로 호스트에는 아무 이벤트도 오지 않는다. 기다림에는 한도가 없다. 수신 알림과 위의 다른 끝 말고도, 애플리케이션이 받는 다음 누름이나 key event가 배치 hold를 끝내듯([배치 트랜잭션](native-surfaces.ko.md#배치-트랜잭션)) 기다림을 그 1005로 끝낸다. `scroll`은 좌표의 웹뷰가 현재 상태를 표시한 뒤 전달한다. WebKit은 스크롤 트리가 표시되기 전에 받은 휠 이벤트로 새 문서를 스크롤하지 않기 때문이다. scroll은 그 표시를 기다리고, view의 입력 등록 끝, 창 닫힘, 프로세스가 응답을 멈췄다는 알림, 그 프로세스의 suspend가 1005로 기다림을 끝낸다. 최소화되었거나 보이지 않는 창으로의 scroll은 그 창이 보일 때까지 아무것도 표시하지 않으므로 곧바로 1005로 거절한다. 창을 가상 키 창으로 만드는 `move`는 창에서 보이는 모든 웹뷰가 활성 상태를 웹 프로세스에 보낼 때까지 기다리며, 각 웹뷰가 그 보냄을 알린다. 같은 끝 이벤트들이 그 기다림을 1005로 끝낸다.
- web view가 아닌 mygo host의 native workbench로의 `down`이나 `up`은 workbench가 그것을 처리한 frame을 만든 뒤 반환한다: workbench는 다음에 만드는 frame에서 입력을 읽으므로, host는 전달 뒤에 만든 창의 frame을 요청하고 그 presentation에서 답하며, 답 뒤의 읽기는 main page에서처럼 입력이 바꾼 것을 찾는다. layout transaction이 잡은 것처럼 창이 잡은 frame은 풀린 뒤에 답하고, 닫히는 창이나 표시에 실패한 frame은 1005 `the workbench did not handle the input: <reason>`으로 답한다. 같은 창의 web view로의 `down`이나 `up`은 receipt 뒤에 그 frame을 기다린다.
- native 라이브러리가 창, 점 또는 누름 때문에 거부한 pointer 입력은 message `the window did not accept the input: <reason>`과 함께 -32602를 반환한다. reason은 라이브러리가 밝힌 이유로, `the window is not shown`, `no view at the point`, `no open press of the pointer and button in the window`, `the window closed before the turn of the request` 같은 것이며, 두 host에서 같은 text다. Windows에서는 platform이 이유를 밝히지 않으므로 message는 `the window did not accept the input`이다. 거부된 모든 pointer 입력, 곧 delivered나 not received가 아닌 결과의 native 기록은 level `error`로 쓰므로, 모든 build의 event log가 그 이유를 가진다([진단](diagnostics.ko.md)). 전달된 입력은 level `info`로 기록한다.
- native 라이브러리가 거부한 key 입력은 message `the window did not accept the input: <reason>`과 함께 -32602를 반환한다. reason은 `sp_input_key`가 밝힌 이유로, `unknown key name`, `the window is not shown`, `a named key types no stated text` 같은 것이며, 두 host에서 같은 text다: `main_sp_input_key`가 결과와 함께 이유를 주고, 각 binding은 그 이유를 바꾸지 않고 반환한다. Windows의 platform은 알지 못하는 key 이름만 거부하며, 그 이유는 `unknown key name`이다.
- 보이지 않는 창, 곧 화면에서 내려졌거나 최소화된 창에 대한 `move`, `down`, `drag`, `up`은 그 turn에 -32602 `the window did not accept the input: the window is not shown`을 반환한다. 사람은 그런 창을 가리킬 수 없고 AppKit도 그 창에 누름을 주지 않는다: `-[NSWindow _handleLeftMouseDownEvent:isDelayedEvent:]`는 창이 보이지 않으면 hit test 전에 끝난다. 창을 누르는 검사는 먼저 그 창을 사람의 창 뒤 화면에 둔다(`orderBack:`).
- WebKit이 웹 프로세스를 suspend한 page, 예컨대 덮인 창의 영역의 숨겨진 문서(`docs/spec/native-surfaces.md#document-regions`)로 가는 `down`, `up`, `scroll`은 그 turn에 -32602 `the window did not accept the input: WebKit suspended the web process of the page under the point, because its document is hidden, and that process handles no pointer input; the input was not delivered`을 반환한다. suspend된 프로세스는 mouse와 scroll event를 처리하지 않으므로, 입력은 그 처리와 receipt를 끝없이 기다리게 된다. 처리를 기다리지 않는 `move`와 `drag`는 보낸다. host는 key-value 관찰이 가능한 `WKWebView._webProcessState`(`docs/operations/private-native-apis.md`)에서 상태를 읽는다.
- AppKit이 누름을 창 크기 변경으로 추적하는 점, 곧 크기를 바꿀 수 있는 창의 resize edge에 대한 `down`은 그 turn에 -32602와 메시지 `the point (<x>, <y>) lies on the <edge> resize edge of the window, where AppKit tracks a press as a window resize; the synthetic press was not delivered`를 반환하며, 두 host는 이 메시지를 native library에서 받는다. `<edge>`는 `right`, `top right`, `top`, `top left`, `left`, `bottom left`, `bottom`, `bottom right` 중 하나이고, edge는 content view 안으로 약 3 point 들어온다. AppKit은 그곳의 누름을 `-[NSWindow _hitTestWithHysteresisCheck:forEvent:allowWindowDragging:]`에서 다루며, 이 메서드는 누름이 돌아오기 전에 main thread에서 만료 없이 다음 마우스 이벤트를 기다린다. 합성 동작의 뗌은 그 누름이 돌아온 뒤에야 보내지므로 누름은 돌아오지 않는다. 사람의 누름은 그곳에서 창 크기를 바꾸고 어떤 view에도 전달되지 않으므로, view로 바로 가는 `down`도 그곳에서 거부된다.
- WebKit은 창이 키 창으로 답할 때만 호버(`pointerover`, 버튼 없는 `pointermove`, `:hover`)를 갱신한다. 실제로 활성이 아닌 애플리케이션에서 `move`는 그 창을 [virtual key window](#virtual-key-window)로 만들며, AppKit이 키 창으로 가진 창도 그렇다. 실제로 활성인 애플리케이션에서 키 창이 아닌 창에 대한 `move`는 1006을 반환한다. 활성 애플리케이션의 키 창은 예를 들어 키 창이 될 때 시스템 포인터 위치도 이동으로 받으며, 합성 `down`과 `up` 사이의 이런 이동은 문서에 끌기로 도착한다. 그래서 활성화 등급 검사는 창을 시스템 포인터에서 떨어뜨려 둔다.
- WebKit은 마우스 이벤트의 눌린 버튼을 이벤트가 아니라 AppKit(`+[NSEvent pressedMouseButtons]`)에서 읽고, 전달 중에는 그 method가 전달되는 pointer의 버튼을 답하므로(아래) 사람이 누른 버튼은 합성 누름에 들어가지 않는다. 애플리케이션이 active인 동안 사람이 누른 버튼은 이 애플리케이션 안의 누름이고 사람이 먼저이므로 그때 `down`이나 `up`을 거부하고 1007을 반환한다. 다른 애플리케이션이 active인 동안 사람이 누른 버튼은 그 애플리케이션의 것이므로 `down`이나 `up`을 전달한다. 마스크만으로는 해당 상태를 만든 원인을 알 수 없으므로, 오류 메시지는 거부와 같은 main run loop 차례에 측정한 마스크와 frontmost 애플리케이션을 보고한다: `AppKit reports NSEvent.pressedMouseButtons mask <mask> while <application> is frontmost; the synthetic press or release was not delivered`. `<mask>`는 `0x` 접두사를 붙인 소문자 16진수 마스크다. `<application>`은 `<bundle identifier> (pid <pid>)` 또는 `an application without a bundle identifier (pid <pid>)`이고, AppKit이 frontmost 애플리케이션을 보고하지 않으면 해당 절은 `while no application is frontmost`가 된다. 두 host는 같은 문장을 만든다. `down`이 열려 있는 동안 페이지는 사람의 경우와 같이 그 pointer의 event `buttons`에서 그 버튼을 보고, 다른 pointer의 event에서는 보지 않는다. 1007의 원인은 사람이 누른 버튼뿐이다.
- `clicks`는 `down`이나 `up` event의 `clickCount`이고, WebKit은 count 2의 press에서 `dblclick`을 만든다. 그래서 double click은 AppKit이 사람에게 주는 것과 같은 event 쌍이다.
- 전달된 `down`부터 그 창에서 같은 pointer와 버튼의 `up`이 전달될 때까지 누름은 열려 있고, 거부된 `up`은 누름을 연 채로 두므로 나중의 `up`이 누름을 받은 뷰에서 그 누름을 끝낸다. pointer가 누름을 쥔 버튼의 `down`은 어느 창에서든 1008과 메시지 `pointer <pointer> holds an open press of this button; send up before the next down`으로 거부한다. `host.buttons`는 1007 거부가 읽는 마스크를 보고하므로, `up`이 거부된 누름은 `host.buttons`가 마스크 0을 보고한 뒤 끝낼 수 있다. 검사 세션은 끝날 때 열어 둔 누름을 모두 끝낸다: timer 없이 `status.watch`로 `host.buttons`가 마스크 0을 보고할 때까지 기다린 뒤 `up`을 보내고, 그 `up`은 전달되어야 한다.
- 누름은 그 `down`을 전달한 endpoint 연결의 것이며, 어느 연결에서든 그 창에서 그 pointer와 버튼의 `up`이 전달되면 끝난다. 연결이 닫히면 그 연결이 아직 가진 모든 누름을 닫힘의 차례에 놓는다: 호스트는 그 누름의 마지막으로 전달된 `down`이나 `drag`의 점에서 그 창에 그 pointer와 버튼의 `up`을 전달하므로, page는 사람의 뗌처럼 제스처의 뗌을 받는다. 1007로 거부된 뗌은 `host.buttons`가 다음에 마스크 0으로 바뀔 때, 1011로 거부된 뗌은 다음 누름이 끝날 때 전달한다. 이 두 event가 그 거부를 푼다. 다른 이유로 거부된 뗌은 창이 닫히거나 view가 제거되거나 사람이 눌러서 누름이 이미 끝났음을 알 뿐 아무것도 끝내지 않는다. 기다리는 뗌과 아무것도 끝내지 않은 뗌은 창, pointer, 버튼, code와 함께 level `info`로 application log에 쓴다. 그래서 끝나는 명령줄, `down`과 `up` 사이에서 멈춘 script, 연결이 닫힌 agent는 열린 누름을 남기지 않는다([명령줄](cli.ko.md)). 그 연결이 닫히며 누름을 뗀 pointer, 버튼, 창에 대해 그 뒤 그들의 `down`이 전달되지 않은 동안 창이 -32602로 거부한 `drag`나 `up`은 거부의 message 뒤에 `; the close of the connection that delivered the down released the press of pointer <pointer> button <button> in window <window>, so a gesture sends its down, drags and up through one connection`을 붙인다: 명령줄의 두 명령이 보낸 `down`과 `up`은 그 이유로 거부되며, `sok input gesture`는 제스처를 한 연결로 보낸다. 누름, drag, 뗌은 위의 점 아래 view로의 직접 전달로 activation 없이 사람의 창들 뒤에 있는 창에 전달된다.
- `activate: true`이면 호스트는 사람이 애플리케이션을 활성화할 때처럼 창을 활성으로 답하는 애플리케이션의 키 창으로 만들고, 창에서 보이는 모든 webview가 활성 상태를 웹 프로세스에 보낼 때까지 기다렸다가 이동을 전달한다. 활성화는 흉내다. 호스트는 시스템에 활성화를 요청하지 않고 창의 순서를 바꾸지 않으므로, 다른 애플리케이션의 키보드를 가져오지 않고 가려진 창과 display에 없는 창에서도 동작한다. 실제로 활성이 아닌 애플리케이션에서는 창이 [virtual key window](#virtual-key-window)가 되고, 실제로 활성인 애플리케이션에서는 키 창이 된다. Linux에서 gpuikit 창의 composition window도 같은 규칙을 따른다. 그 workbench를 그리는 GPUI는 virtual key window를 읽지 않는다. 실제로 활성인 애플리케이션에서 activation은 `SetInputFocus`로 GPUI window에 focus를 옮기고 어떤 창도 raise하지 않으며, composition window는 focus가 그 GPUI window 안에 있는 동안 활성이므로 workbench가 keyboard를 가진 동안에도 그 web view는 활성이다([gpuikit 결정](hosts.ko.md#gpuikit-결정), K2). 키 창이 될 수 없거나 최소화된 창은 곧바로 1006 `the window did not become key`로 거절한다. Webview 단계에는 한도가 없다. 보이는 각 webview가 활성 상태를 보냈다고 알린다. 그 전에 애플리케이션이나 창이 활성 상태를 잃으면 곧바로 1006 `the window lost activation before the webviews applied the active state`로 끝나고, 창 닫힘, webview의 입력 등록 끝, 그 프로세스가 응답을 멈췄다는 알림은 1006 `the webviews did not apply the active state`로 끝낸다. native 기록은 그 단계를 끝낸 이벤트를 적는다. 메시지에는 최전면 애플리케이션을 적는다. Webview 단계의 오류는 미완료 visible webview만 기존 role 또는 view identifier와 등록 index로 식별한다. 각 completion은 자신이 등록된 webview만 완료 처리하며, 중복 또는 늦은 completion은 aggregate를 일찍 완료하거나 두 번 완료하지 않는다.
- OS 입력기는 활성 애플리케이션의 키 창에 있는 활성 입력 컨텍스트만 처리한다. 그 키 창이 아닌 창에 보낸 `input.key`는 다른 창이 키 창이면 거부되고, 키 창이 없는 애플리케이션에서는 전달되지만 입력기에 도달하지 않으므로 그 결과는 입력기 증거가 아니다. 문자 키를 입력 컨텍스트에 넘기는 뷰(예: 터미널 그림 영역)는 애플리케이션이 한 번 활성화된 뒤 키 창이 없는 동안 그 키의 문자를 받지 못한다. 입력 컨텍스트가 키를 받고 입력기가 답하지 않기 때문이다. 터미널 그림 영역은 이런 키를 오류 `input method did not answer native keyCode=<code> outside the key window of the active application`으로 보고하고, [virtual key window](#virtual-key-window)에서는 입력기 없이 그 키를 입력한다. 영역이 직접 보고하는 이름 있는 키와 Control 또는 Option 조합은 어느 창에서나 전달된다. web view도 문자 키를 같은 방식으로 입력 컨텍스트에 넘기므로, 애플리케이션이 한 번 활성이었으면 document 영역도 입력 컨텍스트로는 활성 애플리케이션의 키 창에서만 입력한 문자를 받는다. 활성화를 막는 native test처럼 한 번도 활성이 아니었던 애플리케이션은 여전히 받는다. virtual key window에서 web view는 밝힌 text가 있는 문자 키를 대신 자기 text input으로 받는다. 조합은 어느 창에서나 입력기의 단계를 client에 주는 `input.text`로 판정하고, 터미널 그림 영역과 web view의 문자 입력은 virtual key window에서 검증한다.

Windows 에서 호스트는 pointer 와 foreground 창이 아닌 창의 키에 web view 의 DevTools protocol 을 호출한다. `input.pointer` 는 `Input.dispatchMouseEvent`, `input.key` 는 `Input.dispatchKeyEvent` 가 되며, protocol 이 순서를 지키지 않으므로 호출은 앞 호출이 끝난 뒤에 시작한다. web view 의 첫 입력이 `Emulation.setFocusEmulationEnabled` 를 켜므로 다른 창 뒤에 있는 창에서도 `:focus` 가 유지되고, 입력은 시스템 focus 를 가져가지 않는다. press 규칙은 위와 같고, `move` 는 활성이 아닌 창에 1006 으로 답하지 않는다. Windows 의 키 창인 foreground 창으로 가는 키는 대신 사람의 키처럼 `SendInput` 을 거친다. text 가 비었거나 그 키가 치는 text 인 이름 붙은 키, 글자, 숫자는 modifier 를 먼저 누른 뒤 물리 키의 scan code 로 가므로 focus 의 keyboard layout 과 입력기가 그것을 바꾼다. 그 밖의 text 와 물리 키가 없는 글자는 `KEYEVENTF_UNICODE` 로 UTF-16 단위씩 간다. application 의 다른 창이 foreground 창이면 키는 macOS 처럼 이유 `another window is the key window` 와 함께 1006 을 반환하고, 활성이 아닌 application 의 키는 protocol 로 간다. system 을 거친 키는 system 이 그것을 input stream 에 받은 뒤 답한다. page 의 mouse pointer 는 하나이므로 창은 버튼마다 press 를 하나 가지고, 열린 press 는 모두 한 pointer 의 것이다. 한 pointer 가 창에서 press 를 쥔 동안 그 창에 대한 다른 pointer 의 `move`, `down`, `drag`, `up` 은 이유 `the page has one mouse pointer` 와 함께 1011 을 반환하고, 그 `scroll` 은 전달된다. 대기 시간 안에 끝나지 않은 호출은 실패로 답하며, 그 호출이 끝날 때까지 이후 입력은 모두 거절된다. `activate: true` 는 시스템에 foreground 를 요청하고, 시스템의 거절이 곧 답이다. `diagnostics.capture.still` 은 창과 창이 소유한 창들을 Windows.Graphics.Capture 로 찍어, desktop window manager 가 frame 과 web view 를 포함해 합성한 그대로, 다른 application 의 창은 빼고 담는다. 화면에 없는 창(숨김, 최소화, cloak)은 `window <n> is not on screen` 으로 거절하고, 각 창의 첫 frame 을 기다리는 일은 그 frame 이나 창의 닫힘으로 끝난다. Capture 는 Windows 10 version 2004(build 19041)가 필요하고, Windows 10 build 20348 이전에는 system 이 capture 되는 창 둘레에 노란 테두리를 화면에 그리며 still 에는 담기지 않는다.

Windows 에서 `control`, `option`, `command` 중 하나가 있고 `text` 가 없는 키는 `code`, `windowsVirtualKeyCode`, modifier 를 가진 `rawKeyDown` 으로 내려가며 `commands` 는 없다. macOS 가 아닌 시스템에서는 Blink 가 이런 key down 을 스스로 편집 명령으로 바꾼다. `third_party/blink/renderer/core/editing/editing_behavior.cc` 는 macOS 가 아닌 시스템의 항목에 `{'A', kCtrlKey, "SelectAll"}` 를 Copy, Paste, Cut, Undo, Redo 와 함께 두고(171~181 행), `EditingBehavior::InterpretKeyEvent` 는 `kRawKeyDown` event 를 key code 와 modifier 로 그 표에서 찾는다(242~284 행). `content/browser/devtools/protocol/input_handler.cc` 는 `rawKeyDown` 을 `kRawKeyDown` event 로(1225~1226 행), `windowsVirtualKeyCode` 를 그 key code 로(1251~1252 행) 만든다. 그래서 Control 과 A 는 `Input.dispatchKeyEvent` 가 실을 수 있는 편집 명령인 `commands`(`third_party/blink/public/devtools_protocol/domains/Input.pdl`, 136~139 행) 없이 페이지를 선택한다. 그 표에서 Meta key 항목은 macOS 에만 있으므로(`editing_behavior.cc`, 150~153 행) Windows 에서 `command` 와 A 는 아무것도 선택하지 않는다. 키로 선택·복사·붙여넣기를 하는 test 는 Windows 에서 `control`, macOS 에서 `command` 를 쓴다. protocol 키는 Windows 입력기를 거치지 않아 조합을 시작하지 않지만 foreground 창으로 가는 키는 입력기를 거치며, `diagnostics.input.source` 는 역할의 TSF input profile 을 선택하므로, Windows 의 조합 test 는 input source 를 선택하고 foreground 창에 친다.


Windows 에서 `host.buttons` 와 창의 press·drag 는 system hook 이 아니라 raw mouse input (`RIDEV_INPUTSINK` 를 준 `RegisterRawInputDevices`) 에서 온다. raw input 은 system 이 입력과 나란히 보내는 사본이므로 사람의 입력이 호스트를 기다리지 않는다. bit 0 은 물리적 왼쪽 버튼, bit 1 은 오른쪽, bit 2 는 가운데, bit 3 과 4 는 네 번째와 다섯 번째 버튼이다. 이 원천의 한계는 다음과 같다. 그 thread 는 다른 애플리케이션 위에서도 mouse 가 움직일 때마다 깨어난다. system 이 raw mouse input 으로 보내지 않는 touch·pen 입력은 아무것도 바꾸지 않는다. press 의 hit test 는 버튼이 바뀐 곳이 아니라 원천이 읽을 때 pointer 가 있는 곳에서 한다. keyboard 는 등록하지 않으므로, macOS 와 달리 키 입력이 어느 view 가 focus 를 가졌는지 호스트에 알려 주지 않는다. integrity 가 더 높은 애플리케이션이 foreground 를 가진 동안 raw input 이 호스트에 전달되는지는 관찰하지 않았다.

### Named pointers

`input.pointer`의 `pointer`는 pointer 이름이고, 이것이 없는 요청은 pointer `main`의 입력이다. 각 pointer는 자기 위치, 눌린 버튼, 각 누름을 받은 뷰, 각 누름의 원점을 따로 가지므로 두 pointer가 두 창에서 또는 한 창에서 동시에 누르고 끈다. 실제 cursor는 움직이지 않는다. macOS에서 한 pointer의 입력을 전달하는 동안 `+[NSEvent pressedMouseButtons]`는 그 pointer의 버튼을 답하므로 각 페이지는 자기 gesture의 `buttons`를 보고, 전달 밖에서는, 다른 thread에서도, 사람의 버튼을 답하므로 사람의 event는 합성 gesture의 버튼을 싣지 않는다. 시스템 입력기가 페이지를 처리할 때 WebKit은 전달이 반환된 뒤 `-[NSTextInputContext handleEvent:completionHandler:]`의 completion에서 페이지 이벤트를 만들고, 그 completion은 pointer의 event가 전달될 때 그 pointer가 가진 버튼을 답한다. macOS에서 native library는 애플리케이션의 `input.pointer`를 요청이 main thread에 도착한 순서대로 한 번에 하나씩 전달한다. 요청은 앞 요청이 답한 turn에서 시작하므로, 각 요청의 답이 다음 요청을 시작시키는 event이고 어떤 요청도 자기 차례를 기다리는 동안 lock이나 thread를 쥐지 않는다. 시작하기 전에 창이 닫힌 요청은 close turn에서 입력을 받지 않은 창으로 답한다. 두 host 모두 이 queue로 전달하므로 순서는 한 규칙이다.

사람이 먼저다. macOS에서 사람의 누름, 이동, scroll은 사용자의 동작을 알리는 장치를 통해([배치 트랜잭션](native-surfaces.ko.md#배치-트랜잭션)) 그 차례에 어떤 monitor나 view가 보기 전에 애플리케이션의 열린 합성 누름을 모두 끝낸다: `-[NSApplication sendEvent:]`로 전달되고 native library가 보내지 않은 어느 단추의 mouse down, 그리고 그 메서드로 전달되는 mouse move(`NSEventTypeMouseMoved`)나 scroll이다. native library는 그 메서드로 이동도 scroll도 보내지 않는다: 합성 이동은 tracking area의 owner에게, 합성 scroll은 `-[NSWindow sendEvent:]`로 간다. 각 누름마다 library는 그 gesture의 경로로 누름을 받은 view에, 마지막으로 전달된 `down`이나 `drag`의 점에서 버튼 없이 뗌을 전달하고, 그 누름의 원점과 layout이 따르는 누름을 끝내며, 기록 `{"kind":"interruption","pointer","button","message"}`를 level `info`로 application log에 쓴다. 그 뒤 사람의 event가 그 view에 전달된다. 그 pointer와 버튼의 다음 `drag`나 `up`은 1013과 메시지 `a person's <action> at (<x>, <y>) <place> ended the synthetic gesture of pointer <pointer>, whose press was released at (<x>, <y>)`를 반환한다. `<action>`은 `down of the left button`, `down of the right button`, `down of the other button`, `move`, `scroll` 중 하나이고, `<place>`는 `in the window of the gesture`, `in another window`, `on the screen outside the windows of the application` 중 하나이며, 첫 점은 사람의 event가 난 창의 창 좌표이거나 창이 없는 event에서는 화면 point이고, 둘째 점은 gesture의 창의 창 좌표다. 이 오류는 한 번 답한다. 그 뒤의 `drag`나 `up`은 누름을 찾지 못해 -32602를 반환하고, 그 pointer와 버튼의 `down`이 전달되면 중단을 잊는다. 합성 누름의 전달 중에 view의 event loop가 queue에서 읽는 event는 `-[NSApplication sendEvent:]`를 지나지 않으므로 아무것도 끝내지 않는다. 실제로 활성인 애플리케이션의 키 창은 예를 들어 키 창이 될 때 시스템 pointer의 위치도 이동으로 받으며, 그 이동은 사람의 이동처럼 합성 gesture를 끝낸다. 사람의 끌기와 뗌은 사람의 누름 뒤에 오고, 그 누름이 이미 gesture를 끝냈다. 전달 밖에서 `+[NSEvent pressedMouseButtons]`는 사람의 버튼을 답하므로 사람의 event는 합성 gesture의 끌기로 page에 전달되지 않는다. window check는 `diagnostics.input.person`으로 자기 애플리케이션에서 그런 사람의 동작을 만든다([endpoint](endpoint.ko.md)).

AppKit과 WebKit은 일부 상태를 pointer마다가 아니라 창, 페이지, 애플리케이션마다 하나 둔다. 다른 pointer의 열린 누름과 그런 상태를 공유할 입력은 전달하지 않고, 메시지 `pointer <holder> holds a press that this input would share: <reason>`과 함께 1011을 반환한다. macOS의 경우는 다음과 같다.

- 다른 pointer가 누르고 있는 페이지(좌표의 뷰를 담은 web view 또는 그 뷰 자체)에 대한 `down`: `the page at the point holds its press`. WebKit은 페이지마다 누름 상태를 하나 두고, 페이지가 아직 눌린 버튼을 보고하는 동안의 뗌은 `pointerup`이 아니라 `pointermove`가 된다.
- 다른 pointer가 창에서 누름을 쥔 동안, 누름을 `-[NSApplication sendEvent:]`로 보내는 실제로 활성인 애플리케이션의 키 창에 대한 `down`: `AppKit keeps one press of a window that passes the application`. `NSWindow`는 애플리케이션을 지나는 누름에 대해 버튼마다 대상을 하나 둔다. [virtual key window](#virtual-key-window)는 다른 pointer가 그 창에서 누름을 쥐지 않은 동안에만 누름을 애플리케이션으로 보내므로, 두 번째 누름은 view로 직접 가고 이 이유로 거부되지 않는다.
- 다른 pointer가 누름을 쥔 창에 대한 `move`: `the window has one hover position`. 창은 진입한 tracking area 집합 하나와 페이지의 pointer 위치 하나를 가진다.
- 시스템 입력기가 입력의 페이지 또는 그 누름의 페이지를 처리할 때(그 페이지가 실제로 활성인 애플리케이션의 키 창에서 current input context를 가질 때), 다른 pointer가 누름을 쥔 동안의 `move`, `down`, `drag`, `up`: `the input method of a page answers after the delivery`. WebKit은 마우스 이벤트를 입력기에 넘기고 전달이 반환된 뒤에 페이지 이벤트를 만들므로, 두 pointer의 페이지 이벤트가 전달 순서와 다른 순서로 페이지에 전달될 수 있다.

따라서 두 pointer는 누름을 애플리케이션으로 보내지 않는 창(실제로 활성인 애플리케이션의 키 창이 아닌 모든 창, 예를 들어 [virtual key window](#virtual-key-window))에서 서로 다른 페이지나 뷰를 누를 때 한 창에서 동시에 누르고 끈다. `scroll`은 누름을 갖지 않으므로 다른 pointer 때문에 거부되지 않는다. Windows에서는 페이지의 mouse pointer가 하나이므로, 위 Windows 문단대로 다른 pointer는 페이지의 뗌을 기다린다.

### Virtual key window

실제로 활성이 아닌 애플리케이션에서 `input.key`와 `input.pointer`의 `move`는 macOS에서 그 창을 virtual key window로 만든다. 이 창은 애플리케이션 안에서 key window와 main window로 답하고, 애플리케이션은 활성으로 답하므로 WebKit이 hover와 page focus를 갱신한다. 시스템의 key window는 바뀌지 않고, 애플리케이션은 앞으로 오지 않는다: 앞 애플리케이션이 되지 않고, 시스템은 그것을 활성으로 보지 않는다. 그 밖에 어느 애플리케이션이 앞에 있는지는 다른 process의 일이므로 어떤 검사도 그것으로 판정하지 않는다. 규칙은 다음과 같다.

Windows에서 virtual key window는 DevTools protocol이 활성으로 보이게 한 web view의 창이다. web view의 첫 protocol input이 `Emulation.setFocusEmulationEnabled`를 켜므로, 창이 다른 창 뒤에 있어도 그 page는 focus된 것으로 답하고 system foreground는 바뀌지 않는다. 다른 web view의 protocol input은 그것을 그리로 옮기고, 그 web view가 닫히거나 `input.virtual.end`가 오면 끝나며, 매번 `Emulation.setFocusEmulationEnabled` false와 `native.input.virtual` 기록 하나가 따른다. 그 web view의 다음 protocol input은 emulation을 다시 켠다.

- 프로세스에 많아야 하나다. 다른 창으로 보낸 입력은 상태를 그 창으로 옮긴다.
- 애플리케이션이 활성으로 답하는 동안 애플리케이션이 다른 창을 키 창으로 만드는 요청(`makeKeyWindow`, `makeKeyAndOrderFront:`)은 활성 애플리케이션에서 그 창을 키 창으로 만들듯 virtual key window를 그 창으로 옮기고, 각 창은 그 변화를 듣는다(`NSWindowDidResignKeyNotification`, `NSWindowDidBecomeKeyNotification`). 그래서 host가 보여 주거나 focus한 창이 virtual key window가 되고 그 페이지는 활성이 되었다고 듣는다. `makeKeyWindow`는 창의 순서를 바꾸지 않는다. 시스템 key window는 바뀌지 않는다. virtual key window가 없으면 AppKit은 활성이 아닌 애플리케이션에도 key window를 둘 수 있다. 예를 들어 그때 애플리케이션이 키 창으로 만든 창이고, 이때 `host.window`는 `key` true와 `active` false를 보고한다. 그 창의 입력은 활성이 아닌 애플리케이션의 입력이다. `move`는 그 창을 virtual key window로 만들고, press는 뷰로 바로 간다.
- method는 첫 진입 때 교체하므로, 그런 입력을 받지 않는 애플리케이션은 교체된 method가 없다.
- 이 창의 누름, 그 끌기와 뗌, 키는 바뀐 method가 가상 상태로 답하는 `-[NSApplication sendEvent:]`로 가므로, AppKit이 사람의 입력처럼 다루고 local event monitor가 본다. 다른 pointer가 창에서 누름을 쥔 동안의 누름은 view로 직접 간다. 이동은 창의 tracking area로 직접 가므로 시스템 cursor는 움직이지 않는다.
- Native key producer는 dispatch 전에 원본 event의 `NSEvent.characters`와 `charactersIgnoringModifiers`를 구체화한다. Consumer는 완성된 불변 payload를 받으므로 menu matching이 앞선 observer가 지연된 문자 필드를 읽었는지에 좌우되지 않는다. 시스템 input source의 변환, 물리 key code, modifier flag와 stated-text metadata를 보존하며 Latin 문자로 대체하거나 input source를 바꾸지 않는다.

- 가상 key 경로는 위 shortcut table의 `native menu` 소유권을 시행한다. Command/Control key down을 main menu의 `-[NSMenu performKeyEquivalent:]`에 먼저 보낸다. 활성화된 menu equivalent만 키를 소유하며, 없으면 창의 `-[NSWindow performKeyEquivalent:]`로 보내 view 소유 shortcut과 미등록 shortcut을 보존한다. 둘 다 받지 않는 key down과 모든 key up은 사람의 키처럼 `-[NSApplication sendEvent:]`로 가고, 그 메서드가 virtual key window에 준다. 그 메서드는 애플리케이션에 key window가 있는 동안 Command가 눌린 key up을 어떤 창에도 주지 않으므로, 그런 key up은 사람의 키처럼 어떤 view에도 전달되지 않는다. 이는 가상 input에 대한 프로젝트의 menu 소유권 정책이며 Apple의 기본 view-first dispatch 순서라는 뜻이 아니다. 실제 활성 창의 input은 기존 `-[NSApplication sendEvent:]` 경로를 유지한다. 키의 `input inject` 기록은 `equivalent`와 input hold 뒤에서 기다렸는지(`held`)를 보고한다.
- 창 순서의 자리를 지킨다. `orderFront:`, `makeKeyAndOrderFront:`, `orderFrontRegardless`는 이 창에 대해 거부되고 각각 event `native.input.virtual`을 남긴다. `host.window.raise`는 AppKit의 구현으로 창을 정렬하므로, host의 raise는 virtual key window도 그 level의 모든 창 앞에 둔다.
- 창이 띄운 sheet 는 window server 가 사람의 입력을 sheet 에 주듯 그 창의 입력을 받는다. key 는 띄운 sheet 로 가고, press 는 window server 의 창 순서에서 그 점에 있는 창의 sheet 나 child window 로 간다(`-[NSApplication orderedWindows]` 는 panel 을 빼고, alert sheet 는 panel 이다). drag 와 release 는 press 를 따른다. sheet 는 virtual key window 가 되고, sheet 가 붙은 창은 main window 로 남으며, sheet 가 끝나면 virtual key window 는 그 창으로 돌아간다. virtual key window 는 `-[NSWindow becomeKeyWindow]` 와 `-[NSWindow resignKeyWindow]` 처럼 default button cell 의 Return key equivalent 를 주고 거두므로, Return 은 alert sheet 의 default button 을 누른다. 자기 event loop 로 press 를 추적하는 view(button, menu)는 drag 와 release 를 event queue 에서 읽고, press 는 그 전달이 돌아올 때 끝난다. 그래서 loop 가 그것을 읽는 동안 `+[NSEvent pressedMouseButtons]` 는 그 버튼을 답한다.
- open/save panel(`NSSavePanel`, `NSOpenPanel`)은 내용을 시스템 service 에서 보인다. 그 view(`NSRemoteView`)는 press 를 넘기지 않고 key 는 command equivalent 로만 넘긴다. 그 panel 은 사람의 것이다. 그래서 흉내 입력이 그 panel 에 주는 모든 key, text, 조합, pointer 입력은 그 turn 에 거부되고, 거부된 key 와 pointer 입력은 이유 `the panel content runs in a system service and is the person's; a check answers it through host.dialog` 를 밝히며, panel 은 그대로 남는다. check 는 창의 dialog 에 [`host.dialog`](#dialog) 로 답한다.
- 실제 활성화는 그 순간부터 이 상태를 끝내고 실제 상태가 우선한다. `activate: true`는 그 창을 virtual key window로 만든다. 창이 닫히면 끝난다. 끝날 때마다 `reason`이 있는 `native.input.virtual`을 하나 남긴다. 선언된 entry `input.virtual.end {window, reason}`도 같은 방법으로 끝내므로, 검사가 자신의 정리에서 만든 입력 상태를 끝낼 수 있다.
- 애플리케이션의 pointer는 합성 입력 위치다. `+[NSEvent mouseLocation]`은 그 위치를, `+[NSWindow windowNumberAtPoint:belowWindowWithWindowNumber:]`는 다른 창이 가려도 그 위치에 대해 virtual key window를 답하므로, WebKit은 그 아래 page의 cursor를 정한다. move는 그 위치가 들어간 `NSTrackingCursorUpdate` tracking area마다 그 owner에 `cursorUpdate:`를 주고, cursor rect가 켜진 창에서는 `-[NSWindow resetCursorRects]`로 창의 cursor rect를 다시 만든다. 이것은 AppKit이 사람의 pointer에 하듯 애플리케이션의 pointer에서 cursor를 정한다. AppKit은 마지막 cursor rect의 cursor를 잊고, 그 위치의 cursor update를 `hitTest:`가 찾은 view에 주며, 그 view나 그 위의 view의 `-[NSView cursorUpdate:]`가 그 위치를 담은 자기 cursor rect의 cursor를 정하고 그것을 cursor rect의 cursor로 둔다. WebKit은 AppKit이 그런 cursor를 두지 않은 동안만 page의 cursor를 정하므로(`PageClientImpl::setCursor`), page가 이전 move에 대한 cursor로 cursor rect 위로의 move 뒤에 답해도 rect의 cursor가 남고, page 위에서는 page가 cursor를 정한다. `-[NSCursor set]`은 cursor를 시스템에 넘기지 않고 그 창의 것으로 두며 `+[NSCursor currentCursor]`가 그것을 답하므로, 사람의 cursor는 바뀌지 않는다. `host.window`는 그것을 `cursor`로 보고한다. 그 cursor가 바뀔 때마다 class `lifecycle`의 `info`로 phase `cursor`의 `native.input.virtual`을 남긴다. 그 `reason`은 `host.window`가 보고하는 cursor 이름, `from`, 그리고 `-[NSCursor set]`을 부른 frame 최대 네 개를 각각 image와 symbol로 적어 ` < `로 이은 것이다. 이 기록은 check가 읽는 cursor를 어느 code가 정했는지 보인다.
- 흉내 입력이 구동하는 창은 애플리케이션의 마지막 실제 활성화 이후 virtual key window가 되었던 각 창이며, 그 창이 닫힐 때까지다. 실제 move와 실제 crossing(mouse moved, entered, exited, cursor update)은 virtual key window가 다른 창으로 옮겨 가거나 닫힌 뒤에도 그중 어느 창에도 전달되지 않는다. 실제 cursor 위치와 실제 button mask는 virtual key window의 page에 들어가지 않는다. 실제 활성화는 이 집합을 끝내므로, 사람의 pointer가 다시 모든 창에 전달된다. `host.window`는 합성 입력 위치를 `pointer`로 보고하고, `key`와 `active`는 계속 시스템 상태를 보고하며 그 옆에 `virtualKey`가 있다. 실제 scroll과 실제 press는 그대로 도착하고, 이 창의 실제 press는 애플리케이션을 활성화한다.
- 터미널 그림 영역은 이 창에 답하지 않는 입력기 없이 문자 키를 입력한다. 호출이 `text`를 밝힌 키는 시스템의 입력 소스와 상관없이 그 text를 입력한다. 주입된 event는 `input_inject.h`의 값 `SP_INPUT_STATED_TEXT`를 `kCGEventSourceUserData`에 담고, 영역이 그 surface가 붙잡아 둔 키에서 나중에 받을 때도 그렇다. `text` 없는 키는 현재 입력 소스의 keyboard layout이 만든 문자를 `UCKeyTranslate`와 그 layout의 dead key 상태로 입력하므로, dead key는 아무것도 입력하지 않고 다음 키가 조합된 문자를 입력한다. 한글이나 일본어 같은 입력기 아래의 `text` 없는 키는 오류 `the input source <id> is not a keyboard layout`으로 거부된다. 조합은 시스템만 하고, 그것도 활성 애플리케이션의 키 창에서만 하기 때문이다. 그래서 virtual key window에서 문자를 입력하는 검사는 `text`를 밝히고, 사람의 입력 소스는 바뀌지 않는다.
- 터미널 그림 영역에 `input.text`의 marked text가 있는 동안의 `input.key`도 입력기에 전달되지 않는다. 영역은 marked text를 쥔 동안 Command 조합이 아닌 모든 키를, 이름 있는 키도, 입력 경로로 넘기고, 가상 키 창에서 그 경로는 위와 같이 키를 입력한다. 입력된 text는 replacement range 없는 입력기의 insert처럼 marked text를 대신한다. keyboard layout 아래에서 Backspace, Escape, Space는 조합을 layout이 주는 문자(U+0008, U+001B, 공백)로 바꾸고, 입력기 아래에서는 키가 위와 같이 거부되고 marked text가 남는다. 사람의 입력기는 이 키로 조합을 고치거나 끝낸다. Backspace는 마지막 자모를 지워 한을 하로 만들고, Space는 음절을 확정하고 그 뒤에 공백을 입력한다. 검사는 그 입력기의 단계를 `input.text`의 다음 단계로 준다.
- web view에 `input.text`의 marked text가 있는 동안의 `input.key`도 입력기에 전달되지 않는다. web view는 위와 같이 key binding으로 키를 받고, WebKit은 그 키의 command로 조합을 끝내거나 둔다. `packages/native/tests/platform/darwin/input_virtual_test.m`에서 field의 `a` 뒤에 marked text 하를 둔 채 잰 결과: Backspace는 `deleteContentBackward`의 `keydown`, `beforeinput`, `input`과 `compositionend`를 주고 field는 `a`가 되어 조합 전체가 지워진다. Escape는 `keydown`과 `keyup`만 주고 조합은 하로 marked 상태에 남는다. Space는 `deleteCompositionText`, 공백의 `beforeinput`과 `input`, `compositionend`를 주고 field는 `a`와 공백이 되어 공백이 조합을 대신한다. 사람의 입력기는 Backspace로 ㅎ를, Escape로 하의 확정을, Space로 하와 공백을 준다. 그래서 조합을 고치거나 끝내는 AI는 그 단계를 `input.key`가 아니라 `input.text`의 다음 단계(ㅎ의 `mark`, `unmark`, 또는 키 앞 음절의 `insert`)로 준다.
- document 영역, surface, main page 같은 web view는 호출이 `text`를 밝힌 문자 key down과 이름 있는 key down을 입력기 없이 받는다. 키를 전달하는 동안 그 web view는 입력 컨텍스트 없이 답하므로(WebKit과 `-[WKWebView inputContext]`가 읽는 `-[NSView inputContext]`는 첫 진입 때 교체된다), WebKit은 AppKit이 입력 컨텍스트 없는 view에 하듯 key binding으로 키를 해석한다. 밝힌 text는 키의 명령으로 web view의 `insertText:`에 전달되고, 이름 있는 키는 binding의 명령을 실행하므로 Backspace는 `deleteBackward:`를 실행한다. page는 사람의 키가 주는 것을 받는다. 밝힌 text를 `key`로 하는 `keydown`과 `keypress`, 밝힌 text를 `data`로 하는 `beforeinput`과 `input`, 그리고 key up의 `keyup`이다. `keydown`을 취소한 page는 text를 받지 않는다. AppKit은 두 글자 이상인 text의 key up에 시스템 keyboard layout이 그 key code에 주는 문자를 주므로, 그 문자가 그 `keyup`의 `key`다. `text` 없는 문자 키는 전처럼 web view로 가서 그 입력 컨텍스트를 지나고, 입력기는 이 창에서 그 컨텍스트에 답하지 않는다. 키의 `input inject` 기록은 `virtualKeyText`를 밝히며, 그 값은 밝힌 text에서만 true다. 또 `inputContextAbsent`를 밝히며, 그 값은 key down을 받은 web view가 받기 전과 후에 input context 없이 답했을 때 true이므로 key는 입력기에 전달되지 않는다.
- 키보드를 쥔 채 닫히는 surface와 document 영역은 떠나기 전에 키보드를 content view에 넘긴다. 그러지 않으면 AppKit이 다음 first responder 변경까지 그 view를 붙들어, 닫힌 page와 그 data store가 끝나지 않는다.

실제 입력 경로를 검사하는 테스트는 `input.pointer`와 `input.key`만 사용한다. 테스트는 상태 준비에만 `element.act`를 사용한다.

### 창 snapshot

`exposure.snapshot`은 창과 그 안의 각 surface가 할 수 있는 일과 보이는 상태를 요청 하나로 답한다. 그래서 client는 항목마다 요청하지 않고 창의 상태, element, command를 안다. 결과는 다음과 같다.

| 멤버 | 값 |
| --- | --- |
| `window` | 창. `windows.list`가 주는 `title`과 `project`를 담는다 |
| `layout` | 활성 space의 배치 `{space, focused, root}`. `root`는 root level의 member인 content card와 group card의 tree다. split은 `{direction, size, frame, children}`이며, `direction`은 자식이 왼쪽에서 오른쪽으로 놓이면 `row`, 위에서 아래로 놓이면 `column`이고 `children`은 node를 둘 이상 담는다. card는 `{card, size, frame, tabs}`다. `size`는 부모 split의 방향을 따른 범위에서 node가 차지하는 몫으로 0부터 1까지이고, split의 자식들의 몫을 더하면 1이며, `root`는 1이다. tree는 레이아웃의 저장된 tree다([the model](../../packages/soksak/docs/layout.ko.md#모델)). x를 따른 cut은 `row`, y를 따른 cut은 `column`이고, split의 자식은 그 cut의 kid이며, window sidebar는 빠지고 kid 하나만 남은 cut은 그 kid로 바뀐다. split은 식별자가 없다. 레이아웃의 cut에 식별자가 없기 때문이다. page와 mygo host의 workbench는 `docs/spec/cases/layout/tree.json`의 case로 같은 tree를 읽는다. `size`는 tree가 담는 그 cut의 kid 사이에서 kid가 차지하는 몫으로 반올림하지 않으며, split의 새 card는 레이아웃 library가 나누는 대로 나뉜 card 몫의 절반을 차지한다. `frame`은 창 point 단위의 `{x, y, width, height}`이다. split의 `frame`은 그 자식의 frame을 담는 가장 작은 사각형이므로, row의 각 card 너비와 column의 각 row 높이를 계산 없이 읽는다. `tabs`는 `{tab, plugin, title, active, params}`를 탭 순서로 나열하며, `params`는 탭의 저장된 매개변수이거나 `null`이다. 탭의 식별자는 그 surface의 식별자이므로, 그 surface의 group이 탭의 노출을 담는다. group card는 node `{card, size, frame, leader, group: {name, level, leader, root}}`이며, `root`는 그 사각형 안 member의 같은 형태의 tree이고 `level`과 `leader`는 그 member의 것이다. group card 안의 content card node는 그것을 담은 group card인 `parent`를 가지며, 각 level을 이끄는 member는 `leader: true`를 가진다. root level의 content card node는 `parent`를 가지지 않고 level을 이끌지 않는 content card node는 `leader`를 가지지 않으며, group card node는 늘 `leader`를 가진다. layout은 `groups`를 더한다. 이것은 모든 group card를 workbench order로 한 번씩 `{card, name, level, leader, leading, frame, members}`로 담으며, `members`는 그 member의 식별자이고 `leading`은 자기 level을 이끄는 group card에서 true다([group card](groups.ko.md#상태와-조회)). `focused`는 포커스된 card다. agent는 이것으로 자기 card의 오른쪽 card나 plugin의 탭 같은 자리를 레이아웃 operation이 받는 식별자로 바꾼다([레이아웃에 동작하기](cli.ko.md#레이아웃에-동작하기)) |
| `plugins` | 창에 로드된 각 plugin `{plugin, name, description, surface}`. `surface`는 탭 surface가 없는 plugin이면 `null`이고, 그 밖에는 `{params, opens}`로, 그 탭의 `surface.params` schema 또는 `null`과 `surface.opens`의 확장자 또는 `[]`다([plugin.json](plugins.ko.md#pluginjson)). 그래서 agent는 작업을 하는 plugin과 그 탭을 여는 인자를 찾는다 |
| `groups` | 등록의 owner마다 group 하나: `{owner: "host"}`, main document의 `{owner: "core"}`, 그 뒤 `core.surfaces`의 순서로 surface마다 group 하나 `{owner: "surface", surface, plugin, kind, state, visible}`. 각 group에는 `status`, `commands`, `element`가 있고, 그 owner가 등록한 항목을 각각 선언 형식으로 담는다 |
| `unregistered` | 창의 어느 owner도 등록하지 않은 선언 항목 `{kind, name}`. 그래서 group들과 이 목록을 합치면 창의 `exposure.list` 항목과 정확히 같고, 등록된 항목은 그것을 등록한 owner마다 한 번씩 있다 |

group의 status 항목은 snapshot 시점의 값 `value`, 또는 읽기 실패의 텍스트 `error`를 담는다. element 항목은 그 이름에서 창이 그리는 각 element를 document 순서로 `items`에 담는다: `{index, role, text, rect, inert, disabled, fontSize, fontWeight, radius, command, params}`. 그려지지 않은 element는 item이 없다: page에서는 빈 box, hidden visibility 또는 `hidden` attribute 아래의 element이고, mygo workbench에서는 빈 frame의 element이며, 예를 들어 card head가 보여 주지 않고 크기 없이 그 flow 밖에 둔 command이다. group의 `visible`이 false인 surface는, 예를 들어 비활성 tab의 view는, document가 element를 여전히 배치하더라도 element를 하나도 그리지 않으므로 그 element 항목은 item이 없다. 사람은 그런 element를 보지 않고 두 workbench는 서로 다른 그려지지 않은 element를 가지므로, items는 창이 보여 주는 것을 나열하고 모든 host에서 같다. `index`는 그 이름의 모든 element 가운데 `element.rect`와 `element.act`의 element index이므로 그려지지 않은 element는 items의 index에 빈자리를 남기고, element가 모두 그려지지 않은 항목은 item 없이 나열된다. `fontSize`(DIP 또는 CSS pixel)와 `fontWeight`는 element의 계산된 글꼴 크기와 굵기이고, `radius`는 네 모서리 반지름(좌상, 우상, 우하, 좌하)이다. `role`과 `rect`는 창 좌표의 `element.rect`의 것이고, `text`는 element의 text content에서 연속된 공백(JavaScript regular expression의 `\s` class)을 공백 하나로 합치고 처음 120개의 Unicode scalar value로 자른 것이며(자르기가 문자를 나누지 않으므로 page와 mygo workbench가 같은 텍스트를 준다), `inert`는 열린 dialog 뒤에 있는지를 알리고, `disabled`는 element가 비활성이어서 동작하지 않는지를 알리며 동작하지 않는 동안 `true`, 아니면 `false`이고, `command`와 `params`는 그 `data-command`와 `data-params`이며, command를 실행하지 않는 element이면 `null`이다. command 항목은 그 `params` schema를 담는다.

호스트는 자기 group에 답하고 요청을 `exposure-request`로 main page에 전달한다. main page는 자기 등록, status, element를 한 turn에 읽고, 항목을 등록한 각 surface document에 요청을 한 번씩 전달한다(method `exposure.snapshot`의 `exposureForward`). surface document는 `@soksak/plugin-api`의 exposure 답(`page.exposure`, view이면 view channel)으로 자기 turn 하나에 자기 group을 답한다. view runtime은 plugin을 위해 view의 `core.surface.*` 항목을 등록하므로, plugin이 자기 항목을 하나도 등록하지 않은 view도 요청을 받는다. 그 view channel은 빈 부분(`status`, `commands`, `element`가 빈 것)으로 답한다. plugin의 exposure 답은 첫 등록부터만 듣고, 어느 document도 답하지 않는 요청은 snapshot을 끝없이 열어 두기 때문이다. view channel은 그런 view에 전달된 다른 요청에도 항목이 없는 plugin의 exposure 답처럼 답한다. `status.unwatch`에는 남은 watch가 없으므로 `null`로 답하고, 다시 읽힌 view의 이전 document가 가졌던 watch의 해제에도 그렇다. 그 밖의 요청에는 1002 `<kind> <name> is not registered`로 답한다. surface document는 `element.rect`처럼 `rect`를 `document`와 함께 자기 document 좌표로 답하고 `inert` 없이 답한다. main page는 `element.rect`에서처럼 view나 region의 원점을 더하고, 열린 dialog를 아는 것은 main page뿐이므로 `inert`를 더한다. main page는 각 item의 `rect`를 자기 page 좌표로 답하고, 호스트는 `element.rect`의 `document` 원점에서처럼 그 답의 각 item `rect`의 `x`와 `y`에 창 안의 main web view 원점을 한 번 더하므로, item은 `rect`를 창 좌표, 곧 `input.pointer`의 좌표로 준다. page는 창 안에서 자기 web view의 자리를 읽을 수 없고, Linux에서 main web view는 `GtkMenuBar` 아래에 있기 때문이다. main page는 `layout`의 각 split, card, group card의 `frame`을, 각 group card의 `root` 안에서도, 그리고 `groups`의 각 group card의 `frame`을 자기 page 좌표로 답하고, 호스트는 이 frame 각각의 `x`와 `y`에 같은 원점을 한 번 더하므로, item이 `rect`를 주듯 `layout`은 frame을 창 point로 준다. 그 답에서 `items`가 없는 element 항목, 유한한 `rect` 원점이 없는 item, `null`도 아니고 `root`와 배열 `groups`를 가진 객체도 아닌 `layout`, 유한한 `frame` 원점이 없는 node나 group card, `children`이 없는 split, 멤버의 `root`가 없는 group card node, facts에 main web view가 없는 창은 빠진 값을 밝히는 오류로 요청을 실패시킨다. mygo 호스트는 main document 부분을 창 좌표의 element tree에서 답한다. 따라서 group 하나는 그 자체로 일관되고, 다른 document의 group들은 차례로 읽힌다. 답하기 전에 document가 끝난 surface는 `error` `{code: 1003, message}`, 곧 endpoint의 error 형식으로 된 그 전달된 request의 error와 빈 `status`, `commands`, `element`로 나열된다. unload된 surface(`state` `unloaded`)는 그 document가 항목을 가지지 않으므로 항목 없이 나열된다. `surface`가 있으면 결과는 그 surface의 group만 담는다. mygo 호스트는 main document 부분을 element tree에서 같은 멤버로 답한다.

## 전달

호스트와 페이지는 다음 메시지를 주고받는다. 이 메시지는 코어 내부용이며 엔드포인트에 포함되지 않는다.

| 방향 | 메시지 | 내용 |
| --- | --- | --- |
| 호스트 → 메인 페이지 | 이벤트 `exposure-request` | 코어와 플러그인 이름에 대한 `exposure.list`, `exposure.snapshot`, `status.*`, `command.run`, `element.*`의 `{id, method, params}`. 요청에는 시간 제한이 없다. 메인 페이지가 명령을 전달하든 스스로 답하든 그 답으로 끝난다. 준비되지 않은 메인 페이지는 1003을 반환하고, 메인 페이지의 끝(다시 읽기, 닫기, WebContent 프로세스의 끝)은 그 끝의 turn 안에 페이지로 보낸 요청을 모두 1003으로 끝내며([page 끝](hosts.ko.md#프로세스-생명주기)), 요청을 보낸 endpoint 연결의 끝은 호스트에서 그 요청을 끝내고 호스트는 아무것도 답하지 않는다 |
| 메인 페이지 → 호스트 | 호출 `exposureReply` | `{id, result}` 또는 `{id, error: {code, message}}` |
| 메인 페이지 → 호스트 | 호출 `exposureChanged` | 감시 중인 상태의 `{name, surface?, value}`. 감시가 표면을 지정했으면 `surface`가 있다. 호스트는 `host.`로 시작하는 이름을 `the page cannot change host status <name>`으로 거부한다. host 상태는 호스트만 바꾼다 |
| 표면 페이지 → 호스트 | 호출 `exposureRegister` | `{surface, kind, name}`. `kind`는 `status`, `command`, `element` 중 하나다. view의 페이지는 surface 브리지가 없다. view 채널을 통해 `runtime.native.call`에 `{name: "registered", payload: {kind, name}}`로 호출하고([view surfaces](native-surfaces.ko.md#view-표면)), 메인 페이지가 이 호출로 전달한다. 메인 페이지가 전달한 등록은 view를 가진 surface에만 허용된다. 메인 페이지는 surface를 닫는 중에도 그 view의 등록을 전달할 수 있다. layout이 제거한 surface에 대한 전달은 오류 없이 버리고 reason `surface-removed`와 함께 `host.exposure.discarded`로 저장하며, view를 가진 적이 없는 surface에 대한 전달은 거부한다 |
| 호스트 → 메인 페이지 | 이벤트 `exposure-registered` | `{surface, kind, name}`. 표면이 제거되면 `{surface, closed: true}`. 표면은 메인 페이지를 다시 읽어도 남으므로 메인 페이지가 준비를 알린 뒤 호스트가 살아 있는 등록을 모두 다시 보낸다 |
| 메인 페이지 → 호스트 | 호출 `exposureForward` | 표면 페이지가 등록한 이름에 대한 `{id, origin?, surface, method, params}`, 그리고 [창 snapshot](#창-snapshot)에서 surface의 부분에 대한 method `exposure.snapshot`의 같은 값. `id`는 메인 페이지의 counter이고, `origin`은 메인 페이지가 전달할 때 처리 중인 `exposure-request`의 `id`이며, 메인 페이지가 스스로 시작한 전달에는 없다. 요청에는 시간 제한이 없고 표면 문서의 답으로 끝난다. `origin`이 있는 전달은 호스트에서 그 origin 요청이 열려 있는 동안만 산다. origin 요청이 어떤 이유로든, 곧 메인 페이지의 답, 1003으로 끝남, 그것을 보낸 endpoint 연결의 끝으로 끝나면 그 origin의 기다리는 전달은 모두 그때 결과 없이 끝난다. 도착했을 때 `origin`이 열린 요청을 가리키지 않는 전달은 표면에 보내지 않고 곧바로 1003 `the origin request <origin> has ended`로 거절하므로, 호스트는 열린 origin만 추적하고 끝난 origin은 기록하지 않는다. 메인 페이지가 스스로 시작한 `origin` 없는 전달은 표면 문서의 답이나 아래 이벤트로만 끝난다. 표면 문서가 닫히거나, 표면 페이지의 WebContent 프로세스가 끝나거나, 창의 페이지가 다시 로드되면 그 뒤에는 답이 올 수 없으므로 요청은 그 이벤트의 turn에 1003으로 끝난다 |
| 호스트 → 표면 페이지 | 이벤트 `exposure-request` | `{id, method, params}`. view의 경우 이벤트는 `surface`를 담고, 메인 페이지가 view의 `exposure-request` 구독(`runtime.native.on`)을 통해 view에 전달하며, `data`는 `{id, surface, method, params}`다 |
| 표면 페이지 → 호스트 | 호출 `exposureReply` | `{id, result}` 또는 `{id, error}`. 호스트는 이 값을 `exposureForward`의 결과로 메인 페이지에 반환한다. view의 페이지는 `runtime.native.call`에 `{name: "exposureReply", payload: {id, result\|error}}`로 답하며, 메인 페이지가 view의 surface와 함께 이 호출로 보낸다 |
| 메인 페이지 → 표면 페이지(`exposureForward` 경유) | `status.watch`, `status.unwatch` | `{name}`. 표면 페이지가 값 추적을 시작하거나 멈춘다. `status.watch` 뒤에는 그 이름을 이미 watch하고 있어도 현재 값을 `changed`로 보내고, `status.unwatch`까지 그 뒤의 다른 값을 각각 보낸다. 이름의 첫 `status.watch`는 첫 읽기가 끝날 때 답한다: 값을 `changed`로 보낸 뒤 `null`로, 또는 읽기의 실패로 답하며, 실패는 같은 차례에 watch를 끝내므로 그 이름의 다음 `status.watch`가 다시 읽고 값을 보낸다. 첫 읽기가 도는 동안의 `status.watch`는 같은 읽기가 끝날 때 같은 결과로 답한다 |
| 표면 페이지 → 메인 페이지 | `changed` | watch된 status의 각 값에 대한 `{name, value, version}`. `version`은 1에서 시작해 다른 값마다 하나씩 커진다. 메인 문서의 표면 페이지는 그것을 registry에 준다. view의 페이지는 view 채널로 `runtime.native.call`에 `{name: "changed", payload: {name, value, version}}`을 보낸다([view 표면](native-surfaces.ko.md#view-표면)). 메인 페이지는 그것을 그 표면과 이름의 watch 중 마지막 version이 더 오래된 watch에 전달하므로, 더 새 변화 뒤에 도착한 변화는 전달하지 않는다. 어느 watch도 받지 않은 값은 trace event `workbench.trace.surface.change.dropped` `{surface, name, version, reason}`로 쓰며, `reason`은 `no watch` 또는 `older than version <n>`이다. 호스트는 이것에 대한 메시지를 나르지 않는다 |
| 호스트 → 메인 페이지 | 이벤트 `diagnostics-tick` | 진단 빌드에서만: `diagnostics.drag`의 단계마다 하나를, 그 단계를 그 시점에 읽은 창의 refresh rate로 간격을 둔 뒤 보낸다. 내용은 `{fraction, last}`이며, 단계의 leg 안 위치(leg에 대한 비율)와 그 단계가 leg를 끝내는지 여부다. 호스트가 단계를 간격 맞출 수 없으면 `{error}`를 보내며, 그 메시지로 drag가 끝난다 |
| 호스트 → 메인 페이지 | 이벤트 `diagnostics-surface-released` | `{surface}`. 진단 빌드에서만: `surface`의 `diagnostics.surface.hold`를 요청한 endpoint 연결이 닫혔으므로 hold가 끝난다([endpoint](endpoint.ko.md#진단-빌드)) |
| 표면 페이지 → 메인 페이지 | 없음 | view는 call `runtime.status.watch`로 status를 따라간다. 메인 페이지는 이 document의 registry observation으로 답한다. core status는 이 document에서 따라가고, plugin status는 그것을 등록한 표면을 통해 따라가며, 이 표의 `status.watch`, `status.unwatch`, `changed`를 쓴다. 이 watch에는 호스트 메시지가 없다([view 표면](native-surfaces.ko.md#view-표면)). |

메인 페이지는 이름을 등록하거나 전달하기 전에 선언과 대조해 검증한다. 불러온 배치에 아직 없는 표면의 등록은 보관했다가, 그 표면을 담은 배치를 불러오면 반영하거나 거부한다. 메인 페이지의 `exposureReply`는 호스트의 `exposure-request`에 대한 응답이고, 표면 페이지의 `exposureReply`는 전달된 요청에 대한 응답이다. 호스트는 호출한 웹뷰로 호출자를 구분한다.

표면 페이지는 표면이 제거된 뒤에 전달된 요청에 답할 수 있다. 예를 들어 표면이 닫히면서 답하는 `command.run`이 그렇다. 호스트는 표면을 제거할 때 그 표면에 보낸 모든 요청을 이미 1003으로 끝냈으므로 그 답에는 답할 요청이 없다. 호스트는 호출을 거부하지 않고 그 답을 버리며, 관측 `exposure reply <id> of removed surface "<surface>" arrived after its request ended`를 애플리케이션 로그에 쓴다. 표면은 남은 채 문서가 닫히거나 다시 불러와져서 호스트가 1003으로 끝낸 요청도 같다. 그 요청에 대한 답은 버리고 관측 `exposure reply <id> arrived after its request ended`로 쓴다. 호스트는 끝난 요청을 최근 256개까지 기억하며, 그 밖의 id에 대한 답은 여전히 `exposure reply <id> has no matching request`로 실패한다.

런타임 모듈은 이 호출을 프레임워크 바인딩에 대응시킨다.

| 호출 | Wails 메서드 | Tauri 명령 |
| --- | --- | --- |
| `exposureReply` | `ExposureReply` | `exposure_reply` |
| `exposureChanged` | `ExposureChanged` | `exposure_changed` |
| `exposureForward` | `ExposureForward` | `exposure_forward` |
| `exposureRegister` | `ExposureRegister` (표면 브리지와 메인 페이지) | `exposure_register` |

표면 페이지의 페이지 인터페이스는 `page.exposure`이며 `register(kind, name)`, 전달된 요청마다 `fn({id, method, params})`를 호출하는 `onRequest(fn)`, `reply(id, payload)`로 구성된다. 메인 페이지는 `host.on("exposure-request", fn)`, `host.on("exposure-registered", fn)`, 그리고 위 호출을 담은 `host.call(...)`을 사용한다. `surface`가 없는 응답은 창의 메인 문서 요청에 대한 답이고, `surface`가 있는 응답은 그 표면 문서 요청에 대한 답이며 비어 있지 않은 문자열로 표면을 가리킨다. `surface`가 `null`, 빈 값, 문자열이 아니면 메인 문서 응답으로 처리하지 않고 오류로 거부한다.

### Workbench requests

host는 이 endpoint method들을 창의 workbench에 전달하고(`exposure-request`, 또는 main page가 없는 host에서는 workbench의 호출), workbench가 답한다. 이 표는 [workbench conformance](host-parity.ko.md#workbench-conformance) rule 5의 request의 출처다. 각 workbench의 parity facts([parity facts](host-parity.ko.md#parity-facts))가 그것이 답하는 method를 이름한다. workbench가 답하는데 표에 없는 endpoint method는 계약이 정하지 않은 사실이고, workbench가 답하지 않는 row는 그 workbench의 gap이다(``Requests: `<method>` ``). diagnostics method는 diagnostics build에서만 row다([diagnostic builds](endpoint.ko.md#진단-빌드)).

| Method | Stated in |
| --- | --- |
| `command.run` | [메서드](#메서드) |
| `element.act` | [메서드](#메서드) |
| `element.rect` | [메서드](#메서드) |
| `exposure.list` | [메서드](#메서드) |
| `exposure.snapshot` | [창 snapshot](#창-snapshot) |
| `status.get` | [메서드](#메서드) |
| `status.unwatch` | [메서드](#메서드) |
| `status.watch` | [메서드](#메서드) |
| `surface.window` | [메서드](#메서드) |
| `diagnostics.drag` | [diagnostic builds](endpoint.ko.md#진단-빌드) |
| `diagnostics.fixture` | [diagnostic builds](endpoint.ko.md#진단-빌드) |
| `diagnostics.layout.fail` | [diagnostic builds](endpoint.ko.md#진단-빌드) |
| `diagnostics.page.calls` | [diagnostic builds](endpoint.ko.md#진단-빌드) |
| `diagnostics.page.request` | [diagnostic builds](endpoint.ko.md#진단-빌드) |
| `diagnostics.surface.held` | [diagnostic builds](endpoint.ko.md#진단-빌드) |
| `diagnostics.surface.hold` | [diagnostic builds](endpoint.ko.md#진단-빌드) |
| `diagnostics.transcript` | [diagnostic builds](endpoint.ko.md#진단-빌드) |

## 오류

| 코드 | 의미 |
| --- | --- |
| -32601 | 선언되지 않은 메서드 |
| -32602 | 잘못된 매개변수. 타입이 틀린 값을 포함한다 |
| 1001 | 알 수 없는 이름 |
| 1002 | 선언되었지만 등록되지 않은 이름 |
| 1003 | 소유 문서가 더 이상 없음 |
| 1004 | 이 플랫폼에서 네이티브 입력을 사용할 수 없음 |
| 1005 | 요청이 결과 없이 끝났다: 기다림을 끝낸 이벤트가 결과보다 먼저 왔다. 문서가 입력을 받지 못했거나 macOS가 전체 화면 전환에 실패한 경우다 |
| 1006 | 창이 활성 상태가 아님: 실제로 활성인 애플리케이션에서 `move`와 키에는 그 키 창이 필요하거나, `activate: true`에서 창이 키 창이 되지 않음 |
| 1007 | 애플리케이션이 active인 동안 AppKit이 0이 아닌 `NSEvent.pressedMouseButtons` 마스크를 보고해 합성 포인터 `down`이나 `up`을 전달하지 않음. 메시지는 거부 시점의 마스크와 frontmost 애플리케이션을 보고함 |
| 1008 | pointer의 그 버튼 누름이 아직 열려 있어 포인터 `down`을 전달하지 않음 |
| 1009 | element 요청의 address 에 해당하는 element 가 없음 |
| 1010 | element 가 열린 dialog 뒤에서 inert 이므로 동작을 전달하지 않음 |
| 1011 | 다른 pointer의 열린 누름이 입력이 공유할 상태를 쥐고 있어 입력을 전달하지 않음. 메시지는 그 pointer와 상태를 밝힌다([named pointers](#named-pointers)) |
| 1012 | `surface.window`의 surface가 어느 창에도 없음 |
| 1013 | 사람의 누름, 이동, scroll이 그 pointer와 버튼의 합성 gesture를 끝내 `drag`나 `up`을 전달하지 않음. 메시지는 사람의 그 동작과 gesture를 놓은 점을 밝힌다([named pointers](#named-pointers)) |
| 1014 | 연결의 프로세스가 surface의 프로세스가 아님. message는 [프로세스 identity](sidecars.ko.md#프로세스-identity)의 text 가운데 하나다 |
| -32000 | 등록된 명령이나 status 처리기가 실패함. `message`는 그 오류 메시지다 |

host가 선언하지 않은 host 명령 이름의 `command.run`은 1001과 텍스트 `command <name> is not declared`로 실패한다. host가 선언하지 않은 host status 이름의 `status.get`, `status.watch`, `status.unwatch`는 1001과 텍스트 `status <name> is not declared`로 실패한다. Go와 Rust host는 이 텍스트를 그대로 보낸다.

중계한 요청은 그 답이나 상대의 끝으로만 끝나므로, 그 문서는 끝난 요청에 답을 보내지 않는다. 예외는 endpoint 연결의 끝이 끝낸 요청이다. 호스트는 끝난 요청에 온 답을 받아 관찰 `exposure reply <id> arrived after its request ended`로 쓰고 아무것도 답하지 않는다. 중계가 보낸 적 없는 요청에 온 답은 `exposure reply <id> has no matching request`로 실패한다.

[로컬 엔드포인트](endpoint.ko.md)는 선언되지 않은 메서드를 받으면 연결을 종료한다.

### 창이 소유하는 애플리케이션 메뉴 동작

`host.menu.select`는 요청의 창에서 항목을 실행한다. 창은 플랫폼 포트와 native interface를 거쳐 선택까지 전달되며, 호스트는 다른 창을 고르지 않는다. target이 있는 항목은 그 target에 action을 보낸다. target이 없는 항목은 요청한 창의 first responder부터 그 responder chain을 따라, 그다음 애플리케이션과 그 delegate에 action을 보내며, key window의 responder chain을 거치지 않는다. 선택은 애플리케이션이 활성일 때와 아닐 때 똑같이 동작하고, 창을 활성화하거나 순서를 바꾸지 않는다.

선택은 경우마다 다른 이유로 실패한다: 창이 없음, 메뉴나 항목 제목이 없거나 UTF-8이 아님, 메뉴가 없음, 항목이 없음, 항목에 action이 없음, action을 처리할 responder가 없음. Go와 Rust host의 오류는 요청한 창, 메뉴, 제목을 이유에 더한다.

`host.menu.open`은 platform port를 거쳐 요청의 창에 popup을 보인다. Windows에서는 창을 owner로 한 하위 메뉴의 `TrackPopupMenu`, macOS에서는 창 content view 안의 하위 메뉴 `-[NSMenu popUpMenuPositioningItem:atLocation:inView:]`, Linux에서는 main web view 창의 그 점에 하위 메뉴의 `gtk_menu_popup_at_rect`이다. popup은 system의 메뉴처럼 보이는 동안 keyboard를 가지며, 항목 선택, Escape, popup 밖의 press에 닫힌다. 고른 항목은 `host.menu.select`의 규칙으로 요청의 창에서 실행되고, 답은 항목 뒤에 온다. 창이 없을 때, 메뉴 제목이 없거나 UTF-8이 아닐 때, 메뉴가 없을 때는 `host.menu.select`의 이유로, main page 밖의 점에는 `the point is outside the window`로, system이 보이지 않은 popup에는 system의 이유로 실패하며 아무것도 보이지 않는다. Go와 Rust host의 오류는 이유에 요청된 창과 메뉴를 덧붙인다.
