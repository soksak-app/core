# 표면 합성


Settled 이미지 표시 대기는 완료될 때까지 가장 최근 수락된 frame을 따른다. 대기 시작 시 sequence를 고정하면 후속 수락 frame이 미표시인 상태에서 settled commit이 끝날 수 있으므로, 이전 frame이 후속 수신 전에 완료되었더라도 후속 수락 frame이 대기를 계속 미완료로 유지한다.
Continuous layout 대기는 대신 현재 generation과 raster의 완전한 snapshot이 설치됐음을 요구한다. 같은 raster의 후속 accepted sequence는 그 geometry를 무효화하거나 이 대기를 다시 시작하지 않는다. Raster와 generation 변경은 snapshot을 무효화하며 presentation failure는 여전히 완료를 거부한다. 이 구분은 무관한 같은 크기 image 갱신이 continuous layout transaction을 무한히 연장하지 않도록 하며 settled 완료는 최신 content를 계속 확인한다.

[English](surface-composition.md)

이 명세는 표면 페이지와 네이티브 콘텐츠 사이의 소유 경계를 정의한다. view 표면의 네이티브 영역과 오버레이의 기준 명세다. 바깥 표면의 배치는 [네이티브 표면 배치](native-surfaces.ko.md)가 정의한다.

## 모델

창마다 앱 DOM 웹뷰 하나를 둔다. 표면마다 논리적 `SurfaceHost` 하나가 네이티브 콘텐츠를 클리핑하고 이동하고 숨기고 어둡게 하고 닫는다. `dom` 합성의 플러그인 DOM은 해당 창의 DOM 평면 안에 마운트하고, `view` 합성의 표면은 자기 웹뷰에서 페이지를 실행한다([plugins](plugins.ko.md#view-표면)). 단일 DOM 구현은 진행 중이며 [기능 상태](../features.ko.md)가 검증을 별도로 기록한다.

mygo host에는 application DOM webview가 없다. window의 surface host container는 window의 native view 안에 있고, workbench는 각 surface를 native view element로 보여 준다([native view](hosts.ko.md#native-view)).

```text
창 합성기
├─ NativePlane
│  └─ 논리 표면별 SurfaceHost
│     ├─ 문서 영역
│     ├─ 그림 영역
│     └─ 그 밖의 선언된 네이티브 영역 종류
└─ DOMPlane: 투명한 앱 웹뷰 하나
   ├─ 워크벤치와 마운트한 플러그인 DOM
   ├─ 위치만 제공하고 그리지 않는 네이티브 앵커
   └─ 선언된 DOM 오버레이, 메뉴, 대화 상자
```

`SurfaceHost`만 합성을 소유한다. 어떤 페이지, 플러그인, 사이드카, 호스트 중계기, 플랫폼 어댑터도 그 호스트가 소유한 완전한 선언 합성을 통하지 않고 네이티브 영역을 배치하거나 크기를 정하거나 순서를 바꾸거나 표시·숨김하거나 입력을 분배하거나 표시하면 안 된다.

위에서 설명한 DOM/네이티브 순서는 논리적 소유권과 클리핑의 순서이며, AppKit의 하위 뷰 순서를 무조건 뜻하지 않는다. macOS에서는 투명한 `WKWebView` backing도 네이티브 평면이 아래에 있을 때 네이티브 형제 뷰의 픽셀을 가릴 수 있다. 따라서 Darwin 호스트는 플랫폼 합성기에서 클리핑된 네이티브 평면을 투명한 앱 DOM backing보다 위에 둔다. DOM 오버레이와 입력 분배는 아래의 논리적 순서를 그대로 따르며, 네이티브 콘텐츠는 `SurfaceHost` 밖으로 나가거나 오버레이 영역을 소유할 수 없으므로, Darwin 호스트는 보이는 모든 선언 오버레이 아래에서 네이티브 평면을 잘라내고 그 자리에 오버레이의 DOM 픽셀이 보인다. 플랫폼 어댑터는 CSS 투명도가 네이티브 형제 뷰의 순서를 바꾼다고 가정하지 말고, 같은 합성 규칙을 구현하고 강제해야 한다.

view 표면에서 입력과 시각의 소유 순서는 위에서부터 view의 DOM 오버레이, view 영역, view page DOM이다. 보이는 view 오버레이 사각형 안의 점은 그 view의 DOM이 그 점에서 히트할 때 오버레이의 DOM view로 전달되며, 그렇지 않으면 아무에게도 전달되지 않는다. 영역이나 네이티브 평면으로 전달되지 않는다.

## 선언

모든 `plugin.json` 표면은 합성 하나를 선언한다.

```json
{
  "surface": {
    "composition": { "kind": "view", "page": "ui/view.html" }
  }
}
```

`view` 합성은 페이지를 선언하며, 네이티브 영역과 오버레이가 있으면 `plugin.json`이 그것을 모두 선언한다. 그 페이지는 합성을 만들지 않으며, workbench가 view를 mount할 때 합성을 선언한다([view 표면](plugins.ko.md#view-표면)). view 합성은 페이지를 불러오기 전에 모든 네이티브 영역과 DOM 오버레이를 선언한다. `dom`과 `hybrid` 종류는 제거되었다. reader는 두 종류를 모두 거부한다. `spec` 합성 `{kind: "spec", ui}`는 페이지, 영역, 오버레이를 선언하지 않는다: 코어가 plugin의 service가 보내는 spec 트리로 그 표면을 그리며, 그 트리 안의 영역은 트리의 노드다([plugin UI](plugin-ui.ko.md#선언)).

```json
{
  "surface": {
    "composition": {
      "kind": "view",
      "page": "ui/view.html",
      "regions": [
        {
          "name": "view",
          "kind": "image",
          "sidecar": "@scope/sidecar-probe",
          "present": "copy",
          "input": "dom"
        }
      ],
      "overlays": []
    }
  }
}
```

영역 이름은 중복되지 않고 `^[a-z0-9][a-z0-9-]{0,63}$`와 일치한다. 영역 배열은 뒤에서 앞으로의 순서다. 문서 영역은 `kind: "document"`, `input: "native"`를 쓴다. 그림 영역은 `kind: "image"`이며 플러그인이 이미 나열한 사이드카 하나를 지정하고, `present`를 `copy`나 `lease`로 선언하며([표시 방식](native-surfaces.ko.md#그림-영역)), `input: "dom"`을 쓴다. `overlays`는 같은 이름 문법을 쓰는 중복 없는 이름 배열이다. 알 수 없는 종류·필드·입력 소유자, 선언하지 않은 사이드카, 중복 이름, 영역 이름과 겹치는 오버레이는 오류다. DOM 합성은 영역이나 오버레이를 선언할 수 없다.

워크벤치는 검증한 선언을 모든 바깥 표면 동기화에 포함한다. 호스트는 페이지 요청을 받기 전에 그 선언을 `SurfaceHost`에 저장한다. 호출자, 이름, 종류, 공급자, 세대 또는 연산이 선언과 다르면 호스트가 요청을 거절한다. 하위 브리지를 직접 호출해도 이 검사를 우회할 수 없다.

## 페이지 API

페이지는 합성을 한 번 만든다.

```js
const composition = await bridge.composition.create({
  regions: { view: document.querySelector("[data-region=view]") },
  overlays: {},
  input: { view: (event) => receive(event) },
});
const view = composition.region("view");
```

키는 manifest 선언과 정확히 같아야 하고 모든 값은 호출 문서의 요소여야 한다. `input`은 선언된 image region마다 함수 하나를 두고 다른 키는 두지 않으며, 그 함수가 그 영역의 `input` event의 handler다([image regions](native-surfaces.ko.md#그림-영역)). `input`을 주지 않는 생성은 함수를 하나도 주지 않으므로 image region이 없는 선언에서만 성립하고, 그런 생성의 영역은 input event를 받지 않는다. image region 위에서 `input`이 없거나, 항목이 빠지거나, 더 있거나, 함수가 아니면 `composition input must exactly match the image regions of the surface declaration (expected <names>)`로 생성을 실패시킨다. 생성은 모든 영역을 붙이고 완전한 배치 스냅샷 하나를 보낸다. 선언이나 요소가 빠지거나 더 있으면 아무것도 붙이지 않고 실패한다.

`composition.update(change)`는 코드가 주도하는 DOM 변경을 적용하고, 선언한 모든 앵커와 오버레이를 측정한 다음 완전한 스냅샷 하나를 보낸다. 컨트롤러는 모든 앵커·오버레이·조상의 크기 변경, 뷰포트 크기 변경, 스크롤, DOM 변경을 관찰한다. 감지한 모든 변경은 같은 완전한 스냅샷을 보낸다. 어떤 관찰자나 호출자도 영역 하나만 따로 보낼 수 없다. 개별 공개 `attach`, `place`, 원시 영역 포트는 존재하지 않는다.

뷰포트나 관찰 중인 요소의 크기가 바뀌면 측정된 인셋이 그대로여도 항상 합성 스냅샷을 보낸다. 따라서 표면 전체를 차지하는 그림 영역도 표면 크기가 바뀔 때 새 래스터 설정을 받는다. 표시 중인 view 표면에는 선언된 표시 네이티브 영역마다 붙은 네이티브 영역이 정확히 하나 있어야 한다. 고아 영역이나 선언된 영역이 없는 표시 표면은 오류다.

인셋은 현재 마운트된 뷰포트와 요소의 CSS 사각형으로 계산하고, 웹뷰 frame의 가장자리에서 잰다. 오른쪽과 아래 인셋에는 root의 classic scroll bar(`innerWidth`에서 root `clientWidth`를 뺀 값, 높이도 같다)를 더한다. `visualViewport`는 scroll bar를 빼고 frame은 scroll bar를 포함하기 때문이다. 웹뷰는 방향이 오른쪽에서 왼쪽인 root의 세로 scroll bar를 왼쪽에 놓으므로, 그런 root에서는 왼쪽 인셋에 scroll bar 폭을 더하고 오른쪽 인셋에는 더하지 않는다. 네이티브 표면·영역 프레임은 AppKit point를 사용하고 backing 배율은 래스터 크기에만 적용한다. WebKit은 소수점 AppKit 프레임을 whole CSS pixel로 노출할 수 있다(예: `2x`에서 `200.5pt`가 `200` CSS px로 보고될 수 있다). 이 플랫폼 양자화는 검사로 명시하며 표면의 네이티브 프레임이나 마지막 backing pixel을 바꾸면 안 된다. WebKit은 웹뷰 frame의 whole point만 배치하고 칠하므로, 문서 영역은 인셋 안의 whole point를 쓴다. 오른쪽과 아래 가장자리는 페이지 가장자리까지 안쪽으로 옮기고, 영역의 어떤 row에도 웹뷰 backing이 보이지 않는다. 영역이 남긴 point의 나머지는 뷰 페이지의 영역이며 그 입력을 받는다. 뷰 웹뷰는 표면의 root이므로 표면의 소수점 프레임을 유지하고, 표면의 마지막 backing pixel row는 뷰에 속한다. 이미지 영역은 소수점 프레임을 유지한다. 정수 `innerWidth`·`innerHeight`는 네이티브 래스터 기하를 정의하지 않는다.

반환한 영역 손잡이는 선언한 종류의 연산만 가진다. 문서 손잡이는 불러오기와 탐색을 수행하고, plugin 문서와 메시지를 주고받는다(`post(message)`, `onMessage(fn)`, [문서 영역](native-surfaces.ko.md#문서-영역)). 문서 손잡이는 `history`도 알린다. 이 값은 attach 답이 오기 전까지 null이고, 그 뒤에는 영역이 세션 기록을 restore했는지를 boolean으로 알린다. view 문서 손잡이는 page 문서 손잡이와 같은 `history`를 알리며, boolean `history`가 없는 attach 답은 영역 이름을 밝힌 오류로 합성을 거부한다. 그림 손잡이는 초점, 캐럿, 접근성 텍스트를 제어하고 공급자 이벤트를 받는다. 개별 영역 분리는 허용하지 않는다. 표면을 닫거나 탐색하면 완전한 합성을 제거한다.

관찰된 위치가 직전 placement와 같으면 placement를 보내지 않는다. view 크기 변경 하나가 두 observer에 모두 전달되기 때문이다. 거부된 placement는 다음 관찰에서 다시 보내고, `composition.update`는 항상 placement를 보낸다. host가 caret을 region 기준으로 들고 있으므로 image region은 직전에 받아들여진 값과 같은 caret을 보내지 않고, 거부된 caret은 다시 보낸다.

표면을 닫을 때는 영역을 분리하거나 native 합성 선언을 제거하기 전에 마지막으로 진행 중인 완전한 합성 배치가 끝날 때까지 기다린다. 닫기는 이후 배치를 취소할 수 있지만 선언이나 native 영역을 제거한 뒤 배치가 경합하게 해서는 안 된다.

## 리비전과 원자성

합성과 래스터 진행은 분리한다.

- **합성 리비전**은 모든 영역과 오버레이의 사각형, 표시 상태, 순서, 입력 소유권을 담은 완전한 스냅샷 하나다. 호스트는 전체 스냅샷을 검증한 뒤 원자적으로 적용한다. 부분 또는 오래된 리비전은 거절한다. 리비전은 표면마다 커진다: 호스트는 표면이 파괴되거나 그 문서가 바뀔 때까지 각 표면에 마지막으로 적용한 리비전을 유지하므로, main page는 문서의 모든 배치를 하나의 증가하는 번호로 매긴다. 그래서 표면을 다시 마운트하거나 같은 id의 탭이 다시 열릴 때 만든 합성도 그 표면의 이전 리비전보다 큰 번호를 보낸다. 바깥 표면 이동은 저장된 합성을 같은 네이티브 트랜잭션에서 동기적으로 적용하며 JavaScript나 사이드카를 기다리지 않는다.
- **래스터 리비전**은 그림 영역의 네이티브 픽셀 너비, 네이티브 픽셀 높이 또는 backing 배율이 바뀔 때만 변한다. 위치만 바뀌거나 같은 크기에서 숨김·표시하면 유지한다. 호스트가 적용한 네이티브 사각형으로 예상 래스터 위치를 계산한다. 플러그인은 `clientWidth * devicePixelRatio`로 계산하면 안 된다. 같은 세대에서 다시 붙인 영역(예: page가 표면을 다시 마운트할 때)은 마지막 값보다 큰 리비전으로 이어 센다. 사이드카는 세대와 래스터 리비전이 가진 것보다 새롭지 않은 구성을 무시하기 때문이다.

표면을 붙일 때마다 세대가 있다. 탐색, 교체, 닫기는 그 세대를 끝낸다. 영역 연산과 그림 프레임은 세대를 포함하며, 표면과 영역 이름을 다시 썼더라도 호스트는 이전 세대 데이터를 거절한다.

호스트는 그림 부착의 세대를 application process 하나의 counter에서 발급하며, 새 세대는 이전 세대에 1을 더한 값과 platform boot clock의 microsecond 값 중 큰 값이다. Persistent 공급자는 application process보다 오래 살며 각 표면의 세대를 기억하고, 표면은 창 사이를 옮겨 다니므로, 창마다 또는 process마다 둔 counter의 세대는 공급자가 기억한 세대보다 낮을 수 있다. 그래서 한 boot 안에서 각 세대는 이 process의 창이나 이전 process가 발급한 모든 세대보다 크다. 단, 뒤의 process는 앞의 process가 1 microsecond 안에 발급한 세대 수보다 더 많은 microsecond 뒤에 시작해야 한다. 재시작은 millisecond가 걸리고 다시 읽기는 표면마다 세대를 하나 발급한다. Uptime의 microsecond는 285년 동안 JSON number가 정확히 담는 가장 큰 정수인 2^53보다 작다. Persistent 공급자는 boot와 함께 끝나며, 공급자 하나는 설정 폴더 하나의 client를 섬기고 그 표면들은 서로 다른 식별자를 가진다. 공급자는 더 낮은 세대의 drawing state와, 현재 것보다 새롭지도 같지도 않은 configuration에 `staleGeneration`으로 답하고 아무것도 바꾸지 않는다.

앱 DOM을 다시 불러오면 그 창의 모든 플러그인 문서를 교체한다. 호스트는 대기 중인 배치를 취소하고 논리 표면을 숨기며, 문서·그림 부착을 닫고 공개 항목 등록과 합성 리비전을 지운 다음 새 부착 전에 세대를 진행한다. 이 작업은 sidecar 세션을 닫지 않으며 새 모듈은 같은 세션 소유자에 다시 연결한다. 단일 DOM 모델에서는 탭별 WebView 탐색 콜백으로 이 수명주기를 구현할 수 없다. 다시 읽기 명령은 페이지 process를 끝내기 전에 표면을 숨기므로 창은 페이지 없이 native 표면을 보이지 않는다. 프로젝트 홈을 열고 작업 공간으로 돌아오는 것처럼 페이지 안의 화면 전환은 페이지 없는 frame을 보이지 않는다.

연속 배치는 완전한 네이티브 프레임만 커밋한다. 새 합성 또는 래스터가 준비되지 않았으면 호스트는 이전 완전한 프레임을 계속 표시하며, 새 영역에 이전 래스터를 잘라 붙이거나 늘리거나 플랫폼 기본 배경을 노출하지 않는다. 표시 중인 그림 영역의 합성 리비전, 래스터 리비전, 정확한 크기, 표시된 스냅샷은 모두 준비된 배치에 속해야 호스트가 커밋한다. 첫 유효 스냅샷 전에는 그림 레이어가 투명해서 애플리케이션의 표면 배경이 보인다. 입력이 끝난 뒤 `host.window.presented`는 자체 배치와 `SurfaceHost`가 모두 표시 중인 각 그림 영역이 정확한 현재 래스터를 표시하고 그 결과인 네이티브 트랜잭션이 화면에 도달한 뒤에만 완료된다. 바깥 표면을 숨기거나 다시 표시하면 영역 래스터 리비전을 바꾸지 않고 이 대기 조건을 갱신한다. 이 명령은 누락되거나 실패한 표시를 받아들이지 않고 제한 시간 오류를 반환한다. 빈 네이티브 픽셀, 오래된 래스터 내용, 플랫폼 기본 배경 노출, `SurfaceHost` 밖으로 나온 네이티브 콘텐츠는 실패다.

안정된 `SurfaceHost` 커밋도 같은 완료 경계를 가진다. 안정된 표면 배치는 그 합성 안의 표시 중인 모든 그림 영역이 정확한 현재 래스터를 받고(`consumed`나 `leased`) 표시할 때까지 완료된 것으로 처리하면 안 된다. 프로젝트 홈처럼 네이티브 영역이 없는 페이지에서 네이티브 영역이 있는 view 표면으로 돌아올 때 표시 중인 네이티브 그림 영역이 하나라도 대기 중인 상태에서 복원된 DOM 페이지를 완료로 노출해서는 안 된다. 테스트는 여러 네이티브 영역이 표시된 표면에서 다른 페이지로 이동한 뒤 돌아와, 별도의 표시 명령을 추가로 호출하지 않고 복귀 직후 모든 영역의 사각형과 표시 래스터를 검증해야 한다.

네이티브 트랜잭션 확정과 취소는 창의 다시 그리기 콜백을 동기적으로 호출할 수 있다. 호스트는 프레임워크의 이벤트 전달 잠금 밖에서 네이티브 메인 큐로 이를 실행한다. 해당 잠금을 가진 프레임워크 콜백으로 전달하는 것은 안전한 완료 경계가 아니다. 확정은 여전히 앱 문서의 표시와 정확한 현재 이미지 래스터를 기다린다. 실행 위치를 옮겨도 두 조건을 제거하지 않는다.

## 그림 전송

그림 공급자는 호스트가 보내는 `configure` 이벤트에서 부착 세대, 래스터 리비전, 정확한 픽셀 너비·높이·배율을 받는다. 공급자는 대기 중인 설정을 최신 리비전 하나로 합친다.

각 프레임에서 공급자는 전송 그림을 쓰고 `{name, generation, raster, sequence, token, width, height, scale}`을 보낸다. `copy` 방식에서는 호스트가 `consumed`로 답하거나 거절하기 전에는 그 전송 그림을 수정하거나 재사용하면 안 되고, `lease` 방식에서는 [그림 lease](native-surfaces.ko.md#그림-영역)를 따른다. 시퀀스는 한 세대와 래스터 리비전 안에서 증가한다.

호스트는 호출자, 선언, 공급자, 세대, 래스터 리비전, 시퀀스, 토큰 권한, 실제 그림 크기, 예상 네이티브 크기, 배율을 검증한다. Nonce 인증은 Core Foundation Copy ownership rule에 따라 수락 및 거부 경로 모두에서 비교 후 복사한 IOSurface property를 해제한다. `copy` 방식에서는 유효 픽셀을 호스트 소유 불변 표시 저장소로 복사하고 그림 레이어를 그 스냅샷으로 교체한 다음 `consumed`로 답하며, 네이티브 표시 레이어가 공급자가 덮어쓸 수 있는 저장소를 가리키면 안 된다. `lease` 방식에서는 쥔 전송 IOSurface로 그림 레이어를 교체하고 `leased`로 답한다. 유효하지 않거나 오래된 프레임은 이전 유효 스냅샷을 교체하지 않는다.

## 입력과 쌓임

DOM 평면은 논리적 오버레이 계층으로서 네이티브 영역 위의 소유권을 가진다. 네이티브 픽셀이 보이도록 플랫폼 합성기가 앱 DOM backing보다 네이티브 평면을 위에 둘 수 있지만, 논리적 클리핑과 입력 소유권은 바뀌지 않는다. 현재 합성 리비전의 입력 소유권은 다음 순서로 결정한다.

1. 가장 위의 선언된 DOM 오버레이
2. 네이티브 입력을 소유한다고 선언한 영역 중 가장 위의 영역
3. DOM 평면

DOM 입력을 쓰는 그림 영역은 포인터 이벤트를 앵커로 보내고, 명시적으로 초점을 얻은 뒤 네이티브 키보드 조합과 접근성은 그림 손잡이에 남긴다. 문서 영역은 선언된 DOM 오버레이가 덮은 곳을 제외한 네이티브 포인터 입력을 받는다. 임의 DOM 콘텐츠는 오버레이가 아니며 네이티브 소유 지점의 입력을 가로챌 수 없다.

## 실패 동작

합성 검증은 닫힌 상태로 실패한다. manifest 검증은 선언하지 않았거나 빠졌거나 중복되거나 입력이 충돌하는 영역과 오버레이를 거절한다. 페이지 컨트롤러는 붙이기 전에 선언과 정확히 같은 요소 집합을 요구한다. 호스트는 마지막 완전한 유효 합성을 유지하거나 해당 네이티브 영역을 숨긴다. 부분 요청을 적용하거나, 영역을 `SurfaceHost` 밖으로 옮기거나, 빠진 선언을 추론하거나, 호환 경로로 대체하거나, 좌표 정밀도를 줄이거나, 원인을 모르는 틈을 색으로 덮지 않는다.

검증 상태의 검사가 현재 상태에서 잴 것이 없으면 통과가 아니다. `core.verify`는 그 검사와 이유를 `skipped`에 적고, 행으로도 실패로도 세지 않는다. 검사가 재는 대상을 가질 수 없는 host는 그 검사를 항상 skipped로 적는다. workbench는 창이 plane을 그리는 동안에만 plane을 검증한다. 창에 plane이 없거나, project home이나 settings tab이 plane 앞에 있으면([설정](settings.ko.md#열기와-닫기)) `core.verify`에는 plane의 행이 없다.

`V1`은 grid의 첫 줄과 마지막 줄 사이 각 줄에 걸친 카드의 가장자리를 비교한다. 먼 변이 그 줄에서 끝나는 카드는 그 변이 들어 있는 frame의 수마다 한 묶음이 되고, 가까운 변이 그 줄에서 시작하는 카드는 frame의 수마다, 위 변이면 그 위에 있는 group card 머리줄의 높이마다 한 묶음이 된다. [그리는 사각형](groups.ko.md#그리는-사각형)에 따라 한 묶음의 카드는 한 좌표에, 다른 묶음의 카드는 다른 좌표에 그려지므로, `V1`은 각 묶음 안의 가장자리 차이가 double의 마지막 자리인 10^-9 point 이하이면 통과하고, 카드 둘을 가진 묶음이 없으면 skipped다. `T5`는 layout이 닫을 수 있는 탭 없는 content card를 센다. 마지막 탭이 떠난 카드를 `core.layout.close`가 닫는 것과 같다([레이아웃에 동작하기](cli.ko.md#레이아웃에-동작하기)). 센 카드가 없으면 통과한다. 공간의 마지막 content card처럼 layout이 닫을 수 없는 빈 카드는 모델의 [빈 카드](example-model.ko.md#빈-카드)이고, 창 사이드바는 content card가 아니다.

`V7a`는 compositor의 마지막 commit을 그려진 판과 비교한다. commit의 모든 표면에 그려진 slot이 있고 그려진 모든 slot이 배치되었거나 배치 답이 미룬 표면으로 commit에 있으며, 각 표면의 흐림이 그 slot의 흐림이고, 선언된 각 사각형의 x, y, 너비, 높이가 그려진 slot의 것과 각각 반 point 미만 차이 난다. mygo처럼 slot의 가장자리를 가장 가까운 device pixel에 칠하는 host는 그 device pixel에서 slot을 잰다. 너비나 높이가 0인 invisible 선언은 보이는 영역이 없으므로([native surfaces](native-surfaces.ko.md)) 비교할 자리가 없다. 그 선언도 slot과 흐림에는 센다. Composition을 아직 선언하지 않아 배치가 미룬 view는 선언이 도착해 page가 다시 배치할 때까지 자리가 빈다([native surfaces](native-surfaces.ko.md#view-표면), placement). 그래서 그 view의 그려진 slot은 미룬 표면으로 commit에 있고 비교할 자리가 없다. 이 행은 미룬 표면을 각각 밝힌다.

mygo host와 gpuikit host에서는 답을 기다리는 placement가 3 s 동안 그런 상태다. 이 값은 window check가 멈춘 request로 보는 상한이다. 그때부터 host가 답할 때까지 `V7a`는 실패이고 placement가 기다린 시간을 적는다. 그래서 view가 옛 자리에 머무는데 status가 실패 없음으로 답하는 일이 없다. host가 거부한 placement는 답을 받은 것이다. presentation 실패로 나타나고, placement를 읽는 행은 skipped로 남는다.

mygo와 gpuikit workbench는 자리를 그리는 frame 전에 미리 게시하지 않고 transform이 있는 카드를 그리지 않는다. 그래서 `V7c`와 `V8`을 항상 skipped로 적는다. gpuikit workbench는 마지막 frame이 그린 plane을 검증한다. 그 frame이 기록한 slot, 그린 카드의 element, 그 frame이 남긴 request의 placement를 host 답의 사각형과 scale과 함께 읽는다.

drawn plane의 각 검증은 그 줄이 workbench가 살아 있는 동안 마지막에 쓴 줄과 다를 때 workbench 기록 하나를 쓴다([host](hosts.ko.md#애플리케이션-로그)). 그래서 layout run, 크기 변경, 공간 변경은 그 줄을 유지하고, 그 뒤 같은 줄인 검증은 아무것도 쓰지 않는다. 실패가 없으면 level `info`의 `verify: <n> pass`이고 n은 행의 수다. 실패가 있으면 level `error`의 `verify: <n> fail — <name> (<note>) · …`이고 n은 실패한 행의 수이며, 실패한 각 행이 행의 순서대로 뒤따른다. 그린 plane이 없는 상태는 아무것도 쓰지 않고 마지막 줄을 유지한다. page는 render마다 검증한다. mygo와 gpuikit workbench는 `core.verify`를 읽을 때마다 그린 plane을 검증하므로, 그 기록은 실패를 잰 읽기를 따른다.

준비 또는 표시가 실패하면 요청한 작업을 거절하고 검증 상태와 오류 화면에 알린다. 작업 대기열을 영구적으로 거절하지는 않는다. 이후 사용자 배치 작업은 새 준비를 제출할 수 있다. 거절된 준비 Promise를 재사용하지 않으며, 자동 재시도로 실패한 작업을 성공으로 보고하지 않는다.

## 인수 기준

- 분할 드래그, 창 크기 변경, 숨김·표시, 순서 변경, 탐색, 다시 불러오기, 교체, 닫기 동안 네이티브 콘텐츠가 `SurfaceHost` 안에 클리핑된다. `SurfaceHost`는 콘텐츠를 자기 경계로 자르고, 각 image region이 clip view를 두는 native plane을 담는다(`packages/native/tests/platform/darwin/image_region_test.m`의 TEST 18). geometry가 바뀌는 모든 commit에서 `SurfaceHost`는 그 commit의 slot 위에 서고 native plane이 그것을 채운다. 드래그의 이동마다 commit 뒤 `SurfaceHost`의 frame은 그 이동의 slot이고, 그 layer가 콘텐츠를 자르며, image region의 clip view는 native plane 안에 있다(`the surface host of move`, `packages/native/tests/platform/darwin/surface_layout_test.m`).
- 녹화는 네이티브 입력 전에 시작하고 전체 제스처를 포함하며, 제스처 입력은 요청한 속도로 진행한다. 속도를 지키지 못한 드래그는 실패한다(`a drag that is not paced fails at once with its took, asked, press waits, range and load`, `packages/window-check/test/drag-pace.test.mjs`). 녹화는 실패한 check의 증거로 남고, 녹화의 계약(쓴 still, 시각, gap, 잃은 still)은 capture check가 판정한다. slot에 플랫폼 기본 배경이 드러나지 않는다. 각 commit에서 `SurfaceHost`가 그 commit의 slot 위에 서고 native plane이 그것을 채운다(`clips its content to the slot of the move at its commit`, `packages/native/tests/platform/darwin/surface_layout_test.m`).
- 검사는 합성 스냅샷, 설정 이벤트, 그림 프레임을 지연하고 순서를 바꾼다. 오래된 세대·리비전·시퀀스는 절대 표시되지 않는다.
- view 표면은 소수점 좌표와 backing 배율 변경 후에도 네이티브/DOM 쌓임과 히트 소유권을 유지한다.
- 커밋되는 모든 프레임은 정확한 현재 래스터를 사용한다. 새 래스터가 소비될 때까지 이전 완전한 프레임을 유지한다.
- 두 네이티브 호스트가 같은 선언과 리비전 규칙을 강제한다. 구현할 수 없는 플랫폼은 시작할 때 실패한다.
