# 막대 영역 (F2190)

[English](regions-bars.md)

sidebar, status-bar, space-row, project-column, title-bar 영역을 [워크벤치 영역](workbench-regions-plan.ko.md)의 방법으로 정한다. 각 절은 페이지,
mygo, gpuikit이 오늘 영역을 다르게 조립하는 곳, 결정, 엔진에 필요한 것을 적는다. 파일 줄은 cb596f3f6c 기준이다.

## 1. sidebar

영역의 형태는 셋이고 형태마다 자리가 다르다. `window`는 창 사이드바이며 자리는 그 카드다. `card`는 내용 카드의 한 변이며 자리는 그 변의 자리다.
`edge`는 숨은 변의 버튼들이며 자리는 무대다. `state.sidebars`는 그 자리의 사이드바 하나, 또는 가장자리마다 항목 하나를 담는다. `Each`의 행 키가
element의 item이 된다.

| 차이 | 위치 | 결정 |
| --- | --- | --- |
| 머리가 있는 fill 섹션: 페이지는 전체 자리를 똑같이 나눠 300인 세트에서 본문이 126과 150이고, mygo와 gpuikit은 머리를 뺀 자리를 나눠 138과 138이다 | `scripts/generate-components.mjs:11760`(`flex:1 1 0`), `sidebar_screen.go:129`, `components_sidebar.rs:1963` | 공통 사례 `section-heights.json`은 138과 138이다. 페이지 테스트는 아무것도 그리지 않는 `section-heights.js`를 실행하므로 이 차이를 찾지 못했다 |
| `plugins.md`가 섹션은 줄지 않는다는 말과 높이가 있는 섹션은 줄어든다는 말을 함께 했다 | `docs/spec/plugins.md:216`, `:218` | 줄어든다. 앞 문장을 고쳤다 |
| 틀 `core.card`의 이름: 페이지는 없고 mygo와 gpuikit은 변의 id다 | `components-card.js:38`, `shell_sidebars.go:44`, `cards.rs` `window_sidebar` | 머리와 같은 `<변 이름> 창 사이드바` |
| 플러그인이 정한 세트의 머리: gpuikit은 일반 연결의 제목과 배치 낱말을 보이고 나머지는 보이는 세트의 것을 보인다 | `window_sidebars.rs:165` | `external-sidebars.md`대로 보이는 세트의 것 |
| 숨은 변의 가장자리: gpuikit은 그리지 않는다 | `sidebar-edges.js`, `components_work.go:53`, gpuikit에는 `SidebarEdge`를 부르는 곳이 없다 | 모든 호스트가 그린다 |
| 탭 아래 여백: mygo는 탭 줄을 `sidebarTabsBox`로, gpuikit은 자기 열로 감싸고 페이지는 감싸지 않는다 | `sidebar_screen.go:388`, `components_sidebar.rs:2207`, `sidebar-sections.js:262` | 탭 줄이 세트 안에 바로 있고 여백도 스스로 가진다. 호스트가 영역을 그리면 `sidebarTabsBox`를 지운다 |
| 없는 섹션의 탭 item: 페이지는 섹션 id, mygo와 gpuikit은 `<사이드바>/<섹션>`이다 | `sidebar-sections.js:279`, `sidebar_screen.go:396`, `components_sidebar.rs:2204` | 다른 탭과 같은 `<사이드바>/<섹션>` |
| 탭 세트의 숨은 섹션: 페이지는 숨은 element, gpuikit은 item 없는 absent element다 | `sidebar-sections.js:198`, `components_sidebar.rs:236` | 섹션이 `hidden`으로 트리에 남아 item을 가지고 자리는 숨는다 |
| 접힌 변의 손잡이는 두께 6인데 자리가 5라서 -1에서 시작한다 | `app.css:415`, `shell_sidebars.go:196` | 선 안쪽 자리 5 point를 차지한다. 상자는 잘리는 부모 밖으로 나가지 않아야 한다 |
| `sidebarStatus`와 `sidebarLineHold`는 부르는 곳이 없다. 상태 줄이 있는 사이드바가 없다 | `docs/spec/example-model.md`, `external-sidebars.md` | 트리에 넣지 않는다. 호스트 조립을 지울 때 함께 지운다 |

엔진에 필요한 것과, 없으면 실패하는 이유:

| 필요 | 컴포넌트 | 이유 |
| --- | --- | --- |
| 영역의 하나뿐인 뿌리 노드가 자리를 차지한다 | `sidebarWindow`(`place`에 너비와 높이가 있다) | 지금은 내용 높이라서 세트의 높이가 없다 |
| `padX`를 왼쪽과 오른쪽 padding으로 | `sidebarHead`(`card-head-pad`), `sidebarStatus`, `statusBar` | 생성기가 버린다 |
| 빈칸의 `grow: 1` | `statusSpacer` | `grow: true`만 읽는다 |
| `wrap: ellipsis` 글자는 줄어든다: shrink 1, 최소 너비 0 | `sidebarHeadTitle`, `sidebarSectionName` | 제목이 접기 버튼을 머리 밖으로 민다 |
| 자리 없는 노드: look `hidden`의 prop `hidden`, prop `hovered`가 참이 아닌 `reveal` 행, holder look `hidden`. 그 노드와 아래 노드에 rect가 없고 gap도 없다 | `sidebarSection`, `sidebarFoldHold`, `sidebarEdge`, 접힌 `sidebarCard` 안의 `sidebarSet` | element는 트리에 남는다 |
| holder look: holder의 prop에 따른 `holders`의 look | `sidebarCard` 안의 `sidebarSet`(`side`, `folded`) | 손잡이 띠의 여백 |
| 변마다의 `margin` | `sidebarTabStrip`(`sidebar-tabs-mb`), `sidebarSet`(`divider`) | 생성기가 버린다 |
| `sectionHeight` 대신 flex 항목의 수. 세로 세트에서 `fill` 섹션은 grow 1, shrink 1, basis는 내용, 최소 높이는 내용이고, 본문은 grow 1, shrink 1, basis 0, 최소 높이 `section-min-h`다. 높이가 있는 섹션은 grow 0, shrink 1, basis는 내용, 최소 높이 0이고, 본문은 grow 0, shrink 1, basis `{height}`, 최소 높이 0이다. 머리는 shrink 0이다. `horizontalList` 세트에서 섹션은 grow 1, shrink 1, basis 0, 최소 너비 0이고 세트의 높이를 가지며, 본문은 grow 1, basis 0이다 | `sidebarSection`(prop `fill`, `hidden`), `sidebarSectionBody`(prop `height`) | 아래의 공유 케이스 다섯 개 |
| 변마다 inset을 가진 흐름 밖의 상자. `left`에서는 top 0, right 0, bottom 0, 너비 `divider`, 최대 너비 100%이고, 다른 변도 같은 방식으로 담는 노드의 선 안쪽에서 잰다 | `sidebarGrip` | 6 point 띠, 그리고 선이 있는 6 point짜리 접힌 변에서는 5 point |
| 같은 상자에 point나 담는 노드의 비율인 inset: `left`에서는 left `sidebar-edge-inset`, top과 bottom `sidebar-edge-offset`(30%), 너비 `sidebar-edge-w`. 그리고 `justify: center` | `sidebarEdge` | 가장자리는 무대의 네 변에 선다 |
| 테두리 `width: card`를 별도의 길이로 | `sidebarWindow` | 테마의 seam이 선이면 0이고, 그때도 `bw`는 1이다 |

`docs/spec/cases/layout/section-heights.json`의 공유 케이스 다섯 개가 섹션의 수에서 나온다. 손으로 계산했다:

| 케이스 | basis | 본문의 결과 |
| --- | --- | --- |
| 400 안의 160과 100 | 160, 100 | 아무것도 늘지 않는다: 160, 100 |
| 400 안의 머리가 있는 160, 다음 fill | 184, 32 | fill 섹션이 남은 184를 가진다: 160, 216 |
| 130 안의 160과 100 | 160, 100 | 넘치는 130을 160 대 100으로 나눈다: 80, 50 |
| 100 안의 160, 다음 머리가 있는 fill | 160, 56 | fill 섹션은 최소 높이 56에 머문다: 44, 32 |
| 300 안의 머리가 있는 fill과 fill | 56, 32 | 남은 212에서 106씩 가진다: 138, 138 |

세트는 트리의 `window`와 `card` 아래에 두 번 있고, 두 사본은 같다. 바깥 노드가 차이를 담을 수는 없다. `sidebarWindow`는 네 변의 테두리와 반지름을,
`sidebarCard`는 자기 변의 선 하나를 가지며, `Switch`는 노드 전체를 바꾸기 때문이다. 트리가 공유 부품을 이름으로 부를 수 있게 되면 사본을 하나로 합친다.

## 2. status-bar

`docs/spec/components/status.json`의 `statusBar`가 가진 두 막대는 생성기가 호스트마다 쓰므로 순서와 글은 이미 같다. 영역은 같은 slot을 트리 하나에 담고,
`state.screen`의 `work`와 `home`으로 나눈다. 레이어 버튼의 형태는 호스트가 그리기 전에 넘침 단계로 골라 state에 넣는다.

| 차이 | 위치 | 결정 |
| --- | --- | --- |
| 간격이 0일 때 막대 위쪽 선: mygo는 그리지 않고 페이지와 gpuikit은 `bw`로 그린다 | `statusbar.go:38`, `app.css:185`, `chrome.rs:303` | 막대가 항상 그린다. 무대가 위 막대의 선을 함께 쓰듯 이 선도 함께 쓴다. 그것은 work-area 영역의 아래 가장자리다 |
| 레이어 버튼과 접힘 버튼의 높이는 24인데 자리는 23이라, 접힘 버튼의 테두리가 창 아래로 0.5 point 나간다 | `status.json` `statusLayerIcon`, `statusFold`(`button-sm-h`) | 자리와 같은 23 point |
| 막대보다 긴 프로젝트 이름이 모든 호스트에서 단축키 안내를 창 밖으로 민다 | `status.json` `statusText`(`wrap: none`) | 프로젝트 이름만 줄어든다 |

엔진에 필요한 것:

| 필요 | 컴포넌트 | 이유 |
| --- | --- | --- |
| `borderTop`을 위쪽 변의 테두리로 | `statusBar`, `sidebarStatus` | 생성기가 `border`와 `sides`만 읽어 항목이 0.5 point 높이 선다 |
| sidebar와 같은 `padX`, `grow: 1` | `statusBar`, `statusSpacer` | |
| look이 `wrap: ellipsis`인 flag `cut` | `statusText` | 프로젝트 이름이 줄어든다 |
| 높이 `button-sm-h` 대신 `fillHeight` | `statusLayerIcon`, `statusFold` | 선 안쪽의 자리 |
| 새 부품 `statusLayer`: `gap: statusbar-gap`, `align: center`, `fixed`, `fillHeight`인 행 | status 묶음 | `Each`는 항목마다 노드 하나를 그리는데 레이어는 활동 아이콘과 버튼을 가진다 |
| `activityIcon`을 spec 종류로, 그리고 토큰 이름을 받는 길이 prop(`text: statusbar-text`) | `activityIcon` | 이름 있는 아이콘은 종류 표에 없다 |

## 3. space-row

| 차이 | 위치 | 결정 |
| --- | --- | --- |
| 최대 너비 220 point: 페이지는 탭의 너비, mygo와 gpuikit은 이름의 너비다 | `app.css:461`, `components_cards.go` `spaceTab`, `components_cards.rs:1272` | 카드 탭의 200 point처럼 탭의 너비 |

짧은 줄이 마지막 탭들과 추가 버튼을 자르는 것은 세 호스트가 같고, 이제 스펙 본문이 그렇게 말한다. 그때 사람에게는 그 탭을 보이는 누름이 없으므로,
앞에 있는 탭까지 스크롤하는 줄은 따로 다룰 동작 변경이며 이 영역에 넣지 않았다.

엔진에 필요한 것:

| 필요 | 컴포넌트 | 이유 |
| --- | --- | --- |
| 보통 행인 탭: `height`, `padX`, `gap`, 여백을 포함한 최대 너비 220, shrink 0. 이름은 따로 있는 자식인 새 부품 `barTabName`(바 탭의 글꼴과 크기, `wrap: ellipsis`: shrink 1, 최소 너비 0)이며 활동 아이콘과 닫기 control 사이에 선다 | `spaceTab`, `projectTab`, `projectColumnTab`, `barTabName` | 탭만의 규칙을 두지 않는다. prop `label`은 접근성 이름과 툴팁이다 |
| `padX`와 shrink 0을 가진 잎인 닫기 control | `spaceTabClose`, `projectTabClose` | |
| `height`와 `width`를 가진 잎인 이름 변경 필드, flag `fill`이면 담는 노드의 너비 | `tabRenameField` | |
| 노드의 이벤트: `doublePress`, 편집의 끝(Enter와 포커스 잃음이 `core.rename.commit` 실행), `cancel`(Escape). 입력마다의 commit과 함께 쓴다 | `spaceTab`, `projectTab`, `projectColumnTab`, `tabRenameField` | `core.rename.begin`, `core.rename.commit`, `core.rename.cancel`을 놓을 자리가 트리에 없다. `commit`은 명령 하나만 가진다 |

## 4. project-column

트리는 제목줄 밖의 세 자리 `left`, `right`, `bottom`을 담는다. 자리 `top`의 탭은 title-bar 영역에 있다.

| 차이 | 위치 | 결정 |
| --- | --- | --- |
| 열 안의 이름 변경 필드: 페이지와 mygo는 열의 자리, gpuikit은 180 point라 열이 자른다 | `app.css:458`, `chrome.go` `drawProjectTab`, `cards.rs` `project_column` | 열의 자리 |
| 행의 탭의 최대 너비 220 point, space-row 영역과 같다 | `home.css:165`, `components_home.rs:3512` | 탭의 너비 |

space-row 영역의 필요에 더해 엔진에 필요한 것:

| 필요 | 컴포넌트 | 이유 |
| --- | --- | --- |
| 담는 노드의 너비와 `justify: center` | `projectColumnTab` | 아이콘과 이름이 함께 가운데에 선다 |
| top과 right inset이 `project-tab-x-inset`인 흐름 밖의 상자 | `projectColumnTabClose` | |
| 토큰만이 아니라 state의 색을 받는 색 prop | `projectTab`, `projectColumnTab`(`tint`) | 프로젝트의 색은 프로젝트마다 다르다 |
| `Each`의 행을 다른 행 위로 끄는 이벤트 자리 | `projectTab`, `projectColumnTab` | 프로젝트 순서, `core.project.move {id, delta}` |

## 5. title-bar

| 차이 | 위치 | 결정 |
| --- | --- | --- |
| 프로젝트 탭의 위치: 페이지와 gpuikit은 26 point 행의 위쪽인 5.5, mygo는 6.5 | `app.css:566`, `components_chrome.rs:2311`, `components_chrome.go` `drawChrome` | 가운데인 6.5. 디자인 `.tb`가 항목을 가운데에 두고, 도구와 설정 탭의 칩도 가운데에 선다 |
| 설정 버튼의 이름: 페이지는 설정 열기, mygo와 gpuikit은 설정 | `index.html:596`, `components_chrome.go` `drawChromeTools`, `chrome.rs` `chrome_bar` | 스펙 본문의 설정 열기 |
| 프로젝트 홈에서 설정 탭의 칩: 탭의 행을 없애는 페이지와 gpuikit은 로고 다음, mygo는 도구 앞 | `app.css:104,568`, `components_chrome.rs:2325`, `components_chrome.go` `drawChrome` | 모든 화면에서 도구 앞. 탭의 행은 탭 없이 남는다 |
| 탭이 앞에 오면 칩의 묶음에 테두리가 생겨 2 point 커진다 | `app.css:113`, `components_chrome.go` `chromeSettingsChip` | 묶음이 항상 테두리의 자리를 지키고, 여는 버튼은 디자인 `.tgroup .tchip`처럼 자기 테두리가 없다 |
| 벨의 숫자: 모든 호스트가 양옆에 10 point, 디자인 `.tb-n`은 3 point | `menu.json` `chromeBellCount`(`toast-more-pad-x`) | 3 point |

space-row 영역의 필요에 더해 엔진에 필요한 것:

| 필요 | 컴포넌트 | 이유 |
| --- | --- | --- |
| `titleBar`: 길이 prop `controls`를 시작 여백에 더함 | `chromeBar` | |
| 부품 `lead` 대신 `chromeBrand` look의 로고 다음 여백 `u-1` | `chromeBrand`, `chromeBar` | 트리의 담는 노드는 자식 목록이 하나다 |
| `align: center`, `alignSelf: center`, 자르면서 `shrink: width`. `alignItems: stretch`, `paddingBlock`, 프로젝트 홈의 `hidden`은 없앤다 | `projectTabs` | |
| `fixed`를 줄지 않음으로 | `chromeTools`, `chromeSettingsChip` | |
| `icon.width`, `icon.height`, `icon.square`를 버튼의 크기로, 아이콘은 가운데 | `chromeAct`, `chromeSwitch`, `chromeBell`, `chromeSettingsChipClose` | 엔진에서 이 종류들은 크기가 없다 |
| 종류 `rule`: 높이 `length`, 너비 `bw`, 양옆 `inset` | `chromeToolSeparator` | |
| 여백 `start`, 그리고 오른쪽 위 모서리에서 `offset`인 흐름 밖의 자식 `badge` | `chromeBell` | 벨은 지금 잎이다 |
| 3 point 여백을 새 토큰 `notice-badge-pad`로 | `chromeBellCount` | |
| 두 상태 모두 `border`, 색은 `active`일 때만. `edge` 없음 | `chromeSettingsChip`, `chromeSettingsChipOpen` | |
| `height: {text, space}` | `chromeSettingsChipOpen` | 기본 텍스트의 줄에서 나오는 24 point |
| 프로젝트 홈의 밀기를 없앰 | `chromeTools` | 탭의 행이 그 자리를 차지한다 |
