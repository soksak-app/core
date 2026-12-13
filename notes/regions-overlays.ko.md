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
| 접힌 덱의 간격 | 8 - 10 = -2 | -2 | -2 | -10, lift만 |
| 펼친 덱의 간격 | 8 + 8 = 16 | 16 | 16 | 본문대로 8 |
| 뒤 toast의 배율 | transform, 자리는 그대로 | transform | 더 작은 배치, `components_errors.rs`의 `ToastStack::behind` | 가운데 기준 배율, 자리는 그대로 |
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
`action`, `label`; `line`에는 첫째만), `left`(timer가 없으면 null), `time`, `held`다.

### 필요한 것

| 필요한 것 | 곳 | 이유 |
| --- | --- | --- |
| kinds 표의 `toastStack`과 `toastBar` | generator의 `engineKinds` | 부분 kind `stack`과 `countdown`은 engine의 kind가 아니다 |
| Offset이 길이의 합인 두 축의 anchor: token 목록인 `right`, `left`, `bottom`과 왼쪽과 오른쪽 사이의 자리(`end`, `center`) | `toastStack`의 look, engine | 오른쪽 12와 아래 24 + 10; engine에는 한 변의 offset 하나만 있다 |
| 왼쪽과 오른쪽 offset 사이의 자리로 정하는 `maxWidth` | `toastStack`의 look, engine | 좁은 창 |
| Seat의 비율인 `maxHeight`(`toast-stack-share`) | `toastStack`의 look, engine | 창의 절반을 넘으면 스크롤된다 |
| 음수 `gap` | look modifier `form` `deck`, engine | 접힌 덱; `spread`는 gap을 `toast-gap`으로 되돌린다 |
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
