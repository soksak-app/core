# 설정 탭

[English](settings.md)

설정 탭은 애플리케이션의 설정과 플러그인 페이지의 계약이다. 메인 창의 프로젝트 탭 옆에 있는 탭이다. 범위와 저장 파일은 [프로젝트](projects.ko.md#설정)가, 탭의 그리기 규칙은 [네이티브 모달](native-modals.ko.md)이, 창 사이드바는 [외부 창 사이드바](external-sidebars.ko.md)가, 플러그인 선언은 [플러그인](plugins.ko.md)이, 플러그인 작업은 [애플리케이션의 플러그인 작업](installation.ko.md#애플리케이션-안의-plugin-작업)이 정의한다. 구현과 검증은 [기능](../features.ko.md)에 기록한다.

설정 탭은 메뉴 하나, 한 번에 보이는 페이지 하나, 내용 영역 하나를 가진다. 창이 살아 있는 동안 탭은 닫았다 다시 열어도 페이지, 플러그인 검색어, 선택한 플러그인, 편집 중인 세트를 유지한다. 어떤 파일도 이것들을 저장하지 않는다.

## 열기와 닫기

- `core.settings.open`은 프로젝트 탭 옆에 설정 탭을 연다. 열린 탭이 있으면 그 탭을 앞으로 가져온다. 탭에는 칩 `⚙ 설정`과 닫기 컨트롤이 있다. 칩의 ⚙는 제목줄 ⚙와 같은 크기와 굵기의 설정 icon이다. 크롬 버튼(요소 `core.chrome.settings`), 앱 메뉴 항목 설정…, `cmd+,`가 이 명령을 실행한다.
- 프로젝트 창마다 설정 탭이 하나 있다. 탭은 `projectTabs`의 모든 위치에서 프로젝트 탭 뒤에 놓인다. 탭의 범위는 창의 프로젝트다. 창이 프로젝트 홈을 보이면 선택된 프로젝트가 없으며, 페이지 머리에 범위 컨트롤이 없다([페이지 머리](#페이지-머리)).
- 칩의 닫기 컨트롤(요소 `core.settings-tab.close`)은 `core.settings.close`를 실행한다. 이 명령은 탭을 닫고 창의 작업 화면을 앞으로 가져온다. 이 컨트롤은 디자인의 `.tchip-x`다: 한 변이 `size-control`과 `u-2` 두 번의 아이콘 상자이고 모서리가 `set-r-in`인 정사각형으로, 칩 바로 뒤에 간격 없이 서고 묶음 끝 앞에 `u-1`을 두며, `set-menu-icon` 크기의 아이콘 `settings-close`를 `fg3`로 그린다. pointer가 위에 있는 동안 `line2`로 채우고 아이콘은 `fg`가 된다.
- 칩은 설정 탭이 앞에 있을 때 아이콘과 글자를 fg token으로 그리고, 탭이 다른 화면 뒤에 있을 때 fg2 token으로 그린다. 디자인의 `.tgroup.on .tchip`과 `.tchip`이 그렇게 그린다(docs/design/settings-projects-plugins.html).
- 설정 탭이 앞에 있는 동안 창의 표면은 그려지지 않는다. 표면은 숨겨진 탭이 세션을 유지하듯 세션을 유지한다.
- 설정 탭이 열린 동안 프로젝트 탭을 누르면 작업 화면이 앞으로 오고 설정 탭은 열린 채 뒤에 남는다. `core.projects.browse`와 `core.home.show`도 같은 방식으로 project home을 앞으로 가져온다. 그때 칩은 디자인 `.tchip`의 비활성 모양을 보인다. 글자와 ⚙는 `fg2`, 테두리는 투명하다. 칩을 누르면(`core.settings.open`) 탭이 다시 앞으로 오고, 칩은 활성 모양을 보인다. 글자와 ⚙는 `fg`, 그룹 표면은 `bg4`, 테두리는 `line2`다.
- 제목줄은 앞에 있는 화면의 도구만 보여 준다. 작업 화면은 사이드바 토글 네 개, 구분선, ⚙ 버튼을 보여 준다. 프로젝트 홈은 ⚙ 버튼을 보여 준다. 앞에 있는 설정 탭은 도구를 보여 주지 않는다. ⚙ 버튼은 `core.settings.open`을 실행하므로 화면마다 설정 입구가 하나다.
- 탭 내용의 명령은 탭이 있어야 한다. 창에 설정 탭이 없는 동안 `core.settings-tab.scope`, `core.settings-tab.plugin`, `core.settings-tab.back`, `core.settings-tab.browse`, `core.settings-tab.search`, `core.settings-tab.filter`, `core.settings-tab.find`, `core.settings-tab.edit`, `core.settings-tab.confirm`, `core.settings-tab.undo`, `core.settings-tab.account-id`, `core.settings-tab.account-kind`는 params 검사 뒤에 -32000 `the settings tab is not open`으로 거절되고 아무것도 바꾸지 않는다. 그래서 닫힌 탭은 아무도 보지 않는 상태를 갖지 않으며, 호출자는 먼저 `core.settings.open`으로 탭을 연다. `core.settings-tab.nav`는 탭을 열고([메뉴](#메뉴)), `core.settings-tab.find.focus`는 탭이 앞에 있어야 한다. 탭이 작업 화면이나 프로젝트 홈 뒤에 열려 있는 동안에는 명령이 앞에 있을 때처럼 돌고, status가 그 결과를 알린다([상태](#상태)). `docs/spec/cases/settings-tab-commands.json`의 `closed`와 `behind` case가 이 규칙을 담고, 페이지, mygo workbench, gpuikit workbench가 그 case를 돌린다.
- 설정 탭은 자기 드래그와 자기 사각형이 없다. 내용은 메인 창의 내용이다.

## 메뉴

메뉴는 탭의 왼쪽에 있다. 메뉴의 위쪽에는 검색칸이 있다.

메뉴는 설정 design의 메뉴를 따른다. 폭은 204 point이고 탭의 맨 위에서 padding 10 × 8로 시작한다. 검색칸은 component set의 Search([컨트롤](#컨트롤))이며, field 높이(28)이고 시작 쪽에 검색 icon이 있다. group label은 강한 굵기(`weight-strong`, 600)의 작은 muted 글자로 된 paragraph이며, components spec의 `settingsMenuLabel`이다. 항목은 30 point 높이이고, 시작 쪽에 page의 선언된 icon(plugin 항목은 chevron), 이름, 끝에 badge, count 또는 dot이 있다. 색조 없는 count는 element가 아닌 글 하나로 `set-text-help`, muted 색, 한 줄로 그리며 디자인의 설명 글(`.c-desc`)이고, components spec의 `settingsMenuCount`다. 보이는 page의 항목은 선택 색 위에 굵게 표시된다. 메뉴는 design의 `.c-nav`가 쓰는 `bg2`인 `card` 표면 위에 서고 오른쪽에 `rule` 선이 있으며, 탭의 나머지는 design의 창(`.win`) 표면인 `bg1` 위에 선다. 메뉴의 어떤 두 element도 겹치지 않는다.

| 요소 | 텍스트 | 명령 |
| --- | --- | --- |
| 검색칸 | placeholder `설정 찾기`, shortcut `core.settings-tab.find.focus`(key가 hint로 보인다, macOS에서 ⌘F) | `core.settings-tab.find {query}` |

메뉴는 두 묶음과 플러그인 목록 하나로 이루어진다.

묶음 `설정`:

| 페이지 | 항목 | 배지 |
| --- | --- | --- |
| `look` | 모양 | 없음 |
| `workspace` | 작업 공간 | 없음 |
| `sets` | 사이드바 세트 | 없음 |
| `behavior` | 동작 | 없음 |
| `agents` | 에이전트 연동 | warn, 상태가 `ok`가 아닌 setup part의 개수 |
| `diag` | 진단 | 없음 |

묶음 `플러그인`:

| 페이지 | 항목 | 배지 |
| --- | --- | --- |
| `installed` | 설치됨 | 문제가 있는 플러그인이 있으면 warn, 제목 `문제 <n>`; 없고 업데이트가 있는 플러그인이 있으면 acc, 제목 `업데이트 <n>`; 둘 다 없으면 `pluginsState()`의 `folders` 수를 글자로, `plugins-folders-changed`로 갱신한다 |
| `browse` | 찾아보기 | 카탈로그의 수를 글자로 |

카탈로그는 레지스트리 인덱스가 취소되지 않은 버전으로 나열하는 플러그인과, 설치되었거나 불러온 플러그인을 가진다([레지스트리 인덱스](installation.ko.md#registry-index)).

묶음 `설정이 있는 플러그인`: 설치된 플러그인(`installed.json`이 나열하거나 창이 불러온 것)마다 플러그인 id 순서로 항목 하나를 둔다. 항목에는 플러그인 이름과, 이름 앞의 꺾쇠 아이콘이 있다. 켜진 플러그인은 끝에 점(제목 `사용 중`, 웹이 그리는 방식대로 강조 색)을 보이고, 꺼진 플러그인은 배지 `꺼짐`(neutral)을 보인다. 각 항목은 요소 `core.settings-tab.plugin-item`이며 항목은 `plugin:<id>`다. 설치된 플러그인마다 설정이나 계정 선언과 관계없이 플러그인 페이지가 있다.

페이지 항목은 `core.settings-tab.nav {page}`를 실행한다. `core.settings-tab.nav`는 선택 인자 `group`도 받는다. `group`은 그 페이지 묶음의 `id`([행](#행))이고, 페이지는 그 묶음의 맨 위를 보이는 영역으로 스크롤한다. 이 명령은 닫힌 탭에서도 설정 탭을 앞으로 가져온다(core.settings.open과 같다). 그래서 알림 센터의 ⚙가 이 명령을 실행할 수 있다. 알 수 없는 묶음은 -32602로 거부되고 페이지는 바뀌지 않는다. 플러그인 항목은 `core.settings-tab.plugin {plugin}`을 실행한다. 플러그인 상태의 모든 플러그인에 플러그인 페이지가 있다. 설치된 플러그인과, 설치되지 않은 카탈로그 플러그인이다. 설치되지 않은 플러그인의 페이지는 [설치 전](#플러그인-페이지) 페이지이고, 찾아보기의 행에서 연다. `core.settings-tab.plugin`은 플러그인 상태에 없는 플러그인을 -32602(invalid params)와 모든 워크벤치가 같은 오류 `plugin <id> is not listed`로 거부하고, `core.settings-tab.back`은 플러그인 페이지가 보이지 않는 동안 거부한다. 페이지는 바뀌지 않는다. 결정: 앞의 문장은 설치된 플러그인만 허용했지만, 같은 파일이 설치 전 페이지를 그리고 찾아보기의 행에서 그 페이지를 연다. 행이 여는 페이지가 계약이다. 앞에 있는 페이지의 항목은 선택 상태가 된다. 배경은 강조색 연한 색이고 글자는 굵다. 검색 중에는 선택된 항목이 없다.

## 페이지 머리

페이지 머리는 제목, 한 줄 설명, 범위 컨트롤을 보여 준다.

- 범위 컨트롤은 접근 라벨 `설정 범위`를 가진 Segmented([컨트롤](#컨트롤)) `전역 | <project name> · <n>`이다. 그 상자는 항목 `scope`의 요소 `core.settings-tab.segmented`이고, 각 세그먼트는 요소 `core.settings-tab.scope`다. `<n>`은 페이지에서 선택한 프로젝트가 덮어쓴 설정의 개수다. 세그먼트는 `core.settings-tab.scope {scope}`를 실행하며 값은 `common` 또는 `project`다. 세그먼트는 프로젝트가 선택되어 있고 페이지에 프로젝트가 덮어쓸 수 있는 설정이 있을 때만 보인다. 프로젝트 홈에서는 선택된 프로젝트가 없으므로 세그먼트가 없다. 선택된 프로젝트가 없을 때 `core.settings-tab.scope {scope: "project"}`는 -32602(invalid params)와 모든 workbench에서 같은 오류 `no project is selected`로 거절되고, tab은 전역 범위를 유지한다. `common`이나 `project`가 아닌 `scope`는 선언된 enum이 거절한다.
- 설정이 있지만 프로젝트가 덮어쓸 수 있는 설정이 없는 페이지는 세그먼트 대신 배지 `전역 전용`(neutral)을 보인다.
- 설정이 없는 페이지는 둘 다 보이지 않는다. 설치됨, 찾아보기, 설치 전의 플러그인 페이지가 그렇다.
- core 페이지의 제목은 선언된 `title`이고, 설명은 선언된 `description`에서 `<N>`을 카탈로그 개수로 바꾼 것이다. 개수는 페이지가 나열하는 카탈로그 플러그인 수다(docs/spec/settings.md#pages). 플러그인 페이지는 플러그인의 이름과 설명을 그린다.
- 플러그인 페이지의 제목은 플러그인 이름이고 설명은 플러그인 설명이며, 모든 페이지의 제목과 설명으로 그린다. 디자인은 플러그인 페이지를 모든 페이지의 머리로 그린다(`title=c.name; desc=c.desc`).
- 제목은 level 2 heading `core.settings-tab.title`이며 그 text가 제목이다. [`components/settings.json`](components/settings.json)의 `settingsPageTitle`로, `set-head-title` 크기와 weight `set-head-title-weight`(650), `fg` 색으로 그리고 머리 안에서 줄을 바꾼다. page는 `h2`로 그리고 mygo와 gpuikit은 role `heading`과 level 2를 기록하므로, 모든 워크벤치가 같은 heading을 드러낸다.
- 설명은 문단 하나이며 [`components/settings.json`](components/settings.json)의 `settingsPageDescription`이다. `set-text-sm` 크기, `fg2` 색으로 제목 아래 `set-head-desc-gap`에 그리고, 머리 안에서 어디서든 줄을 바꾼다. 여러 줄인 manifest 설명처럼 설명 안의 줄바꿈은 한 문단 안의 줄바꿈이고 따로 된 element가 아니다. 문단에는 빈 줄이 없으므로 설명의 빈 줄은 빈 줄로 보이지 않고, 각 줄은 끝에 공백이 없고 낱말 사이에 공백 하나를 둔다. 플러그인 페이지에서 문단은 element `core.settings-tab.plugins.about`이고, core 페이지의 설명은 element 이름이 없다. 모든 워크벤치가 문단을 element 하나로 그린다: page는 `p`, mygo와 gpuikit은 role `paragraph`인 text 하나다.
- 플러그인 페이지는 제목 위에 뒤로 가기 링크를 보인다. 링크는 설치됨 또는 메뉴에서 열었으면 `설치된 플러그인`, 찾아보기에서 열었으면 `찾아보기`다. 링크는 디자인의 `.vs-link.bl-back`이다: `set-menu-icon` 크기의 아이콘 `settings-left`와 `set-text-sm` 크기의 글자를 둘 다 accent 색으로 scale 단계 `u-4` 간격을 두고 그리며, 위아래로 `set-back-pad-y`, 아래로 `set-back-space`를 두고, 테두리나 채움은 없다. pointer가 위에 있는 동안 글자에 밑줄을 긋는다. 링크는 `core.settings-tab.back`을 실행하며, 이 명령은 `back` 상태가 가리키는 페이지로 돌아간다.
- 프로젝트 범위에서는 범위 컨트롤 바로 아래의 caption이 프로젝트의 폴더를 보여 준다(요소 `core.settings-tab.folder`). 머리의 옆 칸은 범위 컨트롤, 또는 그 자리의 badge와 caption을 사이와 아래에 여백 없이 쌓는다. 폴더는 이 범위가 저장하는 프로젝트를 알리는 유일한 표시다. 두 프로젝트의 끝 이름이 같을 수 있으므로, caption은 경로 전체를 pane 폭 안에 보인다. 줄은 공백에서, 하이픈 뒤에서, 경로 구분자(`/` 또는 `\`) 뒤에서 바뀌고, 줄보다 긴 이름은 줄 끝에서 바뀐다. caption은 말줄임으로 줄이지 않고, pane 밖으로 넘치지 않으며, 잘리지 않는다. caption은 탭의 경로이며, design의 경로처럼 UI mono 글꼴, `set-text-xs`, muted 색으로 그린다.
- `docs/spec/cases/settings-tab-scope.json`의 각 case는 각 범위의 세그먼트를 실행한 뒤 모양 페이지 범위 컨트롤의 세그먼트, 폴더 caption, 각 행이 보이는 값, disabled인 행, 행의 범위 표시와 press를 받는 각 표시의 명령과 params, 그리고 보이는 범위에 쓰는 견본, switch, 세그먼트 press의 명령과 params를 준다([컨트롤의 범위](#컨트롤의-범위)). 그 파일은 선택된 프로젝트가 없을 때 프로젝트 범위의 거절도 준다. page, mygo workbench, gpuikit workbench가 그 case와 거절을 실행한다.
- 머리는 제목 블록과 옆 블록 둘이고, 모든 host에서 [탭의 tree](regions/settings-frame.json)와 그 [case](cases/regions/settings-frame.json)가 지킨다. 제목 블록 `settingsHeadText`는 가장 넓은 줄만큼 넓고 머리의 폭을 넘지 않으며, 글은 그 안에서 줄을 바꾼다. 옆 블록은 제목 블록 줄의 끝에, 위를 맞추어 선다. 둘과 간격 `u-8`(16pt)이 폭에 들어가지 않으면 옆 블록은 제목 블록의 `u-8` 아래, 그 시작에 선다.
- 범위 컨트롤도 배지도 없는 머리에는 옆 블록이 없다. 폴더 캡션을 보이지 않고 자리도 남기지 않는다.
- 검색 결과의 머리도 탭의 같은 부분으로 pane 위에 있으므로, 결과를 스크롤해도 남는다.
- 값을 바꾸면 내용을 다시 그리고 스크롤 위치를 유지한다. 다른 페이지, 범위, 플러그인 페이지, 편집하는 세트를 보이면 맨 위에서 시작한다. `scroll` 상태가 위치를 보고한다.

## 행

설정 하나가 행 하나다. 행은 굵은 라벨, 라벨 아래의 설명, 오른쪽 컨트롤 칸의 컨트롤을 보여 준다. 컨트롤 칸의 폭은 260pt다. 라벨이 없는 행도 빈 라벨 칸을 유지하므로 컨트롤은 컨트롤 칸에 남는다. 넓은 컨트롤(테마 견본, 계정 목록, 설치 상태)은 행 전체를 쓴다. 단위는 컨트롤의 일부다.

행은 자신을 담은 상자의 폭으로 배치된다. group의 상자와 view 페이지의 surface는 자신의 폭을 묻는 query container다. scale의 breakpoint `row-narrow`(480pt) 이상인 상자에서 행은 위와 같고, settings 탭은 상자를 그만큼 넓게 그린다. 더 좁은 상자에서는 라벨이 행의 `set-row-label-max`(45퍼센트)까지 자신의 폭을 지키고 폭 0으로 잘리지 않으며, 컨트롤은 라벨 12pt 뒤에서 시작해 행의 나머지를 쓰고, 그 안에서 경로와 긴 글은 생략된다. 행의 높이는 부분의 높이에 위아래 4pt를 더한 만큼이다. breakpoint `row-stack`(320pt) 미만에서는 라벨이 컨트롤 위에 서고, 컨트롤은 행 전체를 쓴다. container query는 custom property를 읽지 못하므로 generator가 scale의 breakpoint 폭으로 이 규칙을 `settings.css`의 `settingsRow` breakpoint에 쓴다.

행의 숫자이며, 모든 host에서 [행의 tree](regions/settings-row.json)와 그 [case](cases/regions/settings-row.json)가 지킨다.

- `set-row-label-max`의 비율은 padding 안쪽 행 폭에 대한 것이다.
- 칸을 채우는 컨트롤인 Select, Text, Slider, Folder와 secret 줄은 컨트롤 칸의 한 줄을 모두 쓰고, 범위 표시는 그 `u-4`(8pt) 아래 다음 줄에서 칸의 끝에 선다. 다른 컨트롤 뒤에서는 들어가는 동안 같은 줄에 선다.
- 상자의 두 줄 사이 구분선은 둘째 줄의 맨 위 1pt이고 그 줄의 높이 안에 있으므로, 행의 최소 높이가 구분선을 포함한다.
- 선택의 경고 줄은 컨트롤과 표시 다음의 자기 줄에, 그 `u-4` + `u-2`(12pt) 아래 칸의 시작에서 선다. 필드의 오류 줄은 필드의 `u-2`(4pt) 아래에 선다.
- secret 행은 한 줄이다. 남은 폭을 쓰는 필드, 상태 badge, `설정`, `지우기`가 `u-4`(8pt) 간격으로 선다.
- Folder의 `찾아보기` 버튼은 작은 Button(`sm`, 24pt)이다. 경로의 `u-4` 뒤에 서고, 경로가 한 줄을 모두 쓰면 다음 줄에 선다.
- 상자 아래의 줄, 곧 순서의 단축키와 badge와 되돌리기 또는 규칙의 맞춤 버튼은 상자의 `u-4`(8pt) 아래에 선다.
- 글이 없는 라벨과 글이 없는 설명은 element를 그리지 않는다.

모든 컨트롤은 키보드로 쓸 수 있고, 포커스가 보이고, 비활성 상태가 있다. 한국어 글은 띄어쓰기에서 줄을 바꾼다.

페이지의 묶음마다 `id`가 있다. `id`는 그 페이지 안에서 유일하고 `workbench.json`의 행 선언에 적는다. `id`는 `core.settings-tab.nav {page, group}`에서 묶음을 가리키고, 묶음 이름은 제목일 뿐이다.

제목이 있는 묶음은 제목을 `set-text-sm`(12 point), 굵기 `set-grp-t-weight`(650)로 그린다. 그 아래 설명은 `set-text-help`(11.5 point)이며 scale의 읽기 폭 `w-reading`(600 point) 안에서 줄이 바뀐다. 제목은 level 3 heading `core.settings-tab.section-title`이며 제목 있는 섹션마다 하나이고, 한 줄로 그리고 말줄임으로 끝난다: [`components/controls.json`](components/controls.json)의 `controlsSectionTitle`이다. 설명은 element 이름이 없는 문단 하나, `controlsSectionDescription`이다. 둘 다 묶음의 시작에서 `set-grp-indent`(2 point) 들어가 선다. page는 제목을 `h3`, 설명을 `p`로 그리고, mygo와 gpuikit은 role `heading`과 level 3, role `paragraph`를 기록하므로 모든 워크벤치가 같은 heading을 드러낸다. 플러그인 view의 Section은 제목 element 이름을 주지 않는다. 설명은 제목 아래 `set-grp-t-gap`(2 point)에서 시작해서 행의 카드 위 `set-grp-d-gap`(8 point)에서 끝난다. 카드는 디자인의 선 테두리, 카드 바탕과 반지름을 가진다. 페이지의 묶음은 `set-grp-gap`(22 point) 간격으로 선다.

`stepper` 형태의 행은 선언된 `step`을 가질 수 있다. `step`은 각 버튼이 바꾸는 값으로 양의 정수다. `step`이 없는 행은 1씩 바꾸고, 1보다 작은 `step`은 행 이름과 함께 거부한다.

### 컨트롤의 범위

창 chrome의 설정 컨트롤은 자기 설정의 적용 값과 그 값이 나온 범위를 보여 주고, 그 범위에 쓴다. 선택된 프로젝트가 덮어쓴 설정은 프로젝트 범위에서 값을 가져오고, 나머지 설정은 전역 범위에서 값을 가져온다. settings tab의 컨트롤은 tab의 범위를 보여 주고 그 범위에 쓴다:

- 프로젝트 범위에서 프로젝트가 덮어쓴 설정의 행은 배지 `<project> 값`(acc)과 ↺ 컨트롤을 보인다. ↺ 컨트롤은 디자인 icon `settings-reset`을 그리는 작은 ghost icon 전용 Button(`size` sm, 24 points)이다. ↺ 컨트롤의 제목은 `<label> 전역 값으로 되돌리기`다. ↺는 행의 키 하나를 담은 `core.settings.reset {keys, scope}`를 실행하며, 프로젝트 값을 지운다. 컨트롤은 프로젝트 값을 보여 준다.
- 프로젝트 범위에서 프로젝트가 덮어쓰지 않은 설정의 행은 전역 값을 보여 준다. 그 행을 바꾸면 프로젝트 값이 더해진다.
- 프로젝트 범위에서 전역 전용 설정은 비활성이며 배지 `전역 전용`을 보인다.
- 전역 범위에서 선택된 프로젝트가 덮어쓴 설정의 행은 전역 값을 보여 주고, 행 끝에 칩 `<project>: <value>`(warn 배지)를 보인다. 칩은 `core.settings-tab.scope {scope: "project"}`를 실행해 프로젝트 범위를 연다. 칩의 요소 이름은 `core.settings-tab.applied`이고 키는 `applied:<setting>`이다.
- 전역 범위의 모든 컨트롤은 전역 값에 쓴다. 전역 범위는 프로젝트 값을 더하지도 지우지도 않는다.
- 연결 컨트롤은 `links`를 따르며 `links` 범위의 세트를 선택지로 쓴다. 세트 목록, 그 버튼, 세트 편집은 `sets`를 따른다. 테마 견본은 `theme`을 따른다. 순서 행은 자기 키를 따른다. `links`의 칩은 연결 컨트롤 뒤에, `sets`의 칩은 세트 목록 뒤에 놓이며 project 값의 세트 수로 `<project>: 세트 <n>개`라고 적고, `theme`의 칩은 견본 격자에, 순서의 칩은 첫 행에 놓인다.
- 창 chrome의 스위치는 위의 창 chrome 규칙을 따른다. 변 스위치와 창 사이드바의 접기 컨트롤은 자기 변을 따르고([창 도구](external-sidebars.ko.md#창-도구)), 창의 모드는 `mode`를 따른다.

보이는 범위가 저장하지 않은 설정은 그 기본값을 보인다. `gap`, `radius`, `font`, `size`의 기본값은 settings가 어떤 테마를 저장하든 기본 테마의 shape 값이며, 적용된 모양이 그 값을 쓰는 것과 같다([값](#값)). 테마는 골라질 때 네 값을 정한다. `docs/spec/cases/settings-row-values.json`의 각 case는 저장된 settings에 대해 모양 페이지의 각 행이 보이는 값을 주며, page, mygo workbench, gpuikit workbench가 그 case를 실행한다.

## 저장과 되돌리기

- 바꾸는 즉시 저장한다. 페이지에는 저장 버튼이 없다.
- design의 `.c-foot`처럼 `bg1` 표면 위에 있는 탭의 바닥에는 ok 톤의 check-circle 아이콘 `badge-ok`와 그 뒤의 글 `바꾼 값은 바로 저장된다`가 보인다.
- 설정을 바꾸면 토스트 `<label>: <old> → <new>`와 버튼 `되돌리기`가 5초 동안(5000 ms) 보인다. 버튼 `되돌리기`(`core.settings-tab.undo`)는 바꾼 명령을 이전 값으로 실행하고 토스트를 지운다. 새 토스트는 보이는 토스트를 바꾼다. 토스트에는 닫기 컨트롤이 없고, 시간이 끝나면 사라진다. 토스트는 요소 `core.settings-tab.toast`이며, 탭의 하단(페이지 본문 아래의 행)에 문구와 버튼 `되돌리기`를 담아 그린다.
- 사이드바 변 스위치의 토스트는 `왼쪽 사이드바 보이기: 켬 → 끔`이다. 사이드바 순서의 토스트는 `배치 순서: 왼쪽 → 오른쪽 → 위 → 아래`다. 플러그인 순서의 토스트는 `창 사이드바 배치 순서: <sides>` 또는 `카드 사이드바 배치 순서: <sides>`이며, `<sides>`는 변 이름을 ` → `로 잇는다. 플러그인 순서는 사람이 되돌릴 수 있는 보이는 변경이므로, 그 변경도 다른 설정처럼 토스트를 보인다. 그 토스트의 label은 `창 사이드바 배치 순서` 또는 `카드 사이드바 배치 순서`이고, 되돌리기는 옛 순서를 쓴다.
- 슬라이더는 끄는 동안 토스트를 만들지 않는다. 끌기가 끝나면 토스트를 한 번 만든다.
- 토스트는 값을 바꾼 명령이 아니라 탭이 보여 주는 값을 따른다. `core.settings.change`, `core.settings.set`, `core.settings.reset`, `core.settings.theme`, `core.settings.choose-folder`, 글자 크기 단계처럼 어떤 명령이든 탭이 한 key에 보여 주는 값을 바꾸면 그 key의 토스트가 보이고, theme가 바뀌면 theme의 토스트가 보인다. 여러 key를 한 번에 바꾸면 토스트를 만들지 않고 보이던 토스트를 두며, `sets`, `links`, `diagnostics.log`, `diagnostics.performance`만 바꿀 때도 같다. 되돌리기 버튼은 자기 토스트 없이 변경을 실행한다. `docs/spec/cases/settings-tab-commands.json`의 `toasts` case가 이 규칙을 담고, 페이지, mygo workbench, gpuikit workbench가 그 case를 돌린다.
- 토스트는 설정 탭이 열려 있고 앞에 있는 동안에만 보인다([열기와 닫기](#열기와-닫기)). 탭이 닫혀 있거나, 열려 있어도 작업 화면이나 프로젝트 홈 뒤에 있는 동안 바꾼 값(예: 작업 화면의 사이드바 단축키)은 토스트 없이 같은 저장 값에 쓰이며, 그 뒤에 탭을 앞으로 가져와도 토스트는 보이지 않는다. `docs/spec/cases/settings-tab-commands.json`의 `undo` case가 이 규칙을 담고, 페이지, mygo workbench, gpuikit workbench가 그 case를 돌린다.

## 검색

`core.settings-tab.find {query}`는 설정과 플러그인을 찾는다. 검색어는 앞뒤 공백을 뺀다. 대소문자를 구분하지 않고 부분 문자열로 맞춘다.

- 핵심 페이지의 설정 행은 페이지의 유일한 선언인 `settingsPages` 섹션의 item이다. 각 item은 라벨, 설명, 묶음 이름으로서의 섹션 라벨, 키(키가 없는 item은 명령)를 가진 행이다. 행의 두 번째 목록은 없으므로, 검색 결과는 페이지가 그리는 라벨을 보인다.
- 설정은 라벨, 설명, 묶음 이름, 키로 맞춘다. 핵심 설정의 키는 [값](#값) 표의 이름이다. 진단 switch는 값 표에 키가 없으므로 검색에서의 키는 명령 `core.settings.debug`다. 플러그인 설정은 라벨, 설명, 묶음, 플러그인 이름으로 맞춘다.
- 설치된 플러그인은 이름, id, 설명, 분류 이름으로 맞춘다.
- 설치되지 않은 카탈로그 플러그인은 이름, id, 설명으로 맞춘다. 이 플러그인은 목록에 나열하지 않고 개수로만 센다.

결과는 제목 `“<query>” 찾기`를 보인다. 제목 아래 줄은 `<N>개 설정`을 보이며, 설치된 플러그인이 맞으면 ` · 플러그인 <M>개`를 덧붙인다. `<M>`은 그 수이고, 나머지는 카탈로그 카드가 센다. 결과 설정 중 프로젝트가 덮어쓸 수 있는 설정이 있으면 범위 세그먼트가, 없으면 배지 `전역 전용`이 보인다.

- 설정 결과는 페이지별로 묶는다. 묶음 제목은 핵심 설정이면 페이지 이름(`모양`, `작업 공간`, `동작`, `에이전트 연동`, `진단`), 플러그인 설정이면 `플러그인 › <plugin name>`이다. 각 행은 라벨 칸의 첫 줄로, 라벨의 `u-2`(4pt) 위에 묶음 이름을 보이고, 그다음 라벨, 설명, 컨트롤을 보인다. 묶음 이름은 핵심 설정이면 `<페이지 이름> · <섹션 라벨>`, 플러그인 설정이면 `플러그인 › <plugin name>`이다.
- 맞는 설치된 플러그인은 묶음 `설치된 플러그인`을 이루며, 설치됨의 행과 같은 모양이다.
- 맞는 설치되지 않은 카탈로그 플러그인은 카드 `찾아보기에 <N>개 더 있다`를 이룬다. 카드 아래 줄은 최대 네 개의 이름을 `, `로 잇고, 더 있으면 ` …`을 붙인다. 버튼 `찾아보기에서 보기`는 `core.settings-tab.browse {query}`를 실행해 검색어를 가지고 찾아보기를 연다.
- 맞는 것이 없으면 `일치하는 설정이 없다.`를 보인다.
- 검색은 사이드바 세트 목록이나 설치 목록의 내용과 맞추지 않는다.
- 검색 중에는 선택된 메뉴 항목이 없다. 검색어를 지우면 마지막 페이지로 돌아간다.
- `shortcut`을 가진 Search 항목의 검색칸은 `shortcut`이 이름을 준 `shortcuts.json` 항목의 `key`를 platform의 key text로 힌트에 보인다([키보드 단축키](exposure.ko.md#키보드-단축키)). 그 항목의 `key`가 비어 있는 동안 검색칸은 힌트를 보이지 않으며, `shortcut`이 없는 Search도 힌트를 보이지 않는다.
- 검색은 입력 이벤트마다 불러온 데이터에서 실행한다. 타이머를 쓰지 않는다.

## 페이지

설정 탭은 모든 페이지를 선언에서 그리며, [컴포넌트 집합](#컨트롤)으로만 구성한다. 어떤 페이지도 자체 마크업이나 코드 경로를 갖지 않는다. 핵심 페이지는 `packages/workbench/workbench.json`에, 플러그인 페이지는 `plugin.json`의 `settings`에 선언한다([선언](#선언)). 메뉴는 `settingsMenu`다: 그 group을 순서대로, 각 group의 label과 page를 순서대로 보인다. 어느 host도 group, page, label의 목록을 따로 두지 않는다. `settingsPages` 항목에 icon이 있는 핵심 페이지는 메뉴 항목(label과 icon)과 페이지를 그 항목에서 얻는다. icon이 없는 핵심 페이지는 icon을 선언할 때까지 메뉴 항목을 `rows.pages`에서 얻는다. 진단 페이지는 섹션을 `settingsPages`에서 그린다. 페이지, 섹션, 항목의 글은 선언된 글이며 사람에게 그대로 보인다.

설정 탭은 글을 UI 글꼴인 chrome metric `ui-font`로 그리고, 코드 값(주소, 경로, 키)은 mono 글꼴인 chrome metric `ui-mono-font`로 그린다. 섹션은 라벨과 설명을 테두리와 둥근 모서리가 있는 상자 위에 보이고, 상자는 섹션의 행을 담으며 두 행 사이에 선 하나를 둔다. 행 라벨은 글자 색, `set-text`, 굵기 `set-row-name-weight`(550)이며, element가 아닌 글 하나로 말줄임으로 끝나는 한 줄이다: [`components/controls.json`](components/controls.json)의 `controlsRowName`이다.


페이지는 메뉴의 순서를 따른다. 큰따옴표 안의 글은 사람이 보는 라벨이다.

### 모양

묶음 `미리보기`(설명 없음)는 페이지의 LookPreview를 가진다: 적용된 테마로 그린 샘플 카드 두 개. 이 묶음은 제목을 그리지 않는다. 그 label `미리보기`는 미리보기 상자의 accessible name이며, 페이지의 어떤 글도 그것을 보이지 않는다. 결정: 디자인은 미리보기를 `docs/design/settings-projects-plugins.html`의 `miniPreview`로 그린다. 이것은 `aria-label` `미리보기`를 가진 상자 `.c-pv`이고 heading이 없으며, 디자인의 다른 모든 묶음은 자기 이름을 heading `.c-grp-t`로 그린다(`groupC`). 미리보기는 적용된 모양을 보이므로 이해하는 데 제목이 필요 없고, accessible name은 보조 기술에 그 이름을 남긴다. 페이지는 상자에 attribute `aria-label`을 주고, mygo는 자기 column에 label을, gpuikit은 자기 element에 accessibility label을 준다.


페이지 모양의 제목은 `모양`, 설명은 `테마와 모드, 카드의 간격·모서리·글꼴.`이다.

페이지 맨 위에는 미리보기가 있다. 적용된 테마, 통로, 모서리, 폰트, 글자 크기로 그린 샘플 카드 두 장이며, 머리는 `터미널`과 `브라우저`다. 샘플 글은 고정이다. 통로가 0이면 카드가 한 줄을 공유한다. 색은 디자인의 카드 규칙을 따른다. 바깥 틀은 `bg0`에 `line` 테두리, 각 카드는 `bg1`에 `line2` 테두리이며, 머리 구분선은 `line`, 머리 점은 레일 강조색, 머리와 본문 글자는 `fg2`다. 머리 글자는 글꼴 설정의 고정폭 글꼴(설정이 산세리프이면 `mono-system`)이고, 기준 글자 크기 11.5 px에서 글자 크기 설정에 맞춰 조정된다. 머리는 카드 머리의 값을 쓴다: 높이 `head-h`, 여백 `card-head-pad`, 간격 `card-head-gap`, 점 `cardHeadDot`(단계 `u-3`), 글자 크기 `card-tab-at-base`. 선언은 각 값을 한 번만 가진다. 바깥 틀은 높이 128 px, 모서리 10 px(`set-preview-radius`, `set-preview-height`)이며, 아래에 묶음 간격 22 px를 둔다. 미리보기는 그 자체가 상자이므로 그 묶음은 제목도 행의 상자도 그리지 않는다. 본문 글자는 모든 조각에서 글꼴 설정의 글꼴이다. 굵은 조각과 강조 조각은 굵기와 색만 바꾼다. `docs/spec/cases/settings-look-preview.json`의 각 case는 각 샘플 카드의 이름과 줄을 주며, 각 줄은 글과 tone을 가진 span의 목록이다. page, mygo workbench, gpuikit workbench가 그 case를 실행한다.

### 테마

묶음 `테마`, 설명 `테마가 색과 형태의 기본값을 정하고, 모드는 그 테마의 밝은 쪽과 어두운 쪽을 고른다.`

| 라벨 | 컨트롤 | 선택지 | 기본값 | 범위 |
| --- | --- | --- | --- | --- |
| `테마` | 견본 | 열 개 테마 `midnight`, `nord`, `solar`, `forest`, `ember`, `slate`, `mist`, `grape`, `sand`, `paper`. 각 견본은 테마 색과 이름을 보인다 | `midnight` | 전역과 프로젝트 |
| `모드` | 셀렉트 | `어두움`(`dark`), `밝음`(`light`), `시스템 따름`(`system`) | `어두움` | 전역과 프로젝트 |

모드 컨트롤의 선택지는 `workbench.json`의 `settings.choices.mode` 값이다: `dark`, `light`, `system`. palette 모드(`workbench.json`의 `modes`)는 `dark`와 `light`뿐이다. 각 테마 palette는 두 모드마다 한 scheme을 가지기 때문이다.

견본은 component set의 Theme이며, 디자인 파일 `docs/design/settings-projects-plugins.html` 237–246행의 `.c-themes`와 `.c-theme`처럼 그린다: radio group `테마`의 견본은 행에 들어가는 만큼 최소 `theme-swatch-min-w` 너비의 열에 `theme-grid-gap` 간격으로 서고, 견본이 열을 다 채우지 않을 때도 행의 너비를 나눠 가진다. 각 견본은 key `theme:<name>`인 element `core.settings-tab.theme`이며, catalog 순서를 따르고, 테마 이름을 이름으로 가진 radio다. 견본은 보이는 모드의 scheme으로 그 테마의 미리보기를 `theme-box-h` 높이로 가진다: `line` 테두리의 `bg1` 상자, 시작 쪽의 강조색 `rail` 막대, `line2` 테두리의 `bg2` 카드 둘이며, 첫 카드에 `rail` 점이 있다. 미리보기 아래에 테마 이름이 선다. 보이는 범위의 테마 견본이 선택된 견본이다: 테두리는 `rail`, 채움은 `acc-soft`이고, 이름은 굵기 600의 `fg`다. 견본을 누르면 그 테마와 보이는 범위로 `core.settings.theme {name, scope}`를 실행한다. 누름은 모드를 넘기지 않으므로 command는 `system`을 포함해 범위의 저장된 모드를 유지한다. `docs/spec/cases/settings-theme-swatches.json`의 각 case는 누름 뒤에 선택되는 견본을 주고, `docs/spec/cases/settings-theme-swatch-tokens.json`의 각 case는 견본의 각 부분의 token을 미리보기는 견본의 테마에서, 선택된 견본은 창의 테마에서 준다. page, mygo workbench, gpuikit workbench가 case를 실행한다.

모드 `시스템 따름`(`system`)은 실제 모드를 status `core.appearance`가 보이는 외형으로 정한다([워크벤치 status](exposure.md#workbench-statuses)). 설정에는 `system`이 저장되고, 페이지와 창은 그 값의 `dark` 또는 `light`를 쓴다. host는 시작할 때와 시스템 외형이 바뀔 때마다 값을 발행하고, 워크벤치는 발행된 값을 따르며 어떤 reader도 주기적으로 읽지 않는다. 이 모드에서 창은 자기 외형을 지정하지 않으므로 시스템이 그린다.

상태 토큰 `ok`과 `warn`은 디자인 파일 `docs/design/settings-projects-plugins.html`의 592행부터 594행까지의 값을 모드별로 가진다: 어두움은 `ok` `#4cc38a`, `warn` `#f0a33a`이고, 밝음은 `ok` `#17784c`, `warn` `#9e5000`이다. 모든 테마는 두 모드의 두 토큰을 이 값으로 `workbench.json`에 선언한다. 설정은 이를 다른 색과 함께 루트에 설정하며, 성공과 경고 알림 아이콘이 이를 그린다.

칩의 표면 토큰 `bg4`, 보조(secondary)·고스트(ghost) 버튼과 테마 swatch의 hover 채움, 그리고 칩 그룹의 테두리 토큰 `line2`는 테마마다 디자인 파일 `docs/design/settings-projects-plugins.html`의 공식을 따른다. 테마의 색조 `h`와 채도 `s`는 그 파일의 `THEMES` 표에서 가져온다: 어두움의 `bg4`는 `hsl(h s 16%)`, `line2`는 `hsl(h s 25%)`이고, 밝음의 `bg4`는 `hsl(h s*0.7 93%)`, `line2`는 `hsl(h s*0.5 79%)`이다. 모든 테마는 두 모드의 두 토큰을 `workbench.json`에 선언하며, 값은 그 공식에서 계산한다. 작업 공간 상태 막대의 표면 토큰 `bg2`도 같은 공식을 따른다. 어두움의 `bg2`는 `hsl(h s 11.5%)`, 밝음의 `bg2`는 `hsl(h s*0.6 97%)`이며, 모든 테마가 두 모드의 값을 `workbench.json`에 선언한다.
토큰 `bg1`, `fg2`, `fg3`, `acc-soft`는 모든 테마의 두 모드에 `workbench.json`으로 선언하며, 디자인 파일 `docs/design/settings-projects-plugins.html`의 공식을 따른다. 어두움의 `bg1`은 `hsl(h s 9%)`, `fg2`는 `hsl(h 8% 71%)`, `fg3`는 `hsl(h 6% 56%)`이고, 밝음의 `bg1`은 `hsl(h s*0.5 99.5%)`, `fg2`는 `hsl(h 10% 32%)`, `fg3`는 `hsl(h 8% 42%)`이다. `acc-soft`는 어두움에서는 테마의 강조색 `a`, 밝음에서는 `al`을 알파 0.17로 적용한 8자리 16진수 값이다. `fg2-inv`는 뒤집힌 보조 전경색으로, `fg2`가 `fg`에 대해 갖는 관계를 `bg`에 대해 갖는 색이다. `fg2`의 색상과 채도를 쓰고, 밝기는 `fg2`가 `fg`에서 `bg` 쪽으로 옮긴 만큼 `bg`에서 `fg` 쪽으로 옮긴다. 즉 L(`fg2-inv`) = L(`bg`) − (L(`fg2`) − L(`fg`))이다(어두움 `hsl(h 8% 29%)`, 밝음 `hsl(h 10% 80%)`). `fg`로 채운 뒤집힌 표면 위에서는 모든 전경 token도 뒤집힌다. 글자는 `bg`이고 보조 글자는 `fg2-inv`다. 설정 테마 변수 `--bg1`, `--fg2`, `--fg3`, `--acc-soft`가 이 값을 담는다. 모든 테마의 강조색 `rail`은 어두움에서 디자인의 `a`, 밝음에서 `al`이고, 오류색 `no`는 어두움에서 디자인의 고정 값 `#ff6b6b`, 밝음에서 `#c62828`이다.
모든 테마의 표면과 글자 키는 `docs/design/settings-projects-plugins.html`에서 그 키가 맡는 디자인 토큰 값을 같은 공식으로 가진다. `bg`는 `bg3`(어두움 `hsl(h s 7%)`, 밝음 `#ffffff`), `card`는 `bg2`(어두움 `hsl(h s 11.5%)`, 밝음 `hsl(h s*0.6 97%)`), `edge`는 `line2`, `rule`은 `line`(어두움 `hsl(h s 17%)`, 밝음 `hsl(h s*0.6 89%)`), `muted`는 `fg3`, `fg`는 `fg`(어두움 `hsl(h 8% 93%)`, 밝음 `hsl(h 15% 12%)`), `rail`은 강조색, `no`는 오류색이다. 키 `bg0`(어두움 `hsl(h s*0.8 5%)`, 밝음 `hsl(h s*0.6 88%)`)와 `bg2`는 모든 테마의 두 모드에 선언한다. `focus`와 `fail`은 디자인에 토큰이 없어서 값을 그대로 둔다. `packages/workbench/settings.css`는 디자인의 모든 색을 이 대응으로 받는다: 키가 맡는 디자인 색은 그 키이고, 어느 키도 맡지 않는 디자인 색 `bg0`, `bg1`, `bg4`, `fg2`, `acc-soft`는 같은 이름의 토큰이다. 따라서 디자인의 선택 채움(`.c-nav-i.on`, `.c-seg-b.on`, `.c-opt.hi`)과 focus된 field의 ring은 workbench chrome의 chip 채움인 `chip-on`이 아니라 `acc-soft`다.
스타일시트 `packages/workbench/app.css`는 색 값을 선언하지 않는다. 설정이 테마에서 모든 색 변수를 루트 요소에 설정하며, 테마가 설정하지 않은 변수는 비어 있고 이전 색으로 보이지 않고 없는 것으로 보인다.

묶음 `형태`, 설명 `테마가 준 값에서 시작한다.`

| 라벨 | 컨트롤 | 범위 | 기본값 | 범위 구분 |
| --- | --- | --- | --- | --- |
| `통로`(설명 `카드 사이 간격. 0이면 카드가 선 하나를 공유한다.`) | 단위 `px`가 붙은 슬라이더 | 0–32 | 기본 테마의 shape 값 | 전역과 프로젝트 |
| `모서리`(설명 `카드 모서리의 둥글기.`) | 단위 `px`가 붙은 슬라이더 | 0–20 | 기본 테마의 shape 값 | 전역과 프로젝트 |
| `폰트` | 셀렉트 | `시스템 고정폭`(`mono-system`), `JetBrains Mono`(`mono-jet`), `D2Coding`(`mono-d2coding`), `시스템 기본`(`sans-system`) | 기본 테마의 shape 값 | 전역과 프로젝트 |
| `글자 크기` | 단위 `px`가 붙은 스테퍼 `− value +` | 10–20 | 기본 테마의 shape 값 | 전역과 프로젝트 |
| `글자 크기 단계` | 글자 크기 단계의 셀렉트 | 0.5, 0.67, 0.75, 0.8, 0.9, 1, 1.1, 1.25, 1.5, 1.75, 2, 2.5, 3 | 1 | 전역 전용 |

묶음 `표시`:

| 라벨 | 컨트롤 | 선택지 | 기본값 | 범위 |
| --- | --- | --- | --- | --- |
| `포커스 표시` | 세그먼트 | `border`, `corner` | `border` | 전역과 프로젝트 |
| `경계선` | 세그먼트 | `under`, `over`, `none` | `under` | 전역과 프로젝트 |
| `포커스 밖 흐리게` | 스위치 | 켬, 끔 | 끔 | 전역과 프로젝트 |

`focusInd`와 `fullRule`의 선택지는 페이지가 라벨을 정하지 않았으므로 값 그대로 보인다.

### 작업 공간

페이지 작업 공간의 제목은 `작업 공간`, 설명은 `프로젝트 창, 탭 위치, 사이드바 배치와 크기.`이다.

묶음 `프로젝트`, 설명 `프로젝트를 여는 방식. 모든 프로젝트에 적용되며, 이미 열린 창은 그대로 둔다.`

| 라벨 | 컨트롤 | 선택지 | 기본값 | 범위 |
| --- | --- | --- | --- | --- |
| `열기 방식` | 셀렉트 | `별도 창`(`windows`), `현재 창의 새 탭`(`tabs`), `현재 창 교체`(`replace`) | `별도 창` | 전역 전용 |

묶음 `프로젝트 폴더`, 설명 `새 프로젝트와 Git 저장소 가져오기가 시작하는 폴더. 모든 프로젝트에 적용된다.`

| 라벨 | 컨트롤 | 선택지 | 기본값 | 범위 |
| --- | --- | --- | --- | --- |
| `프로젝트 폴더` | 폴더 | 임의의 폴더 | `~/Projects` | 전역 전용 |

묶음 `위치`, 설명 `프로젝트 탭이 놓이는 위치. 바꾸면 카드 배치도 함께 바뀐다.`

| 라벨 | 컨트롤 | 선택지 | 기본값 | 범위 |
| --- | --- | --- | --- | --- |
| `프로젝트 탭 위치` | 셀렉트 | `위`(`top`), `아래`(`bottom`), `왼쪽`(`left`), `오른쪽`(`right`) | `위` | 전역과 프로젝트 |

묶음 `사이드바`, 설명 `위에 있는 줄부터 자리를 잡는다. 먼저 놓인 변이 그 변의 전체 길이를 쓰고, 다음 변은 그만큼 빠진다. 끈 변도 자기 순서를 지킨다.`

묶음 `사이드바 크기`, 설명 `처음 폭은 최소 폭과 최대 폭 사이여야 한다. 위·아래 사이드바에는 높이로 적용된다.`

| 라벨 | 컨트롤 | 범위 | 기본값 | 설명 | 범위 구분 |
| --- | --- | --- | --- | --- | --- |
| `최소 폭` | 단위 `pt`가 붙은 슬라이더 | 80–400 | 120 | 없음 | 전역 전용 |
| `최대 폭` | 단위 `pt`가 붙은 슬라이더 | 200–800 | 480 | 없음 | 전역 전용 |
| `처음 폭` | 단위 `pt`가 붙은 슬라이더 | 80–800 | 190 | `카드 안 사이드바와 저장된 크기가 없는 창 사이드바가 여는 크기.` | 전역 전용 |

세 폭은 공통 설정이다. 디자인 G1이 전역으로 표시하므로, 그중 하나를 가진 프로젝트 설정 파일은 거부된다(`workspace.settings.rejects-project-global-keys`)([배치 값](#배치-값)).

묶음은 공통 값을 검사한다.

- 최소 폭이 최대 폭보다 작지 않으면 `최소 폭(<값>pt)이 최대 폭(<값>pt)보다 작아야 한다.` 줄을 보인다.
- 처음 폭이 최소 폭과 최대 폭의 범위 밖이면 `처음 폭 <값>pt가 범위 <최소>–<최대>pt 밖이다.` 줄과 버튼 `범위 안으로 맞추기`를 보인다. 버튼(요소 `core.settings-tab.fix`)은 범위 안으로 자른 값으로 `core.settings.change {key: sidebarWidth, value, scope: "common"}`를 실행한다. 최소 폭이 최대 폭보다 작지 않으면 그룹은 `최소 폭(<최소>pt)이 최대 폭(<최대>pt)보다 작아야 한다.` 줄을 보이고 버튼은 없다. 이 줄은 탭의 오류이며 오류 표시에 나오고, 폭이 맞으면 사라진다.

### 비밀 설정

`secret` 형식의 플러그인 설정은 값이 설정 파일, 설정 페이지, log 어디에도 나오지 않는다.

- 선언: 플러그인의 `settings`에서 `kind`가 `secret`이고 `consumer`가 plugin id인 Text 항목이다. 선언은 `{ "type": "secret", "consumer": "<plugin id>" }`로 읽힌다. `consumer`는 값을 읽을 수 있는 플러그인 하나를 밝힌다. `secret` 항목은 `default`, `maxLength`, `scope` 필드를 받지 않으며, 값은 프로젝트 값이 되지 않는다. `consumer`가 없거나 plugin id가 아니면 manifest reader가 플러그인, 페이지, 키를 밝혀 거부한다.
- 저장: 값은 macOS 키체인의 일반 암호 항목 하나이고, Linux에서는 attribute `service`와 `account`를 가진 session bus의 Secret Service의 item 하나다([Linux 상태](hosts.ko.md#linux-상태)). 계정은 `<plugin id>/<key>`이고, 서비스는 애플리케이션 구성 디렉터리가 정한다. 구성 디렉터리가 호스트의 기본 구성 디렉터리([저장](projects.ko.md#저장))이면 서비스는 `app.soksak.plugin-secret`이고, 다른 디렉터리이면 `app.soksak.plugin-secret.<hash>`다. `<hash>`는 구성 디렉터리 경로의 UTF-8 바이트에 대한 SHA-256의 앞 12자리 소문자 16진수이고, 경로는 호스트가 쓰는 정규 경로(절대 경로, 심볼릭 링크 해석, 끝 슬래시 없음)다. 디렉터리 `/srv/soksak/test-a`의 해시 대상 문자열은 `/srv/soksak/test-a`이고 서비스는 `app.soksak.plugin-secret.d95be5b1a12b`다. 호스트는 `--config-dir` 없이 디렉터리를 고르는 함수와 같은 함수(시스템의 사용자 구성 디렉터리에 애플리케이션 식별자를 붙인 경로)로 기본 디렉터리를 계산하고 같은 정규화 뒤에 비교한다. 존재하지 않는 기본 디렉터리는 끝 슬래시 없는 절대 경로로 비교하고, 기본 디렉터리를 가리키는 `--config-dir`은 `app.soksak.plugin-secret`을 쓰며, 시스템이 사용자 구성 디렉터리를 알려 주지 않는 호스트는 기본 디렉터리가 없으므로 해시 서비스를 쓴다. 그래서 자기 구성 디렉터리를 가진 테스트나 스택 인스턴스는 기본 디렉터리 애플리케이션의 항목을 읽거나 쓰거나 지우지 않는다. 설정 파일에는 이 값의 항목이 없다: `core.settings.change`로 이 키를 바꾸는 변경은 아무것도 저장하지 않고 `Invalid setting <plugin id>.<key>: secret value is never stored in the settings files`로 거부되고, environment declaration의 `settings`에 있는 이 키의 값은 load에서 같은 오류로 거부된다(`settings.plugin-values.declared-by-the-loaded-plugins`). 저장된 값이 없는 키를 읽으면 값이 없고 오류가 아니다.
- 호스트 호출: 명령은 `secretSet`, `secretGet`, `secretDelete` 호스트 호출로 키체인을 부른다([호스트 계약](host-contract.ko.md#contract-cases), `settings.secret.host-calls`). 페이지와 명령은 표시를 위해 값을 읽지 않는다.
- 설정 페이지: 행은 가려진 텍스트 칸(요소 `core.settings-tab.secret`)과 버튼 `설정`(`core.settings.secret.set {plugin, key, value}` 실행)과 `지우기`(`core.settings.secret.clear {plugin, key}` 실행)를 그린다. 칸은 저장 상태를 상태 `core.settings.secret`로 `set` 또는 `unset`만 보이며, 값 자체는 보이지 않는다. 칸에서 Enter를 누르면 버튼 `설정`과 같은 명령, 즉 입력한 글을 `value`로 한 `core.settings.secret.set {plugin, key, value}`를 실행한다. 칸은 다른 명령을 실행하지 않는다. 입력한 글은 set 명령이 돌아온 뒤 페이지에 남지 않는다. 컨트롤은 한 줄에 `u-4` 간격으로 다음을 담는다. 가려진 칸은 늘 비어 있고, 항목 label을 label로 가지며 placeholder가 없고, 줄의 나머지를 차지한다. 저장 상태의 badge(요소 `core.settings-tab.secret-state`)는 `set`이면 `설정됨`(ok), `unset`이면 `설정 안 됨`(neutral)이며, 키에 상태가 있는 동안만 그린다. 버튼 `설정`(primary, sm, 요소 `core.settings-tab.secret-set`)과 버튼 `지우기`(기본 variant, sm, 요소 `core.settings-tab.secret-clear`)가 뒤따른다. 명령의 plugin은 설정 이름에서 첫 점 앞 부분이다. 꺼진 `dependsOn`은 칸과 두 버튼을 비활성으로 만든다.
- 읽기: `core.settings.secret.read {plugin, key}`는 호출한 플러그인이 `consumer`로 밝힌 플러그인일 때만 `{value}`를 돌려준다. `value`는 저장된 값이고, 저장된 값이 없는 key이면 `null`이다. 다른 호출자는 `secret <plugin>.<key> is read by <consumer> only` 오류를 받는다. 값은 애플리케이션 log에 쓰이지 않는다.
- 세션: `core.session.secrets {session, secrets}`는 consumer를 위해, 다른 surface가 소유한 세션까지 포함해 deferred owned 세션의 환경에 secret 설정의 값을 넣는다. core가 각 값을 직접 읽고 그 세션의 sidecar에만 보낸다([owned sessions](plugins.ko.md#소유-세션)).
- 상태: `core.settings.secret`은 선언된 각 secret 키에 `set` 또는 `unset`을 보고한다. 설정 페이지가 열리면 workbench는 선언된 모든 secret 키를 호스트 호출 `secretGet`으로 읽으므로, 명령이 건드리지 않은 키도 저장 상태를 가진다. 이후 workbench 명령이 키를 설정, 지우기 또는 읽으면 그 키의 상태가 갱신된다. 읽기가 실패한 키는 상태가 없고, 그 실패는 오류 표시 경로로 보인다. 값은 상태에 들어가지 않는다. 선언되지 않은 키는 키체인을 부르기 전에 `secret <plugin>.<key> is not a declared secret setting`으로 거부되고, 텍스트가 아닌 값은 `secret <plugin>.<key>: the value is not a text`로 거부된다.
- 오류: 키체인 실패는 오류 표시 경로로 `error: secret <plugin>.<key>: <text>`로 보이고, 저장 상태는 그대로 남는다. macOS와 Linux가 아닌 플랫폼은 플랫폼 코드가 `not implemented on <os>`를 돌려주고, 페이지는 설정과 지우기 버튼을 그 이유와 함께 비활성으로 보인다. 키체인 호출이 그 거부를 돌려주면 모든 secret 행은 칸과 두 버튼을 비활성으로 그리고, label 아래의 설명 줄에 선언된 설명 대신 그 거부를 보인다. 각 호출의 거부는 다른 키체인 실패처럼 오류 표시 경로로 간다.

### 사이드바 세트

페이지는 선언에서 그린다. 섹션에는 이름이 없으므로 묶음에는 제목도 설명도 없다. 설계의 renderSets가 제목 없이 줄을 그리기 때문이다. SetList 항목은 세트마다 한 줄, 고른 세트의 편집기를 그 줄 바로 아래에, 마지막에 버튼 새 세트를 그린다. 줄들은 묶음의 카드 없이 페이지에 바로 `u-4` 간격으로 서고, 버튼 새 세트는 그 아래 줄의 시작에 자기 너비로 선다. 디자인이 `.sets`를 그리는 대로다. 프로젝트 범위에서 세트의 범위 표시는 버튼 아래 줄에 선다. 세트가 없는 목록은 버튼 위에 줄 `세트가 없다. 새 세트를 만들어 사이드바에 보여 줄 섹션을 고른다.`를 보인다. 모든 host에서 [목록의 tree](regions/settings-look.json)와 그 [case](cases/regions/settings-look.json)가 지킨다. 편집기는 SetEditor 컴포넌트가 그리며, 페이지는 SetEditor 항목을 선언하지 않는다.


페이지 사이드바 세트의 제목은 `사이드바 세트`, 설명은 `사이드바에 보여 줄 섹션 묶음. 어느 변에 놓을지는 작업 공간과 플러그인에서 고른다.`이다. 세트는 범위 규칙을 따르므로 범위 컨트롤을 보인다.

### 동작

페이지 동작의 제목은 `동작`, 설명은 `언어, 메모리, 알림.`이다. 이 페이지의 행은 모두 전역 전용이므로 페이지 머리는 범위 컨트롤 대신 배지 `전역 전용`을 보인다.

묶음 `언어`, 설명 `애플리케이션 메뉴의 언어. 자동은 시스템 언어를 따르고, 목록에 없으면 영어다.`

| 라벨 | 컨트롤 | 선택지 | 기본값 | 범위 |
| --- | --- | --- | --- | --- |
| `언어` | 셀렉트 | `자동 (시스템)`(`auto`), `한국어`(`ko`), `English`(`en`), `日本語`(`ja`) | `auto` | 전역 전용 |

묶음 `메모리`, 설명 `메모리 절약을 켜면 숨긴 지 정한 시간이 지난 탭을 내리고, 다시 보일 때 저장된 상태로 연다.` 이 묶음의 행은 모두 전역 전용이다.

| 라벨 | 컨트롤 | 선택지 또는 범위 | 기본값 | 의존 |
| --- | --- | --- | --- | --- |
| `보기 프로세스`(설명 `새로 여는 보기부터 적용된다.`) | 세그먼트 | `플러그인마다 하나`(`plugin`), `카드마다 하나`(`view`) | `plugin` | 없음 |
| `메모리 절약` | 스위치 | 켬, 끔 | 켬 | 없음 |
| `숨긴 뒤 내리기까지` | 단위 `분`이 붙은 슬라이더 | 5–480 | 120 | 들여 쓴다. `메모리 절약`이 꺼지면 비활성 |

묶음 `알림`은 [알림](notifications.ko.md#설정)을 따른다. 이 묶음의 키는 `toastStyle`, `noticeCenterStyle`, `quietToasts`, `autoDismissProblemToasts`, `problemToastDismissSeconds`이며, 이 묶음의 행은 모두 전역 전용이다.

### 진단

페이지 진단의 제목은 `진단`, 설명은 `문제를 추적할 때만 켠다.`, 배지는 `전역 전용`이다.

`diagnostics.performance`는 영구 성능 트레이스([성능 트레이스](performance-trace.ko.md))의 스위치다. 불리언이며 기본값은 false이므로, 사람이 켜지 않는 한 release는 trace를 기록하지 않는다. false인 동안 어떤 계층도 성능 기록 작업을 하지 않는다. event를 만들지도 저장하지도 않는다. true로 바꾸면 계층이 trace의 event를 `logs/` 아래 event 파일에 저장하고, 다시 false로 돌리면 다음 이벤트 경계에서 저장이 멈춘다. event 파일과 회전은 설정이 아니라 [event 계약](logging.ko.md#파일)이 정한다.

`diagnostics.log`는 event 로그의 [정책](logging.ko.md#정책)이다. `lifecycle`, `input`, `call`, `io`, `frame` 가운데 일부 class에 대해 저장할 가장 낮은 심각도(`off`, `error`, `warn`, `info`, `debug`, `trace`)를 이름 붙이는 객체다. 이름이 없는 class는 `error`만 저장하는 기본 정책을 따른다. 기본값 `{}`는 모든 class에서 `error`만 저장하므로, 표시 경로가 보이는 모든 오류의 기록이 남는다. 설정 파일로 지정하며, 다섯 class 밖의 이름과 여섯 수준 밖의 값은 설정 이름을 담은 오류로 거부된다. 페이지가 정책을 host에 보내면 host가 `<config-dir>/log-policy.json`을 쓰고, 모든 프로세스는 파일이 바뀔 때 이를 적용한다.


## 플러그인

플러그인 페이지는 불러온 플러그인의 설정을 담는다. 플러그인의 설정, 섹션, 사이드바 선택은 불러온 manifest에서 오기 때문이다. 플러그인은 표면, 섹션, 설정, 계정을 함께 제공하는 한 단위다. 플러그인 참조를 담는 플러그인 설정의 각 컨트롤은, 값이 불러온 플러그인을 가리키지 않으면 배지 `<id> 필요`(warn)를 보인다([의존과 검증 규칙](#의존과-검증-규칙)). 불러오지 않은 플러그인은 창과 카드 선택자를 선언하지 않으므로, 플러그인 페이지는 정보 카드만 그리고 사이드바 묶음을 보이지 않는다. 값이 없는 플러그인 설정은 값이 빈 선택지 `선택`을 고른 상태로 보인다: 셀렉트는 `선택`을 맨 앞에, 그 뒤에 category의 불러온 켜진 플러그인을 이름으로 나열하고, 값이 있는 설정은 플러그인만 나열한다. 셀렉트의 접근 이름은 항목의 label이다. `docs/spec/cases/settings-category-select.json`의 각 case는 category 셀렉트의 선택지와 보이는 글자를 준다([workbench case](host-contract.ko.md#workbench-cases)의 `settings.plugins.category-select-lists-the-prompt`).

플러그인 페이지는 설치됨, 찾아보기, 플러그인마다 한 페이지다. 페이지는 플러그인의 설명, 버전, 사이드카를 보여 주고 플러그인 작업을 실행한다. 플러그인 작업은 [애플리케이션의 플러그인 작업](installation.ko.md#애플리케이션-안의-plugin-작업)이, 작업이 적용하는 상태 변화는 [변경 적용](installation.ko.md#변경-적용)이 정의한다.

### 설치됨

페이지 설치됨의 제목은 `설치된 플러그인`, 설명은 `켜고 끄기, 업데이트, 문제 고치기. 하나를 누르면 그 플러그인의 정보와 설정이 한 페이지에 있다. 새로 찾는 일은 ‘찾아보기’ 화면에서 한다.`이며, 범위 컨트롤이 없다.

페이지는 `installed.json`이 나열하거나 창이 불러온 플러그인의 행을 보인다. 각 행은 요소 `core.settings-tab.plugin-row`이며 항목은 플러그인 id다. 행 앞에는 해당할 때 다음 행을 보인다. 이 행들은 플러그인 행과 같은 부분(이름, 메타 줄, 배지, 버튼)으로 그린다.

- 레지스트리 인덱스가 더 새로운 core release를 나열하면 core 업데이트 행: 이름 `core`, 메타 줄 `core · v<running>`, 배지 `업데이트 <available>`(acc), 릴리스 페이지 링크(`core.app.release`를 실행), 버튼 `업데이트`(`core.app.update`를 실행). 이 행은 요소 `core.settings-tab.plugins.app`이고 링크는 `core.settings-tab.plugins.app-release`, 버튼은 `core.settings-tab.plugins.app-update`이며, 받을 수 있는 release에 맞지 않는 설치된 plugin마다 안내 요소 `core.settings-tab.plugins.incompatible`을 보인다. 업데이트 규칙은 [애플리케이션 업데이트](installation.ko.md#애플리케이션-업데이트)에 있다. 나열된 release가 맞지 않는 설치된 플러그인마다 알림 `<id> <installed> (<range>): <available>에 맞는 최신 버전 <version>`을 보인다. 맞는 버전이 없으면 `<id> <installed> (<range>): <available>에 맞는 버전 없음`이다. 알림은 요소 `core.settings-tab.plugins.incompatible`이다. 행의 링크는 요소 `core.settings-tab.plugins.app-release`이며 이름은 `릴리스 페이지`이고, 버튼은 요소 `core.settings-tab.plugins.app-update`다.
- 오래된 사이드카마다 행: 사이드카 이름, 메타 줄 `사이드카 · <id> · v<running>`이며 `<id>`는 사이드카 id다. 오래된 상태는 package를 나열하지 않는다, 배지 `업데이트 <installed>`(acc), 버튼 `세션 <sessions>개를 끝내고 적용`. 선언되지 않은 사이드카에는 `세션 <sessions>개를 끝내고 종료`. 각 버튼은 `core.plugins.replace {sidecar}`를 실행한다. 선언되지 않은 사이드카의 실행 중인 서비스는 설치된 쪽을 `선언 없음`으로 보인다. 서비스가 version을 보고하지 않은 실행 쪽, 즉 이전 버전의 서비스는 `이전 버전`으로 보인다.

페이지는 도구 행, 행들의 카드(core 업데이트 행, 오래된 사이드카 행, 플러그인 행), 찾아보기를 여는 카드의 순서로 선다. 도구 행과 찾아보기 카드는 행들의 카드 바깥에 선다.

도구 행은 감싸는 한 줄이며, 간격은 `u-4`, 아래 여백은 `u-6`이고, 다음을 가진다.

- 너비 `set-tool-search-w`의 Search([컨트롤](#컨트롤)), placeholder `설치된 플러그인 찾기`. `core.settings-tab.search {query}`를 실행한다. 검색은 플러그인의 이름, id, 설명, 분류 이름과 맞춘다.
- 거르기. 접근 라벨 `거르기`이고 보이는 라벨이 없는 Segmented([컨트롤](#컨트롤))의 선택지 `전체 <n>`, `사용 중 <n>`, `꺼짐 <n>`, `업데이트 <n>`, `문제 <n>`. 각 선택지는 `core.settings-tab.filter {filter}`를 `all`, `active`, `disabled`, `updates`, `problems` 중 하나로 실행한다. `updates` 필터는 `core.plugins.show-updates`가 고르는 필터다.
- 줄의 남은 자리 뒤의 버튼 `모두 업데이트 (<n>)`(sm). 업데이트가 있는 플러그인 행이 있을 때 보인다. `<n>`은 업데이트가 있는 플러그인 행의 수다. `core.plugins.update-all`을 실행하며, 이 명령은 세어진 플러그인 행만 갱신한다. core 행과 사이드카 행은 세지 않고 각자의 `업데이트` 버튼을 쓴다.

행은 왼쪽부터 plugin의 [Mark](projects.ko.md#mark), 배지를 포함한 이름, 메타 줄 `분류 · 패키지 또는 키 · v<버전> · 만든 이`을 보인다. 메타 줄은 불러온 manifest가 선언한 첫 plugin category의 label(창이 불러오지 않은 plugin은 registry 항목이 나열한 첫 category의 label), key, 알려진 경우의 version, 그리고 만든 이가 `soksak`이 아닐 때의 만든 이이며, 값이 없는 부분은 뺀다. category의 label은 `workbench.json`의 `categoryLabels`에서 category 이름에 대응하는 값이고, 값이 없는 category는 plugin이 선언한 이름을 보인다. 만든 이는 [plugin manifest](plugins.ko.md#pluginjson)의 `maker`이며 [registry index](installation.ko.md#registry-index)가 복사한다. `soksak`의 plugin은 만든 이를 보이지 않는다. 행의 오른쪽에는 다음 순서로 버튼이 있다.

플러그인 행은 두 열의 grid다. 왼쪽은 lead(문자 아이콘, 배지를 포함한 이름, 메타 줄)이고, 오른쪽은 260 point 너비의 동작 열이다. 동작은 그 열의 시작에 한 줄로 `u-4` 간격을 두고 선다. 두 열의 간격은 16 point이다. 행은 위아래 10 point, 시작과 끝 14 point의 여백을 가지며, 첫 행을 뺀 모든 행은 위에 구분선이 있고, 그 폭은 행의 높이에 더해진다. `bp-row-narrow`(480 point)보다 좁은 목록에서는 동작이 lead 아래에 `u-2`(4 point) 간격으로, 행의 시작부터 선다.

lead는 문자 아이콘과 머리를 `set-plugin-lead-gap`(10 point) 간격으로 가진다. 배지를 포함한 이름은 머리의 첫 줄이다. 이름은 `set-text`의 굵기 550이고, 배지는 그 뒤에 `set-plugin-lab-gap`(6 point) 간격으로 서며, 줄의 높이는 적어도 `set-plugin-lab-min-h`(22 point)이며 둘은 그 가운데에 선다. 메타 줄은 그 아래 `set-plugin-meta-gap` 밑의 한 줄이다. 메타 줄은 11 point 등폭 글꼴과 fg3 토큰을 쓰며, 행이 좁아 들어가지 않으면 끝을 말줄임표로 줄인다. 메타 줄 아래에는 실행 중인 작업의 줄과, core 업데이트 행에서는 알림이 각각 자기 줄로 선다. core 업데이트 행의 릴리스 링크는 작은 ghost 버튼이고, 버튼 `업데이트`는 모든 행의 버튼처럼 작다. 동작의 key는 플러그인과 동작의 이름을 담는다. 한 행에 없는 플러그인이 둘 이상일 수 있으므로, 필요한 플러그인을 설치하는 동작의 key는 그 플러그인도 담는다: `<plugin>:install-dependency:<required>`.

1. 없는 필요 플러그인의 `<필요 이름> 설치`(sm). 필요 플러그인에 대해 `core.plugins.install {plugin}`을 실행한다.
2. 업데이트가 있으면 `업데이트`(sm). `core.plugins.update {plugin}`을 실행한다.
3. 스위치 `<이름> 사용`. 값에 따라 `core.plugins.enable {plugin}` 또는 `core.plugins.disable {plugin}`을 실행한다.
4. 디자인 icon `settings-right`를 그리는 작은 ghost icon 전용 Button(`size` sm, 24 points) `<이름> 정보와 설정`(제목). `core.settings-tab.plugin {plugin}`을 실행해 플러그인 페이지를 연다.

행의 배지는 다음 순서로 나온다.

| 배지 | 톤 | 조건 |
| --- | --- | --- |
| `꺼짐` | neutral | `installed.json`이 플러그인을 끔으로 나열한다 |
| `업데이트 <latest>` | acc | 설치 버전이 `latest`보다 오래되었다 |
| `개발 빌드` | warn, 제목 `설치 <v> > 배포 <v>` | 설치 버전이 가장 새 배포 버전보다 새롭다. 버전은 숫자로 비교한다 |
| `<id> 필요` | warn | `dependencies`에 적힌 플러그인이 설치되지 않았다 |
| `필요한 플러그인 없음` | warn | 상태 `requires`: 창의 불러와 켜진 플러그인 가운데 이 플러그인이 요구하는 분류의 플러그인이 없다([플러그인 분류](plugins.ko.md#plugin-categories)) |
| `창을 다시 불러오면 적용` | warn | 상태 `reload`: `installed.json`이 창이 불러온 것과 다르다([변경 적용](installation.ko.md#변경-적용)) |
| `불러오지 못함` | warn | 상태 `refused`: 창이 플러그인의 항목이나 manifest를 거부했다 |

문제가 있는 행은 `dependencies`의 플러그인이 없거나, 상태가 `requires`이거나, 상태가 `refused`인 플러그인의 행이다. 필터 `문제`와 메뉴 배지는 문제가 있는 행을 센다.

플러그인 행은 core 행과 사이드카 행 뒤에 정렬한다. 문제가 있는 행이 먼저, 업데이트가 있는 행이 다음, 나머지가 마지막이다. 각 묶음 안에서는 이름 순서다.

이름 순서는 두 플러그인 이름을 대소문자를 구분하지 않고 글자마다 비교하며, 다른 이름의 앞부분인 이름이 먼저다. 공백, 숫자, 글자가 아닌 다른 ASCII 문자가 먼저, 한글 음절이 다음, 나머지 문자가 마지막이며, 각 묶음 안에서는 code point 순서다. 대소문자만 다른 이름은 code point 순서다. 모든 workbench가 이 순서를 쓴다. 결정: 언어를 주지 않은 `localeCompare`는 시스템의 언어를 따르므로, 같은 플러그인이 한국어 시스템의 web view와 mygo, gpuikit에서 다른 순서로 나왔다.

실행 중인 작업은 모든 행의 모든 동작을 비활성으로 만들고, 그 플러그인의 행에 `<plugin> <action> 진행 중`을 보인다. 실패한 작업의 오류는 행 아래에 보인다. host가 보류한 플러그인([영구 서비스](persistent-services.ko.md#updates))은 오류와 함께, 보류 항목의 동작에 따라 `세션 <n>개를 끝내고 업데이트`, `세션 <n>개를 끝내고 설치`, `세션 <n>개를 끝내고 사용` 가운데 하나의 버튼을 보인다. 이 버튼은 `{plugin, end: true}`로 `core.plugins.update`, `core.plugins.install` 또는 `core.plugins.enable`을 실행한다. `<n>`은 플러그인 사이드카의 `sessions` 합이다. 어떤 `sessions`가 `null`이면 버튼이 없다.

행 아래에는 점선 카드 `플러그인 찾아보기`가 있다. 카드는 `카탈로그 <N>개 중 <M>개를 더 설치할 수 있다. 분류·만든 이로 거르고, 설치 전에 필요한 것을 확인한다.`를 말한다. `<N>`은 카탈로그 개수이고 `<M>`은 설치되지 않은 카탈로그 플러그인 수다. 버튼 `찾아보기`(primary, search 아이콘)는 `core.settings-tab.nav {page: "browse"}`를 실행한다. 필터에 맞는 행이 없으면 행의 카드가 설정 행의 안쪽 여백으로 `맞는 플러그인이 없다.`를 보인다.

카드는 한 줄이며 두 부분으로 이루어진다. 왼쪽에 제목과 글, 오른쪽에 버튼이 있다. 제목은 굵고, 선언 metric set-text의 12.5 point 크기다. 카드는 line 토큰의 점선 테두리와 10 point 모서리를 가지며, 위에 14 point의 여백, 위아래 12 point와 시작과 끝 14 point의 안쪽 여백, 두 부분 사이 12 point의 간격을 가진다.

### 찾아보기

페이지 찾아보기의 제목은 `플러그인 찾아보기`, 설명은 `카탈로그 <N>개. 분류를 고르고, 하나를 누르면 설치 전에 자세히 본다.`다. 범위 컨트롤이 없다. 페이지는 `workbench.json`의 선언 페이지 `browse`다. 디자인이 찾아보기에 묶음 설명을 그리지 않으므로 section `플러그인 찾아보기`에는 설명이 없고, 페이지 머리가 카탈로그 개수 `<N>`과 함께 설명을 보인다.

- Search([컨트롤](#컨트롤)), placeholder `이름, 기능, 만든 이로 찾기`는 `core.settings-tab.browse {query}`를 실행한다. 카탈로그 플러그인의 이름, id, 패키지, 설명, 만든 이와 맞춘다.
- select `정렬`은 검색 줄에 있다. `installs`(설치 많은 순), `updated`(최근 업데이트 순), `name`(이름 순)을 고르며 `core.settings-tab.browse {sort}`를 실행한다.
- 분류 칩(요소 `core.settings-tab.browse-category`)은 검색 줄 아래의 상자 `core.settings-tab.browse-categories`에 있으며, 상자는 칩을 줄바꿈한다. `전체`와 `workbench.json`의 `categoryLabels`에 있는 plugin 분류 열 개를 그 선언이 나열한 순서대로 보인다(`agent`, `terminal`, `edit`, `web`, `git`, `lang`, `data`, `side`, `theme`, `tool`, 디자인의 순서다). 칩 순서의 출처는 이 선언의 순서뿐이다. 각 칩은 검색, 세그먼트, 스위치가 남기는 카탈로그 플러그인 중 그 분류의 개수를 보인다. 그런 플러그인이 없는 칩은 `전체`를 빼고 비활성이다. 고른 분류의 칩이 켜져 있다. 누르면 `core.settings-tab.browse {category}`를 실행하며 값은 `all` 또는 분류 이름이다.
- 세그먼트 `모두`, `공식`, `커뮤니티`(요소 `core.settings-tab.browse-maker`)는 `core.settings-tab.browse {maker}`를 실행하며 값은 `all`, `official`, `community`다. `official`은 만든 이가 `soksak`인 카탈로그 플러그인이고, `community`는 그 밖의 모든 플러그인이다.
- 스위치 `설치한 것 숨기기`(기본 끔)는 `core.settings-tab.browse {hideInstalled}`를 실행한다. 이름은 스위치 뒤에 `u-4` 간격으로, `set-text-sm` 크기와 fg2 token의 글자로 보인다.
- 개수 줄은 `<N>개`를 보이며, 검색어, 세그먼트, 칩이나 스위치가 목록을 거르면 `<matched>개 / <N>`을 보인다. `<matched>`는 필터가 남기는 카탈로그 행 수이고, 첫 페이지의 행 수가 아니다(디자인의 개수).

행 하나가 카탈로그 플러그인 하나다. 행은 이름(버튼, 굵게), 필요한 플러그인이 설치되지 않았으면 배지 `<id> 필요`(warn), 말줄임표로 끝나는 한 줄 설명, 그리고 아래 정렬 문단이 주는 분류, 만든 이, 설치 수, 업데이트 날짜의 메타 줄을 보인다. 행은 [설치됨](#설치됨)의 행처럼 같은 두 열로 카드 안에 서고, 맞는 것이 없다는 줄도 그 안에 선다. 행의 오른쪽에는 다음이 보인다.

- 설치되지 않은 플러그인이면 `설치`(primary, sm, plus 아이콘). `core.plugins.install {plugin}`을 실행한다. 플러그인의 dependencies는 [dependencies](plugins.ko.md#pluginjson)가 정한 대로 함께 설치된다.
- 설치되어 켜져 있으면 배지 `설치됨`(ok).
- 설치되어 꺼져 있으면 배지 `설치됨 · 꺼짐`(neutral).

행을 누르면 `core.settings-tab.plugin {plugin}`을 실행해 뒤로 가기 링크 `찾아보기`가 있는 플러그인 페이지를 연다.

목록은 한 번에 30개 행을 보인다. 더 맞는 행이 있으면 버튼 `<n>개 더 보기`가 나온다. `<n>`은 누를 때 더해지는 행의 수다. 30개이고, 마지막 행에서는 더 적다. 버튼(secondary, md)은 카드 아래의 시작 쪽에 서고, `core.settings-tab.browse {more: true}`를 실행한다. 맞는 것이 없으면 `맞는 플러그인이 없다.`를 보인다.

행은 select `정렬`이 고른 순서로 나열한다. `installs`(설치 많은 순)는 설치 수가 많은 행부터 두고, `updated`(최근 업데이트 순)는 갱신 날짜가 최신인 행부터 두며 날짜가 없는 행은 마지막에 둔다. `name`(이름 순)은 [이름 순서](#설치됨)다. 설치 수나 갱신 날짜가 같으면 이름 순이다. 기본값은 `installs`다. 설치 수는 1000 미만이면 그대로의 수이고, 10000 미만이면 소수 한 자리의 천 단위, 10000 이상이면 소수 없는 천 단위다(예: `1.2k`, `12k`). 레지스트리 인덱스는 plugin마다 만든 이, 분류, 갱신 날짜, 설치 수를 나열하고, 페이지는 만든 이로 거른다. 행은 manifest와 인덱스가 제공하는 필드만 보인다. 찾아보기의 행은 `soksak`이 만든 plugin일 때 이름 옆에 배지 `공식`을 보이고, 누락된 의존의 배지 `<id> 필요`, 설명, 그리고 메타 줄 `<분류 label> · <만든 이> · 설치 <설치 수> · 업데이트 <날짜>`를 보인다. 분류 label은 `전체` 칩을 고른 동안만 보인다. 설치 수는 1000 미만이면 그대로 쓰고, 그 밖에는 소수 한 자리의 `<k>k`(10000 미만)이거나 소수 없는 `<k>k`(10000 이상)다. 분류 label과 만든 이는 레지스트리 항목의 값이고, 날짜는 갱신 날짜의 상대 날짜로, 현재 날짜부터 세며 프로젝트 목록과 같은 형식이다: `오늘`, `어제`, 최근 일주일 안은 `<n>일 전`, 그 이전은 `<M>월 <D>일`. 값이 없는 부분은 뺀다. 레지스트리가 실행 중인 core에 맞는 버전을 나열하지 않으면 메타 줄은 `core <running>에 맞는 버전 없음`으로 끝난다. 업데이트 날짜가 `YYYY-MM-DD` 형식의 날짜가 아닌 레지스트리 항목은 플러그인 행 전체를 거부한다. 상태 읽기가 실패하고, 그 오류는 플러그인, 날짜, 형식을 밝힌다. x.y.z가 아닌 설치 version이나 레지스트리 version은 업데이트 확인을 실패시킨다. 설정 탭이 닫히고 비교 오류가 오류 표시에 나타난다.

`core.settings-tab.browse`와 `core.settings-tab.search`는 아래 순서로 탭의 상태를 바꾼다. 모든 registry의 parameter 검사([명령 parameter](exposure.ko.md#command-parameters))가 먼저 돌므로, params schema가 허용하지 않는 member를 가진 요청은 탭이 실행하지 않는다. 거부는 모두 code -32602(invalid params)이며 상태의 member를 하나도 바꾸지 않는다:

| 명령 | 요청 | 거부 |
| --- | --- | --- |
| `core.settings-tab.browse` | 문자열이 아닌 `query`, boolean이 아닌 `hideInstalled`, 선택지 밖의 `maker`, `category`, `sort`, boolean이 아닌 `more`, 또는 schema가 이름 짓지 않은 member | parameter 검사의 거부. 예: `invalid params for core.settings-tab.browse` |
| `core.settings-tab.browse` | `more: false` | `more must be true` |
| `core.settings-tab.search` | `query` 없음 | `command core.settings-tab.search: parameter query is required` |
| `core.settings-tab.search` | 문자열이 아닌 `query` | `invalid params for core.settings-tab.search` |

표가 거부하지 않는 요청은 이름 지은 member를 각각 정하고, `more`가 아닌 member는 첫 30개 행을 다시 보인다. status `core.settings-tab`은 다섯 선택을 `browse`의 `query`, `hideInstalled`, `maker`, `category`, `sort`로 알린다. `docs/spec/cases/settings-tab-commands.json`의 `browse`와 `search` case가 이 규칙을 담고, 페이지, mygo workbench, gpuikit workbench가 그 case를 돌린다.

### 플러그인 페이지

플러그인 페이지는 머리 하나를 가진다. 위의 뒤로 가기 링크, 제목(플러그인 이름), 설명, `사용` 행(스위치와 설치 버전)이다. 제목은 한 번만 보이며, 머리는 다른 제목을 갖지 않는다. 이름, id, 버전, 설명, 섹션, 설정, 계정, 분류는 불러온 manifest에서 온다. 최신 버전과 취소 여부는 레지스트리 인덱스에서 온다([레지스트리 인덱스](installation.ko.md#registry-index)). 레지스트리 항목의 설명은 manifest가 불러와지지 않은 동안에만 대신 보인다. installed.json만 나열하는 플러그인의 플러그인 페이지는 이름으로 플러그인 id를 쓰며 설명이 없다. 설명 줄은 요소 `core.settings-tab.plugins.about`이며, 플러그인에 설명이 있을 때만 보인다.

설치 전 페이지는 다음을 보인다.

- plugin의 [Mark](projects.ko.md#mark), 이름, maker가 `soksak`이면 이름 뒤의 배지 `공식`(neutral), 메타 줄 `<package or key> · v<latest>`, 버튼 `설치`(primary, plus 아이콘)를 가진 카드 행. 필요한 플러그인이 설치되지 않았으면 버튼은 `<필요 이름>와 함께 설치`가 되며, 그런 플러그인의 이름을 모두 `, `로 잇는다. 필요한 플러그인은 플러그인 행의 `dependencies`이며([plugin 상태](installation.ko.md#plugin-상태와-명령)), 그 순서를 따른다.
- 정보 행. 각각 라벨이 라벨 영역에, 값이 컨트롤 열의 끝에 `set-text-sm` 크기와 fg2 token으로 서는 설정 행이다.

| 라벨 | 값 |
| --- | --- |
| `분류` | 레지스트리 항목의 plugin category label, 또는 인덱스가 나열하지 않으면 `—` |
| `만든 이` | 레지스트리 항목의 만든 이, `soksak`이면 ` (공식)`을 붙이고, 인덱스가 나열하지 않으면 `—` |
| `설치 수` | 레지스트리 항목의 설치 수, [찾아보기](#찾아보기)와 같은 형식 |
| `업데이트` | 레지스트리 항목의 갱신 날짜의 상대 날짜(프로젝트 목록과 같은 형식), 인덱스가 나열하지 않으면 `—` |
| `필요` | `dependencies`의 이름을 id 순서로 쓴다. 설치되어 있으면 배지 `있음`(ok), 플러그인과 함께 설치되면 `함께 설치됨`(warn), 그 밖에는 `없음` |
| `사이드카` | 사이드카 각각의 이름과 범위, 없으면 `없음` |
| `더하는 것` | 불러온 manifest의 `사이드바 섹션 <n> · 설정 <n> · <기여>`, manifest가 불러와지지 않았으면 `—` |

- 상자 아래의 줄 `설치하면 왼쪽 ‘설정이 있는 플러그인’에 들어오고, 이 페이지에 그 설정이 나타난다.`. 컴포넌트 세트의 note `settingsSectionNote`다.

`docs/spec/cases/settings-plugin-preview.json`의 각 case는 한 플러그인 상태에서 찾아보기의 행과 그 글자와 동작, 그리고 카탈로그 플러그인의 설치 전 페이지의 카드 행, 정보 행, note를 준다. page, mygo workbench, gpuikit workbench가 이 case를 실행한다.

설치 후 페이지는 다음 행을 가진 정보 카드를 보인다.

- `사용`: 스위치 `<이름> 사용`. 값에 따라 `core.plugins.enable` 또는 `core.plugins.disable`을 실행한다. 메타 줄은 `<분류> · <패키지> · 설치 <버전>`을 보이고, 이어서 ` · 최신` 또는 ` · 배포 <버전>`, 그다음 사이드카를, 이어서 plugin의 기여를 `<point> <n> · <state>`로 보인다. 각 기여는 상태의 label(`연결됨`, `제공자 없음`, `version 불일치`, `오류`)을 쓰며 ` · `로 잇는다. 배지 `개발 빌드`는 목록과 같이 보인다. 업데이트가 있으면 버튼 `<배포 버전>로 업데이트`(sm)가 나오며, `core.plugins.update {plugin}`을 실행한다.
- `필요`: `dependencies`의 플러그인이 설치되지 않았을 때만 있는 행. 경고 줄 `필요한 <이름>(<키>) 플러그인이 설치되어 있지 않다.`를 경고 색과 경고 아이콘으로, 다른 행이 이름 아래 두는 설명 대신 보인다. 버튼 `<이름> 설치`(primary, sm)를 보인다. 버튼은 그 플러그인에 `core.plugins.install {plugin}`을 실행한다.
- `제거`: 설명 `설정 값은 남겨 두고, 다시 설치하면 이어서 쓴다.`와 버튼 `제거…`(danger, sm). 누르면 버튼 `취소`(ghost, sm)와 `제거`(danger, sm)를 보인다. `제거`는 `core.plugins.remove {plugin}`을 실행하고 설치됨으로 돌아간다.

보류된 작업과 플러그인 행의 오류 줄은 플러그인 페이지의 `사용` 행에도 나타난다. 행의 컨트롤 열에 있는 부분은 모든 설정 행처럼 줄을 바꾸는 한 줄로 열의 끝에 선다.

정보 카드는 플러그인의 기여마다 한 줄을 보인다: `<point> 기여 <n>: <state>`. `<n>`은 플러그인 `contributes`에서 항목의 번호다. 이 줄들은 카드 상자의 첫 줄들이며, 각각 설정 행의 안쪽 여백을 가진다. 줄은 요소 `core.settings-tab.plugins.contribution`이며, 상태는 `연결됨`(connected), `제공자 없음`(provider-missing), `version 불일치`(version-mismatch)다. 잘못된 기여(invalid)는 상태 대신 `<point> 기여 <n>: <reason>`을 보이며, 같은 글이 오류 표시 경로로 가서 오류로 표시된다. 기여가 맞게 되면 오류를 거둔다.

정보 카드 아래에는 다음 순서로 묶음이 있다: `계정`, 선언된 설정 페이지의 섹션(또는 `설정`), `섹션`, `창 사이드바`, `카드 사이드바`. 묶음은 제목과 설명을 보인다. `계정`은 `에이전트 CLI 계정.`, `설정`은 `플러그인이 선언한 설정.`, `섹션`은 `이 플러그인이 사이드바에 제공하는 섹션.`이다. 묶음 `설정`은 플러그인이 설정 페이지를 선언하지 않았을 때만 보이며, `이 플러그인에는 설정이 없다.`를 보인다. 다른 묶음은 비어 있으면 보이지 않는다.

묶음 `계정`은 [계정](plugins.ko.md#accounts)을 선언한 플러그인에만 있다. 계정 목록은 계정마다 행 하나를 가진다. 행의 요소는 `core.settings-tab.account`이고 `id`를 가진다. 행은 계정 식별자를 monospace로, 종류 값(`claude` 또는 `codex`, monospace, 툴팁은 종류 글, 요소 `core.settings-tab.account-kind-value`)을, 로그인 상태를 배지로 보인다(login이 실행되는 동안 `로그인 중`은 tone acc, `로그인됨`은 tone ok이고 `until`이 있으면 `<until>까지` 설명을 함께 보인다. `로그인 안 됨`은 tone neutral이고 작은 버튼 `로그인`을 함께 보인다). 사용량 줄도 보인다. 버튼 `취소`, `로그아웃`은 로그인 상태를 따르고, 제목이 `<id> 계정 제거`이고 디자인 icon `settings-close`를 그리는 작은 ghost icon 전용 Button(`size` sm, 24 points)이 글 `삭제`를 대신해 계정을 지운다. 요소는 각각 `core.settings-tab.account-login`, `account-login-cancel`, `account-logout`, `account-remove`다. 로그인의 source 캡션은 요소 `core.settings-tab.account-source`이며, 라벨은 source 글이다. 계정에는 이름 바꾸기가 없다. 마지막 행 `새 계정`은 placeholder `새 계정 식별자`의 칸(`core.settings-tab.account-id`), CLI 종류 셀렉트(`core.settings-tab.account-kind`), 버튼 `추가`(`core.settings-tab.account-add`)를 가진다. 칸이 비었거나 `^[a-z0-9_-]{1,40}$` 형식 밖의 식별자를 가지면 `추가`는 비활성이다. 칸은 monospace이고, 셀렉트는 토큰 `set-account-kind-w`로 110px 너비이며, 버튼은 plus 아이콘을 가진 primary 버튼이다. 거부된 식별자는 칸 아래에 `소문자, 숫자, _ - 만 쓸 수 있다.` 또는 `이미 있는 식별자다.` 줄을 보인다. 묶음의 명령은 `core.accounts.add`, `core.accounts.remove`, `core.accounts.login`, `core.accounts.login-cancel`, `core.accounts.logout`이며 각각 `{plugin, ...}`을 받는다. 페이지의 스크롤 영역은 요소 `core.settings-tab.pane`이다. 새 계정 행의 종류 선택은 사람이 다른 종류를 고르기 전까지 선언의 첫 종류를 고른다. 선언이 더 이상 이름 붙이지 않는 종류의 계정은 그 종류 값을 종류 글로 보인다.

manifest가 선언한 설정 페이지는 섹션을 선언 순서로 보인다. 각 섹션은 label과 description을 가진 Section이고, 각 item은 [선언된 페이지](#선언)가 그리듯 item이 이름 지은 컴포넌트로 그린다. key가 있는 item은 값을 `<plugin>.<key>`에 저장하고, `dependsOn`은 같은 plugin의 key를 가리킨다. 선언된 페이지의 label과 description은 plugin 페이지에 보이지 않는다. 검색 결과와 바뀐 key의 다시 그리기도 같은 item으로 plugin 행을 그린다.

묶음 `섹션`은 플러그인이 선언한 섹션 이름을 읽기 전용 칩으로 보인다.

묶음 `창 사이드바`의 설명은 `이 플러그인의 탭이 포커스 카드의 활성 탭인 동안 쓰는 창 사이드바. 세트를 고른 변만 바뀌고, 위에 있는 줄부터 자리를 잡는다.`다. 이 묶음은 스위치 없이 작업 공간 페이지의 사이드바 묶음과 같은 행 네 개의 목록을 보인다. 번호, 변 이름, 프로젝트 배지, 세트 셀렉트, ↑와 ↓ 버튼이다. 세트 셀렉트는 `core.settings.link {place: "window-<side>", plugin, set, scope}`를 실행한다. 순서는 `core.settings.change {key: "<plugin>.win.order", value, scope}`를 실행하며 `value`는 새 순서 전체다. 프로젝트 범위에서 프로젝트가 링크나 순서를 덮어쓴 행은 배지 `<project> 값`을 보인다. 프로젝트가 순서를 덮어썼으면 카드 아래 줄에 배지 `<project> 순서`(acc)와 버튼 `지우기`(reset 아이콘)를 보인다. 버튼은 `core.settings.reset {key: "<plugin>.win.order", scope: "project"}`를 실행하며 프로젝트 순서만 지운다. 디자인(sideGridC)이 이 줄을 카드 아래에 그리며, 링크는 지우지 않는다. 기본 순서는 `left`, `right`, `top`, `bottom`이다.

묶음 `카드 사이드바`의 설명은 `카드 안쪽 네 변. 세트를 고른 변만 보이고, 위에 있는 줄부터 자리를 잡는다. 순서는 이 플러그인의 카드에만 적용된다.`다. `card-<side>` 연결과 키 `<plugin>.card.order`로 같은 방식으로 동작한다. 표면을 가진 플러그인에만 보인다.

두 묶음은 제목을 전경색 12 point 굵기 650 글자로, 설명을 11.5 point 글자로 그린다. 줄은 테두리와 배경이 있는 카드 하나에 들고 순서 행의 치수를 따르며, 묶음 뒤에는 구분선을 그리지 않는다. 작업 공간이 숨긴 변의 창 줄은, 플러그인이 그 변에 세트를 연결하는 동안 이름 옆에 안내 `포커스 동안만 보임`을 보인다.

플러그인마다 선언이 허용하는 창 셀렉터와 카드 셀렉터가 있다. 플러그인은 자기 설정, 섹션, 계정을 선언하며, 핵심 페이지는 플러그인 이름이나 플러그인 설정을 코드에 적지 않는다.

### 플러그인 명령

`core.plugins.install`, `core.plugins.update`, `core.plugins.remove`, `core.plugins.enable`, `core.plugins.disable`은 `{plugin}`을 받고 자기 동작으로 host call `pluginsRun`을 실행한다. `core.plugins.install`, `core.plugins.update`, `core.plugins.enable`은 `end: true`도 받으며 이를 `pluginsRun`에 넘긴다. `plugin`이 비지 않은 문자열이 아니거나 `end`가 있으면서 `true`가 아니면 명령은 -32602(invalid params)로 실패한다. 작업이 실패하거나 다른 작업이 실행 중이면 host 오류로, host가 없으면 "plugin operations need a native host"로 실패한다. 명령은 host를 부르기 전에 작업을 `core.plugins`에 기록하고, 부른 뒤 결과를 기록한다.

`core.plugins.apply`는 창의 수정된 탭마다 묻고, [변경 적용](installation.ko.md#변경-적용)이 정한 대로 작업 공간을 다시 시작한다. 새로 시작하기 전에 `{reloaded: true}`로 답하고, 탭이 남으면 `{reloaded: false}`로 답한다.

`core.plugins.replace {sidecar}`는 host call `sidecarsReplace`를 실행한다([영구 서비스](persistent-services.ko.md#updates)). `sidecar`가 비지 않은 문자열이 아니면 -32602(invalid params)로, 교체가 실패하면 host 오류로 실패한다.

`core.plugins.registry {index}`는 host call `pluginsUseRegistry`를 실행하고 플러그인 상태를 다시 읽는다. `index`가 비지 않은 문자열이 아니면 -32602(invalid params)로, 인덱스를 읽거나 검사할 수 없으면 host 오류로 실패한다.

`core.plugins.update-all`은 매개변수를 받지 않는다. 업데이트가 있는 플러그인마다 id 순서로 host call `pluginsRun`을 action `update`로 하나씩 실행한다. 각 실행 뒤 플러그인 상태를 다시 읽고, 첫 실패에서 host 오류로 멈춘다. host가 없거나 다른 작업이 실행 중이면 "plugin operations need a native host"로 실패하며, 업데이트가 없으면 아무것도 하지 않는다.

`core.plugins.browse`는 설정 탭을 설치됨에서 연다. `core.plugins.show-updates`는 설정 탭을 필터 `updates`의 설치됨에서 열고 목록의 맨 위로 스크롤한다. 창 바에는 업데이트 컨트롤이 없다([창 도구](external-sidebars.ko.md#창-도구)). 설치됨의 메뉴 배지가 업데이트 수를 보이고, 필터 선택지 `업데이트 <n>`이 그 plugin을 나열한다.

페이지는 보일 때, 각 `plugins-changed` 이벤트 뒤, 각 `sidecars-changed` 이벤트 뒤에 host의 플러그인 상태와 오래된 사이드카를 읽는다. 페이지가 가진 것과 같은 값을 찾는 읽기는 아무것도 그리지 않는다.

host가 없는 browser 애플리케이션에서는 페이지가 불러온 플러그인만 `loaded`로 보이며, 동작은 없다.

## 선언

설정 페이지는 JSON 선언이다. 핵심 페이지는 `packages/workbench/workbench.json`의 `settingsPages` 배열에, 플러그인 페이지는 `plugin.json`의 `settings`에 선언한다. 파일의 다른 member는 핵심 페이지의 묶음이나 행을 선언하지 않는다. `rows` member가 `groups`를 가진 선언은 `workbench.json: rows.groups is not read; the core pages are declared in settingsPages`로 거부한다. 핵심의 메뉴 그룹은 같은 파일의 `settingsMenu` 배열에 순서대로 둔다: `[{ "id", "label", "pages" }]`이며, `pages`는 그 그룹이 보이는 `settingsPages`의 페이지 id를 나열한다. 핵심 선언 검사가 두 배열을 검증하며, 플러그인 리더는 읽지 않는다. `settings`는 페이지의 배열이다. 페이지의 형식은 다음과 같다.

- 페이지: `{ "id", "label", "title"?, "description", "scope"?, "sections" }`. `title`은 core 페이지의 페이지 머리 제목이며, `settingsPages`에서는 필수이고 1에서 40자이며, 플러그인 페이지에서는 거부된다(플러그인 페이지는 플러그인 이름을 그린다). `scope`가 `"global"`이면 페이지는 프로젝트가 아니라 컴퓨터의 것이며 `전역 전용` 배지를 보인다.

페이지 머리는 내용에 맞춰 자란다. 디자인 머리의 여백(위 16, 옆 24, 아래 14 point)을 쓰며, 고정 높이를 갖지 않는다. 머리는 pane 위에서 테두리 두께의 `rule` 선으로 끝나며, 이는 디자인 머리(`.c-head`)의 border-bottom이다.
- 섹션: `{ "id", "label", "description"?, "items" }`. 섹션의 라벨과 설명이 묶음 사이의 경계 라벨이다.
- 항목: `{ "component", "label", "description"?, "key" | "source", "default"?, "values"?, "min"?, "max"?, "step"?, "unit"?, "dependsOn"?, "validate"?, "command"?, "commands"?, "scope"? }`.
- 핵심 설정의 선택지는 그 설정의 저장소가 받아들이는 값이다([값](#값)). `language`의 선택지는 `auto`와 `workbench.json`의 `menuLanguages`다. 받아들이는 선택지마다 항목의 값과 라벨이 있어야 한다. 라벨이 없는 선택지는 페이지 구성을 실패시키고, 저장소가 받지 않는 선언된 값은 제시되지 않는다.

항목은 [컴포넌트 집합](#컨트롤)에서 컴포넌트를 고른다. 항목은 `key`(저장되는 설정) 또는 `source`(호스트 상태 또는 호스트가 계산하는 값)를 가지며 둘을 함께 갖지 않는다. `scope`가 `"global"`인 항목은 공통 전용이다. 프로젝트 범위에서 그 컨트롤은 비활성이며 `전역 전용` 배지를 보이고, 이는 그 범위의 페이지와 같다. 항목의 `scope`는 `key`가 필요하다. 항목의 `dependsOn`은 같은 페이지 Toggle의 key를 적은 문자열이며, 플러그인 페이지에서는 같은 플러그인의 key다. 항목은 그 스위치 아래에 들여 쓰고, 스위치가 꺼진 동안 비활성이다([의존과 검증 규칙](#의존과-검증-규칙)). 데이터 컴포넌트(Status, Badge, Chip)는 `source`가 필요하다. 리더는 다음 각 경우를 파일, 페이지, 섹션, 항목을 담은 오류로 거부한다.

- `settings`가 페이지의 배열이 아닌 경우. 설정 이름에서 선언으로 가는 평면 맵은 거부하며, 오류는 평면 형식이 제거되었다고 말한다;
- 페이지에 `description`이 없거나, 페이지 또는 섹션에 형식 밖의 필드가 있거나, `id`가 소문자 이름이 아니거나, `label`이 1자 이상 40자 이하가 아니거나, `description`이 1자 이상 200자 이하가 아니거나, `scope`가 `"global"`이 아니거나, 섹션이 없거나, `items`가 배열이 아닌 경우;
- 항목이 객체가 아니거나 항목 형식 밖의 필드를 가진 경우;
- `component`가 컴포넌트 집합에 없는 경우. SetList가 편집 중인 세트의 줄 아래에 그리는 SetEditor는 페이지 항목이 아니므로 같은 방식으로 거부한다;
- 플러그인 항목에서 `source`가 core 상태인 컴포넌트(LookPreview, SetList, SetupStatus, PluginHead, InstalledList, BrowseHead, BrowseRow, PluginRow). 플러그인 항목은 자기 플러그인이 선언한 상태만 읽으므로, 읽기 프로그램은 `component <name> reads a core status and is not allowed on a plugin page`로 거부한다;
- `label`이 1자 이상 40자 이하가 아니거나 `description`이 1자 이상 200자 이하가 아닌 경우;
- `key`가 설정 이름(점으로 이어지는 소문자 단어)이 아니거나, `key`와 `source`를 함께 가진 항목인 경우;
- `source`가 비어 있지 않은 이름이 아닌 경우;
- 데이터 컴포넌트에 `source`가 없거나, 저장 컴포넌트(Toggle, Segmented, Select, Text, Number, Slider, Order, Theme, Folder)에 `key`도 `source`도 없는 경우;
- `key`가 있는 저장 항목에 `default`가 없는 경우. 예외는 카테고리 셀렉트 하나이며 `default`를 가지지 않는다(아래);
- 플러그인 항목의 `default`가 테마 토큰 `{ "theme": "<token>" }`인 경우. 테마 토큰은 핵심 선언만 이름을 붙이며 플러그인은 테마 토큰을 선언하지 않는다;
- Select가 아닌 컴포넌트에 `category`가 있거나, `category`가 핵심의 플러그인 카테고리가 아닌 경우;
- 카테고리 셀렉트에 `key`, `label`, `description`, `category`, `scope`, `dependsOn`, `validate` 밖의 필드가 있는 경우(`default`, `values`, `icons`, `min`, `max`, `step`, `unit`, `placeholder`, `command` 포함). 각각 알 수 없는 필드로 거부한다;
- `source`가 있고 `command`가 없는 Toggle; `disabled`가 참이 아니면서 `command`가 없거나 `variant` 또는 `size`가 값 밖이거나, `iconOnly`가 불리언이 아니거나, `iconOnly`가 참인데 `icon`이 없는 Button; `tone`이 `ok`, `warn`, `err`, `acc`, `neutral` 중 하나가 아닌 Badge; `values`도 `source`도 없거나, `command`가 없거나, `remove`가 불리언이 아닌 Chip; `command`가 없거나, `placeholder`가 텍스트가 아니거나, `shortcut`이 이름이 아닌 Search;
- 그 속성을 받지 않는 컴포넌트의 속성은 알 수 없는 필드로 거부한다: `values`와 `icons`(Segmented, Select, 그리고 `values`의 Chip; `icons`는 Segmented만), `min`, `max`, `step`, `unit`(Number와 Slider), `kind`와 `maxLength`(Text), `placeholder`(Text와 Search), `shortcut`(Search), `remove`(Chip), `tone`(Badge), `variant`, `size`, `icon`, `disabled`(Button), `commands`(명령을 이름으로 가지는 [컨트롤](#컨트롤)의 데이터 컴포넌트);
- 항목의 `scope`가 `"global"`이 아니거나, `key`가 없는 항목에 `scope`가 있는 경우;
- 항목의 `dependsOn`이 같은 페이지 Toggle의 `key`가 아닌 경우. `dependsOn must name the key of a Toggle of the page`로 거부한다;
- Folder에 `command`가 없거나, `command`가 이름이 아니거나, `default`가 2048자 이하의 절대 경로 또는 `~/`로 시작하는 경로가 아닌 경우;
- Search의 `shortcut`이 `shortcuts.json` 항목 중 어느 것도 `command`로 선언하지 않은 경우;
- AccountList에 `source`가 없거나, `commands`가 다섯 개가 아니거나, 위치의 이름이 플러그인이 `exposes`로 노출하지 않는 명령인 경우(핵심 항목은 핵심 선언 옵션이 선언하지 않은 명령). 위치와 이름을 밝혀 거부한다;
- 핵심 테마 기본값의 토큰을 카탈로그의 모든 테마가 선언하지 않는 경우;
- Segmented의 `icons` 키가 값 중 하나가 아니거나 값이 `workbench.json` 아이콘 맵의 이름이 아닌 경우; Button의 `icon`이 그 맵의 이름이 아닌 경우; Text의 `placeholder`가 텍스트가 아닌 경우;
- 데이터 컴포넌트의 `commands`가 없거나, 비어 있거나, 명령 이름이 아닌 이름을 나열하는 경우;
- Segmented나 Select에 `values`가 없거나, Segmented의 값이 2개 미만이거나 3개 초과이거나, Select의 값이 2개 미만이거나, 값이 모두 서로 다른 비어 있지 않은 문자열이거나 모두 서로 다른 유한한 수가 아니거나, `default`가 값 중 하나가 아닌 경우;
- Toggle의 `default`가 불리언이 아닌 경우; Order의 `default`가 네 방향을 각각 한 번씩 담지 않는 경우; Order의 `rowControls`가 `"toggle"`과 `{"select": "sidebar-sets", "prefix"}` 항목의 목록이 아니거나(prefix는 글이어야 한다), `note`가 `focus`가 아닌 경우, `shortcuts`가 불리언이 아니거나 플러그인이 선언한 경우; Theme의 `default`가 테마 이름이 아닌 경우;
- Number 또는 Slider의 `min` 또는 `max`가 정수가 아니거나, `min`이 `max`보다 작지 않거나, `default`가 `min`부터 `max`까지의 정수가 아닌 경우. Slider는 정수 `step`과 비지 않은 `unit`도 필요하다;
- Text의 `kind`가 `text` 또는 `address`가 아닌 경우. `text`인 Text에 1 이상의 정수 `maxLength`가 없거나, `default`가 `maxLength`자 이하의 비어 있지 않은 문자열이 아닌 경우. `address`인 Text에 `maxLength`가 있거나, `default`가 비어 있거나 2048자 이하의 `http` 또는 `https` 주소가 아닌 경우.

플러그인의 선언된 키는 모든 페이지의 모든 섹션의 모든 항목의 `key`이다. `source`를 가진 항목은 키를 선언하지 않는다. `plugin.json`의 background 항목은 `settings` 맵에서 선언된 키를 가리킨다. 선언되지 않은 이름은 `plugin <id> background: setting <name> is not declared by the plugin` 오류로 거부된다. 두 항목이 같은 키를 선언하면 `plugin <id>: setting <key> is declared twice` 오류로 거부된다. 선언되지 않은 키의 environment 값은 `plugin <id>: environment setting <name> is not declared by the plugin` 오류로 거부되며, 정렬된 순서의 첫 이름을 보고한다. 키가 있는 항목은 각각 하나의 설정으로 내려가며, 설정 저장소, unit의 키, environment의 기본값이 그 한 번의 내림에서 읽는다. 플러그인 페이지의 `Search` 항목은 `placeholder`를 가진 검색칸을 그리고, 글자가 바뀔 때마다 `command`를 `query`로 실행한다. 글자는 설정 탭의 draft이며 plugin id, page id, 페이지 안의 항목 위치를 키로 메모리에만 둔다. 파일에 쓰지 않는다. 설정 탭이 아직 그리지 않는 컴포넌트를 가진 플러그인 페이지는 mygo 호스트가 거부한다. 그 플러그인만 적재되지 않고 다른 플러그인은 시작하며, `settings: plugin <id> page <page> item <n>: component <name> is not drawn on mygo` 오류를 보인다. `<n>`은 페이지 항목 중 위치다.

핵심 저장 항목은 저장 컴포넌트 어느 것이든 값 대신 `{ "theme": token }`을 기본값으로 가질 수 있다. 값은 테마가 주므로 그 컴포넌트의 값 검사는 그 항목에 적용되지 않는다. 아이콘 이름, 단축키 이름, 테마 토큰은 핵심 선언에 대어 검사한다. 핵심 선언 검사는 plugin-api 리더를 핵심 선언을 옵션으로 주어 실행하므로, 핵심 항목과 플러그인 항목이 한 규칙을 따른다. 그 옵션이 없으면 플러그인의 테마 기본값은 거부되며, sok은 설치할 때 플러그인 항목의 이름을 같은 선언에 대어 검사한다. sok Go 리더는 `packages/sok/go/src`에 둔 `workbench.json`과 `shortcuts.json` 사본을 내장한다. 사본이 원본과 다르면 `check-exposure`가 실패하며, `node scripts/check-exposure.mjs --write`가 사본을 다시 쓴다. Rust 리더는 두 원본을 `include_str!`로 포함한다.

선언에는 코드가 없다. 특별한 부분이 필요한 페이지는 집합의 컴포넌트를 이름 붙이고, 그 컴포넌트를 선언된 `source`와 선언된 `commands`로 채운다.

## 컨트롤

디자인이 `UI.button`으로 그리는 탭의 모든 버튼은 component set의 Button이다. 폴더 선택, setup 동작, plugin과 계정 동작, 규칙 맞추기, 설치됨과 찾아보기의 동작이 그렇다. 메뉴 항목, catalog 항목의 이름, chip은 다른 객체이고 Button이 아니다.

객체 하나는 component 하나를 가진다. component set의 두 module이 같은 이름의 함수를 export하지 않고, 그러면 `make check-components`가 실패한다. `settings-controls.js`는 `settings-components.js`의 component를 조합하고(행, choice, 되돌리기 control, scope 표시) 자기 Button, Badge, Chip, Toggle, Slider를 그리지 않는다. project override의 적용 chip은 `appliedChip`, catalog 항목의 이름은 `entryName`이다. tab의 한 줄 field는 모두 Text의 field인 `textInput`이다. page가 error를 계산하는 새 계정의 식별자 field는 자기 command로 이것을 조합한다.

설정 탭은 각 항목을 그 선언이 이름 붙인 컴포넌트로 그린다. 컴포넌트 집합은 고정이다. 각 컴포넌트는 아래 속성과 한계를 가지며, 모든 명령은 공유 binder를 거친다([노출](exposure.ko.md)). 코어 페이지, 플러그인 머리, 카탈로그 머리에 있는 탭의 모든 스위치는 Toggle 컴포넌트다. role이 `switch`이고 `aria-checked`가 상태를 가진 버튼이며, accent로 그린다.

비활성 컨트롤은 누름을 받지 않으며, 자기 비활성 불투명도로 흐려지고 행의 불투명도로 흐려지지 않는다: Button과 Toggle은 `set-disabled-opacity`(.45), Select는 `set-input-disabled-opacity`(.5). 비활성 컨트롤의 행은 흐려지지 않으므로 그 label은 전체 불투명도를 유지한다.
비활성 Stepper는 상자 전체를 `set-input-disabled-opacity`(.5)로 흐리게 한다.
값이 경계에 있는 Stepper 버튼은 비활성이며 `controlsStepButton`의 alpha step `alpha-7`(.35)로 흐려진다([component](components/controls.json)). 비활성 Stepper 안에서는 상자의 `alpha-5` 위에 그 step으로 흐려지며, 이는 design이 `.c-stepper.is-disabled` 안의 `.c-step:disabled`를 그리는 방식과 같다. 비활성 Stepper와 비활성 Slider 값 상자의 숫자는 자기 opacity를 그리지 않고 상자의 `alpha-5`로 보이므로, 상자는 design의 `.c-stepper.is-disabled`와 `.c-input:disabled`처럼 한 번 흐려진다.

| 컴포넌트 | 속성 | 한계 | 명령 |
| --- | --- | --- | --- |
| Section | 선언된 섹션: `id`, `label`, `description`?, `items`, `rules`? | 디자인의 그룹: 제목, `w-reading`(600) 안에서 줄바꿈하는 설명, 상자 하나에 든 행, 구분선 없음. Order처럼 자기 카드를 그리는 컴포넌트는 상자 안에 든다. 디자인의 sideGridC가 변 목록을 `.c-card`로 감싸는 것과 같다. 단축키 줄이나 고치기 버튼처럼 디자인이 상자 아래에 그리는 부분은 상자 뒤에 온다. 코어 페이지, 플러그인 페이지, 선언된 페이지, 세트 페이지, 찾기 결과에 있는 탭의 모든 섹션은 Section이다. 제목이 없는 섹션은 페이지 머리 아래의 플러그인 정보 상자다. `rules`는 섹션의 Slider 항목에 거는 규칙 목록이다: `{ "rule": "minBelowMax", "min": <key>, "max": <key> }`는 최소가 최대보다 작아야 한다는 줄을, `{ "rule": "inRange", "key": <key>, "min": <key>, "max": <key>, "fix": true }`는 값이 범위 밖이라는 줄을 보이며, `fix`가 true이면 고치기 버튼도 보인다. 각 key는 그 섹션의 Slider 항목을 가리키고, 줄은 상자 뒤에 온다 | 없음 |
| Toggle | `key` 또는 `source`, `command` | 불리언 값 | `core.settings.change {key, value, scope}`, `source`가 있으면 `command` |
| Segmented | `key`, `values`, `icons`?(값마다 `workbench.json` 아이콘 맵의 이름을 가진 맵), `warnIf`?와 `warn`? | 선언 순서의 두 개 또는 세 개 값. 값은 모두 문자열이거나 모두 유한한 수다(숫자 설정은 소수 크기처럼 수 값을 가진다). `warnIf`는 값 중 하나이고 `warn`은 1–200자이며, 둘은 함께 쓴다 | `core.settings.change {key, value, scope}` |
| Select | `key`, `values` 또는 `category`, `warnIf`?와 `warn`? | 두 개 이상 값, 선언 순서대로 값마다 한 옵션. 값은 모두 문자열이거나 모두 유한한 수다; `warnIf`와 `warn`은 Segmented의 규칙을 따른다; `category` 셀렉트는 `default`, `values`, 범위 속성을 가지지 않으며 그 범주의 로드되고 켜진 플러그인을 이름으로 나열한다([플러그인 범주](plugins.ko.md#plugin-categories)) | `core.settings.change {key, value, scope}` |
| Text | `key`, `kind`(`text` 또는 `address`), `maxLength`(`text`는 필수, `address`는 없음), `placeholder`?, `validate`?(입력 중 보이는 메시지를 주는 입력값의 함수) | 한 줄. Enter와 blur에서 값을 저장한다. `validate`가 메시지를 주는 값은 저장하지 않는다. 필드는 입력한 text를 남기고, 메시지를 element `core.settings-tab.text-error`로 보이며, command를 실행하지 않는다. `address`는 빈 값이거나 host가 있고 최대 2048자인 `http` 또는 `https` 주소다. 그 밖의 주소는 같은 방식으로 거부한다. 필드의 text가 받아들여지는 주소가 아닌 동안 필드는 그 아래에 줄 `http:// 또는 https:// 로 시작`을 보인다. `maxLength`가 있는 필드는 글자, 곧 Unicode scalar 값을 그 수까지만 담는다([text limits](text-limits.ko.md#단위)). 더 긴 입력이나 붙여넣은 글은 처음 `maxLength` 글자를 남기고, 입력기가 조합하는 글은 조합이 끝날 때만 잘라 조합한 음절이 나뉘지 않는다 | `core.settings.change {key, value, scope}` |
| Number | `key`, `min`, `max`, `step`?, `unit`? | 28 point 상자 하나에 든 스테퍼 `− 값 단위 +`. `min`부터 `max`까지의 정수 | `core.settings.change {key, value, scope}` |
| Slider | `key`, `min`, `max`, `step`, `unit` | 네 가지 모두 필수. `min`은 `max`보다 작다. 값은 design 폭의 상자 안에서 단위 앞에 놓인 편집 가능한 숫자(spin button)이며, 드래그는 놓을 때 명령을 한 번 실행한다. 상자에 입력하면 같은 명령을 실행한다 | `core.settings.change {key, value, scope}` |
| Search | `command`, `placeholder`?, `shortcut`?(명령 이름이다. 필드에 초점을 두는 [shortcuts.json](../../packages/workbench/shortcuts.json) 항목의 `command`이며, 검색칸은 `core.settings-tab.find.focus`를 매개변수 `{item}`과 함께 이름으로 준다. 핵심 선언 검사와 sok 설치 리더는 어떤 항목도 선언하지 않은 이름을 거부한다. 힌트는 항목의 `key`를 platform의 key text로 보인다([키보드 단축키](exposure.ko.md#키보드-단축키)). 예를 들어 macOS에서 `⌘F`, Linux와 Windows에서 `Ctrl+F`다. `key`가 비어 있는 동안에는 힌트가 없다. 키가 서로 다른 같은 이름의 항목은 오류다) | 한 줄. 입력한 글을 `{query}`로 `command`를 실행한다. `command`가 필요하다. 시작에 검색 icon, 끝에 힌트가 있는 type text input이며, 디자인이 지우기 control을 그리지 않으므로 지우기 control이 없다. 모든 host가 spec에서 그린다. 상자 `controlsSearchBox`는 field의 element 이름, 또는 `core.settings-tab.item-search`의 항목 `command`를 key로 갖는 element `core.settings-tab.search-box`이며, field 높이, edge border, field의 hover와 focus를 그린다. 상자는 시작에서 border와 `u-4` 안쪽에 icon `controlsSearchIcon`을, 그 뒤 `u-3`에 맨몸 field `controlsSearchField`를, 끝에서 `u-3` 앞에 글 `controlsSearchKeyText`를 담은 힌트 `controlsSearchKey`를 담는다. 힌트는 field 위가 아니라 field 뒤에 놓인다. Escape는 글이 있는 칸을 비우고 빈 글과 함께 `command`를 실행한다. plugin 페이지의 Search는 `command`를 key로 갖는 element `core.settings-tab.item-search`이고, 메뉴 검색 필드 `core.settings-tab.find`는 core의 것이다 | 항목의 `command` |
| Badge | `source` | `tone`은 `ok`, `warn`, `acc`, `neutral`, `err` 중 하나다. `err`는 디자인의 `.t-err` 톤이다 | 없음 |
| Chip | `values` 또는 `source`, `command`, `remove`? | 값마다 칩 하나. `remove`는 불리언이며, 제거할 수 있는 칩은 × 를 위해 칩의 값과 함께 그 `command`를 실행한다 | 항목의 `command` |
| Order | `key`, `rowControls`?(`"toggle"`과 `{"select": "sidebar-sets", "prefix": "<배치 접두어>"}`의 목록), `note`?(`focus`), `shortcuts`?(핵심 선언에서만 쓰는 불리언) | 네 방향, 각각 한 번. `toggle`은 변마다 스위치이며 키는 변 이름이다. `select`는 `<prefix><side>`의 연결 세트이며, 같은 변의 `toggle`이 꺼져 있는 동안 비활성이다. `note` `focus`는 각 창 행에 [플러그인 페이지](#플러그인-페이지)의 포커스 안내를 보인다. `shortcuts`가 `true`이면 상자 아래에 [작업 공간 묶음](#순서-행)의 단축키 줄과 초기화 버튼을 보인다 | 전체 새 목록과 함께 `core.settings.change {key, value, scope}`; `select`는 `core.settings.link {place, plugin, set, scope}`를 실행 |
| Theme | `key` | 카탈로그의 테마. 핵심 기본값 `{ "theme": token }`은 카탈로그의 모든 테마가 선언하는 토큰을 이름 붙인다 | `core.settings.theme {name, scope}` |
| Folder | `key`, `command` | POSIX system 또는 Windows의 절대 경로([절대 경로](hosts.ko.md#절대-경로)) 또는 `~/`로 시작하는 경로, 2048자 이하. 경로를 UI mono 글꼴, `set-text-xs`, muted 색으로 보이고 `command`를 실행하는 버튼을 가진다. 명령은 `{key, scope}`로 실행되며 고른 폴더를 `key`에 저장한다(예: `core.settings.choose-folder`). 저장된 값은 plugin-api의 환경 검사가 검사하며, sok은 저장된 값을 읽지 않는다 | 항목의 `command` |
| AccountList | `source`, `commands`(다섯 개, 위치가 역할을 정한다: 1 추가, 2 제거, 3 로그인, 4 로그인 취소, 5 로그아웃) | `source`가 이름 붙인 계정. 행마다 계정과 그 동작을 보인다 | 항목의 `commands` 다섯 개 |
| Button | `label`, `command`, `variant`(`primary`, `secondary`, `ghost`, `danger` 중 하나. 기본값 `secondary`), `size`(`md` 28 point 또는 `sm` 24 point. `sm`은 `set-text-sm` 라벨의 양쪽에 padding `set-btn-sm-pad`를 둔다), `icon`?(`workbench.json` 아이콘 맵의 이름), `iconOnly`?(불리언), `disabled`? | 모든 버튼의 라벨은 굵기 `set-btn-weight`를 가진다. `disabled`가 참이 아니면 `command`가 필요하다. `iconOnly`가 참인 버튼은 정사각형 아이콘 버튼이다. `icon`을 그리고 보이는 라벨이 없으며, `label`은 제목이자 접근 가능한 이름이다 | 항목의 `command` |
| Status | `source`, `commands`(필수) | `source` 상태에서 온 행. 각 행은 선언된 명령으로 동작을 이름 붙인다(예: `고치기`) | 행이 이름 붙인 명령 |
| SetupStatus | `source`, `commands`(세 개, 위치 순서: check, install, change) | `source`의 setup part를 행 하나씩 보이며, 각 행은 상태, 파일, 동작(`설치`, `고치기`, `끄기`, `켜기`)을 가진다. 요약 배지와 버튼 `다시 확인`, `모두 설치`를 함께 보인다 | 세 `commands` |
| PluginHead | `source`, `commands` | 설치됨의 머리: core와 오래된 sidecar의 업데이트 줄, 그리고 검색, 개수가 붙은 거르기, `모두 업데이트`가 있는 도구 줄. item의 행 없이 자기 행을 그린다 | 위치로 정하는 명령 여섯: 1 search, 2 filter, 3 update-all, 4 release(core의 release page), 5 app-update(core update), 6 replace(오래된 sidecar) |
| PluginRow | `source`, `commands` | 카탈로그의 플러그인 하나가 채우는 플러그인 행 | 행이 이름 붙인 명령 |
| InstalledList | `source`, `commands` | 거르기와 검색이 남긴 설치된 플러그인 목록. 플러그인마다 `PluginRow` 하나와 찾아보기를 여는 카드. item의 행 없이 자기 행을 그린다 | 위치로 정하는 명령 여섯: 1 install(없는 dependency), 2 update, 3 enable, 4 disable, 5 open(플러그인 페이지), 6 browse(카드) |
| BrowseHead | `source`, `commands` | 카탈로그 머리: 검색, 만든 이 segment, 정렬, 설치한 것을 숨기는 switch, 개수 줄. item의 행 없이 자기 행을 그린다 | 위치로 정하는 명령 하나: 1 browse |
| BrowseRow | `source`, `commands` | 머리가 남긴 카탈로그 행(하나씩), 맞는 행이 없을 때의 줄, 다음 행 버튼. item의 행 없이 자기 행을 그린다 | 위치로 정하는 명령 셋: 1 install, 2 open(플러그인 페이지), 3 more(다음 행) |
| LookPreview | `source` | 모양 페이지의 샘플 카드 두 개. 적용된 테마로 그린다 | 없음 |
| SetList | `source`, `commands` | 레이아웃과 연결을 가진 세트 목록, 편집 중인 세트의 편집기(그 줄 아래), 버튼 새 세트 | 행이 이름 붙인 명령 |
| Toast | `text` | 바닥의 상태 줄: 텍스트와 되돌리기 버튼(ghost, `sm`) | `core.settings-tab.undo` |
| ChipOpen | 없음 | 프로젝트 탭 옆 칩: 기어 아이콘과 설정 레이블 | `core.settings.open` |
| ChipClose | 없음 | 아이콘 settings-close를 그리는 칩의 닫기 컨트롤, 이름은 설정 탭 닫기 | `core.settings.close` |
| Caption | `text`, `className`? | 한 줄의 흐린 도움말 텍스트 | 없음 |
| Value | `text`, `mono`? | 글 색 한 줄, 또는 mono 글꼴의 row 읽기 전용 값. 말줄임으로 끝난다 | 없음 |
| Choice | `text`, `current`, `label`?(`선택`), `description`?, `command`, `params`?, `expose` | 상자의 행으로 놓이는 목록의 선택지 하나. 글은 row label의 굵기로 행의 나머지를 차지하며 낱말 사이와 긴 낱말 안에서 줄을 바꾸고 잘리지 않는다. 설명은 그 아래 도움말 caption이다. 행 끝의 작은 Button `label`은 현재 선택이면 primary, 아니면 secondary이고, 한 줄을 지키며 줄어들지 않는다. 상자 행의 여백과 구분선을 가지고 행처럼 상자의 폭으로 배치되며, breakpoint `row-stack` 미만에서는 Button이 글 아래에 선다 | `params`와 `command` |
| SearchHead | `query`, `countLine`, `scope` | “<query>” 찾기 제목, 개수 줄, 범위 세그먼트 또는 배지 | 없음 |
| PluginList | `rows` | 검색 결과의 설치된 플러그인 행 | 행이 이름 붙인 명령 |
| BrowseCard | `count`, `names`, `query` | 설치되지 않은 찾아보기 플러그인 개수, 이름, 찾아보기에서 보기 버튼(secondary, `sm`) | `core.settings-tab.browse {query}` |
| SetConfirm | `set`, `uses` | “쓰는 곳은 “사용 안 함”이 된다.” 또는 삭제할까? 줄, 취소(ghost, `sm`)와 삭제(danger, `sm`) 버튼 | `core.settings-tab.confirm {kind, id, answer}`, `answer`는 `no` 또는 `yes` |
| SetEditor | `source`, `commands` | 편집 중인 세트의 편집기, SetList가 그 줄 아래에 그리며 페이지 항목이 아니다 | 행이 이름 붙인 명령 |

`warnIf`를 가진 선택은 값이 `warnIf`와 같은 동안 그 컨트롤 아래에 경고 줄 `warn`을 보인다. 경고 아이콘이 텍스트 앞에 오고, 텍스트는 warn 토큰이며, 디자인의 `.set-help--warn` 줄과 같다. `warnIf`가 없는 선택은 그런 줄을 보이지 않으며, 플러그인은 자기 설정의 `warnIf`와 `warn`을 선언한다([플러그인](plugins.ko.md#설정-선언)).

Number와 Slider 상자의 입력은 입력한 그대로 `core.settings.change`에 보낸다. 저장소는 범위 안의 정수가 아닌 값을 거부하고, 거부 문구를 탭의 오류로 보여 준다. 상자는 값을 범위 안으로 옮기지 않는다.

plugin item의 데이터 컴포넌트는 plugin 페이지가 보이는 동안, plugin이 선언하고 그 surface나 state module이 보내는 status를 읽는다. 아무것도 status를 보내지 않으면 컴포넌트는 값을 그리지 않고, 값이 올 때마다 다시 그린다. 형식은 다음과 같다. Badge는 `[{label, tone}]`, `source`가 있는 Chip은 `[{value, label}]`이며 value는 text나 숫자다. Status는 text로 된 `[{id, label, path, state}]`이고, `state`는 `ok`, `diff`, `missing`, `error` 중 하나이며 배지 `설치됨`(ok), `다름`, `없음`, `오류`(warn)로 그린다. state가 `ok`가 아닌 Status 행은 버튼 `고치기`를 가지며, 이 버튼은 item `commands`의 첫 명령을 `{id}`로 실행한다. 각 Status 행은 key가 `<source>:<id>`인 element `core.settings-tab.status-row`이고, 행들은 item label로 이름 지은 list 하나, 곧 components spec의 상자 `settingsStatusList` 안에 서며 상자가 두 행 사이에 rule 선을 그린다. 형식이 이름 짓지 않은 member를 가진 항목은 형식 밖이다. 형식 밖의 값은 오류 `plugin <id> status <name>: the <component> reads <form>, it has <value>`를 오류 표시 경로로 보이고 값 없음으로 그리며, 형식에 맞는 값이 오면 오류를 거둔다. 두 host는 `<form>`을 같은 text로 쓴다. Badge는 `[{label, tone}] with a tone of ok, warn, err, acc or neutral`, Chip은 `[{value, label}] with a text or number value and a text label`, Status는 `[{id, label, path, state}] of texts with a state of ok, diff, missing or error`다. `<value>`는 보낸 값에 JSON.stringify가 주는 text다. member는 surface가 보낸 순서를 지키고, 공백이 없으며, JSON.stringify가 쓰는 것 외의 escape가 없고, 숫자마다 가장 짧은 text를 쓴다. 두 host는 `docs/spec/cases/source-refusals.json`의 case를 실행한다. control이 보이거나, element의 key로 쓰거나, 선택지의 이름으로 쓰는 숫자는 JavaScript의 String이 쓰는 text로 쓴다. 예를 들어 `1e+21`, `1e-7`, `-0`의 `0`이다. 두 host는 `docs/spec/cases/number-texts.json`의 case를 실행한다.

모든 행의 배치는 디자인 파일의 규칙 표를 따른다. 컨트롤은 28 point, 작은 버튼은 24 point 높이, 행은 최소 36 point 높이이며, 행은 라벨과 설명, 범위 칩, 컨트롤을 260 point 열의 격자로 둔다. 넓은 컨트롤은 행 전체를 차지한다. Status 행은 배지를 78 point 열에 보이고, 제목을 경로 위에, 동작을 끝에 둔다. Status 행들의 상자는 모든 host에서 role list와 그 항목의 라벨을 가지므로, 읽기 프로그램은 행들을 이름 있는 한 목록으로 읽는다.

전체 행을 쓰는 컴포넌트는 디자인이 칩 행을 그리는 것(`.c-row.wide .c-chips`)처럼 `Theme`, `LookPreview`, `Order`, `Status`, `Chip`, `PluginHead`, `InstalledList`, `BrowseHead`, `BrowseRow`, `SetList`다. 전체 행은 라벨을 컨트롤 위에 `u-4` 간격으로 보인다. 나머지 컴포넌트는 260 point 컨트롤 열에 놓이며, 항목에는 `wide` 필드가 없다.

세트 편집기도 같은 컨트롤을 쓴다. 이름은 글자 입력, 배치는 세그먼트, 섹션 행은 셀렉트와 ▲ ▼ −다. 버튼(`편집`, `삭제`, `새 세트`, `완료`, `+ 섹션 추가`, `목록`, `찾아보기`, `설치`, `업데이트` 등)은 동작을 실행하며 설정 컨트롤이 아니다. 변 행의 ▲ ▼는 순서의 컨트롤이다. 범위 컨트롤의 칩은 범위를 고르며 설정이 아니다. `sets`, `diagnostics.performance`, `diagnostics.log`처럼 이 표에 컨트롤이 없는 설정은 자기 명령이나 설정 파일로 바꾼다.

창은 `~/Projects/polyspec/crudui`의 폼 라이브러리로 그리지 않고 이 컨트롤 묶음을 직접 정한다. 그 라이브러리는 폼 template을 compile하고, 애플리케이션이 한 번에 제출하는 record를 bind하며, 행 identity, undo history, `name` 기반 컨트롤과 자기 event binding(`connectForm`)을 가진다. 설정 탭은 바뀐 값을 선언된 명령으로 바로 적용하고, 모든 컨트롤은 공유 binder로 자기 명령을 가리키며 요소 이름을 가진다([exposure](exposure.ko.md)). host는 listener가 동작하지 않는 컨트롤 사본을 그린다([네이티브 모달](native-modals.ko.md)). 라이브러리의 markup과 binding은 출력을 다시 쓰는 층 없이는 이 규칙을 만족하지 않는다. 플러그인 설정 선언에는 위 표의 형식만 필요하므로 의존성을 더할 이유가 없다.

컨트롤의 크기와 키는 다음과 같다.

- 입력칸과 셀렉트는 높이 28pt이고, 작은 버튼(sm)은 높이 24pt이며, 행은 높이 36pt 이상이다.
- 셀렉트 박스는 ↑와 ↓로 강조를 옮기고, Enter로 고르고, Escape로 닫고, Tab으로 나간다. 각 선택지는 끝에 힌트를 보인다. 컨트롤 아래에 공간이 없으면 목록은 위로 열린다.
- 글자 입력칸은 Enter와 포커스 해제(blur) 때 값을 저장한다.
- 값을 바꾸는 키 입력은 자기 컨트롤의 명령을 실행한다. 포커스나 강조만 옮기는 키는 명령을 실행하지 않는다.
- 컨트롤의 모든 색은 적용된 테마의 토큰이다. 배지의 톤은 `ok`, `warn`, `acc`, `neutral`, `err` 중 하나이며 테마 토큰으로 그린다. 디자인의 `.t-ok`, `.t-acc`, `.t-warn`, `.t-neutral`, `.t-err`처럼 `ok`는 `ok`, `acc`는 `rail`, `warn`은 `warn`, `neutral`은 `fg2`, `err`는 디자인의 `err` 값과 같은 `no` 토큰을 쓴다. 아래쪽 줄의 ok 아이콘과 메뉴에서 켜진 플러그인의 점도 `ok`를 쓴다. 강조 색 위의 글자(`acc-fg`)는 강조 색의 WCAG 상대 휘도(sRGB 채널에서 계산)가 0.4보다 크면 `#111111`, 아니면 `#ffffff`다.

### form component의 모양

`packages/workbench/components-form.js`가 form component의 모양을 그린다. Surface, 접기를 가진 Section, Row, Choice, Caption, Value, Button, Toggle, Segmented, 목록을 가진 Select, 오류 줄을 가진 Text, Badge, Chip, Toast, KeyLine, Path, 홀로 쓰는 아이콘의 요소, class, 글, 접근 가능한 이름과 core 아이콘과 design 아이콘의 마크업이다. 이 module은 아무것도 import하지 않고 받은 문서에 그린다. `settings-components.js`와 `settings-controls.js`는 이것으로 component를 그리고 조작 가능한 각 요소에 command와 요소 이름을 붙이므로 객체 하나는 모양 하나를 가진다. plugin-api의 [view component kit](plugins.ko.md#view-component-kit)는 이 module의 추적되는 사본으로 같은 모양을 그리고, 이 stylesheet에서 kit의 class만 이름 짓는 규칙을 쓴다.

- **접기.** `fold` `{folded, command, params, expose, end, summary}`를 가진 Section은 머리 줄 전체를 제목 heading 안의 field 높이 버튼 하나로 만든다: box가 열려 있는 동안 아래로 도는 core 아이콘 `chevron-right`, 말줄임표로 끝나는 제목, 개수 Badge 같은 `end`의 끝 자리. 디자인은 접기를 그리지 않으므로 머리는 디자인의 테두리 없는 버튼의 hover 채움(`.c-nav-i:hover`)인 pointer 아래의 `bg4` 배경, 버튼의 focus ring, `aria-expanded`, box를 이름 짓는 `aria-controls`를 가지며, 누르면 `command`를 `params`와 다른 상태 `folded`로 실행한다. 접힌 section은 box만 숨긴다. 제목, 설명, box 뒤의 부분은 남고 끝 자리는 `summary`를 보인다. 선언은 접기를 이름 짓지 않으며 page나 view가 준다.
- **여러 줄 Text.** Text의 칸은 `multiline`과 2 이상의 `rows`를 받는다: 줄 높이로 그 수만큼의 줄을 가진 textarea이며, 내용은 줄을 바꾸고 손잡이로 아래로 늘어난다. 값은 blur에 저장한다. 칸은 입력할 때마다, 그리고 폭이 바뀔 때마다 적어도 내용만큼 높고 넘치는 부분을 숨기므로, 스크롤하지 않고 크기 손잡이 하나만 그린다. 스크롤하는 칸은 스크롤 막대의 모서리에 손잡이를 하나 더 그린다. 손잡이는 칸을 높이고, 내용보다 낮게 만들지 않는다. secret Text는 한 줄이다.
- **Path와 Surface.** Path는 UI mono 글꼴, `set-text-xs`, 흐린 색의 한 줄 경로이며 앞을 줄이고 경로 전체를 title로 둔다. Surface는 `app.css`를 읽지 않는 문서를 위해 `.settings-tab`의 글 색, 글꼴, 크기와 page의 줄 높이, 낱말 끊기를 가진다. 같은 까닭으로 component set의 버튼은 page의 모든 버튼이 가진 focus ring과 물려받는 글꼴(`app.css`)을 스스로 밝힌다.

### 글 배치

component는 탭과 view에서 한 규칙으로 글을 놓는다.

- label, 버튼, badge, chip, segment, option은 한 줄을 지키고 줄어들지 않는다(`white-space: nowrap`, `flex: none`).
- Section의 제목, 접기의 제목, row label, Select의 값, Path는 자리보다 넓으면 말줄임표로 끝난다. Path는 앞을 줄이므로(box의 `direction: rtl`, 고립된 왼쪽에서 오른쪽 run 안의 경로) 경로의 끝, 곧 파일이 남는다.
- caption, Section의 설명, Toast의 글, 여러 줄 Text는 긴 낱말 안에서도 줄을 바꾼다(`overflow-wrap: anywhere`).
- UI mono 글꼴은 코드에만 쓴다: Path, KeyLine의 키 상자, option의 hint, `mono`로 표시한 Text.

### 프레임 컴포넌트

탭의 프레임은 선언의 항목이 아닌 컴포넌트가 그린다. 선언이 이 가운데 하나를 항목 컴포넌트로 적으면 컴포넌트 집합 밖의 컴포넌트로 거부한다. 각 컴포넌트는 탭 프레임의 한 부분을 그리며, 어떤 페이지도 그 부분을 직접 그리지 않는다.

| 컴포넌트 | 그리는 것 |
| --- | --- |
| Menu | 메뉴: 검색 필드와 그룹([메뉴](#메뉴)) |
| MenuItem | 메뉴의 항목 하나: 아이콘, 이름, 끝의 배지, 개수 또는 점. 선택한 항목은 표시된다 |
| PageHead | 페이지 머리: 플러그인 페이지의 뒤로 링크, 제목, 설명, 범위 컨트롤과 폴더 캡션([페이지 머리](#페이지-머리)) |
| Foot | 저장 줄과 되돌리기 토스트([저장과 되돌리기](#저장과-되돌리기)) |
| MainColumn | 페이지 머리, 패널과 foot |
| Pane | 페이지 또는 검색 결과. scroll key가 바뀌면 위로 돌아간다 |
| KeyLine | 줄바꿈하는 키 줄. 각 키는 key box에 들고 그 뒤에 label이 온다. 작업 공간 사이드바 묶음의 단축키 줄이다([순서 행](#순서-행)) |
| OrderRow | 찾기 결과의 행 하나로 둔 Order 카드. 키가 바뀌면 다시 그린다([검색](#검색)) |

### 특별 컴포넌트

특별 컴포넌트는 `source`의 상태를 그리고 행의 명령을 실행한다. 설치됨 페이지는 `workbench.json`의 선언 페이지 `installed`이며, 두 host가 그 section과 PluginHead, InstalledList item으로 그리고, 각 item은 자기 item의 명령을 실행한다. 보류된 작업은 InstalledList item에서 자기 action(install, update, enable)의 명령을 실행하고, 검색의 플러그인 행과 플러그인 페이지의 control도 그 item의 명령을 실행한다. 찾아보기 페이지는 선언 페이지 `browse`이며, 두 host가 그 section과 BrowseHead, BrowseRow item으로 그리고, 각 item은 자기 item의 명령을 실행한다. 아래 각 이름은 `exposure.json`의 상태 또는 명령이며, 핵심 선언 검사가 이를 확인한다:

| 컴포넌트 | 출처 | 명령 |
| --- | --- | --- |
| LookPreview | `core.settings` | 없음 |
| SetList | `core.settings` | `core.settings.sets.create`, `core.settings.sets.delete`, `core.settings.link`, `core.settings.sets.update`, `core.settings.sets.row` |
| SetupStatus(에이전트 연동) | `core.setup` | `core.setup.check`, `core.setup.install`, `core.setup.change` |
| PluginHead | `core.plugins` | `core.settings-tab.search`, `core.settings-tab.filter`, `core.plugins.update-all`, `core.app.release`, `core.app.update`, `core.plugins.replace` |
| InstalledList | `core.plugins` | `core.plugins.install`, `core.plugins.update`, `core.plugins.enable`, `core.plugins.disable`, `core.settings-tab.plugin`, `core.settings-tab.nav` |
| BrowseHead | `core.plugins` | `core.settings-tab.browse` |
| BrowseRow | `core.plugins` | `core.plugins.install`, `core.settings-tab.plugin`, `core.settings-tab.browse` |
| PluginRow | `core.plugins` | `core.plugins.update`, `core.plugins.enable`, `core.plugins.disable`, `core.settings-tab.plugin` |

AccountList는 `source`로 계정 상태를 가리키고(플러그인은 자기 계정을 선언하며, 에이전트 연동 페이지는 `core.accounts`를 이름 붙인다), `commands`로 다섯 명령을 나열하며 위치가 역할을 정한다: 1 추가, 2 제거, 3 로그인, 4 로그인 취소, 5 로그아웃. 각 이름은 플러그인이 `exposes`로 노출한 명령이어야 하며(핵심 항목은 핵심 선언 옵션의 명령), 그렇지 않으면 위치와 이름을 밝혀 거부한다. 계정 목록의 설명은 그 섹션의 설명이다.

BrowseHead는 명령 하나, BrowseRow는 명령 셋, PluginHead와 InstalledList는 각각 명령 여섯을 받으며 역할은 컴포넌트 표를 따른다. 다른 개수는 `component BrowseHead needs the one command browse`, `component BrowseRow needs the three commands install, open and more`, `component PluginHead needs the six commands search, filter, update-all, release, app-update and replace` 또는 `component InstalledList needs the six commands install, update, enable, disable, open and browse`로 거부된다.

`source`가 주는 값은 다음처럼 읽는다. `null`을 주는 `source`는 그 컴포넌트의 빈 상태를 그린다. 행도 배지도 없고 오류도 없다.

- Badge: `{label, tone}`의 목록이며 항목마다 배지 하나다. `tone`은 모든 Badge의 tone인 `ok`, `warn`, `err`, `acc`, `neutral`이다.
- `source`를 가진 Chip: `{value, label}`의 목록이며, Segmented와 Select의 `values`와 같은 형태다. 항목마다 칩 하나다.
- Status: `core.setup` 값의 `parts` 목록이다. 각 part는 `{part, file, state, reason?, error?}`이며, `state`는 `ok`, `missing`, `error`이고, `reason`은 `absent`, `differs`, `codex absent`, `codex differs`다. `differs` 사유의 `missing` part는 `다름`을, `absent` 사유의 `missing` part는 `없음`을 보이며, `error`인 part는 배지 `오류`(톤 warn)와 함께 그 `error` 문구를 오류 표시 경로로 보인다.
- AccountList: `core.accounts` 값의 `accounts` 목록이며, 그 값은 `{plugin, accounts}` 또는 `null`이다. 계정마다 `{id, kind, login, until, usage}`다.
- PluginHead, InstalledList, BrowseRow, PluginRow는 `core.plugins` 값의 `plugins` 목록을 읽는다. LookPreview, SetList는 `core.settings` 값을 읽는다.

### 스타일 쓰기

컴포넌트 세트 밖의 workbench 모듈은 아래 허용 범위에 있는 element 스타일만 쓴다. 외관(색, 배경, 테두리, 윤곽선, 둥근 모서리, 그림자, 글꼴, 불투명도, 애니메이션, 전환, 필터)은 세트의 컴포넌트만 그리며, 다른 모듈은 쓰지 않는다. `make check-components`(`scripts/check-components.mjs`)는 해당 모듈의 허용 범위에 없는 스타일 쓰기마다 파일과 줄을 보고하며, 쓰기를 컴포넌트로 옮길 때까지 실패한다. 스타일 읽기는 쓰기가 아니므로 보고하지 않는다. 컴포넌트 세트는 web의 `components*.js`, `settings-controls.js`, `settings-components.js`이고 mygo의 `components*.go` 파일이며, 허용 범위 없이 스타일을 쓴다. workbench page `index.html`의 body는 script만 가진다. `components-shell.js`의 `shell`이 page의 shell을 만들고, `shell-mount.js`가 page의 첫 import로 그것을 mount하며, `make check-components`는 body의 다른 element를 모두 보고한다. Painter를 받는 mygo function이나 callback은 칠하므로 component file에 있다.

- engine 배치 `spec-place.js`는 spec node의 기하, 곧 layout engine의 rect(docs/spec/spec-layout.md#placement)를 쓴다. 각 drawn node box의 `position`, `left`, `top`, `width`, `height`와, 재기 위해 떼어 낸 leaf의 폭이다. engine의 rect가 spec node가 받는 유일한 기하이므로 다른 어떤 모듈도 spec node의 위치나 크기를 쓰지 않는다.
- 배치 모듈 `plane.js`, `compositor.js`, `dialog-seat.js`, `device-grid.js`, `sidebar-sections.js`는 저장된 트리에서 실행 중에 계산하는 배치의 기하를 쓴다. 카드, plane, drop 사각형, picker, seat의 `left`, `top`, `width`, `height`, `zIndex`, `transform`과 배치 토큰 `--plane*`, `--p*`, `--section-height`이다. `compositor.js`는 application background 요소의 `clip-path`도 쓰며, 이는 native surface의 사각형을 구멍으로 가지는 paint clip이다. 디자인 값은 쓰지 않는다. 레이아웃에서 계산한 위치는 디자인의 객체가 아니므로 "보이는 객체는 모두 컴포넌트다"라는 규칙이 적용되지 않으며, 외관(색, 테두리, 그려진 상자의 크기)은 디자인의 객체이므로 컴포넌트에 속한다.
- 테마 모듈 `settings.js`, `chrome-metrics.js`, `frame-text.js`는 `workbench.json`이 선언한 값을 문서 루트에 옮긴다. 테마와 지표의 토큰, `colorScheme`이다.
- 상호작용 상태: `card.js`는 드래그 중 body의 `cursor`와 `userSelect`를, `debug-ui.js`는 네이티브 모달이 가리는 카드의 `visibility`를 쓴다. 이 상태는 입력을 나타내며 외관이 아니다.

### 의존과 검증 규칙

- 탭의 모든 오류 줄은 `error: <where>: <text>`를 애플리케이션 log에 쓰는 표시 경로([exposure](exposure.ko.md))를 거쳐 보인다. 잘못된 칸은 칸 아래에 오류 줄을 보인다. 칸은 사람이 입력한 값을 유지하고, 저장된 값은 바뀌지 않는다.
- 여러 칸에 걸친 규칙은 묶음 아래에 오류 줄을 보이며, 고칠 방법이 있으면 고치기 버튼을 붙인다. [배치 값](#배치-값)의 폭 규칙이 예다.
- 섹션의 `rules`는 `{rule: "minBelowMax", min, max}`와 `{rule: "inRange", key, min, max, fix?}`의 목록이다. 각 이름은 같은 섹션의 Slider 항목이다. 플러그인 manifest 읽기는 다른 규칙 종류, 다른 필드, 섹션의 Slider 항목이 아닌 이름을 거부하고 섹션과 규칙을 밝힌다.
- 실패한 세트 섹션, setup 상태의 part 오류 같은 행 오류는 같은 경로로 행이 있는 자리에 오류 줄을 보인다.
- 상태를 나타내는 배지(`불러오지 못함`, `<id> 필요`)는 톤 warn 또는 neutral을 쓰며, err를 쓰지 않는다. setup part의 배지(`설치됨`, `다름`, `없음`, `오류`, `사용 안 함`)는 상태 표([에이전트](#에이전트))의 라벨과 톤을 쓰며, `없음`과 `오류`는 톤 err이다. 설치되지 않은 setup part는 행에서 오류 표시 경로의 inline 형태로 `<part name> 없음`을 그리며 toast는 없다. 기록은 한 번 쓰인다([에이전트](#에이전트), [오류 표시](exposure.ko.md#오류-표시)).
- 다른 설정에 딸린 설정은 디자인의 sub row(`docs/design/settings-projects-plugins.html`의 `.c-row.sub`)처럼 그 설정 아래에 들여 쓴다. 그 row는 섹션 box 안쪽 `set-row-sub-pad`(36)에서 시작하고, `line2` 색의 선 두께 branch line이 row 위의 선에서 row 가운데까지 row 안쪽 `set-row-sub-branch-x`(20)에서 내려와 `set-row-sub-branch-r`(5) 모서리로 row 쪽으로 꺾이며 폭은 `set-row-sub-branch-w`(9)다. 네 measure는 `workbench.json`이 선언한다. 부모가 꺼지면 비활성이다. `memorySaverDelay`는 `memorySaver`에, `problemToastDismissSeconds`는 `autoDismissProblemToasts`에 딸린다.
- 세트 이름 칸이 비면 `이름이 필요하다.`를 보인다. 계정 식별자 칸은 잘못된 식별자에 `소문자, 숫자, _ - 만 쓸 수 있다.`를, 중복된 식별자에 `이미 있는 식별자다.`를 보인다.
- 변 이름은 `왼쪽`, `오른쪽`, `위`, `아래`다. `상단`과 `하단`은 쓰지 않는다.

### 에이전트

페이지 에이전트 연동의 제목은 `에이전트 연동`, 설명은 `에이전트가 이 애플리케이션을 배우고 다루게 하는 항목.`, 배지는 `전역 전용`이다.

묶음 `계정`(설명 `에이전트 CLI 계정.`)은 [계정](plugins.ko.md#accounts)을 선언한 로드된 플러그인마다 AccountList 하나를 가진다. 각 목록은 플러그인 이름을 머리로 두며, 그 플러그인의 status `core.accounts` 항목을 source로 쓴다.

페이지는 컴퓨터의 에이전트가 애플리케이션을 배우고 그것에 연결하게 하는 setup part를 보인다([에이전트](cli.ko.md#에이전트)). 이 part는 프로젝트가 아니라 컴퓨터와 사람의 것이므로 페이지는 전역 전용이다. 페이지는 host call `setupState()`로 part를 읽는다. 이 call은 사람의 login shell 환경에서 사용자 PATH 등록과 다른 setup part를 보고한다. 페이지는 보일 때, 창이 key window가 될 때(`window-active`), 각 `setup-changed` 이벤트 뒤, `core.setup.check`를 실행할 때 part를 읽는다. 타이머는 다시 읽지 않는다.

묶음 `에이전트 연동`에는 넓은 행 `연동 상태` 하나가 있다.

- 요약은 배지 `<n>개 중 <m>개가 다름`(warn, 경고 아이콘)을 보인다. `<m>`은 `differs` 또는 `missing`인 part의 수다. 모든 part가 `ok`이면 `모두 설치됨`(ok, 확인 아이콘)을 보인다.
- 버튼 `다시 확인`(refresh 아이콘, sm, 요소 `core.settings-tab.setup-check`)은 `core.setup.check`를 실행한다.
- 버튼 `모두 설치`(primary, sm, 요소 `core.settings-tab.setup-install-all`)는 상태가 `ok`가 아닌 part가 있는 종류 `skill`과 `mcp`로 `core.setup.install {parts}`를 실행한다. 그런 part가 없으면 비활성이다.

요약은 `u-4`(8 point) 간격으로 줄을 바꾸는 한 줄이다. 배지가 시작에 서고, 두 버튼이 이 순서로 줄의 남은 자리 뒤에 선다. part의 목록은 그 아래 `set-actions-margin`(10 point)에 선다.

part마다 행이 하나이며 part 순서를 따른다. 행은 `연동 상태`라는 이름의 한 목록에 서는 Status의 행([컨트롤](#컨트롤))이다(요소 이름 `core.settings-tab.status-row`). 상태는 배지 열에, 이름은 파일 위에, 동작은 끝에 선다. 행이 좁으면 파일은 말줄임표로 끝난다. `끄기`는 작은 ghost 버튼이고 다른 동작은 작은 secondary 버튼이다.

| Part | 이름 | 파일 | 동작 |
| --- | --- | --- | --- |
| `path` | 명령 경로 | 애플리케이션 bundle의 `sok` | 켜져 있으면 `끄기`(요소 `core.settings-tab.setup-change`)가 `core.setup.change {part: "path", enabled: false}`를 실행한다. 꺼져 있으면 상태에 `사용 안 함`을 보이고 `켜기`가 `enabled: true`로 같은 명령을 실행한다 |
| `skill` | 스킬 | 스킬 파일 | 상태 `missing`이고 사유가 `differs`이면 `고치기`, 그 밖의 `missing`이면 `설치`(sm). 각각 요소 `core.settings-tab.setup-install`이며 `core.setup.install {parts: ["skill"]}`을 실행한다 |
| `mcp` | MCP 등록 | 등록 파일 | `고치기` 또는 `설치`(sm). 각각 요소 `core.settings-tab.setup-install`이며 `core.setup.install {parts: ["mcp"]}`을 실행한다 |
| `hook` | 훅 | 훅 파일 | 없음. 설치 명령은 훅을 받지 않는다 |

상태 배지는 `설치됨`(ok, 상태 `ok`), `다름`(warn, 상태 `missing`과 사유 `differs` 또는 `<kind> differs`), `없음`(err, 상태 `missing`과 사유 `absent`)이다. 상태가 `error`인 part는 [컨트롤](#컨트롤)의 오류 표시를 거쳐 오류 글을 보인다. `없음`인 part는 행에서 inline 형태로 상태를 그리며 toast는 없고, 기록은 `error: setup:<part>:<file>: <part name> 없음`으로 한 번 남는다. 해당하지 않는 part에는 행이 없다. 행이 하나도 없으면 페이지는 목록 대신 `이 컴퓨터에서 설정할 에이전트 항목이 없습니다.`를 보인다.

part의 상태는 이 표의 라벨과 톤으로 배지를 그리며, 색은 [컨트롤](#컨트롤)을 따른다. 다른 사유의 `missing` part는 배지를 그리지 않는다.

| 상태 | 라벨 | 톤 | 뜻 |
| --- | --- | --- | --- |
| `ok` | `설치됨` | ok | part가 설치되어 있고 파일과 맞다 |
| `missing`이고 사유 `differs` 또는 `<kind> differs` | `다름` | warn | part가 파일과 다르다. 사람이 `고치기`로 고친다 |
| `missing`이고 사유 `absent` | `없음` | err | part가 설치되어 있지 않다. 오류 표시의 기록에 남는다 |
| `error` | `오류` | err | part가 실패했다. 오류 글은 오류 표시 경로로 보인다 |
| 끈 path part (`enabled: false`) | `사용 안 함` | neutral | 사람이 part를 껐다. 할 일이 없다 |

`core.setup.check`는 매개변수 없이 part를 다시 읽고 `{parts}`로 답한다. `core.setup.install`은 `{parts}`를 받는다. `{parts}`는 반복 없는 `skill`과 `mcp`의 비지 않은 목록이며, host call `setupInstall`을 실행하고 그 `{parts}`로 답한다. 다른 목록이면 -32602(invalid params)로 실패한다. 설치가 실패하거나 다른 작업이 실행 중이면 host 오류로, host가 없으면 "setup operations need a native host"로 실패한다. 명령 `core.setup.change {part, enabled}`는 `part: "path"`와 불리언 `enabled`를 받는다. 같은 매개변수로 `setupChange`를 실행하고, preference를 저장해 적용한 뒤 `{parts}`로 답한다. 실패한 읽기나 작업은 오류 표시로 보이며, 오류 표시는 그것을 애플리케이션 log에 쓴다.

### 순서 행

`rowControls`가 없는 Order는 디자인의 `.c-order`(UI.order)다. 행을 gap 없이 이어 담는 1 point 테두리(`line2`) 상자 하나다. 각 행은 `set-order-row-h`(32) 높이이고, 첫 행 뒤 각 행의 구분선 1 point는 그 행 윗변에서 행 높이 안에 그린다. 모든 요소가 border-box 크기이기 때문이다. 그래서 행 간격은 32이고 목록 높이는 4 × 32 + 2다.

`rowControls`가 있는 Order는 모든 사이드바 묶음이 그리는 디자인의 side list(`sideList`, `.sl`)다. 행은 자기 상자 없이, 둘레의 카드 안쪽 여백 없이 섹션 카드에 바로 놓인다. 행이 세트 select와 버튼을 담는데 32 point 행은 그것을 담지 못하기 때문이다. 각 행은 `set-side-n`(18), `set-side-name-w`(56), 남은 폭, `set-order-select-w`(200), 그 뒤 행 컨트롤마다 자동 열 하나와 버튼 열 하나로 된 grid이고, gap은 `u-4`(8)다. 행은 최소 `set-side-row-min-h`(44) 높이이고, 안쪽 여백은 위아래 `set-side-pad-y`(6), 오른쪽 `set-side-pad-end`(8), 왼쪽 `set-side-pad-start`(14)다. 첫 행 뒤 각 행의 구분선은 윗변의 1 point `line`이다. 번호는 mono 글꼴 `set-text-xs`(11), 굵기 600, `fg3`이고, 변 이름은 `set-text`(12.5), 굵기 600이다.

Order 컴포넌트는 네 방향의 순서 목록을 카드 하나 안에 그린다. 순서는 `key`에 저장된 값이며, 행 하나가 변 하나다. 각 행은 왼쪽부터 다음을 보인다.

1. 행 번호(1–4).
2. 변 이름 `왼쪽`, `오른쪽`, `위`, `아래`.
3. 프로젝트 범위에서 프로젝트가 행의 값(변 스위치, 변 연결, 순서)을 덮어썼으면 배지 `<project> 값`(acc).
4. 항목이 `note` `focus`를 선언했고, 변 스위치가 꺼져 있으며, 변의 자리가 창 자리(`window-` 접두어)이고, 변에 연결된 세트가 있으면 안내 `포커스 동안만 보임`. 플러그인 페이지는 플러그인이 포커스인 동안 이 안내를 보인다.
5. `rowControls` 순서대로 행 컨트롤:
   - `toggle`: 변의 켬/끔 스위치. `core.settings.change {key: <side>, value, scope}`를 실행한다.
   - `select`: 자리 `<prefix><side>`의 세트 셀렉트이며 폭은 `set-order-select-w`(200)다. 항목은 `사용 안 함`과 모든 세트다. 세트 항목은 힌트 `목록 · <n>` 또는 `탭 · <n>`을 보이며 `<n>`은 세트의 섹션 수다. `core.settings.link {place, plugin, set, scope}`를 실행하며, `plugin`은 페이지의 플러그인이고 작업 공간 페이지에서는 `null`이다. 같은 변의 `toggle`이 꺼져 있으면 비활성이며, 꺼진 동안에도 저장된 연결은 남는다.
6. 작은 고스트 아이콘 버튼(`size` sm, 24 point, 디자인 아이콘 `settings-up`과 `settings-down`), 제목 `위로`와 `아래로`. ↑와 ↓는 방향을 가리킨다. 두 버튼의 item은 `<key>:<side>:up`과 `<key>:<side>:down`이므로, 순서의 버튼마다 자기 element이다. ↑는 행을 한 칸 위로 옮기며 첫 행에서 비활성이고, ↓는 한 칸 아래로 옮기며 마지막 행에서 비활성이다. 둘 다 `core.settings.change {key, value, scope}`를 실행하며 `value`는 새 순서 전체다.

작업 공간 묶음 `사이드바`는 키 `sidebarOrder`, 접두어가 빈 `select`와 `toggle` 행 컨트롤을 선언하고, `note`는 없으며, `shortcuts`는 `true`다. 플러그인 묶음 `창 사이드바`와 `카드 사이드바`는 키 `<plugin>.win.order`와 `<plugin>.card.order`, 소스 `sidebar-sets`의 `select` 행 컨트롤, 접두어 `window-`와 `card-`를 선언하며, `창 사이드바`는 `note` `focus`도 선언한다.

작업 공간 묶음은 `shortcuts`가 `true`인 Order를 선언하고, 디자인의 `.lay-cap`처럼 상자 아래에 단축키 줄을 보인다. `shortcuts`는 핵심 선언에서만 받는 불리언이며, 플러그인 선언은 그 속성을 알 수 없는 필드로 거부한다. 줄은 변을 행 순서와 상관없는 고정 순서 `왼쪽`, `오른쪽`, `위`, `아래`로 보인다. 각 항목은 `shortcuts.json`에서 그 변을 받는 `core.sidebar.toggle`의 키를 key box에 넣고, 공백과 변 이름을 붙인 것이며, 키는 platform의 key text다([키보드 단축키](exposure.ko.md#키보드-단축키)). macOS에서는 `⌘B 왼쪽`, `⌥⌘B 오른쪽`, `⇧⌘J 위`, `⌘J 아래`이고, Linux와 Windows에서는 `Ctrl+B 왼쪽`, `Ctrl+Alt+B 오른쪽`, `Ctrl+Shift+J 위`, `Ctrl+J 아래`다. 키가 빈 변은 빠진다. 줄은 상자 아래 `u-4`(8)에 `set-text-help`(11.5), `fg3`로 그리고, 항목은 행 간격 `set-keys-gap-y`(6)와 열 간격 `set-keys-gap-x`(14)로 줄바꿈한다. key box는 `set-text-kbd`(10.5) mono font, `fg2`이며, `line2` 1 point 테두리, 반지름 `set-r-in`(4), 가로 padding `u-2`(4)를 갖는다.

프로젝트 범위에서 프로젝트가 변 스위치, 전역 변 연결, `sidebarOrder`를 덮어쓰면 단축키 줄의 끝, 단축키 뒤에 버튼 `<project> 값 지우기`(reset 아이콘)를 보인다. 디자인의 `.lay-cap`이 둘을 함께 담기 때문이다. 버튼은 덮어쓴 키의 목록을 `keys`로 담은 `core.settings.reset {keys, scope: "project"}`를 한 번 실행한다. plugin 목록 상자 아래의 줄도 배지 `<project> 순서`와 버튼 `지우기`를 같은 간격과 상자 아래 간격으로 보인다. 목록의 키가 바뀌면 그 목록의 section 전체를 다시 그려, 상자 뒤의 줄이 변경을 따른다.

### 세트 편집기

페이지는 세트 목록을 보인다. 세트 행은 다음을 보인다.

- 이름. 이름이 비면 `(이름 없음)`.
- 배치 배지 `탭` 또는 `목록`(neutral).
- 링크나 카드가 세트를 쓰면 줄 `· 쓰는 곳: <list>`. 목록은 링크 순서로 변(`왼쪽`)과 플러그인 창(`<plugin name> 창 <side>`)을 적고, 이어서 보이는 범위가 덮는 project(공통 범위는 자기 세트가 없는 모든 project, project 범위는 고른 project)의 space별로 세트를 고른 카드를 `<space> 카드 <n>개`로 적으며, 공통 범위에서는 앞에 `<project> · `를 붙인다. 항목은 디자인처럼 `, `로 잇는다. 카드의 한 변이 세트를 저장하면 그 카드가 세트를 고른 것이다. 줄은 layout이 저장될 때마다 따라 바뀌고, 세트를 쓰는 곳이 없으면 없다.
- 섹션 칩. 칩은 섹션 이름을 보인다. 불러오지 않은 플러그인의 섹션 칩은 흐린 점선 테두리와 취소선을 긋은 이름을 보이고, 툴팁은 `<name>(<id>) 플러그인 필요`다([없는 플러그인](plugins.ko.md#없는-플러그인)). 섹션이 없는 세트는 `섹션 없음`을 보인다.
- 버튼 `편집`(secondary, sm)은 `core.settings-tab.edit {set}`을 실행하고, 버튼 `삭제`(ghost, sm)가 있다.

편집 중인 세트의 행은 `편집` 자리에 버튼 `완료`(primary, sm)를 보인다. `완료`는 `core.settings-tab.edit {set: null}`을 실행한다.

각 세트 행은 세트 id를 항목으로 가진 요소 `core.settings-tab.set-card`이며, 디자인의 `.set-row` 카드로 그린다. 테두리는 1점, 안쪽 여백은 위아래 10점, 시작과 끝 12점이다. 이름, 배치 배지, 쓰는 곳 줄, 섹션 칩이 첫 열을 채우고, 버튼은 같은 행의 끝 두 번째 열에 선다. 머리는 이름, 배지, 쓰는 곳 줄을 6점 간격(`set-card-name-gap`)으로 두고, 첫 열의 줄은 6점 간격(`set-card-line-gap`)으로 선다. 편집 중인 세트 카드의 테두리는 rail 색이며, 이는 디자인의 `acc`다.

`삭제`를 누르면 `core.settings-tab.confirm {kind: "set", id, answer: "ask"}`가 실행되고, 행 아래에 확인이 나온다. 링크나 카드가 세트를 쓰면 `쓰는 곳은 “사용 안 함”이 된다.`, 아니면 `삭제할까?`다. 버튼은 `취소`(ghost, sm)와 `삭제`(danger, sm)다. `취소`는 `answer: "no"`로 같은 명령을 실행한다. `삭제`는 `answer: "yes"`로 같은 명령을 실행하며, `yes` 답은 `core.settings.sets.delete {id, scope}`를 실행한다.

버튼 `새 세트`(plus 아이콘)는 `core.settings.sets.create {scope}`를 실행한다. 이 명령은 제목 `새 세트`, 배치 `list`, 섹션 없는 세트를 더하고 그 세트의 편집기를 연다.

세트의 편집기는 다음을 보인다.

- `이름`: 글자 입력 칸. `core.settings.sets.update {id, title, scope}`를 실행한다. 이름이 비면 칸 아래에 `이름이 필요하다.` 줄을 보인다. 1–40자의 이름을 저장한다.
- `배치`: 접근 라벨 `배치`를 가진 Segmented([컨트롤](#컨트롤)) `목록`(`list`)과 `탭`(`tabs`). `core.settings.sets.update {id, layout, scope}`를 실행한다. 세그먼트는 세트의 요소 `core.settings-tab.layout`이다(항목은 `layout:<세트 id>`).
- `섹션`: 세트의 섹션마다 칩 하나를 세트 순서대로 보인다. 칩은 섹션 이름과 버튼 × (`<section name> 빼기`)를 가진다. 불러오지 않은 플러그인의 섹션 칩은 흐린 점선 테두리와 취소선을 긋은 이름을 보이고, 툴팁은 `<name>(<id>) 플러그인 필요`다([없는 플러그인](plugins.ko.md#없는-플러그인)). 세트에 섹션이 없으면 `아직 섹션이 없다.` 줄을 보인다. 칩 뒤에는 접근 이름이 `섹션 추가`인 셀렉트가 있다. 첫 선택지는 빈 값의 안내 `섹션 추가…`이고 아무것도 고르지 않은 동안 보이며, 다른 선택지는 세트가 가지지 않은 등록된 섹션이며, 각 선택지는 플러그인 id를 힌트로 보이고, 플러그인 순서와 선언 순서로 묶인다. 팝오버에서 각 묶음은 플러그인 이름의 라벨 줄로 시작한다. 라벨 줄은 선택지가 아니고 누를 수 없으며, 사람이 선택지가 어느 플러그인 것인지 보게 한다. 세트가 등록된 모든 섹션을 가지면 셀렉트는 비활성이다.
- 줄 `바꾼 값은 바로 저장된다. 같은 섹션은 한 세트에 한 번만 들어간다.` 디자인대로 값 칸에 서고 라벨은 비어 있다.
- 그 줄의 `u-2`(4pt) 아래 버튼 `완료`. item은 편집기 줄의 key인 `editor:<set id>`이고, 카드의 버튼은 세트 id가 item이다.

편집기의 한 줄은 `set-label-w`(72pt) 라벨 칸과 값 칸이 `u-6`(12pt) 간격으로 선다. 필드와 select는 값 칸을 채우고, Segmented와 버튼은 그 시작에 자기 폭으로 선다. 카드의 chip은 item이 `chip:<set id>:<index>`, 편집기의 chip은 `edit:<set id>:<index>`이다.

섹션 컨트롤은 `core.settings.sets.row {id, action, index?, section?, scope}`를 실행한다.

| 컨트롤 | 명령 | 효과 |
| --- | --- | --- |
| `index` 칩의 × | `remove`, `index`와 함께 | `index` 위치의 섹션을 뺀다 |
| `섹션 추가…`의 선택지 | `add`, `section`과 함께 | `section`을 세트 끝에 더한다 |

칩에는 순서를 바꾸는 컨트롤이 없다. 섹션의 순서는 추가한 순서이며, 섹션을 옮기려면 뺀 뒤 다시 더한다. 세트에 같은 섹션이 다시 들어가는 변경은 -32602(invalid params)와 "section <id> is already in set <id>" 오류로 실패하고 아무것도 바꾸지 않는다. 등록되지 않은 `section`을 가진 `add`는 -32602와 "unknown section <id>"로 실패한다. 모든 변경은 [범위 규칙](#컨트롤의-범위)이 주는 `sets` 범위에 바로 저장된다.

### 진단 스위치

묶음 `진단`, 설명 `켜면 성능 트레이스와 모든 로그 종류의 상세 기록이 남는다. 끄면 오류만 기록된다.` 행 `디버그 기록`은 `core.settings.debug {on}`을 실행하는 스위치 하나다. 스위치는 `core.diagnostics` status를 source로 선언하고, 그 status의 값을 보여 준다. 이 status는 `diagnostics.performance`가 true이고 `diagnostics.log`의 모든 class가 `trace`일 때 true인 boolean이다. 각 host는 두 설정이 바뀔 때마다 이 status를 발행하므로, 스위치는 명령이 실제로 다루는 상태를 보인다.


명령 `core.settings.debug {on}`은 두 설정을 함께 켜고 끈다. 켜면 `diagnostics.performance`를 true로, `diagnostics.log`를 모든 class에서 `trace`로 둔다. 끄면 `diagnostics.performance`를 false로, `diagnostics.log`를 `{}`로 둔다. 둘이 모두 꺼져 있는 동안 어떤 계층도 trace의 event나 `error` 아래의 event를 만들거나 저장하지 않는다.

## 값

핵심 설정은 형식 하나를 받는다. 설정 파일을 읽을 때와 모든 변경마다 값을 형식과 대조한다. 형식이 다른 값은 `Invalid setting <key>: <value>`와 이유로 실패한다. 읽기는 값이 있는 파일을 붙여 오류를 보고한다. 공통 설정은 `settings.json: Invalid setting <key>: <value>`, 프로젝트는 `<project root>/.soksak/settings.json: Invalid setting <key>: <value>`이며, 아무것도 바꾸지 않고, 변경은 -32602(invalid params)로 실패하고 아무것도 바꾸지 않는다. `core.settings.change`는 설정의 형식에 맞는 값이나, 컨트롤의 문자열을 받는다. 문자열은 설정이 선언한 불리언이나 숫자가 된다. 그 밖의 입력은 변환하지 않으므로 다른 형식의 값은 거부된다. `sidebarOrder`처럼 목록 형식의 설정은 목록 전체를 배열로 받는다.

| 키 | 형식 |
| --- | --- |
| `projectsFolder` | POSIX system 또는 Windows의 절대 경로([절대 경로](hosts.ko.md#절대-경로)), 또는 `~/`로 시작하는 경로. 전역 범위, 기본값 `~/Projects`: 새 프로젝트와 Git 가져오기의 기본 폴더([프로젝트 폴더](projects.ko.md#프로젝트-폴더)). 다른 값은 `Invalid setting projectsFolder: <value>`로 거부된다 |
| `projectOpening` | `windows`, `tabs` 또는 `replace`, 전역 범위 |
| `theme` | `midnight`, `nord`, `solar`, `forest`, `ember`, `slate`, `mist`, `grape`, `sand`, `paper` |
| `mode` | `dark`, `light` 또는 `system`(실제 모드는 시스템 외형을 따른다) |
| `font` | `mono-system`, `mono-jet`, `mono-d2coding`, `sans-system` |
| `gap` | 0부터 32까지의 정수(px). 인접한 두 카드 사이의 간격 전체다. 스테이지는 디자인의 `.cards`가 카드를 gutter만큼 띄우는 것처럼 평면의 각 변에 자기 테두리를 포함해 간격 전체를 둔다. divider rule은 그 여백 안으로 간격의 절반만큼 들어가고, 스테이지의 모서리는 반지름과 간격의 절반이다. 0이면 두 카드가 한 줄을 공유한다. 평면 간격은 테두리 너비이고, 카드는 자기 테두리와 모서리를 그리지 않는다. 탭 드래그의 drop zone은 모서리를 그리지 않고 테두리 너비의 테두리를 그린다. 스테이지는 여백이 없고 위 줄을 space bar의 아래 줄과 공유한다. 프로젝트 탭이 왼쪽에 있으면 왼쪽 줄도 프로젝트 열의 오른쪽 줄과 공유한다. 그래서 평면의 가장자리는 양쪽에서 한 줄이다(seam) |
| `radius` | 0부터 20까지의 정수(px) |
| `size` | 10부터 20까지의 정수(px) |
| `textSize` | [글자 크기 단계](text-size.ko.md)의 값, 전역 범위, 기본값 1 |
| `projectTabs` | `top`, `bottom`, `left` 또는 `right`, 기본값 `top`. `top`은 프로젝트 탭을 로고 옆 제목줄에 둔다. `bottom`은 작업 영역 아래의 줄에 둔다. `left`와 `right`는 작업 영역의 그 변에 있는 열에 둔다. 프로젝트 홈은 어느 위치에서도 프로젝트 탭을 그리지 않는다 |
| `left`, `right`, `top`, `bottom`, `dim`, `diagnostics.performance` | 불리언. `left`와 `right`의 기본값은 `true`, `top`과 `bottom`은 `false`, `dim`과 `diagnostics.performance`는 `false` |
| `sidebarOrder` | `left`, `right`, `top`, `bottom`이 각각 한 번씩 들어 있는 배열. 기본값은 `["left", "right", "top", "bottom"]`이며, 창 사이드바가 평면의 공간을 차지하는 순서다([외부 창 사이드바](external-sidebars.ko.md#고정-배치와-저장)). 반복되거나 빠지거나 다른 값은 `Invalid setting sidebarOrder: <value> is not an order of "left", "right", "top", "bottom"`으로 거부된다 |
| `<plugin>.win.order`, `<plugin>.card.order` | `sidebarOrder`와 같은 형식의 배열. 기본값은 `["left", "right", "top", "bottom"]`이며, 플러그인 자기 설정의 범위를 따른다 |
| `diagnostics.log` | class와 수준의 객체 |
| `focusInd` | `border` 또는 `corner` |
| `fullRule` | `under`, `over`, `none` |
| `language` | `auto` 또는 애플리케이션 메뉴의 언어(`ko`, `en`) |
| `sidebarMinWidth`, `sidebarMaxWidth`, `sidebarWidth` | [배치 값](#배치-값) |
| `viewProcess` | `plugin` 또는 `view`, 전역 범위, 기본값 `plugin`. host가 이후에 만드는 보기의 WebContent 프로세스다. 플러그인의 보기끼리 공유하거나 보기마다 따로 둔다([view 프로세스](plugin-processes.ko.md#view-프로세스)) |
| `memorySaver` | 불리언, 전역 범위, 기본값 `true`. [메모리 절약](plugins.ko.md#메모리-절약)이 숨긴 탭을 내린다 |
| `memorySaverDelay` | 5부터 480까지의 정수(분), 전역 범위, 기본값 120. 탭이 숨겨진 뒤 메모리 절약이 내리기까지의 시간이다. 다른 값은 `Invalid setting memorySaverDelay: <value>`로 거부되며, 변경은 스케줄러를 다시 맞춘다 |
| `autoDismissProblemToasts` | 불리언, 전역 범위, 기본값 `false`([알림](notifications.ko.md#설정)) |
| `problemToastDismissSeconds` | 1부터 60까지의 정수(초), 전역 범위, 기본값 5([알림](notifications.ko.md#설정)) |
| `sets`, `links` | [저장되는 세트와 연결](#저장되는-세트와-연결) |

모드, 폰트, 메뉴 언어와 기본 언어, 그리고 이 설정들의 기본값, 범위, 선택지, 스위치는 `packages/workbench/workbench.json`의 설정에 한 번 선언한다. `settings.js`와 `text-size.js`는 그 파일을 JSON 모듈로 가져오며, 이 값들을 정의하지 않는다. 전역 전용 키는 `scope`가 `"global"`인 설정 항목의 `key`다([선언](#선언)). `settings` member가 `global` 목록을 가진 선언은 `workbench.json: settings.global is not read; the global keys are the items with scope global in settingsPages`로 거부한다. 브라우저 런타임, mygo, 각 언어 host 라이브러리는 그 파일의 설정 페이지에서 그 키를 읽는다. 사본이 원본과 다르면 `make check-exposure`가 실패한다. `gap`, `radius`, `font`, `size`의 기본값은 그 파일에서 기본 테마의 shape 값이며, `core.settings.theme`은 네 값을 그것이 적용하는 테마의 shape로 정한다. command `core.settings.theme {name, mode, scope}`는 자기 scope에 한 번의 쓰기로 테마, 모드(주어진 모드, 요청이 모드를 주지 않으면 그 scope에 저장된 모드), 그리고 그 테마의 네 shape 값을 쓴다. 카탈로그가 선언하지 않은 테마는 `unknown theme: <name>`으로, `mode`의 선택지가 아닌 모드는 `unknown mode: <mode>`로 거부하며, 거부된 요청은 아무것도 쓰지 않는다. command의 모드는 설정 `mode`의 선택지인 `dark`, `light`, `system`이며 다른 집합은 없다: command는 palette 모드뿐 아니라 `system`도 담는 저장된 설정 `mode`를 쓰고, 모드가 없는 요청은 이미 저장된 `system`을 유지한다. 그래서 `exposure.json`에서 `core.settings.theme`의 parameter `mode`는 parameter `name`처럼 문자열이며, command가 `workbench.json`이 선언한 선택지로 그것을 검사하므로 선택지의 선언은 하나다. `docs/spec/cases/settings-theme.json`의 각 case는 그 command가 저장하는 공통 설정을 주고, page, mygo workbench, gpuikit workbench가 그 case를 실행한다.

`gap`, `radius`, `font`, `size`는 어떤 테마가 적용되든 각각 창의 effective look에서 자기 치수를 정한다: `radius`는 카드의 radius(`--r`), `gap`은 half gap(`--half-gap`)으로 gap의 절반이고 gap이 0이면 적용된 테마의 border 폭의 절반이며, `font`는 창의 글자의 글꼴(`--font`), `size`는 기준 글자 크기(`--size`)이고 글자 크기 factor `textSize`가 그것을 다시 키운다([글자 크기](text-size.ko.md#표시)). `docs/spec/cases/look-settings.json`의 각 case는 그 저장된 공통 설정의 effective look을 주고, 각 workbench는 자기가 적용하는 look으로 그 case를 실행한다: page는 root의 theme token으로, mygo workbench는 `setTheme`으로 보내는 theme으로, gpuikit workbench는 model의 look으로 실행한다.

stage의 inset은 stage의 바깥 가장자리에서 각 변의 plane까지의 거리로 stage의 border를 포함한다: gap이고, gap이 0이면 적용된 테마의 border 폭이다. page는 이를 stage의 border와 padding `2 × --half-gap − --bw`로 이루고, mygo와 gpuikit workbench는 하나의 inset으로 이룬다. plane을 device pixel grid에 놓는 device pixel의 일부는 여기에 더해진다([device pixel grid](native-surfaces.ko.md)). `docs/spec/cases/stage-inset.json`의 각 case는 그 저장된 공통 설정의 inset을 주고, 각 workbench는 자기가 배치하는 stage로 그 case를 실행한다: page는 stylesheet의 stage 선언과 root의 theme token으로, mygo workbench는 자기가 그리는 plane으로, gpuikit workbench는 model의 look의 inset으로 실행한다.

workbench는 폰트 파일을 번들하지 않는다. UI font, mono font와 설정의 각 font stack은 우선순위 순서의 family 이름이다. host는 목록에서 시스템에 설치된 첫 family로 텍스트를 그리고, 그중 아무것도 없으면 목록 끝의 generic family의 시스템 폰트로 그린다. 어떤 host도 폰트를 등록하지 않고, release는 폰트 파일과 폰트 라이선스를 포함하지 않는다. 번들 폰트는 모든 release에 그 파일(D2Coding만 5.6 MB)과 각 파일의 라이선스 조건을 더하며, 목록의 모든 텍스트는 시스템 폰트로 그려진다.

플러그인 설정은 선언의 형식을 따른다([플러그인](plugins.ko.md)).

### 프로젝트 값 되돌리기

`core.settings.reset {keys, scope}`는 `keys`의 키마다 프로젝트 덮어쓰기를 한 번의 쓰기로 지운다. `keys`는 설정 키 하나 이상의 목록이고, `scope`는 덮어쓰기를 담는 유일한 범위인 `project`다. 값 하나의 되돌리기도 키 하나짜리 목록으로 보낸다. 명령의 다른 형태는 없다.

명령은 목록 전체를 거부하며, 아무것도 쓰지 않고, 거부한 키를 이름으로 밝히거나 거부 이유를 적은 오류를 낸다.

- 빈 목록 (`core.settings.reset needs at least one key`);
- `scope`가 없는 호출 (`command core.settings.reset: parameter scope is required`, 필수 parameter가 없을 때 docs/spec/exposure.ko.md가 command parameters에 정한 거부); `project`가 아닌 `scope`는 선언된 enum이 거부한다;
- 어떤 설정도 선언하지 않은 키 (오류가 키를 이름으로 밝힌다);
- 전역 전용 키, 곧 `scope`가 `"global"`인 항목의 `key` (오류가 키를 이름으로 밝힌다);
- 목록이 두 번 적은 키 (오류가 키를 이름으로 밝힌다).

프로젝트가 덮어쓰지 않은 키는 바뀌지 않고 지워진다. 명령은 지운 뒤 남는 유효 값을 검사하고, 그중 하나라도 유효하지 않으면 되돌리기를 거부한다.

## theme token

theme token은 core가 자기 페이지의 root에 설정하고 창의 다른 모든 문서, 즉 view, surface 페이지, modal 페이지에 보내는 custom property다. `setTheme`과 view의 시작 테마 `window.sokTheme`으로 보낸다([native surfaces](native-surfaces.ko.md#view-표면)). `workbench.json`의 `themeTokens`가 그 이름의 유일한 목록이다. 모드에 따른 테마의 색(`--bg`, `--card`, `--fg`, `--muted`, `--edge`, `--rule`, `--rail`, `--focus`, `--no`, `--fail`, `--ok`, `--warn`, `--bg4`, `--line2`, `--bg0`, `--bg1`, `--bg2`, `--line`, `--fg2`, `--fg3`, `--acc-soft`, `--fg2-inv`), accent 위의 글 `--acc-fg`, 모양 `--r`, `--half-gap`, `--bw`, 글꼴 `--font`, `--font-mono`, `--set-preview-font`와 chrome 글의 font stack, 글자 크기 `--size`다. `theme-tokens.js`의 `tokensOf`가 테마, 모드, 모양과 글 설정으로 각 값을 계산한다. 페이지 workbench는 그 값을 보내고, mygo와 gpuikit workbench는 같은 이름을 같은 값으로 보내며, 값이 없는 이름은 이름과 함께 거부된다. `@soksak/plugin-api`의 testing host는 모든 theme token을 기본 설정의 값으로 가진 view를 시작한다(이 source에서 생성한 `view-theme.js`).

view component kit의 글꼴 `--ui-font`와 `--ui-mono-font`는 theme token이 아니다. kit의 stylesheet가 자기 요소에 선언하므로([plugins](plugins.ko.md#view-component-kit)) view root에는 theme token만 있다.

## 이전 형식

설정 파일은 `format` 멤버로 자기 형식을 나타낸다. format 1이 현재 형식이며, 다른 형식이거나 멤버가 없는 파일은 거부된다([저장 데이터 형식](installation.ko.md#저장-데이터-형식)). 이 멤버는 저장 형식을 나타내는 표지이며 설정이 아니다. 작업 공간은 이를 스냅샷에서 숨기고 쓸 때 보존한다. `format`이라는 이름의 설정 키는 다른 알 수 없는 키처럼 거부된다. 이 절의 나머지는 표지 뒤의 설정에 적용된다.

설정 파일은 현재 형식으로만 읽으며, 페이지는 형식을 바꾸지 않는다. 선언되지 않은 키는 이전 설정의 키(`cardSidebar`, `rail`, `railWidth`, `sidebarFoldedWidth`, `latency`, `skew`, `cardSplit`, `autoDismissErrorToasts`, `errorToastDismissSeconds`)를 포함해, 전역 설정에서는 `settings.json: unknown setting <key>`로, 창이 여는 프로젝트의 설정에서는 `<project root>/.soksak/settings.json: unknown setting <key>`로 실패한다. `rail` 링크, 플러그인 이름을 가진 변 링크(`left`, `right`, `top`, `bottom`), 범위가 가지지 않은 세트에 대한 링크는 아래 [저장되는 세트와 연결](#저장되는-세트와-연결)의 검사에서 실패한다. 실패하면 아무것도 바꾸지 않고 아무것도 쓰지 않는다.

## 저장되는 세트와 연결

`sets`와 `links`는 설정이다. 기본값은 정규화된 플러그인 사이드바 선언에서 온다. `environment.json`의 명시적 `sidebars`가 있으면 그 곁에 함께 선다. 환경 세트는 같은 id의 기본 세트만, 환경 연결은 같은 `{place, plugin}`의 기본 연결만 교체하고, 나머지 기본값은 남는다([기본 사이드바 세트](plugins.ko.md#기본-사이드바-세트)). 변경은 다른 설정처럼 [범위 규칙](#컨트롤의-범위)이 주는 범위에 목록 전체를 쓴다. 프로젝트가 `sets`나 `links`를 덮어쓰면 전역 목록을 대체한다.

세트는 `{id, title, sections, layout}`이다.

- `id`: 목록에서 유일한 비지 않은 문자열. 만든 세트는 목록의 어느 세트도 쓰지 않고 어느 project의 space의 카드도 고르지 않은 가장 작은 양의 `n`으로 `set-<n>`을 받으므로, 카드가 아직 가리키는 삭제된 세트가 새 세트로 돌아오지 않는다.
- `title`: 1자부터 40자까지의 문자열. `@soksak/plugin-api`는 이 한도를 `SET_TITLE_LIMIT`로 export한다.
- `sections`: 반복 없는 섹션 id.
- `layout`: `list` 또는 `tabs`([플러그인](plugins.ko.md#섹션)).

연결은 `environment.json`의 `sidebars.links` 규칙을 따르는 `{place, plugin, set}`이다. 유효한 `sets`와 `links`는 플러그인 api 함수 `validateSidebars`와 `checkSidebarReferences`로 검사하며, 이 함수들은 `environment.json`의 `sidebars`도 검사한다. 네이티브 워크벤치는 같은 규칙을 같은 메시지로 검사하고, 창은 검사를 통과한 목록을 다시 검사하지 않고 받는다. 검사는 설정을 읽을 때와 변경을 저장하기 전에 실행한다. 불러온 플러그인이 선언하지 않은 섹션을 이름 붙인 세트, 표면이 없는 플러그인을 가리키는 카드 변 연결, 없는 세트를 가리키는 불러온 플러그인의 연결은 실패한다. 불러오지 않은 플러그인을 가리키는 참조는 유지한다. 제거된 플러그인만 선언한 세트를 가리키는 연결도 유지하며, 플러그인을 다시 설치하면 다시 쓴다([불러오지 않은 플러그인](plugins.ko.md#불러오지-않은-플러그인)). 실패는 다음처럼 보고한다. 읽기는 오류를 보고하고 아무것도 바꾸지 않는다. 변경은 -32602(invalid params)로 실패하고 아무것도 바꾸지 않는다.

세트를 삭제하면 남은 세트와, 삭제된 세트를 가리키지 않는 연결을 같은 범위에 한 번의 변경으로 쓴다. 그 세트를 고른 카드는 선택을 그대로 가지며, 유효 세트가 갖고 있지 않은 세트를 가리키는 모든 변처럼 그 변은 열리지 않으므로([card 사이드바](example-model.ko.md)), 그 세트를 보이던 모든 변이 닫힌다.

## 사이드바 선택

없는 연결은 `off`를 명시적으로 고른 것이다. 모든 선택기는 현재 값이 제시한 선택지 밖이면 거부한다. 브라우저가 첫 항목을 고르게 두지 않는다.

| 연결 | 뜻 |
| --- | --- |
| `{place: "left", "right", "top" or "bottom", plugin: null, set}` | 그 변 고정 창 사이드바의 일반 내용 |
| `{place: "window-left", "window-right", "window-top" or "window-bottom", plugin, set}` | 그 변 고정 창 사이드바의 플러그인 내용 재정의 |
| `{place: "card-top", "card-bottom", "card-left", or "card-right", plugin, set}` | 플러그인 카드의 그 내부 변에 대한 기본 세트 |

모든 `set`은 알려진 세트 ID다. 각 place와 plugin 쌍은 한 번만 나온다. 플러그인 변 연결, null 세트, rail 연결은 거부한다. 세트 ID `off`와 `inherit`은 예약되어 있다. 고정 사이드바 선택과 재정의 rail 경계선은 [외부 창 사이드바](external-sidebars.ko.md)를 따른다. 변의 스위치는 선택을 바꾸지 않고 그 변의 고정 사이드바를 숨긴다. 스위치가 꺼진 변에 플러그인 세트를 고르면 연결은 저장되지만 그 변에는 아무것도 그리지 않는다. 플러그인 세트는 보이는 변의 내용만 바꾼다.

`core.settings.link {place, plugin, set, scope}`는 세트 ID를 받아 연결을 저장하고, `off`를 받아 연결을 지운다. `inherit`은 모든 기본 연결에 대해 -32602로 실패한다. 별도의 `core.card.sidebar.set` 명령은 여전히 `inherit`을 받아 특정 카드의 명시적 재정의를 지운다([예제 모델](example-model.ko.md)).

`core.settings.link`는 registry의 parameter 검사([명령 parameter](exposure.ko.md#command-parameters)) 뒤에 이 표의 순서로 요청을 검사한다. 거부는 모두 code -32602(invalid params)이며 아무것도 저장하지 않는다:

| 요청 | 거부 |
| --- | --- |
| 위 표의 자리 밖의 `place`, 또는 다른 형식의 member | parameter 검사의 거부. 예: `invalid params for core.settings.link` |
| `off`도 `inherit`도 범위의 세트 id도 아닌 `set` | `unknown set <set>` |
| 일반 변(`left`, `right`, `top`, `bottom`)의 `plugin`, 또는 다른 자리에서 `plugin`이 없거나 `null` | `invalid plugin for <place>` |
| `inherit` | `<place> has no inherit choice` |

표가 거부하지 않는 연결은 범위의 연결에서 같은 자리와 plugin의 연결을 바꾸고, `off`는 그 연결을 지운다. `docs/spec/cases/settings-tab-commands.json`의 `link` case가 이 규칙을 담고, 페이지, mygo workbench, gpuikit workbench가 그 case를 돌린다.

## 배치 값

다음 값은 `plane.js`와 `app.css`의 상수였다. 지금은 핵심 설정이며, 작업 공간 › 사이드바 크기에 보이고 단위는 포인트의 정수다.

| 키 | 라벨 | 기본값 | 범위 | 쓰임 |
| --- | --- | --- | --- | --- |
| `sidebarMinWidth` | 최소 폭 | 120 | 80–400 | 카드 내부 사이드바의 가장 작은 폭 |
| `sidebarMaxWidth` | 최대 폭 | 480 | 200–800 | 카드 내부 사이드바의 가장 큰 폭 |
| `sidebarWidth` | 처음 폭 | 190 | 80–800 | 카드 내부 사이드바의 처음 크기이며, 저장된 크기가 없는 창 사이드바의 축 방향 크기다. 왼쪽과 오른쪽 사이드바는 폭, 위와 아래 사이드바는 높이다 |

각 값은 자기 범위의 정수이며, 그 범위는 위 표의 자기 슬라이더 범위다(`workbench.json`의 `layoutRanges`). 범위 밖의 저장된 값은 읽을 때 파일과 값을 밝히고 거부한다. 그런 값을 정하는 변경은 -32602(invalid params)로 실패하고 아무것도 바꾸지 않는다. 유효한 값들 사이의 관계는 저장되고 그려진다. 변경으로 `sidebarMinWidth`가 `sidebarWidth`보다 커지거나, `sidebarWidth`가 `sidebarMinWidth`와 `sidebarMaxWidth` 밖이 될 수 있다. 그러면 묶음은 줄을 보이고, 처음 폭이면 고치기 버튼도 보인다([페이지](#페이지)). 세 값은 전역 전용 설정이다. 프로젝트 범위에서는 그 행이 비활성이고 배지 `전역 전용`을 보인다([컨트롤의 범위](#컨트롤의-범위)).

두 워크벤치가 읽는 배치 값은 `workbench.json`의 chrome metric 하나를 출처로 가진다. 카드 머리 `head-h`와 바닥 `foot-h`가 있다. 머리는 대상 검색의 탭 줄이기도 하다. 대상 검색 띠의 폭 `drop-band`와 여백 `drop-band-margin`이 있다([대상 검색](groups.ko.md#target-찾기)). 탭 줄 임계값 `tab-peek-w`, `tab-min-w`, `tab-grab-w`도 있다. 워크벤치 코드마다 값을 쓰면 값이 어긋나는 사본이 생기기 때문이다. 새 공간의 창 사이드바 크기는 `environment.json`의 `workspace.grid` 카드에서 온다. 설정 편집기의 라벨 열은 chrome metric `set-label-w`(72 point, 설정 디자인의 세트 편집기 라벨 열)다. mygo 워크벤치는 세트 편집기를 그리지 않으므로 이 값을 읽는 것은 웹 설정 페이지뿐이다.

워크벤치 스타일시트(`app.css`, `home.css`, `settings.css`, `overlay.html`)의 길이, 비율, 지속 시간은 `packages/workbench/workbench.json`의 chrome metric이다. 워크벤치는 페이지를 그리기 전에 각 값을 문서 루트의 custom property로 설정하고, 스타일시트는 custom property를 읽는다. 스타일시트는 길이, 비율, 지속 시간의 리터럴을 가지지 않는다. 포커스 표시는 포커스된 카드의 본문 밖에서 모든 변에 `focus-mark-t`만큼 떨어져 선다. 그래서 획이 표면을 덮지 않는다.

워크벤치의 모든 글은 chrome metric의 줄 높이 `line-height`를 가진다. body가 값을 주고 글이 상속한다. 규칙이 `line-height-tight`를 지정한 글은 예외다. `font` 축약형은 줄 높이를 `normal`로 재설정한다. 그 값은 글꼴이 정하며 chrome metric이 정하지 않는다. 그래서 축약형으로 글꼴을 정하는 규칙은 줄 높이도 함께 적는다. 섹션 머리의 이름은 크기 `sidebar-section-at-base`에서 줄 높이 `sidebar-section-line`을, `tabs` 세트 탭의 이름은 크기 `sidebar-tab-text`에서 같은 줄 높이를 가지며([`components/sidebar.json`](components/sidebar.json)의 `sidebarSectionName`과 `sidebarTab`), 각각 제 머리 가운데에 선다. 네이티브 워크벤치도 같은 줄 높이로 이 글을 그리므로, 섹션 이름 요소는 모든 host에서 같은 높이와 자리를 가진다. 페이지의 줄 상자는 줄 높이의 정수 포인트를 모두 차지한다. 12에 1.45를 곱한 계산 줄 높이 17.4는, WebKit 21624.5.1.11.3(macOS 26.6.2)에서 그 글의 각 줄이 17의 높이로 배치된다. 세 줄은 51이다. 고정 줄 높이 20.7은 20으로 배치된다. 네이티브 워크벤치의 글도 같은 정수 포인트로 각 줄을 배치한다(`v0.7.4-244-g4abb83d-soksak.11`의 mygo fork). 워크벤치는 탭의 가운데처럼 자기가 계산하는 자리의 줄을 같은 규칙으로 센다(`packages/workbench-mygo/src/shell.go`의 `lineBox`).

페이지의 input은 자기 규칙이 없으면 브라우저가 정한 모양을 쓴다. 이 모양은 페이지의 색 체계를 따른다. 그래서 스타일시트는 이를 선언하지 않는다. select는 모두 component set의 select다. 네이티브 워크벤치는 `workbench.json`의 `plainControls` 값으로 이를 그린다. 이 값은 페이지의 window가 측정한 값이며, 어떤 스타일시트도 이 표를 읽지 않는다. 워크벤치는 브라우저가 하는 동작도 한다. Tab은 이동한 칸의 글을 고르며, 포커스 명령은 포커스를 받지 않은 칸의 글을 고르고 이미 포커스를 가진 칸의 선택은 그대로 둔다. 설정 탭의 검색칸은 이런 input이 아니라 component set의 Search다([컨트롤](#컨트롤)).

그런 컨트롤의 포커스 링은 어두운 외형의 시스템 포커스 색이다. 페이지는 항상 어두운 외형이므로 이 색은 강조색을 따르며, 어떤 선언도 이를 정하지 않는다. 다른 색은 시스템을 따르지 않는다. 플레이스홀더는 브라우저 스타일시트의 색이다.

워크벤치의 스크롤 영역은 시스템의 스크롤러 스타일을 따른다. 오버레이 스타일에서 스크롤 바는 공간을 차지하지 않는다. 클래식 스타일에서 내용이 넘치는 영역은 세로 바의 폭을 차지한다. 이 폭은 legacy 스타일에 대한 AppKit의 `scrollerWidthForControlSize:scrollerStyle:` 값이며, `scrollbar-width:thin` 영역의 보통 크기는 17포인트, 작은 크기는 13포인트다. 폭은 내용을 배치하는 폭에서 계산하며, 가로 바도 같은 방식으로 높이를 가진다. 페이지 host의 web view가 이를 하고, mygo 프레임워크는 스타일, 변경 알림, 두 폭을 AppKit에서 읽어 같게 한다. 메뉴의 목록은 두 워크벤치의 유일한 thin 영역이다.

## 성능

설정 탭은 모든 페이지에 적용되는 다음 규칙을 지킨다.

- 각 행은 라벨 영역과 컨트롤 영역을 가진다. 컨트롤 영역은 폭 260포인트이고 pane의 모든 행에서 같은 x에서 시작하며, 라벨 영역은 남은 폭을 쓴다. 라벨이 없는 행도 빈 라벨 영역을 둔다. pane의 폭은 layout pass마다 한 번 읽고 행은 측정하지 않으므로, 값이 바뀌어도 행이 움직이지 않는다. 브라우저 host는 `minmax(0,1fr)`과 260포인트 열의 CSS grid로 이를 지키고 `ResizeObserver`를 쓰지 않는다. 네이티브 host는 pane 폭으로 같은 x를 계산한다.
- 변경은 바뀐 설정의 행과, 그 설정에 기대는 설정의 행, 그 설정을 읽는 행만 갱신한다. 기대는 행은 부모가 꺼져 있으면 꺼지고, debug 스위치는 diagnostics 설정을 읽기 때문이다. 여러 필드에 걸친 규칙은 그 group 전체를 다시 그린다. 오류 줄과 고치기 버튼이 group 아래에 있기 때문이다. 페이지는 창을 만들 때가 아니라 보일 때 만든다.
- host는 설정, 계정, 언어, 보이는 페이지, 플러그인 상태, 애플리케이션 업데이트 상태, setup 상태가 바뀔 때만 설정 모델을 만든다. 설정, 계정, 플러그인 상태, 애플리케이션 업데이트 상태의 변경은 callback으로 입력을 올리고, 모델의 key는 페이지, 언어, setup 세대, 실행 중인 플러그인 작업만 담으며 인코딩된 상태는 담지 않는다. 설정 변경은 모델을 한 번 만든다. 쓰기 응답은 성공이든 실패든 모델을 만들지 않는다. 모델은 변경된 값을 보여주며, host가 거절한 쓰기는 저장된 값을 store와 control에 되돌리고, 오류는 하나의 표시 경로로 한 번 보여준다. 따라서 control은 host가 저장한 값을 보여준다. 변경이 없는 프레임은 아무것도 만들지 않으며, 프레임마다 모델을 만들지 않는다.
- 타이머나 poll이 상태를 정하지 않는다. 아직 모르는 상태는 자리표시나 지연 상태로 보이지 않는다. setup 상태와 플러그인 상태는 [에이전트](#선언)와 [설치됨](#설치됨)이 정한 이벤트로 읽는다.
- 되돌리기 토스트는 5초 동안 보인다. 이 시간은 사람이 보는 마감이며, 토스트는 기존 토스트 메커니즘을 쓴다.
- 레이아웃 속성을 바꾸는 애니메이션은 없다. 그림자는 정적인 표면에만 쓴다.
- 카탈로그 목록은 한 번에 30개 행을 보인다. 나머지는 사람이 요청할 때 더 불러온다.
- 슬라이더는 끌기가 끝날 때 명령을 한 번 실행한다.
- 검색과 필터는 입력 이벤트마다 불러온 데이터에서 실행하며, 타이머를 쓰지 않는다.

## 상태

`core.settings-tab`은 창에 설정 탭이 없는 동안, 곧 첫 `core.settings.open` 전과 `core.settings.close` 뒤에는 `null`이다. 탭이 앞에 있든 작업 화면이나 프로젝트 홈 뒤에 있든 열려 있는 동안에는 탭을 알리며, 페이지의 요소를 나열하는 member(`controls`, `actions`, `browse`의 `shown`)는 탭이 앞으로 올 때 페이지가 보여 주는 대로 나열한다. 다음을 보고한다.

| 필드 | 값 |
| --- | --- |
| `page` | 보이는 페이지: `look`, `workspace`, `sets`, `behavior`, `agents`, `diag`, `installed`, `browse`, `plugin` 중 하나 |
| `scope` | `common` 또는 `project` |
| `find` | 메뉴 검색의 글. 기본값은 빈 값 |
| `query` | 설치된 플러그인 검색의 글. 기본값은 빈 값 |
| `filter` | 설치됨의 필터: `all`, `active`, `disabled`, `updates`, `problems` |
| `browse` | 찾아보기의 `{query, hideInstalled, maker, category, sort, shown}`: 검색 글, 스위치, 그 control이 고른 만든 이, 분류, 정렬, 보이는 행 수 |
| `listed` | 설치됨 또는 찾아보기에서 보이는 행의 플러그인 id를 순서대로. 다른 페이지에서는 `[]` |
| `actions` | 플러그인 행과 페이지의 동작 버튼을 문서 순서대로 `{plugin, action, disabled}`로. 항목의 위치는 요소 이름 `core.settings-tab.plugins.action`의 인덱스다 |
| `plugin` | 보이는 플러그인 페이지의 플러그인, 또는 `null` |
| `back` | `installed` 또는 `browse`: 플러그인 페이지의 뒤로 가기 링크가 돌아가는 페이지 |
| `editing` | 편집 중인 세트 id, 또는 `null` |
| `rows` | 플러그인 페이지에서 선언된 설정 행마다 `{key, name, description}` |
| `controls` | 모든 컨트롤의 요소 이름(`name`), 같은 이름의 요소 중 순번(`index`), 키, label, `{name, params}` 형태의 명령(컨트롤이 실행하는 명령과 params, 없으면 `null`. 셀렉트는 선택지들의 명령과 그 선택지들이 공유하는 params를 보고하고, 각 선택지가 더하는 값은 빼요), 현재 값, `disabled`(의존 설정의 부모가 꺼져 있거나 전역 전용 설정을 프로젝트 범위에서 보일 때 true), `primary`(모두 설치처럼 그룹의 주 버튼이면 true), 셀렉트의 선택지 값(`options`, 아니면 `null`) |
| `scroll` | 보이는 내용의 스크롤 위치. 맨 위에서부터의 포인트다. 내용이 시작보다 더 당겨진 동안은 음수다. 숫자가 아닌 값은 거부한다 |
| `undo` | 보이는 토스트를 `{key, label, old, new}`로, 없으면 `null` |
| `confirm` | 열린 확인을 `{kind, id}`로. `kind`는 `set` 또는 `plugin`이며, 없으면 `null` |
| `errors` | 보이는 오류 줄을 `{key, text}`로, 없으면 `[]`. 오류의 key는 그 오류의 설정 자리이며 모든 호스트에서 같고, 오류 하나에는 글 하나가 있다: 실패한 core 업데이트는 `settings core app`과 `<version> 업데이트하지 못했습니다: <error>`, plugin의 붙잡힌 작업은 `settings plugin <id>`와 그 작업의 오류이다 |
| `results` | 검색 중이면 `{settings, plugins, catalog}`: 맞는 설정의 키, 맞는 설치된 플러그인의 id, 맞는 카탈로그 플러그인 수. 그 밖에는 `null` |
| `missing` | 값이 불러온 플러그인을 가리키지 않는 플러그인 설정의 키, 없으면 `[]` |

플러그인 페이지의 요소 이름은 접두사 `core.settings-tab.plugins.`를 유지한다. 설명 줄은 `core.settings-tab.plugins.about`, 기여 줄은 `core.settings-tab.plugins.contribution`이며, 문서 순서를 따른다.

`core.plugins`는 다음을 보고한다.

| 필드 | 값 |
| --- | --- |
| `core` | `pluginsState`가 보고하는 실행 중 core의 버전. 상태를 읽기 전이거나 읽을 수 없거나 host가 없으면 `null` |
| `registry` | 레지스트리 인덱스 URL, 또는 `null` |
| `error` | 레지스트리 인덱스 오류나 플러그인 상태 오류, 또는 `null` |
| `plugins` | 행마다 하나, id 순서로 정렬: `{id, name, description, state, composition, installed, latest, incompatible, sidecars}`. `state`는 `loaded`, `disabled`, `available`, `reload`, `refused`, `requires` 중 하나다. `composition`은 이 창에서 불러온 manifest의 표면 구성 종류이며, 표면 선언이 불러와지지 않았으면 `null`이다. 탭이 열려 있는지와 무관하다. `installed`는 `{version, enabled}` 또는 `null`이다. `latest`는 레지스트리 인덱스가 나열하는 가장 새 버전 중 취소되지 않고 `engines.soksak`이 실행 중 core를 포함하는 버전, 또는 `null`이다. `incompatible`은 레지스트리 인덱스가 취소되지 않은 버전을 나열하지만 그 중 실행 중 core를 포함하는 것이 없으면 `true`다. `sidecars`는 이름 순으로 정렬한 `{name, range, version}`의 목록이며, 설치도 불러옴도 아닌 `incompatible` 플러그인은 `null`이다. `range`와 `version`은 알 수 없으면 `null`이다 |
| `operation` | 첫 작업 전에는 `null`. 이후에는 가장 최근 작업의 `{action, plugin, state, error}`. `state`는 `running`, `done`, `failed` 중 하나이고, `error`는 실패한 작업의 메시지 또는 `null`이다 |
| `reload` | 상태가 `reload`인 플러그인이 있으면 `true`. 상태가 `refused`인 플러그인은 이를 설정하지 않는다 |
| `updates` | 설치된 플러그인 가운데 `latest`가 설치 버전보다 새로운 것을 id 순서로 `{id, installed, latest}` |
| `held` | `pluginsState`의 `held` 목록. 상태를 읽기 전이거나 host가 없으면 `[]` |
| `outdated` | 오래된 사이드카를 `{sidecar, running, installed, sessions, surfaces}`로 사이드카 순서대로. host가 없으면 `[]`([영구 서비스](persistent-services.ko.md#updates)) |

`core.settings`는 `values`에 `sets`, `links`, 배치 값을 포함한 모든 적용 값을, `common`에 모든 키의 전역 값을 보고한다. 전역 값은 저장된 전역 값이며, 전역 설정이 저장하지 않으면 기본값이다. 선택된 프로젝트가 덮어쓴 키는 `values`에 프로젝트 값을, `common`에 전역 값을 가진다. 값이 없는 plugin 설정([plugin categories](plugins.ko.md#plugin-categories))은 `values`에 member가 없다. 저장된 값이 없고 category의 plugin이 정확히 하나가 아니거나, 값이 category의 load되고 켜진 plugin을 가리키지 않는 경우다. `common`은 전역 설정이 그 키를 저장하는 동안 load가 유지하는 저장된 전역 값을 담고, 저장하지 않으면 그 키의 member가 없다. 그런 설정에는 기본값이 없기 때문이다. `core.themes`는 테마 카탈로그를 순서대로 보고한다. 각 테마의 `name`, `shape` 값, `dark`와 `light` 모드의 색 토큰이다.

`core.setup`은 `{parts, running}`을 보고한다. `parts`는 마지막 읽기나 작업의 part를 `setupState()`가 반환한 대로 담으며, 첫 읽기 전에는 `[]`다. `running`은 현재 작업의 종류 목록 또는 `null`이다.

## 완료 기준

- 동작과 모양은 자기 묶음의 설정을 가지며, 페이지의 모든 설정은 [컨트롤](#컨트롤)의 형식에 맞는 컨트롤 하나로 그려진다. 선택지를 버튼 행으로 그리지 않는다.
- 작업 공간 › 사이드바는 셀렉트, 스위치, ↑, ↓를 가진 변 행 네 개를 가진다. 행 순서가 배치 순서다. 첫 행의 ↑와 마지막 행의 ↓는 비활성이다.
- 사이드바 세트는 세트 목록, `새 세트`, 편집기를 가진다. 편집기는 섹션을 ×가 있는 칩으로 보이며, 등록된 섹션 가운데 세트가 가지지 않은 것을 고르는 셀렉트 `섹션 추가…` 하나를 가진다.
- 섹션 컨트롤은 `core.settings.sets.row`로 섹션을 빼고 더한다. 반복된 섹션은 거부된다.
- 설치됨은 설치되었거나 불러온 플러그인의 행을 보이며, 문제와 업데이트가 있는 행이 먼저 온다. `core.settings-tab.filter`로 거른다. 행은 플러그인 페이지를 열고, 뒤로 가기 링크는 `back`이 가리키는 페이지로 돌아간다.
- 찾아보기는 설치되지 않은 카탈로그 플러그인을 검색과 스위치로 거르며, `core.plugins.install`로 하나를 설치한다.
- 플러그인 페이지는 계정, 설정, 섹션, 사이드바 선택을 보인다. 설정이 없는 플러그인은 `이 플러그인에는 설정이 없다.`를 보인다. 페이지는 core 코드에 플러그인 이름을 적지 않으며, core의 설정에 플러그인 설정을 두지 않는다.
- 에이전트 연동은 `sok setup check`가 보고하는 상태로 해당하는 setup part를 보인다. `모두 설치`는 빠진 스킬 파일과 등록을 설치하며, 이미 맞는 것은 바꾸지 않는다. 경로 동작은 권한 상승 없이 원하는 사용자 등록을 적용하고 저장한다.
- 설정을 바꾸면 되돌리기 토스트가 5초 동안 보이며, `되돌리기`는 같은 명령으로 이전 값을 복원한다.
- 각 컨트롤의 요소 이름과 명령은 `core.settings-tab`의 `controls`에 나타난다.
- 탭의 모든 누름과 키는 선언된 명령을 실행한다. 검사는 요소를 그 선언된 명령을 통해 누른다.
- 순서 행은 `core.settings.change`로 전체 순서를 주어 변을 위아래로 옮기고, 창 사이드바는 새 순서대로 배치된다.
- 창 사이드바와 카드 사이드바의 플러그인 선택은 포커스와 탭 변경을 거쳐도 서로 독립이다. 꺼진 변은 플러그인 세트를 골라도 계속 꺼져 있다.
- 배치 값은 카드 내부 사이드바의 제한과 처음 크기, 그리고 창 사이드바 축의 처음 크기를 바꾼다.
- 창 chrome의 스위치, 창 사이드바의 접기 컨트롤, 전역 범위의 모든 컨트롤은 자기가 보이는 값을 그 값이 나온 범위에서 바꾼다.
