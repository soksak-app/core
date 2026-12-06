# 네이티브 호스트 인터페이스

[English](native-host.md)

워크벤치 페이지는 [host.js](../../packages/workbench/host.js)의 인터페이스를 사용한다. 애플리케이션의 런타임 모듈(`@soksak/runtime`, [플러그인](plugins.ko.md#런타임-모듈) 참고)이 런타임 호출, 이벤트, 문서 URL을 제공한다. 일반 브라우저에서는 `native`가 false, `chrome`이 null이며 네이티브 그리기 연산을 실행하지 않는다.

| 인터페이스 | 연산 | 책임 |
| --- | --- | --- |
| `surfaces` | `kinds`, `report`, `theme`, `place` | 네이티브 표면 생성·준비·표시·숨김·흐림 |
| `shapes` | `set`, `clear` | 표면 위의 네이티브 외곽선 |
| `chrome` | `draggable`, `controls` | 메인 창 드래그, 실제 네이티브 버튼 좌표 |
| `overlay` | `show`, `place`, `update`, `hide` | 표시된 DOM 요소의 네이티브 웹뷰 |

`surfaces.place(record)`는 호스트 배치의 Promise를 반환한다. 아직 그리지 않은 레코드는 `syncSurfaces`를 요청하고, 그린 레코드는 `presentSurfaces`도 요청한다. 페이지는 앞 배치의 drawing notice 를 보내고 표시 요청을 보낸 뒤 대기 중인 최신 배치의 준비를 보내고, 앞 표시가 끝난 뒤 그 배치를 그린다([배치 순서](native-surfaces.ko.md#배치-순서)). `surfaces.focus(surface)`는 키보드를 surface에 주고 `null`이면 워크벤치에 준다([surface의 키보드](native-surfaces.ko.md#surface의-키보드)). `surfaces.cancelPrepared()`는 page가 present하지 않는 preparation의 ticket으로 `cancelSurfaces`를 요청한다. 그 preparation은 자기 창의 layout transaction을 쥐고 있고 다른 창이 그 transaction을 기다리기 때문이다. 각 준비는 제목줄 높이 `titlebar` 와, 그 배치를 만든 창의 크기(point) `{width, height}` 인 `viewport` 를 담는다. 진단 build의 layout trace는 `viewport` 를 그 준비의 트랜잭션과 함께 보존하며([endpoint](endpoint.ko.md)), `viewport` 는 요청이 바뀌었는지 가르는 배치에 들어가지 않는다. 준비는 전체 배치의 `ticket` 하나와 `placements` 배열, 호스트가 제목줄을 정한 뒤의 창 `chrome` 을 반환한다([제목줄 높이](native-surfaces.ko.md#제목줄-높이)). 식별자는 해당 창 내부에서만 유효하다. 기다리는 동안 page 시작, 창 닫기 또는 `cancelSurfaces`가 ticket을 취소한 `presentSurfaces`는 `surface preparation <ticket> is no longer current`로 실패한다. 호스트는 배치 트랜잭션을 시작하기 전에 `syncSurfaces` 요청 전체를 검사한다. 표면 id가 비었거나 반복되거나, 표면 사각형이나 창 overlay 사각형에 유한하지 않은 수가 있거나(`surface "<id>" geometry must contain finite numbers`, `window overlay geometry must contain finite numbers`) 크기가 음수이거나(`surface "<id>" geometry must not have a negative size`, `window overlay geometry must not have a negative size`), composition 선언이 올바르지 않거나 표면이 전에 선언한 것과 다르거나, `titlebar` 가 32 이상 200 이하 point 의 수가 아니면(`title bar height must be a finite number from 32 through 200 points`) 창을 바꾸지 않고 요청을 실패시킨다. [표면 명세](native-surfaces.ko.md)가 배치와 표시를 정의한다. 표시의 각 단계는 자기 한도와 오류를 가진다. 호스트는 앱 문서나 image raster가 10초 안에 표시되지 않으면 `syncSurfaces`와 `presentSurfaces`를 실패시킨다. 실패한 배치는 페이지 오류로 보고되며 다음 배치를 막지 않는다.

`onSurfaceInput({press, input})`는 표면 누름과 드래그 단계를 메인 페이지 좌표로 수신한다. 오버레이의 `(key, value)` 응답은 소유 컴포넌트가 등록한 콜백으로 전달한다. [네이티브 모달](native-modals.ko.md)이 필수 속성, 프레임 좌표, 콘텐츠 갱신을 정의한다.

## 프로젝트·설정 연산

`projects.js`, `library.js`, `storage.js`는 런타임 브리지의 `projectFolder`, `projectCreate`, `projectClone`, `folderChoose`, `projectOpen`, `projectShown({project})`, `projectRelease`, `windowNew`, `windowState`, `windowReady`, `windowClose`, `windowCloseKept`, `appUpdateState`, `appUpdateStage`, `projectRemoveAsk`, `projectRemoveAnswer`, `workspace`를 사용하고, `core-exposure.js`는 [project activity 기록](activity.ko.md#project의-activity)의 `projectActivity({id, spaces})`와 event `project-activity`를 사용한다. main page는 [시작 문서](#page-시작)로 시작한다. main webview의 navigation callback은 새 page의 요청과의 전달 순서가 보장되지 않으므로 page 시작 작업을 하지 않는다. `folderChoose`는 호스트의 공개 디렉터리 선택 API를 사용하며 취소 시 경로를 반환하지 않는다. `projectCreate`는 새 디렉터리를 생성하고 정규화된 식별 정보를 반환한다. `folderSave({suggestedName})`는 `suggestedName`을 새 폴더 이름으로 하는 호스트의 저장 panel을 보이고, 사람이 고른 절대 경로를 답하거나 사람이 취소하면 `null`을 답한다. 아무것도 만들지 않는다. 비어 있거나 `.`, `..`이거나 `/`, `\`, NUL 문자를 담은 `suggestedName`은 `folder save: name <name> is not a file name`으로 거부하며, panel의 실패는 `folder save: save panel: <reason>`으로 거부한다. panel은 호출한 창의 저장 panel이거나, 그 창의 `host.dialog`를 감시하는 client의 답이다. `projectClone {address, target}`은 `git clone -- <address> <target>`을 자식 프로세스로 실행하고, git의 출력 줄마다 호출 창에 이벤트 `project-clone`을 `{line}`으로 알리며, 대상의 정규화된 식별 정보를 반환한다. 실패하면 [프로젝트 폴더](projects.ko.md#프로젝트-폴더)의 거부 사유로 실패하며, 호스트는 프로젝트를 추가하지 않는다. `windowNew`는 프로젝트 미선택 앱 창을 생성한다. `projectOpen`은 ownership을 예약하고 `{local, staged}`를 반환하며, 확정된 shown project를 바꾸거나 게시하지 않는다. `staged`는 페이지가 owner를 확정할 때까지 `true`다. `projectShown({project})`은 페이지가 준비한 `{id, root, title}` 프로젝트 또는 `null`을 호출 창의 표시 프로젝트로 확정한다. 저장소 스냅샷은 열린 창이 소유한 프로젝트 ID를 포함한다. `workspace`의 kind `tabState`와 `tabStatePut {tab, entry}`는 [탭 상태 저장소](projects.ko.md#저장) `tab-state.json`을 읽고 쓴다. `tabState`는 저장된 문서를, file이 없으면 `null`을 돌려준다. `tabStatePut`은 다른 kind와 같은 lock 아래에서 한 탭의 entry를 정하거나 `entry`가 `null`이면 지우므로, 다른 탭을 쓰는 window들은 서로의 entry를 지키며, 쓴 file의 byte 크기를 돌려준다. `tabStatePut`은 다른 형식의 file을 `<path>: tab state format <found> is not 1`로, 탭이 없는 요청을 `tab state put requires a tab`로, 비었거나 양의 정수 `format`을 가진 `state {format, value}`, `kept: true`, 1–256자의 `label` 밖의 필드를 가진 entry를 `invalid tab state entry of <tab>: <field>`(빈 entry는 `empty`)로 거부한다. kind `tabSession {tab}`, `tabSessionPut {tab, regions}`, `tabSessions`는 [tab session](projects.ko.md#저장) `tab-sessions/<tab>.json`을 읽고 쓰고 나열한다. `tabSession`은 저장된 문서를, file이 없으면 `null`을 돌려주고, 다른 형식의 file은 `<path>: tab session format <found> is not 1`로 거부한다. `tabSessionPut`은 탭 하나의 file을 atomic replace로 `{format: 1, regions}`로 바꾸고 그 크기(byte)를 돌려주며, `regions`가 `null`이면 file을 지우고 `null`을 돌려준다. `tabSessions`는 file이 있는 탭을 이름 순서로 돌려준다. [host contract](host-contract.ko.md)가 그 오류를 나열한다. 이 kind들은 모두 `workspace-changed`를 알리지 않는다. page의 listener는 `workspace-changed`마다 그 읽기를 나눈다. `workspace` 호출 하나가 도는 동안 읽는 프로젝트 목록과 설정은 그 호출을 쓰고, 각자 자기 값을 받는다. 그 호출이 끝난 뒤 읽는 listener는 host를 다시 부른다. [프로젝트 명세](projects.ko.md)가 파일 저장과 창 동작을 정의한다. Wails는 프레임워크의 서비스 컨텍스트가 제공한 호출 창으로 네이티브 상태를 선택한다. Tauri는 명령의 창으로 선택한다. 이벤트, 표면, 오버레이, 입력 모니터, 사이드카 표면 등록은 해당 창에 속한다. 표면·모달 라벨은 창 사이에서 중복되지 않는다. 창을 닫으면 호스트는 입력 모니터를 제거하고, 표면마다 문서 영역과 그림 영역을 닫은 뒤 표면을 닫고, 그 창의 표면이 닫혔음을 [사이드카](sidecars.ko.md)에 알린다. 표면은 main webview를 보유하고 문서 영역은 자기 web content process를 가지므로, 열린 채 남은 표면이나 영역은 창을 닫은 뒤에도 그 webview와 web content process를 남긴다. webview의 네이티브 입력 등록은 webview가 해제될 때 끝난다.

`projectClone {address, target}`는 `git clone --progress -- <address> <target>`을 자식 프로세스로 실행한다. `--progress`가 있어야 git이 출력이 파이프일 때도 진행 줄을 쓴다. 없으면 git은 첫 줄만 쓴다. git이 실행되는 동안 호스트는 git 출력의 각 줄을 호출을 보낸 창에 이벤트 `project-clone {line}`으로 보낸다. 캐리지 리턴이 줄을 끝내므로 git의 진행 갱신 하나가 이벤트 하나가 된다. 호출은 성공하면 대상의 정식 identity를, 실패하면 git의 글을 답한다.

`workspace` 종류 `notices`와 `noticesPut {notices}`는 애플리케이션 설정 디렉터리의 [notice center](notifications.ko.md#알림-센터) 저장소 `notices.json`을 읽고 쓴다. `notices`는 저장된 문서 `{format: 1, notices}`를 돌려주며 파일이 없으면 `null`을 돌려준다. `noticesPut`은 다른 종류와 같은 잠금 아래 목록을 바꾸고 쓴 파일의 바이트 크기를 돌려준다. 둘 다 다른 형식의 파일을 `<path>: notices.json: format must be 1`로 거부하고, `noticesPut`은 목록이 아닌 값을 `notices put requires a list of notices`로 거부한다. 각 entry의 필드와 만료는 page가 맡는다.


## 애플리케이션 주소

웹뷰 안의 애플리케이션 문서는 주소 `soksak://<owner>/<path>`를 가진다. owner `core`는 core의 문서를 가리키고, plugin id는 그 plugin의 파일을 가리킨다([문서 영역](native-surfaces.ko.md#문서-영역)). 같은 scheme은 애플리케이션 밖에서 여는 딥링크에도 쓰며, 수신 경로가 웹뷰 문서 요청과 운영체제 시작 URL을 구분한다.

## 딥링크

딥링크는 애플리케이션 밖에서 열리는 주소 `soksak://<owner>/<command>?<params>`다. owner는 `core` 또는 plugin id다. 선언된 command 이름은 `<owner>.<command>`이며, `<command>`는 owner 뒤의 경로이고, caller `{kind: "outside"}`로 그 owner의 command로 실행된다([exposure](exposure.ko.md), [명령의 caller](exposure.ko.md#명령의-caller)). owner 뒤의 경로는 한 조각이며, 그 안의 `/`는 거부한다. 쿼리의 각 매개변수는 문자열 매개변수 하나다. 이름과 값은 percent 디코딩하며, 쿼리의 `+`는 공백이다. 매개변수는 문자열 객체를 이룬다. `%` 뒤에 16진수 두 자리가 오지 않으면 거부하며, 같은 이름의 매개변수가 되풀이되면 거부한다.

Wails host는 macOS URL 처리기의 프레임워크 이벤트 `ApplicationLaunchedWithUrl`(`pkg/application/application_darwin.go`, `HandleOpenURL`)로 URL을 받는다. Tauri host는 공식 plugin `tauri-plugin-deep-link`(`on_open_url`과 `get_current`)로 URL을 받으며, `soksak` scheme은 번들 `Info.plist`의 `CFBundleURLTypes`에서 등록한다. mygo host는 macOS 메시지 `application:openURLs:`의 listener인 `App.OnOpenURL`로 URL을 받는다. framework adapter가 애플리케이션 실행 전에 이 listener를 추가하므로 애플리케이션을 여는 링크도 도착한다. 각 host는 파싱한 링크를 host가 고른 창의 `command.run`으로 실행한다. 창은 key 창이며, key 창이 없으면 `windows.list` 순서의 첫 창이다. 첫 창이 준비되기 전에 도착한 링크는 보관했다가 첫 창이 준비되면 실행한다. Wails host와 mygo host는 `Host.WindowReady`에서, Tauri host는 `window_ready`에서 보관한 링크를 실행하며, 이것이 창의 첫 준비 알림이다. mygo 창의 workbench는 command를 선언한 뒤 `Host.WindowReady`를 호출한다. 보관한 링크는 도착한 순서대로 실행하고, 첫 창이 준비된 뒤에 도착한 링크는 바로 실행한다. 첫 창이 준비된 뒤 열린 창이 없을 때 도착한 링크는 거부한다.

거부할 때마다 오류 기록 `error host deep link: <url>: <reason>`을 한 번 쓴다. `<url>`은 받은 그대로의 URL이다. 모든 host의 이유는 같다.

| 조건 | 이유 |
| --- | --- |
| URL이 8192자보다 길다 | `URL is longer than 8192 characters` |
| URL을 해석할 수 없다 | `URL does not parse` |
| scheme이 `soksak`이 아니다 | `scheme "<scheme>" is not soksak` |
| owner가 비어 있다 | `owner is missing` |
| command가 비어 있다 | `command is missing` |
| command가 한 조각을 넘는다 | `command has more than one segment` |
| `%` 뒤에 16진수 두 자리가 오지 않는다 | `invalid percent-encoding` |
| 매개변수 이름이 비었다 | `parameter name is empty` |
| 매개변수 이름이 되풀이된다 | `parameter <name> is repeated` |
| 첫 창이 준비된 뒤 열린 창이 없다 | `no window is open` |

Tauri host는 plugin `get_current`로 실행 URL을 읽으며, 그 읽기가 실패하면 `error host deep link: launch URL: <reason>`을 쓴다. 애플리케이션을 연 링크는 Wails host와 같이 첫 창이 준비될 때까지 보관한다.

`command.run`이 거부한 command(페이지나 host가 선언하지 않은 이름을 포함한다)는 `command.run`이 반환한 오류 문구로 같은 형식의 기록을 남기며 거부한다. 성공한 링크는 기록을 남기지 않는다.

## page 시작

window의 main page는 host가 그 window를 위해 page의 요청 때 만드는 시작 문서 `{ workspace, controls, pendingSurfaces, window }`로 시작한다. `workspace`는 `workspace` 호출이 `snapshot`에 돌려주는 스냅샷이고, `controls`는 그 window의 `windowControls` 답, 곧 native 단추 사각형과 title-bar 행이며, `pendingSurfaces`는 image detach가 pending인 surface를 byte 순서로 나열하며([image detach](sidecars.ko.md)), `window`는 그 window의 이름, 곧 `windows.list`가 그 window에 주는 `window`로, page는 이를 레이아웃 작업의 오류에 적는다([레이아웃에 동작하기](cli.ko.md#레이아웃에-동작하기)). window의 이름은 window가 있는 동안 바뀌지 않으므로 문서가 한 번 담고 어떤 요청도 되풀이하지 않는다. window가 전체 화면처럼 title bar를 보이지 않는 동안 행은 0이다. 표준 단추나 content view가 없는 window는 title bar를 가질 수 없으므로 `windowControls`가 실패한다. 요청에 답하는 것이 page의 시작이다: host는 문서를 보내기 전에 window를 not ready로 표시하고, 이전 page에 보낸 요청을 끝내고, window의 열린 layout을 취소하고, 이전 page의 surface document와 image를 닫고, 그 image의 detach를 응답을 기다리지 않고 보내고, 그 surface가 닫혔다고 알리고, 열린 modal을 버리고, 이어서 창의 title bar를 저장된 frame 배율의 첫 행 높이로 정한 뒤(창이 이전 page를 보이면 새 page의 첫 표시와 함께 커밋하는 시작 transaction 안에서) `controls`를 읽는다([제목줄 높이](native-surfaces.ko.md#제목줄-높이)). page의 module graph가 이 문서를 포함하고 page 코드는 graph를 다 불러온 뒤에만 실행되므로, 이 요청은 새 page의 모든 호출보다 앞선다. Wails는 요청이 가리키는 window(`x-wails-window-id`)를 위해 asset server에서 `/start.json`을 제공한다. Tauri는 요청한 webview를 위해 비동기 custom URI scheme handler에서 `soksak://core/start.json`을 제공하고 `Access-Control-Allow-Origin`으로 page origin을 허용한다. WebKit은 main thread에서 handler에 묻고, handler는 자기 thread에서 document를 만들어 다 만들었을 때 답하므로, main thread는 title bar의 start transaction을 기다리지 않는다([main thread](hosts.ko.md#wails-host의-main-thread)). 거부된 `projects.json`이나 `settings.json`은 스냅샷을 실패시키지 않는다([projects](projects.md#settings)). 페이지는 스냅샷이 담은 오류를 보이고 시작한다. workspace 스냅샷이 실패해도 host는 문서로 답한다. title bar를 설정이 없을 때의 높이인 40으로 설정하고, 그 뒤 `controls`를 읽으며, `workspace` 대신 스냅샷 오류를 담은 `{ error, controls, pendingSurfaces, window }`를 보낸다. page는 `controls`로 창 버튼 영역을 비우고, 애플리케이션 로그에 쓰는 오류 표시로 오류를 보이며, 준비를 보고하지 않은 채 시작을 멈춘다. 그래서 창 버튼이 멈춘 page의 첫 행을 덮지 않는다. 다른 시작 단계나 `windowControls`가 실패하면 문서로 답하지 않는다. window를 가리키지 않는 요청은 오류로 실패하고 아무것도 시작하지 않는다. Tauri는 window의 main webview가 아닌 webview의 요청도 거부한다. runtime 파일 `runtime/start.js`는 문서를 default export로 내보낸다. browser runtime은 저장된 workspace를 top-level await로 읽고 `controls: null`, `pendingSurfaces: []`, 그리고 browser tab 하나인 window의 이름 `window: "browser"`를 내보낸다.

main page의 module script는 `head`의 render-blocking script(`blocking="render"`)다. HTML 표준은 `body`가 생기기 전에만 render-blocking 요소를 받아들인다. module은 document를 다 읽은 뒤 실행되어 `environment.json`, `exposure.json`, `/installed-plugins.json`을 JSON module로, 시작 문서를 `runtime/start.js`로 가져오고, 첫 `await` 전에 단추 여백과 행을 적용한 window chrome과 프로젝트 홈이나 window의 project space 카드를 그린다. plugin 내용, native surface, 비동기 읽기는 그 뒤에 이어진다. 그 전에는 document를 그리지 않고, WebKit은 다시 읽기의 이전 page를 새 page가 그릴 때까지 화면에 두므로, 다시 읽기의 첫 frame은 그 완전한 첫 화면이다. main page 다시 읽기는 WebContent process를 유지한다.

WebKit은 window가 화면에 있는 동안에만 web view를 그리고, window가 화면에 올라갈 때 그 그리기를 기다리지 않는다. 그래서 page가 그리기 전에 보인 window는 열리는 동안 빈 window를 보인다. 두 host는 모든 window를 숨긴 채 만들고, 투명하게 한 뒤 화면에 올리고, main webview의 첫 읽기가 성공이든 실패든 끝나고 그 뒤의 presentation update가 끝나면 불투명하게 한다(`sp_window_reveal_after_load`). 첫 화면은 읽기가 끝나기 전에 그려지므로, 시작할 때의 첫 window를 포함해 새 window의 처음 보이는 frame은 그 완전한 첫 화면이고, 읽지 못한 page도 그 실패와 함께 보인다.

debug view는 처음 쓸 때 불러오므로, 시작 문서는 import하지 않고 첫 window는 그 module을 하나도 읽지 않는다. 설정 탭도 처음 쓸 때 같은 방식으로 불러오므로, 첫 window는 그 module도 읽지 않고 처음 `core.settings.open`이 그 module을 불러온다. 한 번도 불러오지 않은 화면은 status를 닫힌 상태로 답하고, 그 첫 command가 화면을 불러온다.

시작 문서가 import하는 첫 module이 시작 오류 handler를 설치한다. page가 첫 화면을 그리기 전에는 `error` event(시작 문서의 module이 불러오지 못하거나 해석하지 못하거나 실행 중 던진 오류)와 `unhandledrejection` event가 `report` host 호출로 `error workbench start: <text> @ <file>:<line>`을 애플리케이션 로그에 쓴다. 같은 문구는 한 번만 쓴다. page는 첫 화면을 그린 뒤 이 handler를 제거(`finishPageStart`)하고, 그 뒤에는 page의 오류 표시([애플리케이션 로그](hosts.ko.md#애플리케이션-로그))가 이어받는다. 그래서 page가 시작하지 못한 창의 오류는 `<config-dir>/logs/application.log`에 남는다.

mygo host에는 main page가 없다. framework adapter는 창의 워크벤치를 만들 때마다 시작 문서 없이 시작 문서의 시작 단계를 실행한 뒤 워크벤치에 시작했다고 알리고(`Shown`), 워크벤치는 host 호출로 시작 상태를 읽는다. 이 단계가 실패하면 그 시작은 실패한 시작 문서가 page의 시작을 끝내듯 끝난다. adapter는 그 이유를 place `workbench start`의 `error` record로 애플리케이션 로그에 쓰고, 워크벤치에 시작했다고 알리지 않는다(`Shown` 대신 `StartFailed`). 워크벤치는 host를 호출하지 않고 그 이유를 오류 notice(`core.toasts`)로 첫 화면에 보이며, 이 첫 화면이 시작 동안 창이 붙잡은 frame을 놓고 새 창을 화면에 올린다. 워크벤치는 창이 ready라고 알리지 않는다. 시작이 도는 동안 창이 닫히면(quit이 마지막 창을 닫을 때처럼) 그 시작은 실패 없이 끝난다. 닫힌 뒤의 시작 단계는 native 창을 건드리지 않고 창이 없다고 답하며(`ErrNoStartWindow`), adapter는 record를 쓰지 않고 닫힌 워크벤치에 아무것도 알리지 않는다.

## page 다시 읽기

`host.window.reload`는 window의 main page를 새 WebContent process에서 다시 읽고, 이전 process는 이전 문서와 함께 끝난다([비공개 native API](../operations/private-native-apis.md)). main page의 page 변경도 같다. 준비된 page는 먼저 대기 중인 저장을 끝낸다(`core.projects.flush`). 그다음 host는 web view를 직접 다시 읽지 않고 그 page에 `page-reload` 이벤트를 보낸다. 다시 읽기가 요청을 멈춘 뒤에 쓴 host 응답은 사라지고 Wails가 이를 오류로 기록하기 때문이다. 이벤트를 보내는 것이 page의 generation을 끝낸다([page 끝](hosts.ko.md#프로세스-생명주기)): 같은 turn 안에 host는 window를 준비되지 않은 상태로 두고, page와 그 window의 surface document로 보낸 요청을 1003으로 끝내고, 새 page가 시작할 때까지 그 document로 가는 이후 요청을 1003으로 거부하고, page가 답하지 않은 닫기 질문에 답한다. 끝은 page가 보낸 각 host 호출의 presented 대기(`waitPresented`)도 1003 `the page is reloading`으로 끝내고, 이벤트 뒤 새 page가 시작하기 전에 host에 도착한 presented 호출도 곧바로 같은 방식으로 끝난다. 끝난 page의 화면은 그 호출을 위해 표시되지 않고, page는 그 호출이 답을 받은 뒤에야 다시 읽기 때문이다. page process의 끝은 그런 대기를 1003 `the page process ended`로 끝내고, 새 page의 시작은 그 앞 page의 호출들의 presented 대기를 1003 `a new page started`로 끝낸다. endpoint 요청의 presented 대기(`host.window.presented`)는 page의 호출이 아니다. page의 끝은 그것을 두며, 그것은 다시 읽기를 지나 새 page의 화면을 기다린다. page는 이벤트 뒤에 host 호출을 보내지 않는다: 이벤트 뒤에 하는 호출은 곧바로 오류 `host call <name>: the page is reloading`으로 거부되어 host에 도달하지 않고, 거부된 호출로 기록된다. page는 이벤트 전에 보낸 호출이 모두 답을 받으면 스스로 다시 읽는다. 그 호출 가운데 이 page의 답이나 이 page의 화면을 기다리는 것은 없다. page의 끝이 page를 기다리던 요청에 모두 답하고 그 호출의 presented 대기를 모두 끝냈기 때문이다. 준비를 알리지 않은 page에는 `page-reload` listener가 없을 수 있으므로 host가 직접 다시 읽는다. 명령은 새 page가 준비를 알린 뒤 끝난다. 한도는 없다. page가 기다리는 각 host 호출은 자기 이벤트로 끝나고, 다시 읽기는 다음 가운데 먼저 오는 것으로 끝난다: 새 page의 준비; 새 page 시작의 실패(1003 `the reloaded page did not start: <reason>`로 실패하며, host가 시작 문서에 답하지 못했거나 workspace snapshot의 오류로 답한 경우이고, 그 뒤 page는 준비를 알리지 않는다); 창 닫힘(1003 `the window closed before the reloaded page reported ready; running host calls: <calls>`로 실패); 그 준비 전의 page process 끝(1003 `the page process ended before the reloaded page reported ready; running host calls: <calls>`로 실패). `<calls>`는 그 window에서 아직 돌아오지 않은 host 호출을 시작 순서로 각각 `<name> <seconds>s`로 적거나 `none`이다. 다시 읽기는 그 호출을 기다리므로 오류가 무엇을 기다렸는지 밝힌다. 다시 읽기 전에 온 page process의 끝은 다시 읽기를 끝내지 않는다. 다시 읽기는 새 page를 시작하며, page process가 끝난 window는 그렇게 회복된다. 끝난 다시 읽기는 자기 대기를 지우므로, 이후 window의 준비는 끝난 다시 읽기에 답하지 않는다.

page는 이 경로로만 reload한다. page의 generation은 host만 끝낼 수 있고, page가 스스로 시작한 reload는 그 끝만 답하는 call을 기다리기 때문이다. plugin 변경(`core.plugins.apply`, `plugins-changed`, `starter-installed`)을 적용하는 page는 그 operation과 함께 host 호출 `pageReload {cause}`를 보낸다. host는 다른 cause를 `request.cause must be one of core.plugins.apply, plugins-changed, starter-installed, not <cause>`로 거부하고, 호출에 바로 답하고, 그 cause로 `host.window.reload`의 reload를 실행한다. page가 호출 전에 project를 저장했으므로 `core.projects.flush`는 하지 않는다. 그 reload의 실패는 받을 caller가 없으므로 host가 application log에 `error: page reload: <text>`로 쓴다. `page-reload` 이벤트는 `{cause}`를 담는다. endpoint command에서는 `host.window.reload`, 그 밖에는 `pageReload`의 operation이다.

reload는 window의 모든 view를 caller `documents-reloaded`로 끝내고 다음 page는 그 이유를 알 수 없으므로, 각 reload는 원인을 기록한다. page는 `page-reload` 이벤트의 `cause`와 함께 `workbench.page.reload`를 쓰고 원인 없는 이벤트를 거부한다. host는 page가 시작할 때마다 `host.page.started`를 쓴다. `cause`는 ready가 아닌 page의 workbench를 host가 시작했으면 `host.window.reload`, 그 밖에는 `page`이고, 그 시작이 끝내는 view 수를 함께 적는다.

## host 호출

Wails page runtime은 document별로 framework module을 한 번 lazy import하고 bound call과 listener 등록이 그 import promise를 공유한다. 기존 native bridge를 통한 호출은 framework import를 요청하지 않는다. 모든 framework consumer는 같은 import 실패를 받으며 runtime은 실패한 import를 재시도하거나 다른 transport로 대체하지 않는다. Promise 재사용은 module 평가 후 module-loader 진입을 반복하지 않게 한다.

두 애플리케이션에서 main page는 모든 host 호출을 하나의 호출 경로(`packages/workbench/host-calls.js`)로 보낸다. JSON은 NaN, Infinity, -Infinity를 `null`로 쓰고, host는 숫자 field의 `null`을 page가 가졌던 수를 밝히지 않고 거부하므로, page는 인자에 그런 수가 든 호출을 보내기 전에 거부한다. 호출은 `TypeError`로 실패하며 message는 `host call <name>: <path> is <value>, which JSON sends as null`이다. `<path>`는 field를 가리키거나(예: `surfaces[0].y`) 인자 자체가 그 수이면 `the argument`다.

각 host는 host 호출과 surface 페이지가 page runtime으로 보내는 호출의 모든 인자를 호출이 실행되기 전에 자기 인자 decoder로 해석한다. framework 자체의 인자 해석은 인자를 raw JSON으로 받아 아무것도 거부하지 않으므로, 두 host는 같은 인자를 같은 문장으로 거부한다. field는 선언이 그렇게 말할 때 선택 사항이다: Tauri host에서는 `Option` field나 `#[serde(default)]` field, Wails host에서는 pointer field나 `json` tag에 `omitempty`가 있는 field다. 값이 `null`인 field는 빠진 field로 보므로, 선택 field는 빠지거나 `null`일 수 있다. decoder는 인자를 `argument <path> <problem>` message로 거부한다:

- `<path> is missing`: 선택 사항이 아닌 field가 빠졌거나 `null`이다. view message의 JSON 값 field인 view reply의 `result`, view event의 `data`, view request의 `params`는 예외로, 그 `null`은 값이며 보존된다([view 표면](native-surfaces.ko.md#view-표면)).
- `<path> must be <expected>, not <actual>`: 값이 다른 JSON 형식이다. `<expected>`와 `<actual>`은 `null`, `a boolean`, `a number`, `a string`, `an array`, `an object` 중 하나다.
- `<path> must be an integer from <min> to <max>`: 정수 field의 수가 그 field 범위의 정수가 아니다.
- `<path> must be an array of <n> items`: 고정 길이 배열의 길이가 다르다.

`<path>`는 인자 이름으로 시작하고 `.<field>`와 `[<index>]`를 붙인다. 예: `request.rect.h`, `request.surfaces[0].x`. runtime adapter가 보내지 않은 인자는 `null`이다. 인자 형식이 선언하지 않은 field는 무시한다. 두 인자는 두 host에서 형식이 다르다: Tauri runtime adapter는 host가 page의 key 순서를 그대로 중계하도록 exposure 응답과 상태 변경 값을 JSON 텍스트로 보내며([exposure](exposure.ko.md)), Tauri host는 인자를 해석한 뒤 그 텍스트를 검사한다. 값이 빠졌거나 `null`인 상태 변경은 두 host에서 상태를 `null`로 바꾼다.

실패한 image 영역 호출은 호출을 밝힌다: 인자 해석 뒤 `imageAttach`, `imageFocus`, `imageCaret`, `imageText`, `imageDetach`의 실패는 두 host에서, 그리고 main page와 surface page 경로 모두에서 `<call>: <reason>`이다. 예: `imageDetach: image "view" is not attached`.

## event listener

Tauri page runtime(`apps/tauriv2/runtime`)은 webview마다 각 event의 native listener를 하나만 등록하고 page의 listener들이 그것을 함께 쓴다. listener가 끝나면, 예를 들어 tab이 닫혀 그 surface의 listener들이 끝나면, 그 listener는 자기 event의 listener 목록에서만 빠지고 native listener는 그대로 남는다. Tauri는 native listener의 callback을 page에서 곧바로 지우고, host 쪽 listener는 host가 unlisten 명령에 답할 때에야 지운다. 그래서 그 사이에 host가 보내는 event, 예를 들어 닫힌 surface의 document region이 보내는 마지막 상태는 callback을 찾지 못하고, Tauri는 page의 console에 `[TAURI] Couldn't find callback id <id>`를 쓴다. main page는 이것을 `workbench.console.warn`으로 기록한다. page의 native listener는 page가 내려갈 때(`pagehide`) 끝나므로, 다시 읽은 page는 자기 listener만 가진다. 예외를 던진 listener는 같은 event의 다른 listener를 멈추지 않고, 그 실패는 page의 error event에 전달된다.

## macOS 구현

Wails는 앱이 생성한 추가 `WKWebView`, Tauri는 자식 웹뷰 API를 사용한다. 두 호스트 모두 해당 프로젝트 `NSWindow` 안에 뷰를 배치한다. 설정과 메뉴는 추가 OS 창을 생성하지 않는다. 현재 표면·배경 변경으로 프레임워크 의존성을 변경하지 않았다.

공통 AppKit 코드가 창 제목줄, 입력 대상 선택, 표면 배치 트랜잭션, 창 크기 변경 애니메이션을 처리한다. 두 호스트는 첫 창을 만들기 전에 `NSWindowResizeTime`을 0.001로 등록해 확대와 애니메이션 크기 변경이 화면 갱신 한 번 안에 끝나게 한다. 창 프레임과 웹 내용은 따로 표시되므로 애니메이션이 길면 그동안 이전 내용이 보인다. 사용자가 직접 설정한 값이 있으면 그 값을 쓴다. 입력 코드는 히트 테스트와 `_setIgnoresMouseMoveEvents:`로 보이는 웹뷰만 포인터 추적을 수신하게 한다. 지연된 커서 응답 처리는 변경하지 않는다. 표면 표시는 메인 문서와 표시 중인 앱 문서들의 `_doAfterNextPresentationUpdate:`가 완료된 뒤 레이어 트랜잭션을 커밋한다. 표시 상태 대기는 창의 열린 트랜잭션이 커밋되기를 기다리고, 이어서 그 표시 갱신을 기다린 뒤 화면의 `CADisplayLink`에서 다음 갱신 시각을 읽는다. 외부 문서의 렌더링을 기다리지 않으며 UI 스레드를 차단하지 않는다. 설정과 메뉴는 투명 배경을, 일반 표면은 불투명 렌더링을 사용한다. 공통 CSS가 모달 배경과 블러를 정의한다.

Wails는 저장된 창 좌표를 적용하기 전에 초기 웹뷰 크기 보정을 완료한다. 이후 프레임 크기와 위치의 조회·설정 함수는 같은 좌표 기준을 사용한다.

창 버튼 컨테이너는 녹화 중 AppKit이 버튼의 부모를 변경하면 버튼을 다시 배치한다. 위치 조회는 좌표만 읽는다. 전체화면 전환 중에는 버튼을 표준 타이틀바 컨테이너로 일시 복원한다.

Windows와 Linux의 네이티브 호스트 동작은 검증하지 않았다. Windows에서 두 호스트는 디렉터리 식별만 구현하며 애플리케이션 시작이 실패한다. [네이티브 호스트](hosts.ko.md#windows-상태)가 이 상태를 설명한다. Linux 구현은 없다. [기능 상태](../features.ko.md)는 검증과 배포를 구분해 기록한다.
