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

모든 workbench가 그리는 component는 그 묶음의 spec file `docs/spec/components/<family>.json`(`{family, components}`, 각 component는 그 묶음을 이름한다. 묶음과 각 writer가 채우는 file은 생성기의 `FAMILIES`이고, `@soksak/plugin-api`의 plugin kit은 묶음 `controls`의 page file을 복사한다)에 한 번 선언되고, `scripts/generate-components.mjs`가 그것을 각 workbench의 component file에 쓴다. 그래서 그 모양은 손으로 workbench마다 달라질 수 없다. spec은 workbench들이 나누는 것을 담는다: 이름, element name, role, part, `workbench.json`의 chrome metric과 theme token으로 쓴 모양, state마다의 모양. workbench가 자기 방식으로 그리는 것(text input과 IME, selection과 clipboard, pointer drag, popover의 자리, custom paint, scrolling)은 behavior로 이름하고, 각 writer가 자기 workbench에 대해 한 번 대응시킨다. component는 family 단위로 spec에 옮긴다. spec이 이름하지 않는 component는 손으로 쓴 채 남고, layer component는 자기 item이 옮길 때까지 손으로 쓴 채 남는다.

spec의 component는 아래 field를 가진다. reader는 다른 field, 모르는 값, declaration에 없는 참조를 거부한다:

| Field | 값 |
| --- | --- |
| `name` | component 이름, lower camel case: `statusText` |
| `family` | component의 묶음, `scripts/generate-components.mjs`의 `FAMILIES` key이며 각 target의 file을 이름한다: `status`는 page의 `components-bars.js`와 `app.css`, mygo의 `components_bars.go`, gpuikit의 `components_bars.rs`다 |
| `summary` | instance 하나가 무엇인지, 각 target의 문서 주석 글 |
| `element` | element name을 주는 parameter. `optional`이면 주어졌을 때만 element를 기록한다. element가 아닌 space와, title bar의 묶음이나 menu의 머리처럼 element name이 없는 row와 글은 `null`이다 |
| `role` | `null`, `button`, `group`, `radio`, element의 role. element name이 있는 row는 group이고, element name이 없는 row와 글은 role `null`이다. 다만 element name이 없는 글은 paragraph일 수 있고, gpuikit은 heading을 이름 있는 element에만 기록하므로 heading에는 element name이 있어야 한다. radio는 그 row가 선택하는 button이다 |
| `params` | 순서대로의 parameter, 각각 `{name, kind, optional?, default?}`. `kind`는 `element`, `text`, `color`, `size`(호출하는 쪽이 주는 너비와 높이), `length`, `children`, `flag`(state가 읽는 boolean)이고 color와 length의 default는 theme token이다 |
| `parts` | part tree: text parameter `text`를 보이는 `text` 또는 `button`인 `{kind, text}`, children parameter의 항목을 담는 row인 `{kind: row, children}`, 늘어나는 빈 자리인 `{kind: space}` |
| `look` | `font`, `size`, `line`은 chrome metric을 이름한다(`line`은 `size`에 곱하는 line height). `wrap: none`은 줄어들지 않는 한 줄을 지킨다. `color`는 color parameter나 theme token을 이름하고 `underline`은 boolean이다. 글의 look은 `weight`(font weight 숫자), `scale`(`caption`이나 `small`, size 설정에서 그 단계의 글자 크기, `size` 대신), `wrap: wrap`(글이 줄을 바꾼다), `wrap: ellipsis`(자기 폭을 갖지 않고 row가 자르는 곳에서 말줄임으로 끝나는 한 줄. page는 `min-width:0`, `overflow:hidden`, `text-overflow:ellipsis`, mygo는 `Ellipsis("…")`, `MinWidth(0)`, `Shrink(1)`, gpuikit는 `min_w_0`, `overflow_hidden`, `text_ellipsis`. box에는 쓰지 않는다), `wrap: elide-start`(그 한 줄의 앞을 잘라 말줄임 뒤에 글의 끝이 남는다. page는 `direction:rtl`과 `text-align:left`를 더하고 글을 `dir="ltr"`인 `bdi`에 넣고 글 전체를 title로 둔다. mygo는 fork의 `EllipsisStart()`, gpuikit는 `text_ellipsis_start`. box에는 쓰지 않는다), `mono: true`(font catalog의 `mono-system`, page의 `--font-mono`, `font` 대신), 그리고 글을 감싸는 box인 `fill`(theme token), `pad`(CSS padding 축약형의 chrome metric), `radius`(chrome metric)도 가질 수 있다. 이 field들은 look에 더해지는 것이고, 이것이 없는 look은 전과 같이 그려진다. reader는 `scale`과 `size`, 또는 `mono`와 `font`를 함께 가진 look, `size` 없는 `line`, 세 field를 다 갖추지 않은 box, text part의 look이 아닌 곳의 box를 거부한다. row의 look은 `height`(page의 높이), `padX`와 `gap`(chrome metric), `align: center`, `fixed`(늘거나 줄지 않음), `frame: true`(길이가 [글자 크기](text-size.ko.md)의 frame text 배율을 따르는 title bar의 row), `background`(token), `borderTop` `{width, color}`(length parameter와 token), 그리고 page가 상속으로 항목에 주는 글 모양 `text`를 가진다. space의 look은 `grow: 1`이다 |
| `states` | `{state, look, design}`의 list: look 위에 놓는 `hover`의 모양, 또는 flag `checked`가 켜진 동안의 `checked` 모양과 그것을 보이는 design의 자리다. radio는 flag `checked`와 state `checked`가 필요하고 state `checked`는 radio만 받으며, 어떤 state도 읽지 않는 flag는 거부한다. page는 `checked`에 `[aria-checked="true"]` rule을 쓰고 factory가 element 이름 뒤에 flag를 받아 `role`과 `aria-checked`를 둔다. mygo의 press는 element tree가 label을 접어 읽으므로 look의 크기와 굵기를 누르는 요소에 두고, radio는 `RoleRadio`를 flag로 `Checked` 표시한다. gpuikit radio는 `when`으로 `checked` 모양을 그리고 flag를 binder element의 fact `checked`(`Bound::checked`)로 기록한다 |
| `behaviors` | behavior primitive: `press`. role `button`은 이것을 요구한다 |
| `targets` | workbench마다 spec이 줄 수 없는 것: page의 CSS class(`page.class`), 글의 page element tag(`page.tag`: 없으면 `span`, 그 밖에 `strong`, `div`, `time`), 그리고 workbench가 지금 container에서 받는 모양에 대한 `inherits`와 그 `reason`. workbench 사이의 알려진 차이다 |

각 writer는 spec을 자기 workbench에 대응시킨다:

- **page.** family의 component file에 있는 factory `<name>Element(doc, <text>, <element>)`. class `page.class`인 `span` 또는 type button인 `button`을 만들고 `data-expose`를 element name으로 정한다. rule은 `app.css`에 있다: class 위의 look(button이면 `button.<class>`), frame·fill·padding이 없는 button part, pointer cursor를 보이는 press, state마다 rule 하나(`:hover`). color parameter는 default token을 그리고, default가 없으면 container의 색을 따른다. `weight`는 `font-weight`, `scale`은 custom property `--text-<scale>`, `wrap: wrap`은 선언 없음(page의 글은 줄을 바꾼다), `mono`는 `font-family:var(--font-mono)`, box는 `background`, `padding`, `border-radius`다. page는 press의 command를 element name으로 묶는다. row는 page의 shell이 만드는 element이고, `<name>Element(root)`가 그것에 row의 class를 준다. 그 rule은 look의 높이와 항목을 위한 글 모양을 담고, frame의 row는 root가 `data-frame-text`를 가질 때 `--frame-text`로 zoom하는 두 번째 rule을 가진다. element name이 없는 글은 `<name>Element(doc, <text>)`이고 `data-expose`를 정하지 않는다. space는 늘어나는 그 class의 `span`이다(`flex:1 1 auto`).
- **mygo.** `components_<family>.go`에 있는 Shell의 draw method `<name>`. element name, press의 command, text, color를 받는다. press는 element의 role과 label을 가진 `binder.Press`이고, optional element name은 비어 있지 않을 때 `binder.Name`이다. look은 `ui.Text`의 builder chain이다: `wrap: none`은 `SingleLine`, `font`는 그 metric의 chrome 값, `size`는 shell의 chrome metric, `line`은 그 배수에서 size의 line box, token은 palette의 색이다. `weight`는 `FontWeight`, `scale`은 그 단계의 shell 글자 크기(`textCaption`, `textSmall`), `wrap: wrap`은 `Wrap`, `mono`는 font catalog의 `mono-system` stack, box는 글을 감싸고 padding, radius, background를 가진 `ui.Box`다. hover는 눌리는 element의 `Hovered` state이며, 색을 정하고 글에 밑줄을 긋는다. row는 호출하는 쪽의 size를 가진 `ui.Row`이고, 자기 이름의 element이며 그 이름을 label로, role group을 가지고, `children` 함수가 항목을 그린다. element name이 없는 row는 role과 label이 없는 context의 `ui.Row`이고, fixed row는 `Shrink(0)`을 가지며(`ui.Row`는 따로 정하지 않으면 1만큼 줄어든다), frame의 row는 길이를 `frameLength`로 읽는다. element name이 없는 글은 context의 `ui.Text`이다. space는 shell에서 아무것도 읽지 않으므로 method가 아닌 함수다.
- **gpuikit.** `components_<family>.rs`의 component `<Name>`, 한 번 render하는 struct다. `new`는 binder와 element name, text, color, frame look을 받고, optional element name은 builder `named`, press는 builder `on_press`다. `Bound`가 role, text, 그리고 press가 있으면 press가 없는 동안의 disabled state와 함께 기록하는 `div`를 render한다. press는 div에 element name과 text로 만든 id와 click을 준다. look은 style chain이다: `wrap: none`은 `flex_none`과 `whitespace_nowrap`, `size`는 선언된 length, `line`은 frame look의 line, token은 그 palette의 색이다. `weight`는 `font_weight`, `scale`은 `text-<scale>-at-base`에서 frame look의 text, `wrap: wrap`은 호출 없음(div는 줄을 바꾼다), `mono`는 `mono-system`의 font stack, box는 글을 감싸고 radius와 fill을 가진 padding된 `div`다. hover는 div의 `hover` style이다. row는 page가 `part`나 `ParentElement`로 더하는 children을 가진다. element name이 없는 row와 글은 binder와 이름을 갖지 않고 `Bound` 없이 자기 `div`를 돌려주며, frame의 row는 chrome metric을 frame look의 `length`로 읽는데, 이것은 `step`처럼 frame 배율을 곱한다. 그리고 space는 div가 늘어나는(`flex_1`) unit struct다. spec이 주고 target이 물려받지 않는 font는 writer가 그릴 때까지 거부한다.

생성된 block은 주석 줄 `generated:begin <name>`으로 시작해 `generated:end <name>` 줄로 끝나며, 주석 문법은 그 file의 것을 따른다. 그래서 block 밖의 글은 손으로 쓴 채 남는다. 새 component는 이 두 줄로 block의 자리를 한 번 표시하고, `node scripts/generate-components.mjs`가 모든 block을 쓴다. `make check-generated-copies`는 각 block을 지금 writer가 주는 것과 비교하고, 다른 block, 없는 block, spec의 component를 이름하지 않는 block에서 실패한다.

### 구조 field

look은 구조 field도 받는다. 구조 field는 scale의 단계와 theme token만 이름한다(F1987):

- `padding`은 CSS 축약형 순서의 한 변에서 네 변까지이고, 각 변은 공간 단계 `u-`이거나 공간이 없는 `u-0`이다. 글과 row가 받는다. reader는 이것을 `padX`나 box의 `pad`와 함께 거부한다. page는 `padding`, mygo는 `Padding`, gpuikit은 `pt`, `pr`, `pb`, `pl`로 쓴다.
- box의 `pad`는 네 변에 하나의 값이거나, `padding`처럼 한 변에서 네 변까지이다.
- `direction: column`은 row의 항목을 위에서부터 쌓는다. page는 `flex-direction:column`, mygo는 `ui.Column`, gpuikit은 `flex_col`이다.
- `columns`는 row의 항목을 각각 한 track에 놓는다. track은 `fr`(너비 0까지 늘고 준다), `auto`(내용에 맞춘다), 또는 폭 단계 `w-`이다. page는 grid로 쓴다. mygo는 `ColumnTracks`를 가진 `ui.Grid`로 쓴다. gpuikit의 grid는 같은 폭의 열만 가지므로, gpuikit은 flex row 안에 track마다 칸 하나를 쓴다. reader는 `columns`를 `direction`과 함께 거부한다.
- row의 `border`는 `{sides, color, style?}`이다. `sides`는 `top`, `right`, `bottom`, `left` 중 일부이다. `color`는 color parameter나 theme token이다. `style`은 `dashed`이고, 없으면 실선이다. 선의 폭은 theme의 `bw`이다. row의 `radius`는 radius 단계 `r-`이다.
- 글과 row의 `width`, `minWidth`, `maxWidth`는 폭 단계 `w-`이다. reader는 size parameter를 가진 row의 `width`를 거부한다.
- 글의 role `heading`은 1에서 6까지의 `level`이 필요하고, role `paragraph`는 문단이다. 둘 다 `page.tag`를 받지 않는다. page는 `h<level>`과 `p`로 그린다. mygo는 `RoleHeading`과 그 level을 기록한다. gpuikit은 role `heading`과 그 level을 binder element의 facts에 기록한다. mygo는 문단을 `RoleParagraph`로, gpuikit은 role `paragraph`로 기록하고, page는 `p`에서 role `paragraph`를 읽는다. 문단의 의미는 접근성 tree의 몫이다. page는 그것을 DOM에, mygo는 system의 접근성 tree에 가지고, window snapshot은 이름이 등록된 element에서만 그것을 보인다. gpuikit에는 system의 접근성 tree가 없으므로 binder tree가 role의 유일한 자리이다. writer는 element name이 있는 문단에 `Bound`로 role `paragraph`를 주고, snapshot item이 그것을 보인다. element name이 없는 문단은 gpuikit에서 `Bound`를 갖지 않으므로 그 role을 보이는 관측값이 없고, page와 mygo는 그것을 각자의 접근성 tree에 가진다.

- flag의 state(`checked`, `expanded`, `disabled`, `active`, `highlighted`)는 같은 이름의 flag parameter가 켜진 동안 자기 `color`와 `weight`를 그린다. reader는 그 flag가 없는 state와 어떤 state도 읽지 않는 flag를 거부한다. `expanded`와 `disabled`는 button part가 필요하고, `checked`는 role `radio`가 필요하다. page는 요소에 `aria-checked`, `aria-expanded`, `disabled`, `data-active`, `data-highlighted`를 표시하고 그 표시로 state를 그린다. mygo는 누르는 요소에 `Checked`, `Expanded`, `Disabled`를 표시한다. gpuikit은 flag가 켜진 동안 state를 그리고, `checked`와 `expanded`를 binder element의 facts에 기록한다. 꺼진 button은 누름을 실행하지 않고 `disabled`를 기록한다.

- button part의 state, 즉 hover나 flag의 state는 look 위에 각각 theme 색인 `background`와 `border`를 그릴 수 있다. look 자체는 둘 다 받지 않고, 글 part도 받지 않는다. border를 그리는 state가 있는 part는 모든 state에서 `bw` 너비의 투명한 선을 유지해서, state가 주위를 움직이지 않는다. page는 state의 rule에 `background`와 `border-color`를 쓰고 look에 `border:var(--bw) solid transparent`를 쓴다. mygo는 두 색을 처음에 투명한 변수 `background`와 `edge`에 두고, state와 hover가 그것을 정하며, 누르는 요소가 hover 뒤에 `Background`와 `Border`로 그린다. gpuikit은 hover와 각 flag의 `when` 안에서 `bg`와 `border_color`를 그리고, 선은 `border`와 `border_color(crate::components::transparent())`로 그린다. block은 자기가 부르는 crate의 helper(`part_focus`, `part_focus_handle`, `transparent`)를 `gpui_kit::AnyElement`처럼 경로로 부르므로, family 파일은 그것을 import하지 않아도 된다.

- design이 `on`이라 부르는 state(설정 chip의 `.tchip.on` 등)는 flag state `active`이다. spec은 같은 뜻의 state를 둘로 두지 않는다.

- modifier(`modifiers`, 각각 `{modifier, value?, look, design?}`)는 호출하는 쪽이 고른 동안 look 위에 `color`, `weight`, `background`, `border`를 그린다. flag parameter의 modifier는 flag가 켜진 동안, kind `choice` parameter(`{name, kind: "choice", values, default}`)의 modifier는 parameter가 modifier의 `value`를 가진 동안 그린다. 설정의 `.set-btn--sm`과 `.set-btn[data-variant="primary"]`가 그 예다. flag는 state나 modifier 중 하나만 읽고, choice는 modifier가 읽는다. `background`와 `border`는 button part가 필요하다. page는 요소에 class `<class>--<flag>`와 choice의 data 속성을 표시하고, 각 modifier의 rule을 state rule 앞에 써서 state가 modifier 위에 그린다. mygo는 choice를 string으로 받고, state 앞에서 `if <flag>`와 `if <choice> == "<value>"` 아래 look의 변수를 정한다. gpuikit은 choice를 `SharedString`으로 두고, state 앞에서 `when(self.<flag>, …)`와 `when(&*self.<choice> == "<value>", …)`로 각 modifier를 그린다. button part의 modifier는 크기도 그리며, 각 값은 scale의 step이고 다른 길이는 받지 않는다: `size`(`size-` step, look에 size가 있고 line이 그 배수여야 한다), `height`(`{text, space}`, 글 step의 line과 space step의 두 배), `padding`(space step), `width`(`w-` step), `square`(정사각형 상자, `aspect-ratio:1`, `AspectRatio(1)`, `aspect_square`). 두 modifier는 필드의 합으로 더해지고 뒤의 것이 앞의 것 위에 그려지므로, 작은 icon button은 작은 높이의 정사각형이 되고 그 짝을 이름 짓는 rule은 없다. 높이나 정사각형 상자가 있는 part는 label을 가운데 두고, border와 padding을 높이에 넣는다. mygo는 label의 크기와 padding을 변수 `size`와 `pad`에서 읽고, 높이, 너비, 정사각형 상자를 각 flag 아래 누르는 요소에 그린다. gpuikit은 `when` 안에서 frame look의 각 step을 그리고, `u-0`인 변은 길이 0으로 그린다. modifier는 호출하는 쪽이 고른 동안 part의 hover 위에 `hover`(`color`, `background`, `border`)를 그릴 수 있다. page는 hover 뒤에 `<selector><mark>:hover`를 쓰고, mygo는 hover 안의 조건 아래 변수를 정하며, gpuikit은 조건 아래 part의 hover 색 다음에 modifier의 색을 놓은 hover 하나를 준다. part가 hover style을 하나만 가지기 때문이다. 모든 host에서 hover는 flag의 state 위에 그린다. page의 button part는 look의 padding을 유지한다.

- press part와 look `focusWithin: true`인 row는 부품의 focus 하나를 그린다. `docs/spec/cases/part-focus.json`이 설정 칸의 focus와 같은 값으로 그것을 적는다: 상자 둘레의 `bw` 너비 `rail` 선과 그 밖의 `set-focus-ring` 너비 `acc-soft` ring이다. press part는 키가 focus한 동안, row는 항목이 focus를 가진 동안 그것을 그리고, element name이 없는 row는 focus를 받지 않는다. page는 `:focus-visible`과 `:focus-within`으로 그리며, 선과 ring을 합한 너비의 shadow 위에 outline을 그린다. mygo는 누르는 요소(`FocusVisible`)와 row(`FocusWithin`)에 shell의 `partFocus`를 부르고, 이것은 system의 ring을 끄고 두 선을 부품의 radius로 그린다. gpuikit은 부품의 id로 window의 focus handle(`part_focus_handle`)을 두고, div가 그것을 track하고 `Bound`가 기록하며, press part에는 `focus_visible`로 `part_focus`의 shadow를 그린다. row는 자기 handle이 항목의 focus를 가진 동안 그리고 자기 focus를 가진 동안은 그리지 않는다. gpuikit에서는 row를 누르면 row가 focus를 받지만 page에서는 어떤 요소도 받지 않기 때문이다. 꺼진 press part는 키가 멈추는 자리가 아니다.

coverage는 그 종류의 단계가 아닌 padding 변, track, 폭, row radius를 scale 밖으로 센다.

### 생성기의 target

target은 그리는 engine이다. core에는 셋이 있다: page(Wails v3, Tauri v2, Windows web view host가 함께 쓰는 DOM과 CSS), mygo, gpuikit. 네 번째 target은 plugin이다. plugin은 view를 순수 JavaScript나 TypeScript, React, Vue, Svelte 같은 view framework로 그리므로, 생성기는 같은 spec에서 어느 framework에도 속하지 않는 binding을 쓴다:

- design token을 CSS custom property로 내보내고, host가 실행 중에 view의 theme token 경로(F1867)로 각 view의 root에 값을 넣는다. component가 읽는 shape와 metric token도 함께 넣는다.
- 각 component를 custom element로 쓰고, 그 attribute, property, event의 TypeScript 선언을 함께 쓴다. 그래서 모든 framework가 같은 element를 쓴다.
- element가 type을 실을 수 없는 framework에만 얇은 wrapper를 같은 spec에서 쓴다. 예를 들면 React의 props와 event type이다.

plugin이 그리는 sidebar section은 plugin binding을 쓰고, core가 그리는 sidebar 틀은 core target이다. clubhouse plugin의 view가 그리는 묶음 `room`은 plugin target만 갖는다.

### 값은 token이다

look의 모든 값은 token을 이름한다: theme 색, `workbench.json`의 chrome metric, 사람이 정하는 token. spec에는 숫자도 색도 없다. token이 없는 값은 먼저 chrome metric을 얻는다. 종류의 이름(`center`, `none`, `caption`)은 값이 아니다. 생성은 build 때 돌고 같은 spec에 같은 글을 준다. 각 target은 token 값을 실행 중에 읽고(page는 `var()`, mygo는 metric과 palette, gpuikit은 declaration과 look, plugin binding은 view의 custom property), 어느 writer도 값을 code에 박지 않는다. 사람이 token을 바꾸면 모든 target의 모든 component가 같은 규칙으로 따라간다.

부품 안의 radius와 간격은 사람이 정한 token에서 spec이 쓴 규칙으로 유도한다: card 안 부품의 radius는 모서리 `r`에서 부품의 inset을 뺀 값이고 0 아래로 내려가지 않는다. 통로는 padding이 아니다: 부품은 card 사이 거리에서 padding을 얻지 않는다. 통로가 0이면 card가 선 하나를 공유해 부품이 무너지기 때문이다.

| Token | 정하는 곳 | 미치는 곳 |
| --- | --- | --- |
| `--r` | 모양 › 형태 › 모서리 | card의 모서리, 그리고 card 안에서 규칙이 그것에서 유도하는 모든 radius |
| `--half-gap` | 모양 › 형태 › 통로 | card 사이 거리와 그 사이 seam. 부품의 padding은 아니다 |
| `--bw` | theme의 shape | 모든 선의 너비 |
| `--font` | 모양 › 형태 › 폰트 | look이 글꼴 token을 이름하는 모든 부품의 글 |
| `--size` | 모양 › 형태 › 글자 크기와 글자 크기 단계 | 모든 글자 크기 metric `*-at-base`, 크기를 `text-base`로 나눈 비율로 |
| theme 색(`--bg`부터 `--acc-soft`) | 모양 › 테마와 mode | 모든 부품의 모든 색 |

유도 token은 `workbench.json`의 `derived`에 한 번 `{"<name>": {"op": <op>, "of": <token 또는 token들>, "by": <계수 또는 token>}}`으로 선언하고, 모든 target이 읽는 token에서 실행 중에 계산해서 그것을 따라간다: `scale`은 `of`에 계수 `by`를 곱한다(`r-xs`는 `r` × .5, `r-sm`은 `r` × .75). `inset`은 `of`에서 token `by`를 빼고 0 아래로 가지 않는다(card 안 부품의 radius). `sum`은 `of`의 token을 더한다. `mix`는 `of`의 두 색을 percent token `by`로 `color-mix`한다. `foreground`는 색 `of` 위에서 읽히는 글 색이다(`no-fg`는 `no`의 foreground, `rail`의 `acc-fg`처럼). 규칙의 계수는 규칙의 일부이지 부품의 값이 아니다. component는 유도 token을 다른 token처럼 이름한다.

`scripts/component-coverage.mjs`가 규칙을 지킨다: spec file에는 literal 값이 없고, plugin이 그리는 모든 부품(묶음 `controls`와 `room`)은 plugin binding에 custom element를 갖는다.

### The scale

component의 모든 값의 기준은 canvas, design 파일, page가 아니라 규칙적이고 멱등한 scale 하나다. 그것들은 부품의 뜻을 보여 주고, 부품의 값은 그 뜻에 가장 가까운 scale 단계다. 그 단계가 지금 target이 그리는 값을 바꾸어도 그렇다. scale의 우선순위는 성능, 멱등성, 규칙성 순이고, 많은 부품이 쓰는 값이라도 규칙을 깨면 단계를 따로 받지 않는다.

사람이 정하는 token은 다섯이다: 통로, 모서리 `r`, 글자 크기, 글꼴, 테마 색. `packages/workbench/workbench.json`의 `scale`이 규칙을 data로 갖고, `packages/workbench/scale.js`의 `scaleOf`가 글자 크기와 모서리에서 모든 단계를 만든다:

| 단계 | 규칙 | 글자 크기 13, 모서리 10에서 |
| --- | --- | --- |
| 간격 `u-1` … `u-32` | 2px 단위의 `k`배(`k`는 1, 2, 3, 4, 6, 8, 12, 16, 24, 32). 글자 크기를 따르지 않는다 | 2, 4, 6, 8, 12, 16, 24, 32, 48, 64 |
| 모서리 `r-0` … `r-4` | 모서리에서 `k`단위를 뺀 값이고 0 아래로 가지 않는다. 부품 안의 부품은 바깥 모서리에서 inset을 뺀다 | 10, 8, 6, 4, 2 |
| 글자 `size-caption` … `size-heading` | 글자 크기 × 1.08의 -3, -2, -1, 0, 1, 2, 4제곱(caption, small, control, base, lead, title, heading)을 반 픽셀로 반올림 | 10.5, 11, 12, 13, 14, 15, 17.5 |
| 줄 `line-<글자>` | 글자 단계 × 줄 비율 1.45(chrome metric `line-height`)를 단위로 올림 | 16, 16, 18, 20, 22, 22, 26 |
| 높이 | `heightOf`: 글자 단계의 줄 + 간격 단계 두 배, 또는 줄만(`u-0`) | status bar와 작은 button 24(`small`, `u-2`), field 28(`base`, `u-2`), settings row 36(`base`, `u-4`) |
| 아이콘 상자 | `iconBoxOf`: 아이콘 크기(글자 단계) + 간격 단계 두 배, 또는 아이콘만(`u-0`). 아이콘에는 줄이 없다 | 접기 button 18(`lead`, `u-1`), card button 22(`lead`, `u-2`) |
| mix `mix-1` … `mix-5` | 테마 색 둘의 `color-mix` 퍼센트 | 8, 15, 25, 40, 55 |
| alpha `alpha-1` … `alpha-3` | 아래에 겹치는 테마 색의 alpha | .25, .45, .7 |
| 굵기 `weight-regular`, `weight-strong` | 글자 굵기 | 400, 600 |
| 비율 `ratio-<이름>` | 길이가 아닌 이름 있는 비율(sidebar 가장자리의 위치 등). scale의 `ratio`가 이름마다 선언한다 | — |
| 폭 `w-<역할>`, 경계 `bp-<역할>` | 간격이 아닌 역할의 길이: menu, control, 읽기 폭의 너비와 layout이 바뀌는 container 너비. scale의 `width`와 `breakpoint`가 역할마다 선언하고, 각각 `roleStep`(4)단위인 8px의 배수이며 다른 값은 거부한다. 글자 크기를 따르지 않는다 | 묶음이 선언한다 |

색은 테마 색, mix 단계로 섞은 테마 색, alpha 단계의 테마 색 중 하나다. scrim은 테마와 mode의 색에 alpha 단계를 쓰고, 고정된 검정을 쓰지 않는다. look은 mix를 `{"mix": "mix-2", "of": "fg", "with": "bg"}`로, alpha를 `{"alpha": "alpha-1", "of": "focus"}`로 쓴다. page는 root의 단계를 읽는 `color-mix`를 그리고, mygo와 gpuikit은 같은 단계로 palette 색을 섞는다. 통로는 card 사이의 거리일 뿐이다. look은 단계 이름(`u-4`, `r-1`, `size-small`, `line-base`, `weight-strong`, 높이는 `{"text": "small", "space": "u-2"}`)을 필드마다 그 종류로 쓴다. page는 단계를 `var(--<단계>)`로 읽고, root가 `scale.js`의 `scaleProperties`로 `--size`와 `--r`의 CSS 값을 둔다. mygo는 shell의 `s.step`으로, gpuikit은 frame look의 `step`으로 읽는다. 그리고 글자 크기는 모든 target에서 글자 단계다. 아이콘 크기도 글자 단계라서 옆 글자와 함께 커지고, 아이콘이 아닌 길이(focus 표시의 길이)는 간격 단계다. 부품의 높이는 규칙대로만 그 글자 단계의 줄과 간격 단계 두 배의 합이다: control 글자에 위아래 `u-1`이면 22, small 글자에 `u-2`인 status bar는 24이고, 역할 때문에 다른 높이를 받지 않는다. 역할이 같은 부품은 글자 단계도 같다: card, sidebar, group의 머리줄은 밑선을 한 줄에 맞추는 한 역할이라 셋 다 small 글자에 높이 28(`small`, `u-3`)이고, 다른 높이를 그린 design은 의도만 보여 준다. 폭은 간격 단계가 아니다: 역할이 있는 폭은 그 역할의 폭 이름을 쓰고, 한 역할의 부품(menu와 그 옆 검색 field)은 폭 하나를 함께 쓴다. spec은 폭이 어디서 나오는지 적는다(읽기 폭은 그 글자 단계의 em 수 등). 폭은 같은 동률 규칙으로 가까운 8px 배수로 간다(204와 210은 208). container 경계는 `bp-<역할>`이고, container의 몫은 비율이다. 비율은 literal이 아니다: 부품은 scale의 비율 이름을 쓰고, coverage는 다른 비율을 허용하지 않는다. look의 길이는 그 종류 단계의 비율 `{"ratio": "ratio-activity-icon", "of": "size-base"}`일 수 있고, page는 둘의 `calc()`로, mygo와 gpuikit은 둘의 곱으로 그린다. gpuikit은 단계에 frame 배율이 이미 있으므로 비율에는 배율을 곱하지 않는다. page, mygo, gpuikit의 모든 글자는 똑같이 글자 크기를 따른다. target이 두 단계 사이 값을 그리면 모든 종류에 같은 규칙 하나, `nearestStep`으로 정규화한다: 더 가까운 단계로 가고, 두 단계의 정가운데 값은 큰 쪽으로 간다(5는 `u-3`, 10은 `u-6`, 모서리 10에서 모서리 5는 `r-2`, 글자 12.5는 `size-base`). 맨 위 단계보다 큰 값은 맨 위 단계로 간다(mix 70은 `mix-5`). 맨 위 mix 단계보다 진해야 하는 부품은 mix 대신 테마 색을 쓴다. 줄과 간격 단계로 만들 수 없는 높이는 같은 규칙으로 가까운 높이로 가고, 정규화 표(부품, 이전 값, 단계)가 바뀐 값마다 남는다. `scripts/component-coverage.mjs`는 component 값 중 scale 밖 값을 모두 찾는다.

지원. page에는 `var()`가 든 `color-mix()`와 `round()`가 필요하다. WebKit은 Safari 16.2와 15.4부터 이 둘을 지원하므로(MDN browser-compat-data의 `css.types.color.color-mix`, `css.types.round`) native application의 가장 오래된 macOS인 macOS 14.4의 WebKit에 둘 다 있다. application이 받는 가장 오래된 WebKitGTK인 2.38([Linux 상태](hosts.ko.md#linux-상태))에는 둘 다 있다. WebKit의 tag `webkitgtk-2.38.0`에서 `CSSColorMixEnabled`가 기본으로 켜져 있고(`Source/WTF/Scripts/Preferences/WebPreferencesExperimental.yaml`), calc parser가 어떤 설정에도 묶이지 않고 인자 둘이나 셋과 nearest, up, down, to-zero keyword의 `round(`를 받는다(`Source/WebCore/css/calc/CSSCalcOperationNode.cpp`의 `createRound`, `CSSCalcExpressionNodeParser.cpp`의 `CSSValueRound`). WebView2에는 `round()`가 처음 들어간 Chromium 125 이상의 Runtime이 필요하다(`color-mix()`는 111부터, [Windows 상태](hosts.ko.md#windows-상태)). host는 시작할 때 버전을 확인한다(F2044, F2045). `color-mix()` 안의 custom property는 다른 값과 같이 색을 계산하기 전에 치환된다.

성능. 생성은 build 때 한 번 돈다. page는 생성기가 쓴 정적 class와 token이 바뀔 때 core가 root에 두는 custom property로 부품을 그리고, 그리는 동안 따로 style을 쓰지 않는다. mygo와 gpuikit은 token이 바뀔 때 단계를 한 번 계산해 두고, frame마다 계산하지 않는다. plugin binding의 custom element는 adopted stylesheet 하나를 함께 쓴다. scale로 옮기는 묶음마다 같은 기계에서 application별로 `make benchmark-input-latency`, `make benchmark-layout-redraw`, `make benchmark-idle-tab`, `make benchmark-split-load`(각각 `B3_OUT`과 함께)를 전후로 재고, 커진 수치는 그 변경의 결함이다.

멱등성. 같은 spec과 같은 scale은 같은 생성 결과를 주고, `make check-generated-copies`가 다른 곳마다 실패한다. 같은 token은 모든 target에서 같은 단계를 준다. token이 바뀌면 다시 생성하거나 build하지 않고 run time에 적용된다.
