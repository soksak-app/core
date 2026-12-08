# 외부 창 사이드바

[English](external-sidebars.md)

## 선언과 선택

창의 변은 `left`, `right`, `top`, `bottom`이다. 플러그인은 `sidebars.window` 객체에서 네 변 가운데 어느 것이든 알려진 로컬 세트 ID로 지정할 수 있다. 알 수 없는 변, 객체가 아닌 매핑, 없는 세트는 거부한다. 카드 변 선언은 독립적으로 유지한다. 플러그인 선택은 `{place: "window-<side>", plugin, set}`로 정규화한다. 일반 선택은 `{place: "<side>", plugin: null, set}`이다. 덮어쓴 선언도 포함해 모든 선언을 검증한다. 명시적 환경 목록은 기본값을 대체하고, 저장된 목록은 유효 목록을 대체한다.

창의 외부 사이드바는 각 변에 최대 하나이며, 카드 ID는 그 변의 이름이다. 플러그인 설정은 이 같은 고정 사이드바의 내용을 덮어쓰며, 다른 사이드바를 만들지 않는다. 포커스된 내용 카드의 활성 플러그인에 선언된 오버라이드가 있으면 그것을 쓰고, 없으면 일반 변 선택을 쓴다. 이는 정상적인 선택 우선순위이며 오류 복구가 아니다. 잘못되었거나 없는 세트 참조는 다른 세트를 고르지 않고 거부한다. 변에 선택이 있지만 일치하는 오버라이드도 일반 세트도 없으면 고정 사이드바를 유지하고 내용을 비운다. 비활성 플러그인의 출력은 추가 사이드바로 표시하지 않는다. 섹션 탭은 선택된 세트 안에 있다.

네 변의 이름은 예약된 카드 ID다. 변 이름이 가리키는 `environment.json` `workspace.grid`의 카드는 `tabs`를 선언하지 않으며, 변 이름이 가리키는 저장 카드는 data가 없다. 둘 중 어느 경우든 카드 이름을 밝힌 오류로 거부한다.

`core.settings.link`는 알려진 세트 또는 `off`를 받는다. 플러그인 링크를 제거하면 오버라이드가 없어져 일반 선택이 드러나고, 일반 링크를 제거하면 일반 내용 선택이 없어진다. 이 링크에 `inherit`를 쓰면 거부한다. 기존 카드 내부 네 변의 독립 선택기는 유지한다. 옛 플러그인 변 링크(플러그인을 지정하는 변 place), null 세트, 레일 링크, 폐기된 `cardSidebar` 위치 설정은 거부한다. 별칭이나 마이그레이션은 추가하지 않는다.

## 고정 배치와 저장

변은 표시 스위치(변 이름의 설정: `left`, `right`, `top`, `bottom`)가 켜져 있고 그 변의 선택(일반 링크 또는 플러그인 창 링크)이 있는 동안 창 사이드바를 가진다. 창 사이드바는 plane의 고정 카드다. 축은 `left`와 `right`가 `x`, `top`과 `bottom`이 `y`다. 사이드바는 자기 변의 plane 경계에 서며, 자기 축으로 slot 하나의 두께를 가지고, 다른 축으로는 순서가 허용하는 만큼 뻗는다.

설정 `sidebarOrder`는 사이드바가 plane의 공간을 차지하는 순서로 네 변을 나열한다. 사이드바가 있는 첫 변의 사이드바는 자기 변을 따라 plane 전체에 걸친다. 그 뒤의 사이드바는 다른 축으로 그 축의 앞선 변 사이드바 사이에서만 뻗는다. `top`이 처음이면 위 사이드바가 폭 전체를 쓰고, 왼쪽과 오른쪽 사이드바는 그 아래에 선다. `left`가 처음이고 `top`이 둘째이면 위 사이드바는 왼쪽 사이드바의 오른쪽에서 시작한다. 한 축의 두 변은 만나지 않는다. 따라서 순서에서 다른 축의 변이 두 변 사이에 있지 않으면, 둘의 상대 순서는 그려지는 결과를 바꾸지 않는다.

Workbench는 사이드바를 순서의 역순으로 배치한다. 각 사이드바는 자기 변의 경계선(`left`와 `top`은 선 0, `right`와 `bottom`은 마지막 선)에 자기 축으로 `insertAt`하고, 저장된 크기와 함께 고정한다. 그래서 마지막 삽입인 첫 변의 사이드바가 plane을 가로질러 뻗는다. Plane은 모든 카드를 레이아웃 최소 크기 위에 둔 채 저장된 크기를 담지 못할 수 있다. 그런 사이드바는 저장된 크기보다 작은 px 정수 가운데 자기 경계선 삽입이 담을 수 있는 가장 큰 크기로 서며, 그 크기는 선언된 사이드바 최소 폭 `sidebarMinWidth`([배치 값](settings.ko.md#배치-값))보다 작지 않다. 레이아웃은 삽입한 카드를 그 크기보다 작게 그려 다른 카드를 최소 크기에 두므로, 삽입은 plane이 사이드바를 그 크기로 그릴 때만 그 크기를 담는다. 탐색은 1 px 단위로 나아가고, 기록은 그 크기를 따른다. 그 최소 폭 이상의 어떤 크기도 담지 못하는 변은 건너뛰고 다른 변은 그대로 선다. 배치는 `the plane holds no window sidebar of <sides> at <sidebarMinWidth> px or more`로 거부되며, `<sides>`는 건너뛴 변들을 순서대로 `, `로 이은 것이다. 같은 plane 상태가 이미 거부한 배치는 다시 시도하지 않는다. 사이드바를 가진 변이나 그 배치가 순서가 주는 것과 다르면, workbench는 모든 창 사이드바를 withdraw한다. 그러면 그 cut의 다른 kid가 비율에 따라 그 자리를 받는다([add and remove](../../packages/soksak/docs/layout.ko.md#add-and-remove)). 그런 다음 workbench는 다시 배치한다. 창 사이드바가 없는 plane에서 다시 배치하므로, 한 순서는 앞선 배치와 상관없이 같은 배치가 된다. 다른 창 사이드바를 제외하면 레이아웃의 마지막 카드가 되어 withdraw가 아직 거부하는 사이드바는, 다른 창 사이드바가 떠난 뒤에 떠난다. 어느 것도 떠날 수 없으면 배치는 그것들과 각 거부를 밝히는 오류로 거부된다. 포커스와 활성 탭 변경은 내용과 연결 대상만 고르며, 사이드바를 삽입, 이동, 크기 조정, 중복 생성하지 않는다. 표시 스위치는 그 사이드바를 숨기고 선택, 크기, 섹션 surface를 보존한다. 스위치가 꺼져 있는 동안 섹션 surface는 숨겨진 채 남는다([섹션](plugins.ko.md#섹션)). 전체 화면은 다른 카드를 잠시 숨기며, 복원할 때는 [전체 화면 계약](example-model.ko.md#카드-전체-화면)에 따라 그 레이아웃을 돌려준다.

크기는 `windowSidebars`에 변을 키로 저장한다. `left`와 `right`는 `{width}`를, `top`과 `bottom`은 `{height}`를 가진다. 크기는 유한한 양수다. 다른 축의 member나 다른 member를 가진 변의 레코드, 그리고 알 수 없는 변의 레코드는 그 변을 밝히는 오류로 거부한다. 저장 레이아웃을 읽는 쪽이 파일을 밝힌다. 플러그인 소유자는 저장하지 않는다. 오버라이드 컨텍스트는 현재 포커스된 카드와 활성 탭에서 얻는다. 저장 소유자 필드, 플러그인별 사이드바 ID, 옛 레일 카드, 레일 너비, 위치 데이터는 명시적으로 거부한다. 사이드바를 지우고 다시 배치해도 변의 크기는 유지한다. 옛 저장 레이아웃을 정상처럼 보이는 새 레이아웃으로 변환하지 않는다.

저장된 크기가 없는 사이드바는 자기 축에서 설정 `sidebarWidth`의 크기로 시작한다. 저장된 tree에 있는 side의 카드처럼 px 크기와 저장된 크기가 모두 없는 plane의 창 사이드바 카드도 plane의 fraction이 그리는 크기가 아니라 `sidebarWidth`를 쓴다. 그 크기는 plane의 것이며 plane과 함께 바뀌므로, 사이드바에는 지킬 자기 크기가 없다. 새 스페이스의 사이드바는 `environment.json` `workspace.grid`에 있는 자기 카드의 `width`(왼쪽과 오른쪽) 또는 `height`(위와 아래)를 쓴다.

## 창 plane

창의 plane은 창에서 stage와 프로젝트 column을 뺀 영역이다. Stage는 plane의 각 변에 테두리 `BorderWidth`를 포함해 `Gap`을 차지하고, seam에서는 `BorderWidth`를 차지한다(`stageInset`, `packages/workbench-mygo/src/cards.go`). 왼쪽이나 오른쪽의 프로젝트 column(`packages/workbench-mygo/src/chrome.go:140-156`)과 아래의 프로젝트 행(`packages/workbench-mygo/src/chrome.go:160-165`)은 stage 전에 창에서 빠진다(`packages/workbench-mygo/src/components_work.go:14-24`). 저장된 크기가 없는 창 사이드바는 `sidebarWidth`의 plane 카드다(`packages/workbench-mygo/src/layout/sidebars.go:618-621`). 한 줄의 두 카드는 `Gap`의 corridor로 떨어진다(`packages/workbench-mygo/src/layout/lay.go:41-43`, `packages/workbench-mygo/src/layout/lay.go:177`).

왼쪽과 오른쪽 창 사이드바 사이의 내용 카드 한 줄에서 창은 다음과 같다.

    window = content + 2 × sidebarWidth + 3 × Gap + 2 × BorderWidth

`3 × Gap`은 stage(전체 `Gap` 하나, 각 변에 절반)와 각 창 사이드바와 내용 사이의 corridor 하나다.

세 kid를 가진 cut의 폭이 `C`일 때 몫 `s`의 카드는 `s × (C − 2 × Gap)`로 그린다. kid 사이의 corridor 두 개를 먼저 뺀다(`packages/workbench-mygo/src/layout/lay.go:177`). 최소 폭 `M`을 지키는 조건은 `s × (C − 2 × Gap) ≥ M`이다. Thin 창은 cut의 가장 얇은 카드가 `M`을 지키면서 왼쪽 창 사이드바를 놓을 수 있는 가장 작은 창이다. 그 폭은 다음과 같다.

    window = ceil(M / s) + 5 × Gap + sidebarWidth + 2 × BorderWidth + sidebarMinWidth

다섯 gap은 stage(하나), 두 창 사이드바의 corridor(둘), cut의 세 kid 사이 corridor(둘)다. `sidebarWidth`는 오른쪽 창 사이드바가 서는 폭이고, `sidebarMinWidth`는 왼쪽 창 사이드바가 서는 가장 작은 폭이다([배치 값](settings.ko.md#배치-값)). 선언된 값으로 예를 들면 `M = 127`, `s = 0.12`, `Gap = 12`, `sidebarWidth = 190`, `BorderWidth = 1`, `sidebarMinWidth = 120`일 때 `ceil(127 / 0.12) = 1059`이고 `1059 + 60 + 190 + 2 + 120 = 1431`이다. 1430 point 창은 왼쪽 창 사이드바를 거부하고, 1431 point 창은 120 point로 놓는다.

## 창 도구

창의 제목줄 행은 창 앞에 있는 화면에 적용되는 도구만 보인다. 화면은 작업 화면, 설정 탭([설정](settings.ko.md)), 프로젝트 홈([프로젝트 홈](projects.ko.md#프로젝트-홈))이다.

| 앞에 있는 화면 | 도구, 왼쪽부터 |
| --- | --- |
| 작업 화면 | 네 변의 스위치, 구분선, 설정 버튼, 종 |
| 설정 탭 | 종 |
| 프로젝트 홈 | 설정 버튼, 종 |

SOKSAK 로고는 모든 화면에서 제목줄의 첫 element `core.chrome.projects`다. 로고는 `core.projects.browse`를 실행한다. 이 명령은 창에 프로젝트 홈을 보여 주며 현재 작업을 유지한다. 종을 뺀 이 줄에는 다른 element가 없다. 카드 자동 정렬 버튼, 라이트·다크 모드 스위치, 플러그인 업데이트 컨트롤은 이 줄에 없다.

설정 버튼은 element `core.chrome.settings`다. 이 버튼은 `core.settings.open`을 실행하며, 툴팁은 설정 열기다. 화면마다 설정 입구가 하나이므로, 설정 탭이 앞에 있으면 설정 버튼이 없다.

작업 화면의 제목줄에는 변마다 스위치 하나가 있으며, 고정된 순서 `left`, `right`, `top`, `bottom`으로 놓인다. Element는 `core.chrome.left`, `core.chrome.right`, `core.chrome.top`, `core.chrome.bottom`이고, 아이콘은 `panel-left`, `panel-right`, `panel-top`, `panel-bottom`이며, 툴팁은 왼쪽 사이드바 보이기, 오른쪽 사이드바 보이기, 위 사이드바 보이기, 아래 사이드바 보이기다. 스위치는 변의 적용 값을 보여 주며, 그 적용 값이 나온 범위로 `core.settings.change {key: <side>, value: <적용 값의 반대>, scope}`를 실행한다. 범위는 선택한 프로젝트가 그 변을 덮어쓰면 `project`, 아니면 `common`이다. 그러므로 누르면 스위치가 보여 주는 값만 바뀌고 프로젝트 값은 추가되지 않는다([컨트롤의 범위](settings.ko.md#컨트롤의-범위)). 적용 값이 참이면 스위치는 눌린 상태로 보인다. 누르면 그 차례에 값을 적용한다. 누른 뒤 첫 프레임은 바뀐 사이드바로 plane을 그리고 섹션 surface를 배치한다. 이 프레임과 배치는 뒤따르는 설정 쓰기를 기다리지 않는다. 명령은 host가 설정을 쓴 뒤에 응답한다.

변마다 작업 화면의 단축키가 하나씩 있으며, `core.sidebar.toggle {side: <side>}`를 실행한다. `cmd+b`는 `left`, `opt+cmd+b`는 `right`, `shift+cmd+j`는 `top`, `cmd+j`는 `bottom`이다([키보드 단축키](exposure.ko.md#키보드-단축키)). 명령은 그 변의 적용 값을 반대로 바꾸고, 그 변의 스위치와 같은 범위로 쓴다. 그러므로 단축키와 스위치 누름은 같은 값을 바꾼다. 명령은 프로젝트 홈에서 거부하며, `left`, `right`, `top`, `bottom`이 아닌 변은 매개변수 스키마가 거부한다. 텍스트 입력에 포커스가 있으면 변 단축키는 실행되지 않는다. 페이지나 플러그인 뷰의 텍스트 입력은 키를 글자로 받으며, 플러그인 뷰는 자기 텍스트 입력이 처리하는 키를 넘기지 않는다([텍스트 입력 키](exposure.ko.md#키보드-단축키)).

종은 element `core.chrome.notices`이며 모든 화면에서 제목줄의 마지막 element다. `core.notices.toggle`을 실행한다([종](notifications.ko.md#종)). 창 도구가 선언하는 element와 명령은 다음과 같다. Element는 `core.chrome.projects`, `core.chrome.settings`, `core.chrome.notices`, `core.chrome.left`, `core.chrome.right`, `core.chrome.top`, `core.chrome.bottom`, `core.sidebar.fold`, `core.sidebar.edge`이고, 명령은 `core.settings.open`, `core.settings.change`, `core.sidebar.toggle`, `core.projects.browse`, `core.notices.toggle`이다.

## 상태줄

메인 창은 작업 화면, 설정 탭 또는 프로젝트 홈이 앞에 있는 동안 아래 가장자리에 상태줄이 있다. 프로젝트 홈에도 상태줄이 아래 가장자리에 있으며 글꼴과 높이 토큰은 같다. 작업 화면의 상태줄은 element `core.statusbar`, 프로젝트 홈의 상태줄은 element `core.home.status`이며, 각 항목의 element를 담는다. 상태줄의 글꼴은 선언된 상태줄 글꼴로 11px 고정폭 `ui-mono-font`(chrome `statusbar-text`)이며, `docs/design/settings-projects-plugins.html`의 `.sbar`가 고정 11px 고정폭 글자를 쓰므로 글자 크기 설정을 따르지 않는다. 상태줄은 왼쪽부터 `프로젝트 n · 열림 n`을 보인다. 첫 수는 창의 목록에 든 프로젝트 수이고, 둘째 수는 창이 열어 둔 프로젝트 수로 줄의 `열림` 표지와 같다(element `core.home.status.projects`와 `core.home.status.open`, 상태 `core.home`의 필드 `projects`와 `open`에서). `플러그인 a/b`는 a가 켜진 플러그인, b가 설치된 플러그인 수다(element `core.home.status.plugins`, 필드 `plugins`에서). 버튼 `← 작업 화면으로`(element `core.home.status.back`)는 `core.home.back`을 실행해 창의 작업 화면을 되돌리며, 창에 되돌아갈 작업 화면이 있을 때만 보인다. 오른쪽의 버튼 `+ 새 창`(element `core.home.status.new`)은 `core.window.new`를 실행한다. 상태줄은 왼쪽부터 항목 홈(element `core.statusbar.home`, `core.home.show`를 실행해 창에 프로젝트 홈을 보인다), 창의 프로젝트 이름(element `core.statusbar.project`, 상태 `core.project`에서), `카드 n` 형식의 그리드 카드 수(element `core.statusbar.cards`, 상태 `core.grid`에서. 네 변 이름은 카드가 아니므로 뺀다), `·`로 나눈 창의 테마와 모드(element `core.statusbar.theme`, 설정 `theme`과 `mode`에서), 오른쪽의 단축키 안내를 보인다. 안내는 platform의 key text로 쓴 `core.settings.open`의 키와 ` 설정`이며([exposure](exposure.ko.md#키보드-단축키)), macOS에서 `⌘, 설정`, Linux와 Windows에서 `Ctrl+, 설정`이고, 그 키가 빈 동안에는 안내가 없다. 단축키 안내는 요소가 아니라 글자이며, 화면마다 설정 입구가 하나이기 때문이다([설정](settings.ko.md#열기와-닫기)). 상태줄은 그릴 때 값을 읽고, 높이는 토큰 `statusbar-h`다.

### 레이어 아이콘

상태줄은 오른쪽 끝에 `core.layers`가 나열하는 보이는 space의 layer마다layer의 tab이 어느 plugin의 것이든 아이콘 하나를 그리고, 나머지는 접는다. core는 선언된 data로만 정하며 plugin 이름으로 정하지 않는다.

- **아이콘.** layer의 아이콘은 그 tab의 key를 가진 element `core.status.layer`다. tab의 plugin이 선언한 아이콘, tab의 제목, activity의 점, 작은 글을 반경 `status-layer-radius`의 상자에 그린다. 점은 activity의 색이다([그리기](activity.ko.md#그리기)). `attention`은 `focus`, `running`은 `rail`, `failed`는 `fail`, `idle`은 `muted`이며, unload된 tab처럼 activity가 없는 tab은 채우지 않은 `muted` 고리다. 작은 글은 `muted`로 `attention`이면 `확인 필요`, 아니면 tab의 note([note](activity.ko.md#note))이고 없으면 없다. 보이는 layer의 아이콘은 `acc-soft` 배경을 가진다. 아이콘의 title은 tab의 제목이다.
- **펼침과 접힘.** activity가 `attention`, `running`, `failed`인 layer와 보이는 모든 layer는 자기 아이콘을 가진다. 그 밖의 layer, 곧 유휴이거나 activity가 없으면서 숨은 layer는 상태줄 오른쪽 끝의 chip `대기 N` 하나(element `core.status.layers.idle`)로 접히며, N이 0이면 chip이 없다.
- **우선순위.** 아이콘은 우선순위 순으로 놓인다. `core.layers` 순서의 `attention` layer, 그다음 보이는 layer, 그다음 `running` layer(가장 늦게 `running`이 된 것이 먼저), 그다음 `core.layers` 순서의 `failed` layer다. workbench는 각 `running` 변화를 받은 순서로 running layer를 정렬한다.
- **넘침.** 아이콘과 chip은 상태줄의 다른 항목이 남긴 자리를 `status-layer-gap` 간격으로 쓰며, 아래 각 단계는 들어맞지 않는 동안에만 진행한다. layer, 그 activity, note, 제목, 창의 너비가 바뀔 때마다 다시 잰다.
  1. `attention`도 아니고 보이지도 않는 각 아이콘의 제목은 `status-layer-title-short`에서 말줄임으로 끝나고 작은 글을 버린다. 그다음 낮은 우선순위부터 그런 아이콘은 제목을 버리고 plugin 아이콘과 점만 남긴다.
  2. 낮은 우선순위부터 그런 아이콘이 `대기 N` 앞의 chip `진행 +N`(element `core.status.layers.more`) 하나로 접힌다. `attention` 아이콘과 보이는 아이콘은 펼친 채로 남는다.
  3. 그것조차 들어맞지 않으면 모든 아이콘이 chip `확인 A · 진행 +B`(element `core.status.layers.more`) 하나로 접힌다. A는 `attention` layer의 수, B는 나머지의 수이며, A가 0이면 `진행 +B`다. A가 0보다 큰 동안 chip은 `warn` 테두리를 가진다.
- **누름.** 아이콘을 누르면 숨은 layer는 `core.layer.show {tab}`, 보이는 layer는 `core.layer.hide {tab}`을 실행한다. chip을 누르면 상태줄 위에 그 목록(element `core.status.layers.list`)이 열리고, 다시 누르거나 Escape를 누르거나 바깥을 누르면 닫힌다. `대기 N`의 목록은 캡션 `대기 N · 누르면 그 레이어가 열려요`를 가지며 행을 방별로 묶는다. 방은 layer의 `home` 카드를 품은 가장 바깥 group card의 이름이고, `core.layers`에 처음 나온 순서를 따르며, `home`이 어느 group card에도 없거나 `null`인 layer는 이름 없이 마지막에 온다. `진행 +N`의 목록은 접힌 layer를 우선순위 순으로 담는다. 행은 그 tab의 key를 가진 element `core.status.layers.row`로 plugin 아이콘, 제목, 점을 가지며, 누르면 `core.layer.show {tab}`을 실행하고 목록을 닫는다.
- **Case.** `docs/spec/cases/status-layers.json`은 space의 layer와 각 아이콘의 각 형태와 각 chip의 너비에 대해 너비마다의 아이콘, chip, 목록을 적는다. `packages/workbench/status-layers.js`, `packages/workbench-mygo/src/status_layers.go`, `packages/workbench-gpuikit/src/status_layers.rs`가 이것을 실행한다.

이유. 방은 그 owner가 가진 group이다. group의 owner가 기록되기 전까지는 `home` 카드를 품은 가장 바깥 group card가 그것을 대신하고, group이 owner를 기록하면 묶음은 owner를 따른다. note는 plugin이 선언한 data이므로, core가 방을 알지 않고도 방은 자기 단계와 역할을 보인다.

## 사이드바 머리와 가장자리

그려진 각 창 사이드바의 머리는 사이드바의 맨 위 줄인 element `core.sidebar.head`이며, 사이드바는 세트 아래에서 끝난다. 머리는 왼쪽부터 자기 변이 배치 순서에서 차지하는 위치(`sidebarOrder`에서 1부터 센 변의 번호, 머리의 첫 항목인 순서 배지가 텍스트로 가진다: 글자색 `fg`를 `acc-soft` 배경 위에 두고, 최소 `order-badge-min` 크기의 상자에 여백 `order-badge-pad`와 반경 `order-badge-radius`를 주며, 고정폭 글꼴로 기본 글자 크기의 `order-badge-at-base` 배율 크기와 굵기 `order-badge-weight`로 그린다), 보이는 세트의 이름(고정폭 글꼴 `sidebar-head-font`로 기본 글자 크기의 `sidebar-head-at-base` 배율 크기, 굵기 `sidebar-head-weight`, 글자색 `fg2`), 그 세트의 배치 배지 `탭` 또는 `목록`(기본 글자 크기의 `sidebar-head-desc-at-base` 배율 크기, 글자색 `fg3`, 이름과 같은 글꼴과 굵기), 오른쪽의 × 버튼을 보인다. 세트가 없으면 변 이름(왼쪽, 오른쪽, 위, 아래)을 보이고 배지는 없다. 포인터가 사이드바 위에 있거나 사이드바에 포커스가 있으면 × 버튼이 보인다. 이 버튼은 element `core.sidebar.fold`이며, 변의 적용 값이 나온 범위로 `core.settings.change {key: <side>, value: false, scope}`를 실행한다. 창 사이드바는 세트를 내용으로 보이는 평면의 카드이므로, 머리 줄은 카드의 머리다. 높이는 모든 카드 머리의 높이인 `head-h`이고 아래 여백이 없으며, 항목 사이 간격은 `sidebar-head-gap`이다. `.sb-h`에 테두리가 없으므로 머리는 아래에 선을 그리지 않는다. 세트는 그 여백 아래에서 시작한다.

설정된 선택이 있는 변이 꺼져 있으면, 포인터가 내용 영역 위에 있을 때 버튼을 보인다. 버튼은 plus 아이콘과 변의 이름이며, 왼쪽과 오른쪽 변의 버튼은 이름의 글자를 한 줄에 하나씩 세로로 쌓고(`vertical-rl`), 위와 아래 변의 버튼은 가로로 읽는다. 가장자리 띠는 너비 22pt이고 변에서 2pt 떨어지며, 각 끝은 무대 길이의 30%만큼 짧다(크롬 측정값 `sidebar-edge-w`, `sidebar-edge-inset`, `sidebar-edge-offset`). 레이블은 fg3이고, 포인터가 버튼 위에 있으면 포커스 테두리와 acc-soft 배경을 보인다. 변의 이름은 왼쪽, 오른쪽, 위, 아래다. 버튼은 `core.settings.change {key: <side>, value: true, scope}`를 실행한다. 이는 변 스위치의 명령이며, 범위는 그 변의 범위다. Element는 `core.sidebar.edge`이며, 구현이 이 버튼과 함께 선언한다.

머리와 가장자리에는 순서 컨트롤이 없다. 변의 순서는 설정 탭에서만 바꾸며, 배치는 위의 배치 규칙을 따른다.

그려진 각 창 사이드바는 상태줄이 없다. 그 sidebar의 닫히지 않은 notice는 알림 센터에만 보인다([sidebar notice](notifications.ko.md#sidebar-notice)). 없는 플러그인의 경고도 같다([없는 플러그인](plugins.ko.md#없는-플러그인)).

## 오버라이드 컨텍스트와 레일 보더

현재 적용된 플러그인 오버라이드만 고정 사이드바를 포커스된 내용 카드와 활성 surface에 연결한다. 그 카드와 탭을 `context.card`와 `context.surface`로 전달한다. 일반 내용은 연결 대상이 null이며 레일 보더가 없다. 다른 플러그인을 선택하면 같은 표시 갱신에서 선택된 세트, 컨텍스트, 레일을 함께 바꾸고, 이전 섹션은 폐기한다. 섹션 상태 모듈은 선언된 우선순위를 유지한다. 필수 surface 상태나 명령이 없으면 다른 surface를 고르지 않고, 명시적인 사용 불가 상태와 오류를 낸다.

레일은 내용 카드와 오버라이드된 외부 사이드바를 잇는 경계선만 뜻한다. 표시된 사각형에서 계산한다. 선언된 간격을 사이에 둔 인접 사각형은 하나의 바깥 윤곽선을 만들고, 떨어진 사각형은 각각 별도의 윤곽선을 만든다. 일반 사이드바와 카드 내부 섹션은 레일 그룹을 만들지 않는다. 포커스 표시는 따로 유지한다.

`core.rail`은 연결된 내용 카드와 어느 변이든 고정 창 사이드바 ID를 식별하는 전체 경로와 그룹을 공개한다. `core.sidebars`는 모든 변의 사이드바에 대해 배치, 적용된 플러그인 또는 null, 카드와 활성 탭 또는 null, 선택된 세트, 방향, 섹션 탭, 표시된 사각형, 카드 사이드바의 표시된 상태 글(`status`, notice가 보이는 동안 null)과 보이는 notice(`notice`, `{id, kind, title}` 또는 null)를 공개하며, 창 사이드바는 `status`와 `notice` 필드가 없다. 포커스된 카드가 다른 플러그인에 속하면, 세트를 보여 주지 않는 고정 창 사이드바(예: 플러그인 창 링크의 사이드바)는 상태 줄을 그리지 않으며, 세트와 layout이 `null`이고 섹션이 없으며 그 사각형으로 보고되고, `status`와 `notice` 필드가 없다. `left`나 `right` 창 사이드바의 섹션은 세로 구현을 쓰고, `top`이나 `bottom` 창 사이드바의 섹션은 카드의 위와 아래 변의 가로 구현을 쓴다. 내부 섹션은 카드 변의 방향을 따른다.

창 사이드바 섹션은 section surface다. 그 view는 자기 플러그인의 명령을, `core.sidebars`가 그 섹션에 보고한 surface에서 실행한다. 그 surface는 포커스된 카드의 활성 탭이며, 사람이 마지막으로 클릭한 surface와 다를 수 있다([섹션](plugins.ko.md#섹션)). Surface나 명령 등록이 없으면 실패한다. 명령은 다른 surface나 owner로 대체되지 않는다.

## 검증

plane 검사 `P 자리는 카드다`는 순서와 사이드바를 가진 변들에서 각 창 사이드바의 기대 자리를 계산한다. 사이드바는 고정되어 있고, 자기 변의 경계선에 서며, 다른 축으로는 경계나 그 축의 앞선 변 사이드바의 안쪽 선에서 시작해 반대 경계나 그런 사이드바의 안쪽 선까지 뻗고, 자기 축에서 저장된 크기보다 크게 그려지지 않는다.

네 변의 window check(`e2e/window-sidebar-order.test.mjs`)는 각 변에 세트 하나를 연결하고 네 스위치를 켠다. 네 변의 24개 순서 각각에 대해 `core.grid`가 순서가 정하는 자리에 사이드바를 담을 때까지 기다린다. 각 변의 사이드바는 그 변의 plane 경계에 서고, 자기 축에서 첫 순서에서 가진 두께를 유지하며, 다른 축으로는 경계에서 또는 그 축의 앞선 변 사이드바 안쪽 선 뒤의 간격에서 시작해 반대 경계나 그런 사이드바 앞의 간격까지 뻗는다. 각 순서에서 `core.sidebars`는 변마다 창 사이드바 하나를 보고하며, 그 사이드바 카드 안에서 자기 축의 방향과 사각형을 보고한다. `core.verify`는 실패한 행을 보고하지 않으며, 창의 still 이미지는 각 사이드바 카드의 네 경계선에 테마의 경계 색을 보여 준다. 제목줄 스위치는 왼쪽에서 오른쪽으로 `left`, `right`, `top`, `bottom` 순서로 놓인다. 스위치를 클릭하면 그 변이 숨고, 다른 사이드바는 그 변을 뺀 순서가 정하는 자리에 선다. 다시 클릭하면 그 변이 다시 보인다. 전체 화면에서 사이드바는 더 큰 plane에서 같은 두께로 순서가 정하는 자리에 선다. 전체 화면을 나오면 이전 사각형으로 돌아가며, workbench를 다시 불러온 뒤에도 순서와 자리가 유지된다.

## 인수 기준

- 같은 변의 중복 사이드바, 선택된 오버라이드 우선순위, 폐기된 식별자와 소유자, 불필요한 레일 그룹에 대한 수정 전 Red를 소유 테스트에 남긴다. 수정 후에도 같은 assertion을 실행한다.
- 포커스와 탭 변경을 거쳐도 고정 식별, 자리, 크기를 검증한다. 일반 내용, 플러그인 오버라이드, 유효한 빈 내용, off 선택, 저장된 크기, 잘못된 데이터는 각각 별도 case로 검사한다.
- 순서와 표시 변경에 따른 배치를 검증한다. 여기에는 뒤쪽 사이드바가 그 안에 서 있는 순서의 첫 변을 숨기는 경우가 포함된다. 두 workbench에서 공용 layout case `docs/spec/cases/layout/window-sidebars.json`을 쓴다.
- 다시 빌드한 모든 호스트는 구성된 각 변마다 순서대로 사이드바 하나만 표시해야 한다. 실제 섹션 탭과 출력, 레일 보더를 관측한다. 전체 화면, 복원, 설정 변경, 리로드 뒤 저장을 측정하며, 전체 제스처를 기계가 검사할 수 있는 좌표와 픽셀로 기록한다.
- 현재의 옛 열 테스트와 이전 녹화는 수정된 계약을 검증하지 않는다. 시간, 기하, 입력 완전성, 정리 기준을 약화하지 않고 영향받는 fixture를 갱신한다. 공통 검사와 릴리스 적용은 별도의 미완료 작업으로 남는다.
