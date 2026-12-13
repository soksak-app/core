# 오버레이 영역의 spec (F2190)

[English](regions-overlays.md)

영역은 toasts, notice-center, picker, dialogs, layers, debug다. 각 절은 host가 오늘 어떻게 다른지, 결정, engine이나 look에 없는 것을 적는다.
규칙은 spec 본문에 있고 이 파일은 비교만 담는다.

## toasts

출처: `packages/workbench/notice-view.js:98`(page), `packages/workbench-mygo/src/errors_screen.go:671`(mygo),
`packages/workbench-gpuikit/src/screens.rs:53`(gpuikit), 그리고 각 host의 생성된 `toastStack`.

| 차이 | page | mygo | gpuikit | 결정 |
| --- | --- | --- | --- | --- |
| Toast의 action | 전부, `notice-view.js:163` | 전부, `errors_screen.go:906` | `카드로 가기`만, `screens.rs:111` | 전부 |
| Action을 누르면 실행하는 것 | command, 그다음 listener가 닫음, `notice-view.js:173` | command, `errors_screen.go:928` | command, `screens.rs:119` | `core.notices.act {id, action}`, toast도 닫는다 |
| Action 요소의 item | 없음, `notice-view.js:171` | notice id, 두 action이 같음, `errors_screen.go:928` | `<id>:<label>`, `screens.rs:116` | `<id>:<n>` |
| 한 줄 모양의 폭 | 부분들의 폭 | 더미 전체, `errors_screen.go:814` | 부분들의 폭 | 부분들의 폭, 더미를 넘지 않음 |
| 한 줄 모양의 긴 title | 줄이 바뀌고 잘림 | 좁힌 열에서 줄이 바뀜 | 줄이 바뀌고 잘림 | 한 줄, 말줄임표 |
| 접힌 덱에서 뒤 toast의 자리 | 흐름 안, 간격 8 - 10 = -2라서 거의 전부 보인다 | 같음 | 같음 | 앞 toast의 상자를 10의 n배만큼 올린 것; 앞 toast만 자리를 차지한다 |
| 접힌 덱의 toast 수 | 전부, `notice-view.js:210` | 전부 | 전부, `screens.rs:47` | 전부; design에는 수가 없다 |
| 펼친 덱의 간격 | 8 + 8 = 16 | 16 | 16 | 본문대로 8 |
| 뒤 toast의 배율 | transform, 자리는 그대로 | transform | 더 작은 배치, `components_errors.rs`의 `ToastStack::behind` | 뒤의 모든 toast에 같은 배율 0.96, 윗변의 가운데 기준 |
| 알림 센터가 열릴 때의 toast | 보이던 것은 남음, `notices.js:105` | 남음, `errors_screen.go:275` | 모두 숨김, `toasts.rs:191` | 남는다 |
| 서랍 옆의 자리 | 서랍 아래 | 서랍 아래 | 그리지 않음 | 서랍의 왼쪽 |
| Info mark의 색 | `rail` | `rail` | `rail` | `rail`; parity 본문은 `focus`라고 했다 |

영역의 seat는 창 전체다. 기본 theme에서 anchor의 수는 다음과 같다.

| 모양 | Seat의 오른쪽 변 | Seat의 아랫변 | 폭 | 높이 |
| --- | --- | --- | --- | --- |
| 카드, 덱 | offset 12 | offset 24 + 10 = 34 | 330, seat에서 24를 뺀 폭 이하 | seat의 절반 이하 |
| 한 줄 | 가운데 | offset 24 + 12 = 36 | 같음, 줄은 부분들의 폭 | 같음 |
| 서랍 옆 | offset 380 + 12 = 392 | 같음 | seat에서 404를 뺀 폭 이하 | 같음 |

### 상태

Host는 `form`, `spread`, `drawer`, `shown`(그리는 toast의 수), `rest`(나머지의 수), `openNext`(수를 누르면 정하는 값), `cards`(상자로
그리는 toast, 새것이 마지막), `line`(없거나 하나)을 준다. Toast는 `id`, `kind`, `title`, `count`, `text`, `turning`, `actions`(`id`,
`action`, `label`; `line`에는 첫째만), `left`(timer가 없으면 null), `time`, `held`다. `cards`의 toast에는 `behind`도 있다. 접힌 덱에서 앞에 선 toast의 수이고, 다른 곳에서는 0이다.

### 필요한 것

기본 theme의 CSS다. 수는 모두 spec의 token이다.

| Component | CSS | 이유 |
| --- | --- | --- |
| `toastStack` | `position: absolute; inset: auto 12 34 12; max-width: 330; margin-left: auto; max-height: 50%; flex-direction: column; gap: 8; align-items: flex-end; overflow-y: scroll` | 오른쪽 변, 좁은 창, 창의 절반 |
| `toastStack`, `line` | `inset: auto 12 36 12; margin-right: auto; align-items: center` | 가운데의 한 줄 |
| `toastStack`, `drawer` | `inset: auto 392 34 12` | 서랍의 왼쪽 |
| `toastBox` | `align-self: stretch; flex-shrink: 0` | 더미의 폭 |
| `toastBox`, 0보다 큰 `behind` | `position: absolute; inset: calc(-10 * behind) 0 calc(10 * behind) 0` | 앞 toast의 상자를 위로 옮긴 것 |
| `toastBody` | `flex: 1 1 0; min-width: 0` | 끝의 닫기 control |
| `toastHead`, `toastTitle`, `toastLineTitle` | `flex-shrink: 1; min-width: 0` | title이 자리를 내준다 |
| `toastLine` | `max-width: 100%; flex-shrink: 0` | 가장 긴 줄은 더미의 폭에서 끝난다 |
| `toastMark`, `toastAction`, `toastMore`, `toastClose`, `toastLineClose` | `flex-shrink: 0` | control은 폭을 지킨다 |
| `toastBar` | `position: absolute; inset: auto 0 0 0; height: 2` | border 안의 아랫변 |

CSS가 아닌 것:

- 끝에서 시작해 끝을 따르는 스크롤(`stick` `end`): `toastStack`, host.
- 한 줄 모양의 title `toastLineTitle`, `wrap` `ellipsis`, `toast.json`의 component.
- Title을 label로 갖는 role `alert`나 `status`: `toastBox`, `toastLine`.

### Page의 재생

지금의 engine에서는 toast가 있는 모든 toasts case가 `the engine has no kind toastStack`에서 멈춘다. 각 노드의 row는 모든 case에서
통과한다. 더미 폭의 seat에서 toast 상자만 따로 풀면 case의 rect가 나온다(그 seat가 늘리는 줄의 폭은 빼고). `shrink`와 고정 폭의 제한이
없는 곳만 다르다.

## notice-center

출처: `packages/workbench/notice-view.js:240`(page), `packages/workbench-mygo/src/notice_center_draw.go:41`(mygo),
`packages/workbench-gpuikit/src/screens.rs`의 `notice_center`와 `center_entry`(gpuikit).

| 차이 | page | mygo | gpuikit | 결정 |
| --- | --- | --- | --- | --- |
| 묶음 `진행 중`의 `지우기` | 없음 | 없음 | 그린다, command는 그 묶음을 거부한다 | 없음; 본문은 각 묶음이라고 했고 고쳤다 |
| `모두 지우기`와 진행 항목 | 남긴다, `notices.js:504` | 남긴다, `notice_store.go:309` | 지운다, `notices.rs:880` | 남긴다; 본문은 모든 항목이라고 했고 고쳤다 |
| 항목의 닫기 control | notice가 보이는 동안 | 항상, `drawNoticeEntry` | notice가 보이는 동안 | 본문대로 notice가 보이는 동안 |
| 항목 누르기 | 읽고, listener가 card에 focus | 읽고 나서 focus | 읽고 나서 focus | command 하나 `core.notices.open {id}` |
| 항목의 action | 그 command | 그 command | 그 command | `core.notices.act`, item은 `<id>:<n>` |
| Action이 없는 줄 | 그린다, 높이 5 point | 그린다 | 그린다 | 그리지 않는다 |
| 닫기 control의 label | 수가 붙은 title | 같음 | title | title |
| 묶음 | 묶음마다 holder | 묶음마다 holder | panel의 줄 | 묶음마다 holder |
| 스크롤되는 것 | 머리까지 panel 전체 | 같음 | 같음 | 거르기와 바닥글 사이의 목록 |
| 서랍의 바닥글 | 마지막 항목 뒤 | 같음 | 같음 | 창의 맨 아래 |
| 도착한 항목의 강조 | 없음 | 없음 | 없음 | 본문이 요구하는 대로 1초 동안 `bg` |
| 좁은 창의 폭 | 380, 왼쪽 변을 넘는다 | 같음 | 같음 | 창에서 24를 뺀 폭 이하, 서랍은 창 이하 |

Seat는 창 전체다. 기본 theme의 수: 폭 1280인 창의 종은 1248, 7.5에 있는 24 x 22이므로
팝오버는 888, 35.5에 선다. 오른쪽 끝은 종의 8이 아니라 12 떨어진다. `inside`가 그 자리를 지킨다. 고정된 자리의 윗변은 36이었지만 이제 종이
정하는 35.5다. 오른쪽 끝에 폭 138의 창 버튼이 있으면 팝오버는 종을 따라 754에 선다. 서랍은 위에서 offset 38, 오른쪽에서 0이고 폭은 380이다.
제목줄 row의 높이는 `max(38, 36 × frame 배율)`이다. 이 case들의 이전 상태는 서랍과 dialog에 36을 썼고, 그것은 틀렸다.

### 상태

`style`, `anchor`(창 안 종의 상자), `filter`, `filters`(각 선택의 `value`와 `text`), `allRead`, `quiet`, `quietNext`, `groups`(`group`과 그 `entries`)다. 항목은 `id`,
`kind`, `title`, `count`, `text`, `source`, `sourceName`, `progress`, `time`, `read`, `closable`, `marked`(보여 준 항목이나 지난 1초 안에 도착한
항목), `reveal`, `actions`다.

### 필요한 것

기본 theme의 CSS다. 수는 모두 spec의 token이다.

| Component | CSS | 이유 |
| --- | --- | --- |
| `noticePanel`, 첫 배치 | `width: 380; max-height: 460` | 끝이 없는 seat에서 얻는 팝오버의 크기 |
| `noticePanel`, 둘째 배치 | `position: absolute; left: x; top: y; width: w; height: h` | `inside` 12로 종에 맞춘 상자 |
| `noticePanel`, `drawer` | `position: absolute; inset: 38 0 0 auto; width: 380; max-width: 100%` | 제목줄 row 아래의 창 높이 |
| `noticeHead`, `noticeFilters`, `noticeFoot` | `flex-shrink: 0` | 목록이 스크롤되는 동안 그대로 있다 |
| `noticeGroups` | `flex: 1 1 auto; min-height: 0; overflow-y: scroll` | 목록이 스크롤된다 |
| `noticeEntry` | `gap: 8; align-items: flex-start` | 표시, 본문, side column |
| `noticeEntryBody` | `flex: 1 1 0; min-width: 0` | 본문이 남은 폭을 쓴다 |
| `noticeSide` | `flex-shrink: 0; align-items: flex-end; gap: 8` | side column이 폭을 지킨다 |
| `noticeEntryMark` | `flex-shrink: 0; margin-right: 6` | 12 point의 표시가 18의 칸을 쓴다 |
| `noticeEntryText`, `noticeMeta` | `margin-top: 4` | body의 줄 |
| `noticeProgressBar`, `noticeEntryActions` | `margin-top: 5` | body의 줄 |
| `noticeGroupLabel`, `noticeFoot` | `justify-content: space-between` | 오른쪽 끝의 버튼 |
| `noticeFootText` | `flex-shrink: 1; min-width: 0` | 긴 글이 버튼의 폭을 남긴다 |
| `noticeSpacer` | `flex: 1 1 0` | title 뒤의 빈 곳 |
| `noticeUnreadDot` | `position: absolute; inset: 15 auto auto 5` | 읽지 않은 항목의 점 |

CSS가 아닌 것:

- Prop의 배열 안에 있는 값: tree가 적을 수 있을 때까지 거르기의 글은 상태에 있다.

### Page의 재생

아홉 case가 문제 없이 풀리고 줄마다 key가 맞다. 다섯은 `the engine has no kind noticeEntry`에서 멈춘다. 항목이 없는
넷은 다른 rect에 그려지며, 원인은 확인했다. 위 표에서 아래 속성만 빼면 네 case 모두 노드 19개 전부에서 Chrome이 engine과 같은 rect를 준다.
그러므로 다른 차이는 없다.

| Component | Kind 표에 없는 속성 | Engine의 결과 |
| --- | --- | --- |
| `noticePanel` | `position`, `left`, `top`; 서랍에서는 `inset`과 `max-width` | 0, 0에서 폭 380, 내용의 높이 |
| `noticeSpacer` | `flex-grow` | 폭 0이라서 버튼이 제목 바로 뒤에 온다. Look은 `grow: 1`이지만 generator는 `grow: true`만 읽는다 |
| `noticeGroups` | `flex-grow` | 서랍에서 목록이 내용의 높이다 |
| `noticeFoot` | `justify-content` | 버튼이 글 바로 뒤에 온다. Look은 `justify: between`이지만 generator가 쓰지 않는다 |

## picker

출처: `packages/workbench/plane.js:1084`의 `openLayer`와 `packages/workbench/picker-layer.js`(page),
`packages/workbench-mygo/src/components_picker.go`(mygo), `packages/workbench-gpuikit/src/components_picker.rs`(gpuikit).

| 차이 | page | mygo | gpuikit | 결정 |
| --- | --- | --- | --- | --- |
| 레이어를 가두는 곳 | plane, 2 point 안쪽 | 창, mygo의 popover가 정한다 | 창, 0 point 안쪽 | 창, 2 point 안쪽 |
| Anchor 아래에 자리가 없을 때 | 위로 옮겨 버튼을 가린다 | mygo의 popover가 정한다 | anchor 위에 선다 | 위의 자리가 더 크면 anchor 위 |
| 변에 가까운 점의 메뉴 | 자기 크기로 들어갈 때까지 옮긴다 | 최대 크기로 옮겨 점에서 일찍 떨어진다 | 반대쪽으로 뒤집는다 | 자기 크기로 들어갈 때까지 옮긴다 |
| 스크롤되는 것 | 질문과 항목 | 항목 | 항목 | 항목 |
| 빈 질문 | 줄 없음 | 줄 없음 | 빈 줄, `picker_head` | 줄 없음 |
| 레이어보다 낮은 창 | 묶음이 없는 레이어에 제한이 없다 | 같음 | 같음 | anchor 쪽의 자리 |
| 172보다 좁은 창 | 최소 폭이 변을 넘는다 | 같음 | 같음 | 창에서 4를 뺀 폭 |
| 탭과 상태 메뉴 항목의 element 이름 | 자기 이름 | 자기 이름 | 자기 이름 | 자기 이름, Switch의 case |

`topLayerCopy`와 `topLayerSheet`는 page host의 레이어 문서에 속하며 main page가 그린 부분을 복사한다. Tree의 부분이 아니다.
`overlay.html`과 `top-layer.html`의 손 배치도 같다. 복사한 부분의 rect가 사본의 자리를 정한다. `tooltipFrame`은 모든 region의 어느 요소
위에서나 pointer를 따르므로 자기 seat가 없고 tree에 서지 않는다.

### 상태

`title`(질문이 없으면 비어 있다), `grouped`, `anchor`(창 안의 상자), `align`(`start`나 `end`), 그린 순서의 `rows`다. 줄에는 `kind`가 있다.
`group`은 `key`, `name`, `depth`, `map`을 가지고, `item`, `keep`, `layer`, `waiting`, `fold`는 `key`, `name`, `index`, `icon`, `mark`,
`depth`, `active`, `highlighted`를 가진다.

### 필요한 것

기본 theme의 CSS다. 수는 모두 spec의 token이다.

| Component | CSS | 이유 |
| --- | --- | --- |
| `pickerLayer`, 첫 배치 | `width: max-content; min-width: 168; max-width: 264; max-height: 238` | 끝이 없는 seat에서 정하는 레이어의 크기 |
| `pickerLayer`, 첫 배치, `grouped` | `max-width: 304; max-height: 480` | 묶음이 있을 때의 크기 |
| `pickerLayer`, 둘째 배치 | `position: absolute; left: x; top: y; width: w; height: h` | 아래의 자리 정하기가 준 상자 |
| `pickerList`, 새것 | `flex: 0 1 auto; min-height: 0; flex-direction: column; overflow-y: scroll` | 질문은 그대로 있다; mygo와 gpuikit은 손으로 배치한다 |
| `pickerHead`, `pickerItem`, `pickerGroup` | `flex-shrink: 0; min-width: 0` | 줄은 높이를 지키고 이름을 자른다; `pickerGroup`은 leaf다 |

### Page의 재생

아홉 case가 문제 없이 풀리고 줄마다 key가 맞다. 모두 `the engine has no kind pickerList`에서 멈춘다.

## dialogs

출처: `packages/plugin-api/modal-frame.js`(모든 host에서 view의 문서 안에 그리는 틀),
`packages/workbench-gpuikit/src/placement.rs:786`의 `dialog_seat`, `packages/workbench-mygo/src/dialog_surface.go:154`의 `dialogSeat`.

Dialog의 seat는 세 host에서 같다. 제목줄 아래의 창 내용이다. 모달의 틀은 구현이 하나라서 host끼리 다르지 않다. 정해지지 않았던 것은
다음과 같다.

| 질문 | 오늘 | 결정 |
| --- | --- | --- |
| View가 없는 spec surface의 모달 틀 | 그리는 host가 없다: view kit 밖에서 `modalHead`를 쓰는 곳을 찾지 못했다 | 창이 tree 둘레에 같은 틀을 그린다 |
| 틀의 수 | look `modalFrame`의 `u-8`에만 있다 | 16 point, 이제 본문에 있다 |
| 틀을 재기 전 카드의 위쪽 | `set-card-top`, 72 | 다른 곳의 줄의 아랫변이고, engine이 첫 frame에 준다 |
| 낮은 창 | 카드의 규칙이 없다 | 머리와 다른 곳의 줄은 높이를 지키고, 카드가 내주며 그 내용이 스크롤된다 |
| 제목줄의 어두움 | 없다, seat가 뺀다 | 없다; backdrop이 덮고 흐리게 하며 pointer를 받는다 |

`modalFrame`과 `dialogFrame`은 문서의 view frame이다. Tree는 `modalBox`를 머리, 다른 곳의 줄, 카드의 holder로 쓴다. `frameSheet`와
`kitSheet`는 style sheet를 담으며 tree에 서지 않는다. 어두움은 seat에 속한다.

### 상태

`kind`(`dialog`나 `modal`), `tab`, `plugin`, `title`(view가 알리기 전에는 null), `waiting`, `places`다. 각 place는 `key`, `kind`(`card`나
`side`), `label`, `card`, 그리고 side이면 `side`를 가진다.

### 필요한 것

기본 theme의 CSS다. 수는 모두 spec의 token이다.

| Component | CSS | 이유 |
| --- | --- | --- |
| `dialogBackdrop` | `position: absolute; inset: 0` | 창 |
| `dialogSeat` | `position: absolute; inset: 38 0 0 0` | 제목줄 row 아래의 leaf |
| `modalBox`, 새것 | `position: absolute; inset: 38 0 0 0; flex-direction: column; padding: 16` | 틀 |
| `modalHead` | `flex-shrink: 0` | 높이를 지킨다 |
| `modalPlaces` | `flex-wrap: wrap; flex-shrink: 0` | 높이를 지킨다 |
| `modalTitle` | `flex: 1 1 0; min-width: 0` | 버튼이 머리 안에 남는다 |
| `modalSeat`, 새것 | `flex: 1 1 0; min-height: 0` | 카드, 남은 높이의 leaf |

### Page의 재생

다섯 case가 문제 없이 풀리고 줄마다 key가 맞다. 하나는 `the engine has no kind dialogSeat`에서, 넷은 `modalBox`에서 멈춘다.

Spec의 어디에도 창의 최소 크기가 없고 어느 host도 그것을 정하지 않으므로, 그 크기의 case는 없다.

## layers

출처: `packages/plugin-api/layer-frame.js`(모든 host에서 view의 문서 안에 그리는 머리줄),
`packages/workbench-gpuikit/src/components_top.rs:132`의 `spec_layer_frame`, `packages/workbench-mygo/src/layers.go:959`와
`packages/workbench/plane.js:4570`의 `drawLayerDrop`, `packages/workbench-gpuikit/src/shell.rs`의 `layer_drop_parts`.

| 질문 | 오늘 | 결정 |
| --- | --- | --- |
| Spec surface 레이어의 머리줄 | gpuikit은 머리줄, 선, 가장자리 없이 tree만 그려서 사람이 레이어를 옮기거나 끝낼 수 없다 | 창이 같은 머리줄을 그리고 tree는 그 아래에서 시작한다 |
| 좁은 레이어의 머리줄 | 제목 말고는 자리를 내주지 않는다; 폭 200에서 버튼이 틀을 벗어난다 | 칩이 제목을 내준다; 480보다 좁으면 배지와 원래 카드 버튼이 없고, 320보다 좁으면 토글도 없다 |
| 가장자리 | 모든 host에서 변은 4 point, 모서리는 6 point | 그대로 |
| 놓을 곳과 칩 ghost | 세 host가 같은 상자: 점 아래의 카드, 그리고 점 | 그대로 |

레이어의 틀은 사람이 정해 저장한 창 안의 틀이다. 그래서 상태가 상자를 가지고, 어느 변에도 붙지 않는다. `layerSlot`은 page가 바꾸는
문서의 부분을 담으며, tree는 그 항목을 직접 적는다. `layerSeat`는 view의 seat, 곧 틀 전체이고 host에 남는다.

### 상태

올린 순서의 `layers`: `tab`, `plugin`, `title`, `icon`, `activity`, `badge`, `home`, `homeName`, `frame`,
`overlays`(`overlay`, `label`, `shown`, `next`). `badge`는 activity다. 틀의 폭이 480보다 좁으면 `badge`와 `home`은 null이고, 320보다 좁으면
`overlays`는 비어 있다. `target`은 끄는 동안 점 아래 카드의 상자나 null이다. `ghost`는 `x`, `y`, `title`이나 null이다.

### 필요한 것

기본 theme의 CSS다. 수는 모두 spec의 token이다.

| Component | CSS | 이유 |
| --- | --- | --- |
| `layerStack`, 새것 | `position: absolute; inset: 0` | 창; 자식 밖에서 pointer를 받지 않는다 |
| `layerBox`, 새것 | `position: absolute; left: x; top: y; width: w; height: h; flex-direction: column` | prop으로 받은 저장한 틀 |
| `layerDropTarget` | `position: absolute; left: x; top: y; width: w; height: h; border: 2` | prop으로 받은 끄는 점 아래의 카드 |
| `layerChipGhost` | `position: absolute; left: x; top: y` | 점에 놓인 leaf |
| `layerChip` | `flex: 0 1000 auto; min-width: 62; max-width: 50%` | 토글보다 먼저 폭을 내준다; 손잡이는 `flex-shrink: 0`인 자식이다 |
| `layerChipTitle` | `flex-shrink: 1; min-width: 0` | title이 먼저 자리를 내준다 |
| `layerMove` | `flex: 1 1 0; align-self: stretch` | 옮기는 자리 |
| `layerToggles`, 새것 | `gap: 6; flex: 0 1 auto; min-width: 0; overflow-x: scroll`, 각 자식 `flex-shrink: 0` | 자리보다 많은 토글은 스크롤된다 |
| `layerBody`, 새것 | `flex: 1 1 0; min-height: 0` | tree나 view, leaf다 |
| `layerLine` | `position: absolute; inset: 0` | 선 |
| `layerEdge`, 변, 예컨대 `n` | `position: absolute; inset: 0 6 auto 6; height: 4` | 가장자리 |
| `layerEdge`, 모서리, 예컨대 `ne` | `position: absolute; inset: 0 0 auto auto; width: 6; height: 6` | 모서리 |

### Page의 재생

열한 case가 문제 없이 풀리고 줄마다 key가 맞다. 모두 `the engine has no kind layerStack`에서 멈춘다.

## debug

출처: `packages/workbench/debug-ui.js`와 `packages/workbench/components-debug.js`의 `debugCard`(page),
`packages/workbench-mygo/src/debug_screen.go`(mygo), `packages/workbench-gpuikit/src/screens.rs:561`의 `debug`와
`components_debug.rs`(gpuikit).

| 차이 | page | mygo | gpuikit | 결정 |
| --- | --- | --- | --- | --- |
| 모두 저장과 타임라인 | 모든 화면, `debugCard`의 template | 모든 화면, `drawDebugPane` | 목록에만 | 목록에만 |
| 저장의 진행 | 모든 화면 | 모든 화면 | 목록에만 | 모든 화면 |
| 파일, 상태 파일, 타임라인의 bar | 스크롤되는 곳 안, look `sticky` | 스크롤되는 곳 안, look `sticky` | 스크롤되는 곳 밖 | 스크롤되는 곳 밖 |
| 파일의 시각 | `2026/12/13 오후 2:05:09` | locale에 따라 `2026. 12. 13. 오후 2:05:09` | mygo와 같음 | 애플리케이션의 `instant` 글, `2026. 12. 13. 14:05` |
| 약 340보다 낮은 창 | 72부터 창의 74%라서 카드가 아랫변을 넘는다 | 같은 look | 같은 look | 아랫변에서 16 위에서 끝난다 |
| 672보다 좁은 창 | look에 따라 폭 640 | 같은 look | 같은 look | 창에서 32를 뺀 폭 |

### 상태

`view`(`list`, `file`, `state`, `timeline`), `saving`, `progress`(`fraction`과 `text`, 또는 null), `files`(`path`, 글로 쓴 `size`와 `time`,
`state`), `file`(`path`, `size`, `truncated`, `text`나 `image`, `tail`), `state`(`path`, `with`, `options`, `differences`, `lines`),
`timeline`(`following`, `older`, `omitted`, `filter`, `rows`)이다. 단계의 오류는 토스트이고 이 tree의 부분이 아니다.

### 필요한 것

기본 theme의 CSS다. 수는 모두 spec의 token이다.

| Component | CSS | 이유 |
| --- | --- | --- |
| `debugScrim` | `position: absolute; inset: 0; flex-direction: column; align-items: center; padding: 0 16` | 창의 가운데 |
| `debugCard` | `width: 640; max-width: 100%; max-height: 74%; margin: 72 0 16; flex: 0 1 auto; min-height: 0` | scrim에 위아래 padding이 없어서 비율은 창의 비율이다 |
| `debugPane` | `flex: 0 1 auto; min-height: 0; flex-direction: column; padding: 14 18 0` | bar가 그대로 있다 |
| `debugBody`, 새것 | `flex: 0 1 auto; min-height: 0; overflow-y: scroll; padding-bottom: 18` | 스크롤되는 내용 |
| `debugView`, 새것 | `flex-direction: column; flex-shrink: 0` | 화면의 부분들; gpuikit은 `debug_rows`에서 손으로 배치한다 |
| `debugFileRow` | `gap: 12; align-items: center` | 파일의 칸; 경로가 남은 폭을 쓴다 |
| `debugFileActions` | `gap: 8; flex-shrink: 0`, 각 자식 `flex-shrink: 0; width: 56` | 파일의 동작 |
| `debugFilterRow` | `flex-wrap: wrap` | 거르기 |
| `debugFilterRow`, 각 자식 | `flex: 1 1 152; min-width: 0` | 거르기의 항목 |
| `debugTitle`, `debugPath`, `debugLine`, `debugFileSpace`, `debugProgressBar`, row 안 | `flex: 1 1 0; min-width: 0` | 줄의 글 |
| `controlsSelect`, `debugChoiceRow` 안 | `flex: 1 1 0; min-width: 0` | 비교할 상태 파일 |
| `controlsTextInput` | `width: 100%; min-width: 0` | 입력칸이 bar의 남은 자리를 쓴다 |
| `debugActions` | `margin-bottom: 10` | 동작 버튼 아래의 자리 |

CSS가 아닌 것:

- Kind 표의 `debugImage`.

### Page의 재생

열 case가 문제 없이 풀리고 줄마다 key가 맞다. 모두 `the engine has no kind debugPane`에서 멈춘다.

## Chrome의 rect

각 case를 위 표의 CSS와 case의 leaf 크기로 Chrome 159가 배치했다. 적힌 rect 402개가 모두 Chrome의 rect와 같다. toasts 68, notice-center 78,
picker 40, dialogs 34, layers 92, debug 90이다. Case는 tree가 그린 leaf만 잰다. 손으로 계산한 rect 하나가 틀려서 고쳤다. 모달의 열세 번째 place 버튼은 아직 첫 줄에 들어간다.
세 모양은 Chrome의 결과로 골랐다.

- 두 inset과 `max-height: 460`을 가진 상자는 inset이 늘리므로 내용이 120이어도 높이가 460이다. 그래서 팝오버에는 inset이 없고
  자리 정하기가 그 상자를 준다.
- 높이를 자른 wrap row는 레이어 머리줄의 순서를 주지 않는다. Row의 첫 항목은 줄을 바꾸지 않으므로 폭 200에서 토글이 잘린 채 남는다. 칩이 121.5이면
  412보다 좁을 때 옮기는 자리가 사라진다. 줄이 바뀐 버튼은 `overflow: hidden`과 `overflow: clip`에서 모두 키보드 focus를 받는다. 그래서 상태가
  control을 뺀다.
- Grid는 필요 없다. 이 region의 grid 셋, 곧 항목, 파일, 파일의 동작은 각각 한 줄이고, flex로도 Chrome의 rect 402개가 모두 같다.
- `debugCard`의 비율 74%는 holder의 content 상자로 센다. 그래서 `debugScrim`에는 위아래 padding이 없다.

## Component spec 안의 CSS

`docs/spec/components`는 위의 표를 각 component와 modifier의 field `css`로 담고, 그 파일로도 Chrome이 같은 rect 402개를 준다.
실행: `node packages/layout/css/region-styles.mjs overlays`. 설정과 카드의 공용 control 여섯도 자기 CSS를 담는다.

- Leaf의 크기는 상자 전체다. Host가 leaf의 padding과 선을 그 안에 그리므로, 실행에서는 그것을 뺀다.
- `modifiers`는 prop이 맞는 동안 속성을 바꾸고, `items`는 holder의 각 자식의 style이다.
- `placed`는 picker와 알림 팝오버의 둘째 배치에서 맞고, 자리 정하기의 상자를 쓴다.
- 제목줄 row의 높이는 host가 계산하므로 state의 길이 `below`로 받는다. `layer-chip-min-w`(62)는 선언했다.
- `layerFrame`과 `modalFrame`은 view 문서의 틀이므로, 창이 그리는 상자는 `layerBox`와 `modalBox`다.
- `css` 옆에 `place`를 남기는 component는 일곱이고, 각각 `placeFor`를 가진다. `layerHead`, `layerLine`, `layerEdge`는 kit이 view 문서에
  고정한다(`view-document`). `layerDropTarget`, `layerChipGhost`, `noticePanel`, `noticeUnreadDot`의 자리는 host의 손 코드가 정한다(`host`).
- 각 component의 look은 engine이 CSS를 읽을 때까지 `css` 옆에 남으므로, host는 전과 같이 그린다.
- `layerChip`의 손잡이는 component 안의 부분이라 tree에 없다. 실행에서는 11.5 x 11을 주었다.

## 메뉴의 자리 정하기

자리 정하기는 engine 밖의 순수 함수다([메뉴의 자리 정하기](../docs/spec/example-model.ko.md#place-of-a-menu)). MIT인 Floating UI가 같은 일을
하므로 먼저 실행했다.

| 실행 | 결과 |
| --- | --- |
| `@floating-ui/core` 1.8.0, 그 tag의 시험 | 27개 중 27개 통과 |
| 교차 축과 맞춤을 뺀 `flip`, `offset` 6, `shift` 2, `size` 2로 picker case 아홉 | 9개 중 9개가 적힌 rect와 같다 |
| 무작위 anchor, 크기, 창 100000개 | 100000개가 함수와 같다 |
| Rust port `floating-ui-core` 0.6.0(1.7.3의 port): `floating-ui-utils`와 함께 자기 시험 | 모두 통과; picker case 9개 중 9개, 무작위 상자 2000개 중 2000개가 함수와 같다 |
| Node 26에서 한 번의 시간 | 함수 0.1 마이크로초, Floating UI 9에서 30 마이크로초, Rust port 3.5 마이크로초 |
| 팝오버의 모양으로 taffy 0.15.1, 내용 120과 900, 창 1280 x 800과 300 x 300 | Chrome의 rect와 같다. 두 inset의 늘림도 같다 |

결정: 배우기만 한다. Rust port는 바로 답하고 상자도 같지만, 세 언어 중 하나만 쓰므로 page와 mygo에는 함수가 그대로 남는다. 함수는 여덟 줄이고 element, platform 객체, promise가 필요 없다. JavaScript package는 promise로 답하므로 동기 배치 단계가
기다릴 수 없다. Go 버전은 찾거나 실행하지 않았다. Floating UI는 기준으로 남는다. 함수를 바꾸면 다시 비교한다.

## 알림 누르기의 옛 path

[알림 누르기의 명령](../docs/spec/exposure.ko.md#알림-누르기의-명령)이 아래를 대신하며, host 부분에서 지운다.

| Host | 곳 | 오늘 하는 일 |
| --- | --- | --- |
| page | `packages/workbench/notice-view.js:173` | action의 명령 뒤에 listener가 toast를 닫는다 |
| page | `packages/workbench/notice-view.js:363`부터 `369` | 항목이 `core.notices.read`를 실행하고 listener가 card에 focus를 준다 |
| page, mygo | 항목과 card status line의 action | action의 명령을 실행하고 아무것도 닫지 않는다 |
| mygo | `packages/workbench-mygo/src/notice_center_draw.go:170` | 항목이 명령 둘을 실행한다 |
| gpuikit | `packages/workbench-gpuikit/src/screens.rs:524`부터 `533` | 항목이 명령 둘을 실행한다 |
| gpuikit | `packages/workbench-gpuikit/src/screens.rs:111`부터 `119` | toast가 `카드로 가기`만 그리고, notice의 action과 `자세히`가 없다 |

## 지울 접힌 덱의 margin

Spec의 덱은 뜻이 하나인 token 하나를 쓴다. `toast-deck-lift`는 10 point이고 덱의 look이 그것을 뺀다. 지금 선언은 -10px이고 각 host가 margin으로 쓴다.
아래 줄은 host가 더미를 tree에서 그릴 때 지운다. 선언의 값(`packages/workbench/workbench.json:1516`과 그 사본)도 같은 commit에서 바꾼다. Margin 10px은
덱을 벌리기 때문이다.

| Host | 자리 |
| --- | --- |
| generator | `scripts/generate-components.mjs:10108`(page), `:10158`(mygo), `:10239`(gpuikit) |
| mygo | `packages/workbench-mygo/src/errors_screen.go:836`, `shell.go:211`과 `:533`의 field `toastDeckLift`, `tests/notice_path_test.go:279` |
| gpuikit | `packages/workbench-gpuikit/src/components_errors.rs:382`와 `:461` |
| 시험 | `packages/workbench/test/error-display.test.mjs:88`, `scripts/test/generate-toast-stack.test.mjs:99` |

## 바뀐 spec의 규칙

본문의 해석이 아니라 본문의 변경이다.

| 규칙 | 이전 | 지금 | 이유 |
| --- | --- | --- | --- |
| 묶음의 `지우기` | 모든 묶음 | `진행 중`이 아닌 묶음 | 진행 항목은 그 작업과 함께 끝나고, command도 거부한다 |
| `core.notices.clear-all` | 모든 항목 | 진행 항목이 아닌 모든 항목 | 같음 |
| Spec surface의 레이어 머리줄과 모달 틀 | 어느 workbench도 그리지 않는다 | 창이 그린다 | 그 surface에는 view가 없어서 사람이 옮기거나 끝낼 수 없었다 |
| 좁은 레이어의 머리줄 | 규칙이 없다 | 폭의 두 한계 | 폭 200인 레이어에서 버튼이 틀을 벗어났다 |
