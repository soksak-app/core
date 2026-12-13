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

| 필요한 것 | 곳 | 이유 |
| --- | --- | --- |
| kinds 표의 `toastStack`과 `toastBar` | generator의 `engineKinds` | 부분 kind `stack`과 `countdown`은 engine의 kind가 아니다 |
| Offset이 길이의 합인 두 축의 anchor: token 목록인 `right`, `left`, `bottom`과 왼쪽과 오른쪽 사이의 자리(`end`, `center`) | `toastStack`의 look, engine | 오른쪽 12와 아래 24 + 10; engine에는 한 변의 offset 하나만 있다 |
| 왼쪽과 오른쪽 offset 사이의 자리로 정하는 `maxWidth` | `toastStack`의 look, engine | 좁은 창 |
| Seat의 비율인 `maxHeight`(`toast-stack-share`) | `toastStack`의 look, engine | 창의 절반을 넘으면 스크롤된다 |
| 흐름 밖의 inset: top은 `behind`와 `toast-deck-lift`의 곱, bottom은 부호를 바꾼 같은 값, left와 right는 0 | `toastBox`의 param과 look, engine | 뒤의 toast; 펼친 덱과 다른 모양에서는 `behind`가 0이라 흐름에 선다 |
| 끝에서 시작해 끝을 따르는 상자의 스크롤(`stick` `end`) | `toastStack`의 look, host | 가장 새 toast가 계속 보인다 |
| Border 안, padding 밖의 anchor와 폭 `fill` | `toastBar`의 look, engine | 막대는 상자의 아랫변에 놓인다 |
| Engine의 `shrink` `width`, 그리고 `wrap` `ellipsis`인 text의 줄어듦 | `toastHead`와 `toastLineTitle`의 look | title이 자리를 내주고 action, 수, 닫기 control은 그대로다 |
| 고정 폭은 holder의 교차 축 자리를 넘지 않는다 | engine | 풀이의 3단계가 그렇게 말한다; 오늘은 296인 자리의 `toastBox`가 330으로 놓인다 |
| 한 줄 모양의 title `toastLineTitle`: `wrap` `ellipsis` | `toast.json`의 component, host 단계에서 만든다 | 카드 모양의 title은 줄이 바뀐다 |
| Title을 label로 갖는 `role` `alert`나 `status` | `toastBox`, `toastLine` | tree에 그 prop이 없다 |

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

Seat는 창 전체다. 기본 theme의 수: 두 모양의 윗변은 seat의 윗변에서 offset 36이다. 팝오버는 오른쪽 변에서 offset 12, 폭 380, 높이 460
이하다. 서랍은 offset 0, 폭 380이고 높이는 seat보다 36 작다.

### 상태

`style`, `filter`, `filters`(각 선택의 `value`와 `text`), `allRead`, `quiet`, `quietNext`, `groups`(`group`과 그 `entries`)다. 항목은 `id`,
`kind`, `title`, `count`, `text`, `source`, `sourceName`, `progress`, `time`, `read`, `closable`, `marked`(보여 준 항목이나 지난 1초 안에 도착한
항목), `reveal`, `actions`다.

### 필요한 것

| 필요한 것 | 곳 | 이유 |
| --- | --- | --- |
| Token으로 정한 윗변과 오른쪽 변의 offset, modifier `drawer` | `noticePanel`의 look, engine | 지금의 `place`는 host의 길이를 받는다; 그 뒤 `below`와 `room`은 param에서 빠진다 |
| 두 offset 사이의 자리로 정하는 `maxWidth`; token과 위 offset 아래의 자리 중 작은 `maxHeight`; 그 자리인 `height` | `noticePanel`의 look, engine | 팝오버, 서랍, 좁은 창 |
| `scroll` `y`와 함께 쓰는 `shrink` `height`, modifier `drawer`의 `grow` | `noticeGroups`의 look; `noticePanel`은 더 스크롤되지 않는다 | 목록만 스크롤된다 |
| Column `[길이, fr, auto]` | 표에 kind가 없는 `noticeEntry`의 look, engine | mark, body, side column |
| `margin` | `noticeEntryText`, `noticeProgressBar`, `noticeMeta`, `noticeEntryActions`, engine | body의 줄 사이 4와 5 point |
| `justify` `between` | `noticeGroupLabel`, `noticeFoot`, engine | 오른쪽 끝의 버튼 |
| `true`로 읽는 `grow` `1` | `noticeSpacer`, `engineLook` | title과 버튼 사이의 빈 곳이 오늘은 자리를 차지하지 않는다 |
| Border 안의 두 offset으로 정하고 흐름과 column 밖에 있는 `place` | `noticeUnreadDot`, engine | 5와 15에 놓인 점 |
| 줄이 바뀌는 text의 `shrink` `width` | `noticeFootText`, engine | 긴 바닥글이 버튼의 폭을 남긴다 |
| Prop의 배열 안에 있는 값 | surface spec | 거르기의 글이 tree가 아니라 상태에 있다 |

### Page의 재생

다섯 case는 `the engine has no kind noticeEntry`에서 멈춘다. 항목이 없는 세 case는 풀린다. 크기와 안쪽 자리는 모두 case와 같고, 모든 노드가
panel에 없는 offset만큼 어긋난다. 항목의 rect는 손으로만 계산했다.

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

| 필요한 것 | 곳 | 이유 |
| --- | --- | --- |
| 상태의 상자에 붙는 anchor: `anchor`, `align`, 사이 `u-3`, 아래가 낮으면 위, 창에서 `u-1` 안쪽 | `pickerLayer`의 param과 `place`, engine | 모든 메뉴의 자리 |
| `maxWidth`, 그리고 token, 창에서 token을 뺀 높이, 그 쪽의 자리 중 가장 작은 `maxHeight`; 창이 `minWidth`보다 앞선다 | `kinds.json`에 `maxHeight`가 없는 `pickerLayer`, engine | 크기 규칙 |
| Component `pickerList`: `scroll` `y`와 `shrink` `height`의 column | `menu.json`, engine | 질문은 그대로 있다; mygo와 gpuikit은 손으로 배치한다 |
| Holder가 아니라 leaf | 아이콘과 이름이 part인 `pickerGroup` | 표가 holder라고 해서 높이가 padding뿐이 된다 |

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
| 낮은 창 | 카드의 규칙이 없다 | 남은 높이, 0부터 |
| 제목줄의 어두움 | 없다, seat가 뺀다 | 없다; backdrop이 덮고 흐리게 하며 pointer를 받는다 |

`modalFrame`과 `dialogFrame`은 문서의 view frame이다. Tree는 `modalFrame`을 머리, 다른 곳의 줄, 카드의 holder로 쓴다. `frameSheet`와
`kitSheet`는 style sheet를 담으며 tree에 서지 않는다. 어두움은 seat에 속한다.

### 상태

`kind`(`dialog`나 `modal`), `tab`, `plugin`, `title`(view가 알리기 전에는 null), `waiting`, `places`다. 각 place는 `key`, `kind`(`card`나
`side`), `label`, `card`, 그리고 side이면 `side`를 가진다.

### 필요한 것

| 필요한 것 | 곳 | 이유 |
| --- | --- | --- |
| Family `frames`의 component를 kind 표에 넣기 | 하나도 없는 `kinds.json` | `modalHead`, `modalTitle`, `modalWaiting`, `modalPlaces`, `modalPlacesCaption` |
| `padding` `u-8`의 column이고 `chrome-row-h` 아래에서 남은 높이를 차지하는 `modalFrame` | `modalFrame`의 look, engine | 틀의 자리 |
| Component `modalSeat`: 남은 높이를 0부터 차지하는 leaf | `frames.json`, engine | 카드 |
| `chrome-row-h` 아래에서 holder를 채우는 leaf인 seat | `dialogSeat`, engine | dialog의 seat |
| `cover`: holder가 창을 채운다 | `dialogBackdrop`, engine | root |
| 먼저 폭을 내주는 text의 `grow` `1` | `modalTitle`, `engineLook` | 버튼이 머리 안에 남는다 |

### Page의 재생

여섯 case가 문제 없이 풀리고 줄마다 key가 맞다. 하나는 `the engine has no kind dialogSeat`에서, 다섯은 `modalFrame`에서 멈춘다.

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

올린 순서의 `layers`: `tab`, `plugin`, `title`, `icon`, `activity`, `home`, `homeName`, `frame`, `overlays`(`overlay`, `label`, `shown`,
`next`). `target`은 끄는 동안 점 아래 카드의 상자나 null이다. `ghost`는 `x`, `y`, `title`이나 null이다.

### 필요한 것

| 필요한 것 | 곳 | 이유 |
| --- | --- | --- |
| Prop의 길이 `left`, `top`, `width`, `height`로 정한 상자 | `layerFrame`, `layerDropTarget`, `layerChipGhost`, engine | 레이어의 틀, 놓을 곳, ghost |
| Component `layerStack`: 창을 채우고 자식 밖에서 pointer를 받지 않는다 | `frames.json`, engine | root |
| Component `layerBody`: 남은 높이를 차지하는 leaf seat; column인 `layerFrame` | `frames.json`, engine | 머리줄 아래의 tree나 view |
| Component `layerToggles`: `gap` `u-3`의 row | `frames.json`, engine | 함께 빠지는 holder 하나 |
| Holder의 비율로 정한 `maxWidth`, 그리고 먼저 폭을 내주는 자식 | `layerChip`(`layer-chip-max-w`), `layerChipTitle`, engine | 칩과 제목 |
| Holder의 폭이 480과 320보다 좁으면 노드를 빼는 look | `layerHead`, engine | 좁은 머리줄 |
| 자식 옆에서 자리를 차지하는 holder의 part | 손잡이가 part인 `layerChip`, engine | 칩의 폭 |
| Holder가 아니라 leaf | 손잡이와 제목이 part인 `layerChipGhost` | 표가 holder라고 한다 |
| Border 위, 흐름 밖에서 두세 변으로 정하는 `place` | `layerLine`, `layerEdge`, engine | 선과 가장자리 |
| `alignSelf` `stretch` | `layerMove`, engine | 옮기는 자리의 높이 |

### Page의 재생

일곱 case가 문제 없이 풀리고 줄마다 key가 맞다. 모두 `the engine has no kind layerStack`에서 멈춘다.

## debug

출처: `packages/workbench/debug-ui.js`와 `packages/workbench/components-debug.js`의 `debugCard`(page),
`packages/workbench-mygo/src/debug_screen.go`(mygo), `packages/workbench-gpuikit/src/screens.rs:561`의 `debug`와
`components_debug.rs`(gpuikit).

| 차이 | page | mygo | gpuikit | 결정 |
| --- | --- | --- | --- | --- |
| 모두 저장과 타임라인 | 모든 화면, `debugCard`의 template | 모든 화면, `drawDebugPane` | 목록에만 | 목록에만 |
| 저장의 진행 | 모든 화면 | 모든 화면 | 목록에만 | 모든 화면 |
| 파일, 상태 파일, 타임라인의 bar | 스크롤되는 곳 안, look `sticky` | 스크롤되는 곳 안, look `sticky` | 스크롤되는 곳 밖 | 스크롤되는 곳 밖 |
| 파일의 시각 | `2026/12/13 오후 2:05:09` | locale에 따라 `2026. 12. 13. 오후 2:05:09` | mygo와 같음 | page의 형식 |
| 약 340보다 낮은 창 | 72부터 창의 74%라서 카드가 아랫변을 넘는다 | 같은 look | 같은 look | 아랫변에서 16 위에서 끝난다 |
| 672보다 좁은 창 | look에 따라 폭 640 | 같은 look | 같은 look | 창에서 32를 뺀 폭 |

### 상태

`view`(`list`, `file`, `state`, `timeline`), `saving`, `progress`(`fraction`과 `text`, 또는 null), `files`(`path`, 글로 쓴 `size`와 `time`,
`state`), `file`(`path`, `size`, `truncated`, `text`나 `image`, `tail`), `state`(`path`, `with`, `options`, `differences`, `lines`),
`timeline`(`following`, `older`, `omitted`, `filter`, `rows`)이다. 단계의 오류는 토스트이고 이 tree의 부분이 아니다.

### 필요한 것

| 필요한 것 | 곳 | 이유 |
| --- | --- | --- |
| `cover`: holder가 창을 채운다 | `debugScrim`, engine | 창의 가운데 |
| 창에서 `u-8` 둘을 뺀 `maxWidth`; 창의 74%와 카드 아래의 자리에서 `u-8`을 뺀 것 중 작은 `maxHeight` | `kinds.json`에 `maxHeight`가 없는 `debugCard`, engine | 카드의 크기 |
| Kind 표의 `debugPane`: `grow`와 `shrink`의 column이고 더 스크롤되지 않으며 아래 padding이 없다 | `debugPane`, engine | bar가 그대로 있다 |
| Component `debugBody`: `scroll` `y`, `grow`, `shrink`, `dbg-pane-pad-bottom` | `debug.json`, engine | 스크롤되는 내용 |
| Component `debugView`: `width` `fill`의 column | `debug.json`, engine | 화면의 부분들; gpuikit은 `debug_rows`에서 손으로 배치한다 |
| Column `[fr, auto, auto]`와 `dbg-act-w` 셋 | `debugFileRow`, `debugFileActions`, engine | 파일의 칸 |
| 항목이 자라는 `basis`가 있는 `wrap` | `debugFilterRow`, engine; `kinds.json`에 `wrap`이 없다 | 거르기 |
| `margin` | `debugActions`, engine | 동작 버튼 아래의 10 |
| Row의 방향에서만 `true`로 읽는 `grow` `1` | `debugTitle`, `debugPath`, `debugLine`, `debugFileSpace`, `engineLook` | 제목, 경로, 줄의 글 |
| Row 안의 select의 `width` `fill`; 거르기 항목에는 `fill` 없음 | `debugChoiceRow`의 `controlsSelect`, engine | 비교할 상태 파일 |
| Kind 표의 `debugImage` | `debug.json` | 파일의 이미지 |

### Page의 재생

열 case가 문제 없이 풀리고 줄마다 key가 맞다. 모두 `the engine has no kind debugPane`에서 멈춘다.

## Engine의 field

위의 필요한 것을 taffy에 대응하는 배치 노드의 일반 field로 쓴 것이다. 길이는 token, 길이 prop, 그리고 token과 수 prop의 곱을 더한 값이다.

| Field | 대응 | 쓰는 곳 |
| --- | --- | --- |
| `position` `absolute`와 `inset` `[top, right, bottom, left]`, 각각 길이나 `auto` | `position`, `inset` | `toastStack`, `toastBox`, `toastBar`, `noticePanel`, `noticeUnreadDot`, `modalFrame`, `layerFrame`, `layerLine`, `layerEdge`, `layerDropTarget`, `layerChipGhost`; `dialogBackdrop`, `debugScrim`, `layerStack`은 inset 0 |
| 축마다 `size`, `min`, `max`: 길이, holder의 비율, 여럿 중 가장 작은 값 | `size`, `min_size`, `max_size` | `toastStack`, `noticePanel`, `pickerLayer`, `layerChip`, `debugCard` |
| 수로 쓰는 `grow`, `shrink`, `basis` | `flex_grow`, `flex_shrink`, `flex_basis` | title들, `noticeGroups`, `pickerList`, `modalSeat`, `layerBody`, `debugBody`, `debugFilterRow` |
| 변마다 `margin`, `auto` 포함 | `margin` | `noticeEntryText`, `noticeProgressBar`, `noticeMeta`, `noticeEntryActions`, `debugActions`, `toastStack`의 가운데 |
| `justify` `between`, `alignSelf` | `justify_content`, `align_self` | `noticeGroupLabel`, `noticeFoot`, `layerMove` |
| 길이, `fr`, `auto`의 `columns` | `grid_template_columns` | `noticeEntry`, `debugFileRow`, `debugFileActions` |
| `grow`, `shrink`와 함께 쓰는 `scroll` `y` | `overflow` | `toastStack`, `noticeGroups`, `pickerList`, `debugBody` |
| Holder의 폭보다 좁으면 `display` `none`, 오늘 look에 있는 `below` | `display` | `layerHead`의 배지, 원래 카드 버튼, 토글 |

메뉴만 이것으로 부족하다. Anchor의 아래와 위 중 어디에 설지는 풀린 높이에 달려 있다. 그것은 풀이 다음의 단계이고, anchor, 크기, 창을 받아
모든 host가 함께 쓰는 함수 하나이며, engine의 field가 아니다.
