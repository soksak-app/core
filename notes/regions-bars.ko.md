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

기본 테마의 순수한 CSS다. 각 수는 스펙의 토큰이다. 표에 다른 말이 없으면 노드는 `display: flex`, `box-sizing: border-box`,
`position: relative`를 가진다.

| 컴포넌트 | CSS | 이유 |
| --- | --- | --- |
| `sidebarWindow` | 자리 전체; `flex: 1 1 0; min-width: 0; min-height: 0; flex-direction: column; border: 1` | |
| `sidebarHead` | `align-items: center; gap: 6; height: 28; padding: 0 10; flex-shrink: 0` | |
| `sidebarHeadOrder`, `sidebarHeadLayout`, `sidebarFold` | `flex-shrink: 0` | |
| `sidebarHeadTitle`, `sidebarSectionName` | `flex-shrink: 1; min-width: 0` | 제목이 접기 버튼보다 먼저 줄어든다 |
| `statusSpacer` | `flex: 1 1 0` | |
| `sidebarFoldHold` | `flex-shrink: 0`; `display: none` `hovered`가 참이 아닐 때 | element는 남는다 |
| `sidebarSet` | `flex: 1 1 auto; min-height: 0; flex-direction: column; overflow-y: scroll`; `flex-direction: row` (`horizontalList`) | |
| `sidebarSet` in `sidebarCard` | `margin: 0 6 0 0` at `left`, 다른 변에서는 안쪽 변; `display: none` `folded`일 때 | 손잡이의 띠 |
| `sidebarTabStrip` | `flex-wrap: wrap; gap: 4; margin-bottom: 6; flex-shrink: 0` | |
| `sidebarSection` | `fill`: `flex: 1 1 auto`; 높이가 있는 섹션: `flex: 0 1 auto; min-height: 0`; `horizontalList` 안: `flex: 1 1 0; min-width: 0`; `hidden`: `display: none` | 아래의 다섯 케이스 |
| `sidebarSectionHeader` | `align-items: center; gap: 6; height: 24; padding: 6 8 2; flex-shrink: 0` | |
| `sidebarSectionBody` | `fill`: `flex: 1 1 0; min-height: 32`; 높이가 있는 섹션: `flex: 0 1 {height}; min-height: 0`; `horizontalList` 안: `flex: 1 1 0; min-height: 0` | |
| `sidebarCard` | 자리 전체; `flex-direction: column`; 안쪽 변에 1인 테두리 | |
| `sidebarGrip` | `left`: `position: absolute; inset: 0 0 0 auto; width: 6; max-width: 100%`. 다른 변도 같다 | 접힌 변에서는 5 point |
| `sidebarEdge` | `left`: `position: absolute; inset: 30% auto 30% 2; width: 22; align-items: center; justify-content: center`; `display: none` `hovered`가 참이 아닐 때 | |

CSS 밖에서 필요한 것:

- 해석기의 노드 `Region`. 세트의 element는 그 노드를 가진 사이드바의 item을 유지한다.

`docs/spec/cases/layout/section-heights.json`의 공유 케이스 다섯 개가 섹션의 수에서 나온다. 손으로 계산했다:

| 케이스 | basis | 본문의 결과 |
| --- | --- | --- |
| 400 안의 160과 100 | 160, 100 | 아무것도 늘지 않는다: 160, 100 |
| 400 안의 머리가 있는 160, 다음 fill | 184, 32 | fill 섹션이 남은 184를 가진다: 160, 216 |
| 130 안의 160과 100 | 160, 100 | 넘치는 130을 160 대 100으로 나눈다: 80, 50 |
| 100 안의 160, 다음 머리가 있는 fill | 160, 56 | fill 섹션은 최소 높이 56에 머문다: 44, 32 |
| 300 안의 머리가 있는 fill과 fill | 56, 32 | 남은 212에서 106씩 가진다: 138, 138 |

세트는 따로 있는 영역 `docs/spec/regions/sidebar-set.json`이다. `window`와 `card`는 사이드바를 state로 주는 `Region` 노드로 세트를 가진다. `Region`의 뿌리는
그 노드의 경로에 서므로 케이스의 경로는 그대로다. renderer는 아직 이 노드를 모르므로 sidebar의 페이지 재생은 여기서 실패하고,
`region-styles.mjs`는 그 자리에 트리를 넣는다.

## 2. status-bar

`docs/spec/components/status.json`의 `statusBar`가 가진 두 막대는 생성기가 호스트마다 쓰므로 순서와 글은 이미 같다. 영역은 같은 slot을 트리 하나에 담고,
`state.screen`의 `work`와 `home`으로 나눈다. 레이어 버튼의 형태는 호스트가 그리기 전에 넘침 단계로 골라 state에 넣는다.

| 차이 | 위치 | 결정 |
| --- | --- | --- |
| 간격이 0일 때 막대 위쪽 선: mygo는 그리지 않고 페이지와 gpuikit은 `bw`로 그린다 | `statusbar.go:38`, `app.css:185`, `chrome.rs:303` | 막대가 항상 그린다. 무대가 위 막대의 선을 함께 쓰듯 이 선도 함께 쓴다. 그것은 work-area 영역의 아래 가장자리다 |
| 레이어 버튼과 접힘 버튼의 높이는 24인데 자리는 23이라, 접힘 버튼의 테두리가 창 아래로 0.5 point 나간다 | `status.json` `statusLayerIcon`, `statusFold`(`button-sm-h`) | 자리와 같은 23 point |
| 막대보다 긴 프로젝트 이름이 모든 호스트에서 단축키 안내를 창 밖으로 민다 | `status.json` `statusText`(`wrap: none`) | 프로젝트 이름만 줄어든다 |

기본 테마의 순수한 CSS다. 각 수는 스펙의 토큰이다. 표에 다른 말이 없으면 노드는 `display: flex`, `box-sizing: border-box`,
`position: relative`를 가진다.

| 컴포넌트 | CSS | 이유 |
| --- | --- | --- |
| `statusBar` | `align-items: center; gap: 14; height: 24; padding: 0 10; border-top: 1` | |
| `statusText` | `flex-shrink: 0`; 새 flag `cut`: `flex-shrink: 1; min-width: 0`와 말줄임표 | 프로젝트 이름만 줄어든다 |
| `statusLayer`, 새 부품 | `align-items: center; gap: 14; align-self: stretch; flex-shrink: 0` | 레이어는 활동 아이콘과 버튼을 가진다 |
| `statusLayerIcon`, `statusFold` | `align-self: stretch; flex-shrink: 0` | 선 안쪽의 23 point |
| `statusButton`, `statusWaiting`, `activityIcon` | `flex-shrink: 0` | |
| `statusSpacer` | `flex: 1 1 0` | |

CSS 밖에서 필요한 것:

- 토큰 이름을 받는 길이 prop: `activityIcon`의 `text`. 이 컴포넌트는 트리가 부를 수 있는 종류여야 한다.

## 3. space-row

| 차이 | 위치 | 결정 |
| --- | --- | --- |
| 최대 너비 220 point: 페이지는 탭의 너비, mygo와 gpuikit은 이름의 너비다 | `app.css:461`, `components_cards.go` `spaceTab`, `components_cards.rs:1272` | 카드 탭의 200 point처럼 탭의 너비 |

세 호스트는 짧은 줄이나 열에서 마지막 탭들과 추가 버튼을 자르므로 누를 수 없다. 이것은 모든 호스트의 결함이다. 탭은 스크롤하고,
활성 탭은 보이게 되며, 추가 버튼은 항상 보인다(F2197).

기본 테마의 순수한 CSS다. 각 수는 스펙의 토큰이다. 표에 다른 말이 없으면 노드는 `display: flex`, `box-sizing: border-box`,
`position: relative`를 가진다.

| 컴포넌트 | CSS | 이유 |
| --- | --- | --- |
| `spaceRow` | `align-items: center; gap: 4; height: 31; padding: 0 8; border-bottom: 1` | 위아래 여백을 없애 스크롤하는 부분의 높이가 30이 되고, 26인 이름 변경 필드를 자르지 않는다 |
| `barTabs`, 새 부품 | `flex: 0 1 auto; min-width: 0; align-self: stretch; align-items: center; gap: 4; overflow-x: scroll` | 스크롤하는 부분 |
| `barTabs`, `place: column` | `flex: 0 1 auto; min-height: 0; flex-direction: column; gap: 4; overflow-y: scroll` | |
| `spaceTab`, `projectTab` | `align-items: center; gap: 6; height: 22` (`projectTab` 24)`; padding: 0 10; max-width: 220; flex-shrink: 1` | 최소 너비는 내용의 너비다. 닫기 버튼이 있으면 59 |
| `barTabName`, 새 부품 | `flex-shrink: 1; min-width: 24`와 말줄임표. 열에서는 `min-width: 0` | 새 토큰 `bar-tab-name-min-w`는 컴포넌트 spec이 읽을 때 선언한다. 잘리는 글의 최소 내용 너비는 0이고, 다른 글은 자기 너비다 |
| `spaceTabClose`, `projectTabClose` | `flex-shrink: 0` | |
| `tabRenameField` | `height: 26; width: 180; flex-shrink: 0`; `width: 100%` (`fill`) | |
| `chromeBarAdd` | `height: 22` (`space`), 그 밖에는 24; `flex-shrink: 0` | |

CSS 밖에서 필요한 것:

- 탭과 이름 변경 필드의 `reveal`: 스크롤하는 노드가 그것을 [보이게 한다](../docs/spec/projects.ko.md#scroll-of-the-tabs).
- 이벤트 `doublePress`(`core.rename.begin`), Enter나 포커스 잃음으로 끝나는 편집(`core.rename.commit`), Escape의 `cancel`(`core.rename.cancel`). 입력마다의 commit과 함께 쓴다.

## 4. project-column

트리는 제목줄 밖의 세 자리 `left`, `right`, `bottom`을 담는다. 자리 `top`의 탭은 title-bar 영역에 있다.

| 차이 | 위치 | 결정 |
| --- | --- | --- |
| 열 안의 이름 변경 필드: 페이지와 mygo는 열의 자리, gpuikit은 180 point라 열이 자른다 | `app.css:458`, `chrome.go` `drawProjectTab`, `cards.rs` `project_column` | 열의 자리 |
| 행의 탭의 최대 너비 220 point, space-row 영역과 같다 | `home.css:165`, `components_home.rs:3512` | 탭의 너비 |

기본 테마의 순수한 CSS다. 각 수는 스펙의 토큰이다. 표에 다른 말이 없으면 노드는 `display: flex`, `box-sizing: border-box`,
`position: relative`를 가진다.

| 컴포넌트 | CSS | 이유 |
| --- | --- | --- |
| `projectColumn` | `flex-direction: column; gap: 4; width: 64; padding: 5`; 안쪽 변에 1인 테두리 | |
| `projectRow` | `align-items: center; gap: 4; height: 35; padding: 0 5; border-top: 1` | `spaceRow`와 같다 |
| `projectColumnTab` | `align-items: center; justify-content: center; gap: 6; height: 36; padding: 0 4; flex-shrink: 0` | |
| `projectColumnTabClose` | `position: absolute; inset: 2 2 auto auto` | |

CSS 밖에서 필요한 것:

- state의 색을 받는 색 prop: 프로젝트 탭의 `tint`.
- `Each`의 행을 다른 행 위로 끄는 이벤트: `core.project.move {id, delta}`.

## 5. title-bar

| 차이 | 위치 | 결정 |
| --- | --- | --- |
| 프로젝트 탭의 위치: 페이지와 gpuikit은 26 point 행의 위쪽인 5.5, mygo는 6.5 | `app.css:566`, `components_chrome.rs:2311`, `components_chrome.go` `drawChrome` | 가운데인 6.5. 디자인 `.tb`가 항목을 가운데에 두고, 도구와 설정 탭의 칩도 가운데에 선다 |
| 설정 버튼의 이름: 페이지는 설정 열기, mygo와 gpuikit은 설정 | `index.html:596`, `components_chrome.go` `drawChromeTools`, `chrome.rs` `chrome_bar` | 스펙 본문의 설정 열기 |
| 프로젝트 홈에서 설정 탭의 칩: 탭의 행을 없애는 페이지와 gpuikit은 로고 다음, mygo는 도구 앞 | `app.css:104,568`, `components_chrome.rs:2325`, `components_chrome.go` `drawChrome` | 모든 화면에서 도구 앞. 탭의 행은 탭 없이 남는다 |
| 탭이 앞에 오면 칩의 묶음에 테두리가 생겨 2 point 커진다 | `app.css:113`, `components_chrome.go` `chromeSettingsChip` | 묶음이 항상 테두리의 자리를 지키고, 여는 버튼은 디자인 `.tgroup .tchip`처럼 자기 테두리가 없다 |
| 벨의 숫자: 모든 호스트가 양옆에 10 point, 디자인 `.tb-n`은 3 point | `menu.json` `chromeBellCount`(`toast-more-pad-x`) | 3 point |

기본 테마의 순수한 CSS다. 각 수는 스펙의 토큰이다. 표에 다른 말이 없으면 노드는 `display: flex`, `box-sizing: border-box`,
`position: relative`를 가진다.

| 컴포넌트 | CSS | 이유 |
| --- | --- | --- |
| `chromeBar` | `align-items: center; gap: 12; height: {height}; padding: 0 8 0 calc(12 + {controls}); border-bottom: 1` | |
| `chromeBrand` | `margin-right: 2; flex-shrink: 0` | 부품 `lead` 대신 |
| `projectTabs` | `flex: 1 1 88; min-width: 0; height: 36; align-items: center; gap: 4` | `stretch`와 위아래 여백이 없고 프로젝트 홈에서 숨기지 않는다 |
| `chromeSettingsChip` | `align-items: center; padding-right: 2; border: 1; flex-shrink: 10000` | 테두리의 색만 `active`를 따른다 |
| `chromeSettingsChipOpen` | `height: 24; flex-shrink: 1; min-width: 46`; 테두리 없음 | 아이콘과 여백, 간격의 너비. 이름은 줄임표로 끝나고 접근성 이름은 그대로다 |
| `chromeSettingsChipClose` | `width: 20; height: 20; flex-shrink: 0` | |
| `chromeTools` | `align-items: center; gap: 2; flex-shrink: 0` | 프로젝트 홈의 밀기가 없다 |
| `chromeAct`, `chromeSwitch`, `chromeBell` | `width: 24; height: 22; flex-shrink: 0`; `chromeBell`: `margin-left: 2` | |
| `chromeToolSeparator` | `width: 1; height: 16; margin: 0 4; flex-shrink: 0` | |
| `chromeBellCount` | `position: absolute; inset: -3 -3 auto auto; height: 14; min-width: 14; padding: 0 3` | 새 토큰 `notice-badge-pad` |

## 제목줄에 필요한 너비

너비 480과 560의 케이스가 제목줄의 모든 rect를 적는다. 탭을 빼면 391
point가 필요하다. 시작 여백 12, 창 버튼 69, 이름이 있는 마크 80과 그 margin 2, 간격 12, 간격 4와 추가 버튼 25, 간격 12, 도구 167, 끝 여백
8이다. 창의 나머지가 탭을 스크롤하는 부분의 자리이고, 480에서는 89 point다. 탭은 이름 말고 35 point를 쓴다. 여백 10 두 개, 간격 6, 닫기 버튼
9다. 이름은 적어도 24 point여서 가장 작은 탭은 59 point다. 창 버튼이 없으면 합은 322다. 설정 탭의 칩은 106을 더한다.
칩과 가장 작은 탭이 있는 제목줄은 556 point를 쓰고, 가장 작은 창은 560 point다. 더 좁은 자리에서는
flex 값만으로 다음 순서로 줄어든다. 탭이 가장 작은 탭까지 줄고(556), 칩의 이름이 없어질 때까지 줄고(532), 그다음 탭 부분이 줄어
473에서 없어진다. 88은 가장 작은 탭, 간격, 추가 버튼의 자리다. 칩의 큰 `flex-shrink`가 이 자리보다 칩의 이름을 먼저 줄인다.

## 없어지는 손으로 쓴 CSS

생성 블록 밖에는 다섯 region의 class를 쓰는 규칙이 없다. page는 생성된 규칙으로 이 region들을 그리고, 그 규칙은 generator가 spec에 따라
바꾼다. 사람이 쓴 것은 `app.css`의 `:root` 변수와 스크립트의 대입 두 곳이다.

| Region | page에서 region을 옮기는 커밋에서 없어지는 것 |
| --- | --- |
| sidebar | `--section-height`(`sidebar-sections.js:184`)와 `section-heights.js`. 높이는 `flex`가 준다 |
| status-bar | 없음 |
| space-row, project-column, title-bar | `--bar-tab-font-size`(`app.css:20`)와 `--chip-hover`(`app.css:40`). 셋 가운데 마지막 region과 함께 |
| title-bar | `--controls-w`(`app.css:78`, `index.html:518`). `--chrome-row`(`app.css:86`)는 `dialogSeat`와 `notice-view.js:258`이 읽지 않게 된 뒤 |

`--inset`(`sidebarFold`)과 `--text-caption`은 다른 region도 써서 마지막으로 읽는 곳과 함께 없어진다. core에는 `--chip`, `--chip-on`,
`--chip-sel`(`app.css:39,41,42`)을 읽는 규칙이 없지만 플러그인이 이 이름을 쓴다. `--chip`은 jipil(`ui/jipil.css:30`), `--chip-on`은
editor(`ui/editor.js:33`), `--chip-sel`은 agents(`ui/tree-view.js:59`)와 files(`ui/tree.js:81`)다. surface module은 page의 shadow root에
그려서(`surface-modules.js:1175`) 이 변수를 물려받는다. view의 문서는 `themeTokens`만 받고, 거기에는 셋 다 없다.

## Rects in Chrome

`node packages/layout/css/region-styles.mjs bars`가 케이스를 Chrome과 비교한다. 그 표 `regions/bars.mjs`는 컴포넌트 스펙이 CSS를 가질 때까지 위의 CSS를
담는다. 각 케이스를 Chrome 159가 위 표의 CSS와 케이스가 준 잎의 크기로 배치했다. 적힌 rect 325개 중 325개가 Chrome의 rect와 같다. sidebar 89, status-bar 40,
space-row 30, project-column 34, title-bar 132이다. 고친 rect는 없다. 잎의 크기는 상자 전체이므로 케이스의 크기 두 개를 고쳤다. 설정 칩의 버튼은
70 × 24, 벨의 숫자는 12 × 14다.

페이지 재생의 틀린 좌표는 지금 엔진이 받지 않는 선언에서 나온다. 엔진이 종류를 모두 아는 13개 케이스에서 엔진은 틀린 rect 85개를 주고, 다음 선언을
빼면 Chrome도 그중 84개를 똑같이 준다:

- 영역의 뿌리의 너비와 높이
- `sidebarHead`와 `statusBar`의 옆 여백, `statusBar`의 `border-top`
- `statusSpacer`의 `flex-grow`, `sidebarSection`과 `sidebarSectionBody`의 모든 flex 수
- 모든 노드의 `flex-shrink`, `sidebarTabStrip`의 `margin`
- `display: none`, 그리고 `sidebarEdge`의 inset, 크기, `justify-content`

남은 하나는 숨은 섹션의 본문이다. 엔진에서는 너비가 140이고 이 실행에서는 0인데, 상자가 없어야 한다.
