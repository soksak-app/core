# 네이티브 모달

[English](native-modals.md)

이 명세는 `data-native-modal`을 정의한다. 구현·검증·배포 상태는 [기능 상태](../features.ko.md)에 기록한다.

mygo host는 modal web view를 만들지 않는다: 그 workbench의 modal은 native UI다([native view](hosts.ko.md#native-view)). 이 명세는 Wails host와 Tauri host에 적용된다.

애플리케이션이 기존 debug view와 선택 메뉴 DOM을 관리한다. `overlay.show()`는 표시된 요소를 메인 OS 창 내부의 다른 네이티브 웹뷰에 렌더링한다. 요소에는 `dialog` 또는 `menu`, 고유한 `id`, `aria-label`이 필요하다.

| 모드 | 웹뷰 영역 | 배경 | 닫기 |
| --- | --- | --- | --- |
| `dialog` | 메인 콘텐츠 뷰포트 | 불투명도 50%의 검정색; 각 배경 웹 문서와 image region에 3px 블러 | debug view는 × 버튼으로 닫기 |
| dialog surface | sidebar를 포함한 창의 content | dialog의 page가 그리는 불투명도 50%의 검정색; workbench의 그림과 다른 각 문서와 image region에 3px 블러 | page가 닫는다([dialog](plugins.ko.md#dialogs)) |
| `menu` | 선택 메뉴 사각형을 그림자 크기만큼 각 변으로 넓힌 영역, 창 안으로 제한한다; pointer는 선택 메뉴 위에서만 받는다 | 배경색 및 블러 없음 | 선택, 외부 클릭, Escape |

메인 문서가 카드 사각형을 측정한다. 카드 이동은 전체 뷰포트 대화상자 웹뷰를 이동하지 않고 DOM 위치를 갱신한다. 대화상자 웹뷰는 메인 창과 함께 크기를 변경하고, 배경 입력을 차단하며, 새로 생성된 표면 위에 표시된다. 이 웹뷰는 dialog surface가 열려 있지 않을 때만 열린다. [dialog surface](plugins.ko.md#dialogs)는 modal web view가 아니라 plugin의 view surface이며, 그 순서는 [surface host container](native-surfaces.ko.md#surface-host-container)의 규칙이다.

대화상자 문서가 `body::before` 의사 요소로 반투명 배경을 그린다. workbench의 애플리케이션 배경은 메인 문서의 element이고 네이티브 페인트 클립은 그 element의 inline style이므로, 메인 문서의 style sheet만 받는 대화상자 문서에는 둘 다 없다. 복사된 애플리케이션 배경은 네이티브 표면을 가릴 것이다. 카드는 의사 요소 위에 놓이며 선명하게 유지한다. 메인 웹뷰는 자기 콘텐츠에 CSS 블러를 적용하고, 호스트는 각 document web view, 곧 view 표면의 page와 각 document region, 그리고 각 image region을 같은 반경의 native filter로 흐리게 한다([native surfaces](native-surfaces.ko.md)). 대화상자의 CSS 필터는 다른 네이티브 웹뷰를 흐리게 만들 수 없다. dialog surface와 보이는 modal을 포함한 모든 대화상자 뒤에서 workbench의 그림은 반경 `scrim-blur`로 흐려진다. 메인 웹뷰는 호스트가 `window.__soksakBackground`로 설정하는 CSS 블러를 적용하고, mygo workbench는 자기 그림을 직접 흐리게 하며, GPUI가 그림 위에 filter를 그리지 않는 gpuikit 호스트에서는 대화상자가 열린 동안 호스트가 workbench의 view를 native filter로 흐리게 한다([gpuikit 결정](hosts.ko.md#gpuikit-결정)). 호스트는 웹뷰 API로 불리언 `window.__soksakBackground`를 설정한다. 배경 스크립트는 초기화 전에 설정된 상태를 적용하고 이후 설정도 같은 속성으로 처리한다.

열기, 닫기, 표면 생성, 표면 탐색에 현재 배경 상태를 적용해야 한다. 닫을 때 페이지의 기존 스타일을 변경하지 않고 적용한 스타일시트를 제거한다. 메인 문서를 다시 로드하면 해당 모달과 배경 효과를 제거한다. 모달 웹뷰와 해당 초기 문서는 투명하고 카드는 자체 배경을 그린다. 별도의 OS 창이나 플랫폼 시각 효과 뷰는 필요하지 않다.

인수 기준은 블러와 반투명 색상, 선명한 대화상자 내용, 배경 클릭과 스크롤 차단, debug view의 × 버튼 전용 닫기, 닫은 후 표시와 입력 복원이다. `e2e/modal.test.mjs`는 이를 host와 문서가 보고하는 값으로 판정한다: `host.window`에서 view surface의 각 문서와 image region의 `blurred`, module surface 문서의 CSS filter, 대화상자 문서의 scrim 배경과 filter 없음, 대화상자 뒤 지점의 네이티브 hit와 뒤 요소의 거부, 닫은 뒤 블러 해제와 문서의 네이티브 hit 복원이다(`settings blocks background input and closes only through its close button`, `an open modal's document receives the content the page updates`). 카드 이동, 내용 갱신, 표면 교체와 탐색, 부모 창 크기 변경, 메인 문서 다시 로드에서도 이를 유지해야 한다. 추가 및 분할 메뉴는 두 배경 효과를 적용하지 않는다. 같은 window check는 배경 클릭과 스크롤 차단을 입력 event로도 판정한다. 열린 설정 뒤의 view 위 클릭과 wheel은 그 view가 아니라 설정 webview에 전달되어 그 view는 wheel을 기록하지 않고(`core.surface.input`), 설정을 닫은 뒤 그 view에 보낸 wheel은 그 view에 전달된다.

시각 효과 정의는 공통 웹 코드다. 각 플랫폼에는 작동하는 네이티브 웹뷰 호스트와 동작 검증이 필요하다. Wails host는 macOS와 Linux에서 native library의 `nativeWebviewCreate`로 추가 웹뷰를 만든다. Windows에서 Go host는 생성에 `native webview is not implemented on windows`로 답한다. Linux에서 library는 view를 자기 window의 main web view와 web context와 settings를 공유하는 `WebKitWebView`로 window composition 안 main web view 위에 만들고, 각 문서 시작에 host의 script를 실행하고 main page origin의 문서가 보낸 string message만 받는 자체 user content manager를 둔다. Library는 view의 input을 등록하고, page focus를 무시하고, 배치하고, 모서리를 둥글게 하고, 위로 올리며, modal로서 keyboard를 준다. packages/native의 `native_webview_test`가 X display에서 이 동작을 검사한다. 이 명세의 인수 기준은 Linux에서는 `e2e/modal.test.mjs`가 Linux의 Wails application에서 실행되지 않았으므로, Windows에서는 Wails host가 그곳에서 추가 웹뷰를 만들지 않으므로 미검증이다.

비공개 투명도·입력 의존성과 필요성은 [비공개 네이티브 API 목록](../operations/private-native-apis.ko.md)에 기록한다. 네이티브 업데이트 후 모달 동작이 실패하면 이 문서부터 검토한다.

## Toast overlay

Toast는 창 아래쪽 상태줄 위에 있으며([토스트](notifications.ko.md#토스트)) 창의 가장 위 layer다. Wails와 Tauri host에서 toast component는 main page의 element이고 surface host container는 main web view 위에 있으므로, surface가 toast를 가릴 수 있다. Modal web view가 열려 있지 않은 동안 page는 각 toast의 rectangle을 `cut`이 true인 창 overlay로 보낸다([surface host container](native-surfaces.ko.md#surface-host-container)). Host는 surface host container를 container의 bounds에서 각 cut rectangle을 뺀 모양으로 mask하므로, 각 toast 자리에서는 main web view가 보이고 다른 창 overlay처럼 pointer를 받는다. Toast가 열리거나 닫히면 page가 plane을 다시 배치하므로 cut rectangle은 toast stack을 따른다. 알림 센터가 열려 있는 동안 page는 popover나 drawer 패널의 rectangle을 같은 방식으로 `cut`이 true인 창 overlay로 보내, surface가 센터를 가리지 않는다.

- **Modal.** Dialog modal은 자기 document에 toast를 담고, 열려 있는 동안 toast가 바뀔 때마다 그 modal의 `overlayUpdate`를 보내 그 복사본이 바뀐 toast를 담게 한다. Menu modal은 창의 pointer를 정하므로, 그중 하나가 열려 있는 동안 page는 cut rectangle을 보내지 않는다. Dialog surface는 surface host container 안에 있으므로 cut은 toast를 dialog 위에 보이게 하고, toast는 dialog 뒤에서 inert가 아니다([exposure](exposure.ko.md#메서드)). 따라서 dialog가 열려 있는 동안 나타난 워크벤치 오류는 그 dialog 위에 보인다. Dialog page는 자기 오류를 자기 page에 보인다([view 표면](native-surfaces.ko.md#view-표면)).
- **Input.** Keyboard는 그대로 있다. Toast 자리에서는 main web view가 pointer를 받고, toast의 close control은 `core.notices.close`를 실행한다.
- **Visibility period.** Page가 각 toast의 visibility period를 가진다. 배치가 그 period를 다시 시작하지 않는다.

mygo host는 toast를 native UI로 surface 위에 그리며 창 overlay를 보내지 않는다.

## 키보드

modal web view 는 그 문서가 렌더를 마쳤다고 알릴 때(`modalReady`) 창의 키보드를 받고, 그 전에는 받지 않는다. 숨은 web view 가 키보드를 가지면 사람이 볼 수 없는 곳이 키를 받기 때문이다. 그래서 modal 이 열리는 순간 사람이 누른 키는 뒤의 view 에 전달되지 않고 modal 을 기다린다. modal 의 show 는 이전 modal 을 제거하고 web view 를 만들기 전에 창의 키 대기를 시작하고, ready 요청이 modal 에 키보드를 주면 기다린 키는 순서대로 modal 에 전달된다. 기다리는 것은 키뿐이고 pointer event 는 붙잡지 않으므로, scrim 이나 modal 위의 press 는 곧바로 전달된다. modal 이 닫히거나, show 가 실패하거나, 그 문서의 process 가 끝나거나, main page 가 시작하거나, 창이 닫혀도 대기는 끝나고, 창 닫힘은 키를 버린다. 시간은 대기를 끝내지 않는다. modal 을 교체하는 show 는 교체한 modal 을 위해 대기를 유지한다. modal 대기는 워크벤치의 결정을 기다리는 창의 키 대기와 같은 대기다([surface 의 키보드](native-surfaces.ko.md#surface의-키보드)). 둘 중 하나라도 기다리는 동안 키는 기다린다. modal 을 여는 core command 는 호스트가 그 show 에 응답한 뒤에 응답하므로, command 가 응답할 때 대기는 열려 있다([exposure](exposure.ko.md#등록)).

## 사용

빈 값이나 다른 값은 `show()`가 거절한다. 요소에는 비어 있지 않은 고유 `id`와
`aria-label`도 필요하다. 모드는 열기 전에 정하고, 바꾸려면 닫은 뒤 다시 연다.
한 번에 하나만 열린다. dialog surface가 열려 있는 동안 `show()`는 요소를 `the window shows the dialog <name> of <plugin>`으로 거부한다. 다른 것을 열면 이전 네이티브 뷰가 닫히며, 이전 원본 DOM의
정리는 소유 컴포넌트가 맡는다.
Modal은 `show()`부터 열려 있으므로 `core.modal`과 워크벤치의 키보드가 곧바로
따르고, `hide()` 때까지 또는 호스트가 그 `overlayShow`를 거부할 때까지 열려 있다.
거부는 그 modal이 아직 보이는 것이면 답이 온 차례에 `hide()`처럼 modal을 끝내고,
`show()`의 넷째 인자 `refused(reason)`을 불러 소유자가 자기 layer를 닫게 한다:
modal의 선택을 기다리는 질문은 선택 없이 끝난다. 답이 오기 전에 바뀌거나 닫힌
modal의 거부는 아무것도 바꾸지 않고, 실패는 application log에 남는다.

아래 마크업은 예제의 `app.css` 클래스를 사용한다. scrim은 메인 문서에 남아 그
문서의 DOM 입력을 막고, 카드만 네이티브 웹뷰에 복사된다. 네이티브 `dialog`에서는
복사된 카드 문서가 시각적인 scrim을 직접 그린다. 메인 문서의 배경 페인트는 그
문서에 복사하면 안 된다.

```html
<div class="set-scrim" id="debug-scrim">
  <div id="debug" class="set-card" data-native-modal="dialog"
       role="dialog" aria-modal="true" aria-label="Debug">
    <header class="set-card__head">
      <span class="set-card__title">설정</span>
      <button class="act" type="button" data-key="close" aria-label="닫기">×</button>
    </header>
  </div>
</div>
```

네이티브 호스트 안에서 이 요소를 메인 문서에 붙인 뒤 다음과 같이 연다.

```js
import { overlay } from "./host.js";

const el = document.getElementById("debug");
const scrim = document.getElementById("debug-scrim");
const plane = document.getElementById("plane").getBoundingClientRect();
const r = el.getBoundingClientRect();
overlay.show(el, {
  x: r.left - plane.left, y: r.top - plane.top, w: r.width, h: r.height,
}, (key, value) => {
  if (key === "close") {
    overlay.hide(el);
    scrim.remove();
  }
  // 카드의 다른 응답은 여기서 처리한다.
});
el.style.visibility = "hidden";
```

`show()`와 `place()`의 프레임은 `#plane` 기준 CSS 픽셀이다.
호스트는 열린 모달의 내용과 위치를 바꿀 때마다 번호를 붙인다. 모달 문서는 처음
내용을 호출의 응답으로, 이후 변경을 이벤트로 받으며 둘은 다른 경로로 도착한다.
문서는 내용과 위치를 번호 순서로 적용하고 이미 적용한 것보다 오래된 값을 버린다
([`workbench/modal-order.js`](../../packages/workbench/modal-order.js)).
`show()`는 루트의
클래스, 내부 마크업, 페이지 스타일시트를 복사하며 문서 내부 효과에 사용하는
adopted 스타일시트는 제외한다. 내용 갱신에도 같은 규칙을 적용한다. 배경 블러가
대화상자 스타일로 복사되면 안 된다. 원본 DOM을 감추거나 제거하지
않는다. 원본이 배치를 담당한다면 `visibility: hidden`으로 측정 가능하게 유지한다.
위치나 크기가 바뀌면 `overlay.place(el, rect)`, 내용이 바뀌면 `overlay.update(el)`을
호출한다. 보이는 modal에 대해 host가 마지막으로 받은 복사본과 같은 복사본의 update는
보내지 않으므로, 한 변경을 두 호출자가 알려도 update는 하나만 나간다. 복사본은 update를 보낼 때 읽으므로, 기다리는 동안 생긴 변경은 그 update가 보낸다. JavaScript 리스너와 폼 프로퍼티는 직렬화되지 않는다. 복사할 초기 상태는
`checked`, `selected`, `value` 등의 속성에 적는다.

[`workbench/card.js`](../../packages/workbench/card.js)가 `data-key` 클릭과 `data-set` 변경을
`(key, value)`로 전달한다. `menu`의 Escape는 빈 key를 보낸다. 복사본의 select 상자
(`data-key`가 있는 `role="combobox"`)에서 누른 키는 상자의 key와 값 `key:<키>`로 응답한다.
ArrowDown과 ArrowUp은 언제나, Enter, Space, Escape는 목록이 열려 있을 때만이다. 복사본의
상자에는 리스너가 없기 때문이다. 소유자는 그 키를 자기 카드의 상자에 넘긴다. 응답의 의미를 처리하고
닫을 때 원본 DOM을 제거하는 것은 소유 컴포넌트의 일이다. 바깥 클릭 처리도 그
컴포넌트가 맡는다. 실제 소유자는 [`settings-ui.js`](../../packages/workbench/settings-ui.js)와
[`plane.js`](../../packages/workbench/plane.js)다.
