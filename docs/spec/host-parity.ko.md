# 호스트 동일성

[English](host-parity.md)

네 애플리케이션 호스트(`wailsv3`, `tauriv2`, `mygo`, `gpuikit`)는 같은 제품을 구현한다. 각 호스트는 language host library(`packages/host/go`, `packages/host/rust`)와 그 framework adapter(`packages/host/wailsv3`, `packages/host/tauriv2`, `packages/host/mygo`, `packages/host/gpuikit`), 그리고 애플리케이션으로 이루어진다([네이티브 호스트](hosts.ko.md)). 호스트 사이의 동일성은 검토 의견이 아니다. 아래의 각 명제는 `make check-hosts-same`(`scripts/check-hosts-same.mjs`)가 판정한다. 도구는 호스트들의 소스를 읽고 차이가 있으면 실패한다. 정당한 차이는 명제를 늦추는 것이 아니라, 수정과 함께 이 문서의 명제 자체를 바꾸는 것이다.

## 명제

1. **공개 바인딩은 같은 집합이다.** 각 호스트가 등록하는 페이지 대상 명령면 — Tauri framework adapter의 Rust `bindings!` 블록이 정의하고 등록하는 명령의 이름과 Go language host library의 내보낸 `Host` 메서드, snake case 로 비교 — 이 하나의 집합이다. 한쪽에만 있는 명령은 검사를 실패시킨다. Rust language host library의 다른 adapter인 GPUI framework adapter는 Tauri와 비교한다. 그 page runtime(`apps/gpuikit/runtime/index.js`)은 Tauri page runtime의 host.call 이름을 받고, 각 이름은 `packages/host/gpuikit/src/platform/darwin/bindings.rs`의 dispatch arm을 가진다.
2. **엔드포인트 메서드는 같은 집합이다.** 각 빌드가 선언하는 [엔드포인트](endpoint.ko.md) 메서드 이름 — 기본 메서드, 구독 메서드, 진단 빌드 전용 추가 — 이 같은 빌드 맛에서 두 호스트 하나의 집합이다. 호스트가 선언하는 진단 빌드 전용 메서드는 각각 [진단 빌드](endpoint.ko.md#진단-빌드) 표의 행이고, 그 표의 각 행은 어느 호스트가 선언하는 메서드다.
3. **애플리케이션 메뉴는 선언된 계약이다.** 두 호스트의 메뉴 바는 [호스트 계약](host-contract.ko.md)의 메뉴 계약 표대로 같은 항목을 같은 순서·같은 단축키로 담는다. 검사는 실행 중인 호스트의 실제 메뉴 바를 열거하고, 한쪽에만 있는 항목은 실패시킨다.
4. **단일 호스트 면제는 여전히 참이어야 한다.** 호스트 계약 사례 표의 모든 `<host> only: <이유>` 행은 관측이 여전히 확인하는 차이를 인용한다. 인용한 차이가 더 참이 아니면 면제는 낡았고, 사례가 `all` 이 될 때까지 검사는 실패한다.
5. **검사는 그 기능이 있는 곳에, 모든 언어가 같은 수준으로 둔다.** 제품 폴더는 같은 트리에 소유 검사를 두고 모든 언어의 모음이 같은 게이트에서 돈다. 검사는 폴더별·게이트별로 비교한다. 다른 언어보다 낮게 연결된 언어나 소유자에게서 떨어진 검사는 실패한다.
6. **모든 플랫폼 메서드는 호출하는 곳이 있다.** Rust 플랫폼 interface(`packages/host/rust/src/platform/platform.rs`)의 모든 trait과 Go 플랫폼 interface(`packages/host/go/src/platform/platform.go`)의 모든 interface의 각 메서드는 그 language host library의 `src/platform` 밖 제품 소스가 부른다. Rust에서는 `.name(`이나 `::name(`으로, Go에서는 `.Name(`이나 메서드 값 `.Name`으로 부른다. test file(`_test.rs`, `_test.go`), test build만 compile하는 Rust 소스의 item(`#[cfg(test)]`와 `#[cfg(all(test, ...))]`), 주석 줄은 호출하는 곳이 아니다. free function 안의 호출은 제품이 그 function을 호출할 때만 센다. 그 function이 진입점(`main`, Go `init`, `#[tauri::command]`, cgo `//export` function)이거나, 그 language host library의 소스나 library를 link하는 framework adapter와 애플리케이션의 소스(`packages/host/tauriv2/src`, `packages/host/wailsv3/src`, `packages/host/mygo/src`, `apps/tauriv2/src`, `apps/wailsv3/src`, `apps/mygo/src`)에서 세는 호출이 그 이름을 부를 때다. 그래서 test만 부르는 function은 호출하는 곳이 아니고, 서로만 부르는 function들도 아니다. method, impl, package 수준 값 안의 호출은 센다. 호출하는 곳이 없는 메서드는 검사를 실패시키고 그 구현과 함께 제거한다. 어떤 build 검사도 쓰이지 않는 trait 메서드와 내보낸 Go interface 메서드를 보고하지 않기 때문이다.
7. **Framework port는 같은 method를 가진다.** `packages/host/go/src/framework.go`의 `Framework`와 `Frontend` interface의 각 method는 `packages/host/rust/src/framework.rs`의 같은 이름 trait에 snake case로 같은 이름의 method가 있고, 그 반대도 같다. 한 언어만 가진 method는 [언어 표](hosts.ko.md#언어-표)의 P 행이 그 언어의 칸에 `<port>.<method>`로 이유와 함께 들 때만 통과하고, 그 언어에 없는 method나 두 언어가 모두 가진 method를 드는 P 행은 실패한다. 검사는 이름을 비교한다. Signature는 각 언어를 따른다.
8. **네 application은 같은 이름을 선언하고 같은 check를 돌린다.** Wails, Tauri, mygo, gpuikit application은 같은 status, command, element name을 선언한다. `packages/workbench-mygo`와 `packages/workbench-gpuikit`는 각각 `exposure.json`, `shortcuts.json`, `workbench.json`의 사본을 원본과 같게 담고, `make check-exposure`가 이를 판정한다. 두 package의 test는 `packages/plugin-api`가 게시한 contribution case를 같은 검사 아래의 `tests/testdata/contributions.json` 사본에서 읽는다. core package의 test는 다른 core package의 경로를 읽지 않기 때문이다. 모든 window check는 `Object.values(APPS)`로 네 application에 돈다. 다만 main page나 modal web view가 주제인 check는 `mainPageApps()`를 돈다. `scripts/check-e2e-host-parity.mjs`는 다른 집합을 도는 check를 거부한다.
9. **workbench들은 하나의 계약을 지킨다.** [Workbench conformance](#workbench-conformance)가 [workbench implementations](hosts.ko.md#workbench-implementations) 표의 각 workbench를 계약에 묶는 rule과 check를 정한다.

검사의 출력이 차이 보고서다. 수정은 같은 도구로 Red(수정 전 트리에서 실패)와 Green(수정 뒤 통과)을 밟는다.

## Workbench conformance

[workbench implementations](hosts.ko.md#workbench-implementations) 표의 workbench들은 하나의 계약을 구현하고, 제품은 그들 사이에서 비교된다. 그래서 계약이 각 동작을 정하며, 어떤 구현도 다른 구현의 기준이 아니다. 아래 규칙이 그들을 계약에 묶는다. 각 check는 그 표에서 구현을 읽으므로, 표가 나열한 workbench는 모든 check의 판정을 받고, check는 코드에 workbench 이름을 쓰지 않는다.

1. **사실마다 출처는 하나다.** 동작은 [workbench cases](host-contract.ko.md#workbench-cases) 표의 row이며, 그 `Files` column이 그 row의 shared case file을 이름한다. 한 file이 여러 row에, 한 row가 여러 file에 쓰일 수 있다. case의 data는 `docs/spec/cases`의 file이다. declaration `exposure.json`, `shortcuts.json`, `workbench.json`의 원본은 `packages/workbench/`에 있고, 각 workbench는 byte가 같은 사본을 담는다. Go embed와 Rust crate package는 자기 package 안의 file만 읽기 때문이다. 모양은 component set이 선언한다: `workbench.json`의 token, `docs/spec/cases/form-components-sheet.json`의 측정값, fixture `docs/spec/cases/component-sheet`. 그 component는 모양과 크기를 design([design](../design/settings-projects-plugins.html))에서 가져온다. 새 object는 먼저 set의 component를 재사용하고, 맞는 것이 없으면 새 component를 정해 set에 한 번 선언하며 모든 workbench가 그 declaration에서 그것을 그리므로, 어떤 workbench도 자기만의 모양을 그리지 않는다. 한 구현에 필요하지만 계약이 정하지 않은 사실은 먼저 계약에 더한다.
2. **어떤 구현도 다른 구현을 이름하지 않는다.** 한 workbench의 source, comment, test, test fixture는 표의 다른 row의 package를 이름하지 않으며, 어떤 workbench도 다른 workbench가 소유한 fixture를 돌리지 않는다. 한 구현이 다른 구현에서 인용할 문장은 specification의 문장이며, 구현은 specification을 인용한다.
3. **언어마다 case loader는 하나다.** test는 자기 언어의 case loader로만 `docs/spec/cases`를 읽고, 다른 test source는 그 folder를 이름하지 않는다. loader는 file의 모든 case를 돌려주고, 각 case를 그 이름의 test로 돌리며, case reader가 모르는 field를 거부하고, 고르는 기능이 없다. 그래서 file을 읽는 test는 그 모든 case를 돌린다. assertion 전에 return하는 case body는 어떤 test에서처럼 정적으로 찾지 못한다.
4. **각 row는 각 구현이 덮는다.** workbench cases 표의 각 row는 각 workbench에, 그 언어의 package layout이 정하는 test folder(`src/`와 `tests/`)에서, test 바로 위의 `// contract: <id>`로 그것을 선언하는 test를 가진다.
5. **미완 구현은 이름 붙은 예외다.** 한 workbench의 gap은 그 workbench의 열린 checklist 항목이 그것을 나열하는 동안에만 pending이다. 항목의 글이 그 row의 package를 code span으로 이름하면 그 항목은 그 workbench의 항목이다. gap은 세 종류이고 각각 목록이 있다. workbench가 덮지 않은 workbench cases 표의 row(``Cases: `<id>`, ...``), exposure check의 rule 2가 workbench에서 등록되지 않았거나 어떤 element도 달지 않았다고 찾은 선언된 status, command, element name(``Names: `<name>`, ...``), 그 언어의 page runtime의 host call 가운데 workbench의 host-call table에 없고 [framework 표](hosts.ko.md#framework-표)의 어떤 row B도 허용하지 않는 것(``Host calls: `<name>`, ...``, snake case로 비교한다)이다. 각 check는 나열된 id가 gap이 아닐 때, gap을 나열한 항목이 닫혔을 때, gap을 나열한 열린 항목이 없을 때 실패한다. 그래서 각 예외는 유한하고, 소유자가 있으며, 더 이상 참이 아니면 끝난다. 명제 4가 host에 대해 정하는 것과 같다.
6. **check는 균일하다.** declaration 사본, exposure check의 rule 1과 2, host-call table의 동일성, component file의 rule, row의 coverage는 표를 돌고, 언어(JavaScript, Go, Rust)마다 reader가 하나다.
7. **동작과 모양.** 사람의 조작은 command, status, element name이므로, `APPS`를 도는 window check(명제 8)가 각 조작을 모든 application에서 돌리고, `packages/window-check/app.mjs`의 `APP_NAMES`는 표의 application과 같다. `make check-hosts-same`은 `APP_NAMES`에 없는 표의 application과, 표의 application이 아니거나 두 번 나오는 `APP_NAMES`의 이름에서 실패한다. 모양은 선언된 측정값에 대해 판정한다. 각 workbench는 component sheet를 자기가 그린 것을 그 값에 대해 재고, `e2e/design-hosts.test.mjs`는 각 application을 다른 application이 아니라 측정값과 비교한다. design이 보이지 않는 element는 그 사실만으로 결함이 아니다. 그것은 set이 선언한 component의 instance이고, 각 workbench는 그 declaration에서 그것을 그린다.

판정과 답한 반론:

- **package마다 declaration file이 아니라 표 하나.** check에 필요한 모든 위치(source와 test folder, host-call table, component file, declaration 사본)는 그 언어의 package layout에서 나오므로, package마다 file을 두면 그 rule을 반복하고 어긋날 수 있다. application manifest를 통한 discovery는 지금 실패한다. mygo와 gpuikit application은 `@soksak/workbench`에 의존하고, page workbench는 두 package다. check는 각 application의 manifest를 그것을 이름한 row와 비교한다.
- **이름 붙은 예외는 기준을 낮추지 않는다.** 그것이 없으면 새 workbench는 완성될 때까지 `main` 밖에 있거나, row가 모든 구현에 대해 완화된다. 예외는 check가 stale일 때 끝내는 열린 항목의 row이므로, 기준은 모든 구현에 같다.
- **coverage는 정적이고, 완전성은 loader다.** test가 어떤 file을 읽는지는 그 text로 판정할 수 없으므로(Go는 path를 조각으로 만든다), row의 declaration이 coverage이고 loader가 그 folder의 유일한 reader다.

## 하나의 spec에서 만드는 component

모든 workbench가 그리는 component는 `docs/spec/components.json`에 한 번 선언되고, `scripts/generate-components.mjs`가 그것을 각 workbench의 component file에 쓴다. 그래서 그 모양은 손으로 workbench마다 달라질 수 없다. spec은 workbench들이 나누는 것을 담는다: 이름, element name, role, part, `workbench.json`의 chrome metric과 theme token으로 쓴 모양, state마다의 모양. workbench가 자기 방식으로 그리는 것(text input과 IME, selection과 clipboard, pointer drag, popover의 자리, custom paint, scrolling)은 behavior로 이름하고, 각 writer가 자기 workbench에 대해 한 번 대응시킨다. component는 family 단위로 spec에 옮긴다. spec이 이름하지 않는 component는 손으로 쓴 채 남고, layer component는 자기 item이 옮길 때까지 손으로 쓴 채 남는다.

spec의 component는 아래 field를 가진다. reader는 다른 field, 모르는 값, declaration에 없는 참조를 거부한다:

| Field | 값 |
| --- | --- |
| `name` | component 이름, lower camel case: `statusText` |
| `family` | 각 workbench의 component file: `bars`는 page의 `components-bars.js`, mygo의 `components_bars.go`, gpuikit의 `components_bars.rs`다 |
| `summary` | instance 하나가 무엇인지, 각 target의 문서 주석 글 |
| `element` | element name을 주는 parameter. `optional`이면 주어졌을 때만 element를 기록한다. element가 아닌 space는 `null`이다 |
| `role` | `null`, `button`, `group`, element의 role. row는 group이다 |
| `params` | 순서대로의 parameter, 각각 `{name, kind, optional?, default?}`. `kind`는 `element`, `text`, `color`, `size`(호출하는 쪽이 주는 너비와 높이), `length`, `children`이고 color와 length의 default는 theme token이다 |
| `parts` | part tree: text parameter `text`를 보이는 `text` 또는 `button`인 `{kind, text}`, children parameter의 항목을 담는 row인 `{kind: row, children}`, 늘어나는 빈 자리인 `{kind: space}` |
| `look` | `font`, `size`, `line`은 chrome metric을 이름한다(`line`은 `size`에 곱하는 line height). `wrap: none`은 줄어들지 않는 한 줄을 지킨다. `color`는 color parameter나 theme token을 이름하고 `underline`은 boolean이다. row의 look은 `height`(page의 높이), `padX`와 `gap`(chrome metric), `align: center`, `fixed`(늘거나 줄지 않음), `background`(token), `borderTop` `{width, color}`(length parameter와 token), 그리고 page가 상속으로 항목에 주는 글 모양 `text`를 가진다. space의 look은 `grow: 1`이다 |
| `states` | `{state, look, design}`의 list: look 위에 놓는 `hover`의 모양과 그것을 보이는 design의 자리 |
| `behaviors` | behavior primitive: `press`. role `button`은 이것을 요구한다 |
| `targets` | workbench마다 spec이 줄 수 없는 것: page의 CSS class(`page.class`), 그리고 workbench가 지금 container에서 받는 모양에 대한 `inherits`와 그 `reason`. workbench 사이의 알려진 차이다 |

각 writer는 spec을 자기 workbench에 대응시킨다:

- **page.** family의 component file에 있는 factory `<name>Element(doc, <text>, <element>)`. class `page.class`인 `span` 또는 type button인 `button`을 만들고 `data-expose`를 element name으로 정한다. rule은 `app.css`에 있다: class 위의 look(button이면 `button.<class>`), frame·fill·padding이 없는 button part, pointer cursor를 보이는 press, state마다 rule 하나(`:hover`). color parameter는 default token을 그리고, default가 없으면 container의 색을 따른다. page는 press의 command를 element name으로 묶는다. row는 page의 shell이 만드는 element이고, `<name>Element(root)`가 그것에 row의 class를 준다. 그 rule은 look의 높이와 항목을 위한 글 모양을 담는다. space는 늘어나는 그 class의 `span`이다(`flex:1 1 auto`).
- **mygo.** `components_<family>.go`에 있는 Shell의 draw method `<name>`. element name, press의 command, text, color를 받는다. press는 element의 role과 label을 가진 `binder.Press`이고, optional element name은 비어 있지 않을 때 `binder.Name`이다. look은 `ui.Text`의 builder chain이다: `wrap: none`은 `SingleLine`, `font`는 그 metric의 chrome 값, `size`는 shell의 chrome metric, `line`은 그 배수에서 size의 line box, token은 palette의 색이다. hover는 눌리는 element의 `Hovered` state이며, 색을 정하고 글에 밑줄을 긋는다. row는 호출하는 쪽의 size를 가진 `ui.Row`이고, 자기 이름의 element이며 그 이름을 label로, role group을 가지고, `children` 함수가 항목을 그린다. space는 shell에서 아무것도 읽지 않으므로 method가 아닌 함수다.
- **gpuikit.** `components_<family>.rs`의 component `<Name>`, 한 번 render하는 struct다. `new`는 binder와 element name, text, color, frame look을 받고, optional element name은 builder `named`, press는 builder `on_press`다. `Bound`가 role, text, 그리고 press가 있으면 press가 없는 동안의 disabled state와 함께 기록하는 `div`를 render한다. press는 div에 element name과 text로 만든 id와 click을 준다. look은 style chain이다: `wrap: none`은 `flex_none`과 `whitespace_nowrap`, `size`는 선언된 length, `line`은 frame look의 line, token은 그 palette의 색이다. hover는 div의 `hover` style이다. row는 page가 `part`나 `ParentElement`로 더하는 children을 가지고, space는 div가 늘어나는(`flex_1`) unit struct다. spec이 주고 target이 물려받지 않는 font는 writer가 그릴 때까지 거부한다.

생성된 block은 주석 줄 `generated:begin <name>`으로 시작해 `generated:end <name>` 줄로 끝나며, 주석 문법은 그 file의 것을 따른다. 그래서 block 밖의 글은 손으로 쓴 채 남는다. 새 component는 이 두 줄로 block의 자리를 한 번 표시하고, `node scripts/generate-components.mjs`가 모든 block을 쓴다. `make check-generated-copies`는 각 block을 지금 writer가 주는 것과 비교하고, 다른 block, 없는 block, spec의 component를 이름하지 않는 block에서 실패한다.
