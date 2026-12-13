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
