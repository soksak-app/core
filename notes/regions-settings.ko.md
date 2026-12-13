# 설정의 영역 (F2190)

[English](regions-settings.md)

[영역 계획](workbench-regions-plan.ko.md)의 묶음 `settings`의 tree와 case다. 줄 번호는 5b204e8ef5의 것이다.

## settings-rows

이 영역은 tree 두 개다. `settings-row.json`은 상자의 한 줄이고 `settings-rows.json`은 페이지의 묶음들이며, 그 상자는 줄마다 `settings-row`를
담는다. sub 행은 같은 tree를 다시 담고 검색 결과는 한 줄만 보이므로, 한 줄이 자기 tree를 가진다. 줄의 상태는 host가 model에서 읽은
`shape`, `form`, 값과 범위 표시다. 모든 글은 tree에 있다.

| 부분 | page | mygo | gpuikit | 결정 |
| --- | --- | --- | --- | --- |
| 라벨 없는 행 | 빈 이름을 그린다 | 그리지 않는다 | 그리지 않는다 | 빈 글은 element가 아니다 |
| 폴더의 찾아보기 버튼 | md, 28 | md, 28 | sm, 24 | sm: `controlsFolder`가 작은 버튼이라고 적는다 |
| secret 줄 | 규칙 없는 class라 세로로 쌓인다 | 줄을 바꾸는 컨트롤 칸 | 한 줄, `u-4` | 한 줄, 계정의 키와 같은 `settingsAccountKey` |
| 선택의 경고 | 들어가면 컨트롤 옆 | 컨트롤 아래, 칸의 끝 | 그리지 않는다: `src`에 `warnIf`를 읽는 파일이 없다 | 컨트롤 아래 자기 줄, 칸의 시작 |
| 두 줄 사이 구분선 | 둘째 줄 안의 border | 자기 줄 | `controlsBox` | 둘째 줄 안 |
| 위·아래 버튼 | 라벨 `왼쪽 위로`, item은 모두 순서의 key | `위로`, `order:<key>:<index>:up` | `왼쪽 위로`, `<key>:<index>:up` | 라벨은 spec의 `위로`, item은 `<key>:<side>:up` |
| 순서 아래 되돌리기의 아이콘 | `reset` | 아이콘 없음 | `settings-reset` | `settings-reset` |
| 작업 공간 순서 되돌리기의 자리 | 상자 아래의 줄 | 목록의 다섯째 행 | 상자 아래의 줄 | 상자 아래의 줄 (spec 글) |
| 덮어쓴 변의 행 안 되돌리기 | 없음 | 변마다 하나 | 없음 | 없음: spec의 순서 행에 없고, 상자 아래의 줄이 함께 되돌린다 |
| 프로젝트 범위의 변 스위치 | 저장할 수 없으면 비활성 | 거기서 비활성을 정하지 않는다 | 비활성이 없다 | 다른 컨트롤처럼 비활성 |

tree는 정해진 문법으로 쓰였다. `Region`의 `name`과 `state`는 `props`에 있고, `slot`은 자식의 member이며, 모든 `Each`에 `key`가 있고, 자리가
하나뿐인 부품의 자리 이름은 param의 이름과 관계없이 `children`이다. renderer는 아직 읽지 않는다.

필요한 surface spec 규칙, engine key와 component param은 영어 문서의 표와 같다. `slot`, `Region`, 값인 `command`, `commit.on`의 `input`,
range의 `select`; part와 그 rect, `breakpoints`, `maxWidth`, `justify`, `padStart`와 `padEnd`, `between`과 `borderTop`, `margin`, `gapY`,
줄을 바꾸는 행의 `fill`, `controlsSelect`의 `width`, `controlsSliderRange`의 `grow`, `controlsHelpText`의 줄어듦; `controlsStepButton`의 제목.

## settings-frame

tree는 `settings-frame.json` 하나이며 메뉴, 머리, pane, 발을 가진다. pane은 페이지의 상태로 영역 settings-rows를 담고, 그다음 맞는 것이 없는
검색의 줄과 카탈로그 카드를 담는다. 자리는 작업 영역이다.

| 부분 | page | mygo | gpuikit | 결정 |
| --- | --- | --- | --- | --- |
| 검색의 머리 | pane의 첫 부분이라 스크롤되고 padding이 두 번 든다 | pane 위 | pane 위 | pane 위 |
| 검색 결과의 묶음 이름 | padding 없는 상자의 자기 줄, 아래에 구분선 | 행의 위, padding 밖 | mygo와 같다 | 라벨 칸의 첫 줄 |
| 검색의 플러그인 설정 | 설정마다 묶음 | page와 같다 | 플러그인마다 묶음 | 플러그인마다 묶음 (spec 글) |
| 검색 머리가 세는 플러그인 | 설치된 것 | 설치된 것 | 설치된 것과 카탈로그 | 설치된 것 |
| 메뉴의 배지 | 색조, 제목, 수 | 색조, 제목, 수 | 페이지 item에는 배지와 수가 없고 배지는 모두 neutral | spec의 메뉴 표 |
| 메뉴 페이지의 item | `nav:<page>` | `nav:<page>` | `<page>` | `nav:<page>` |
| 머리의 제목 블록 | 규칙 없는 class | 줄지 않는 칸 | 줄지 않는 칸 | 새 `settingsHeadText`: 줄어드는 칸 |
| 설정이 없는 페이지의 머리 | 빈 옆 블록, 프로젝트 범위에서는 폴더 | 빈 옆 블록 | 빈 옆 블록 | 옆 블록과 폴더가 없다 |

`settingsSurface`와 `settingsFold` 세 개는 어느 tree에도 없다. 설정 탭에는 접는 묶음이 없고 `settingsSurface`는 플러그인 view의 문서이므로,
영역이 아니라 플러그인의 form kit에 속한다. `settingsToolSearch`와 `settingsToolFill`은 settings-plugins의 설치됨 도구 줄에 선다.

필요한 것은 영어 문서의 표와 같다.

## settings-look

tree는 `settings-look.json` 하나이며 부분 `themes`, `preview`, `sets`를 가진다. `settings-row`가 담는다. `themes`는 넓은 행의 컨트롤에,
`preview`와 `sets`는 자기 줄에 선다. `box`가 `bare`인 묶음은 상자 없이 줄을 그린다.

| 부분 | page | mygo | gpuikit | 결정 |
| --- | --- | --- | --- | --- |
| 세트 편집기의 마지막 줄 | 저장 안내가 72 폭 라벨 칸에, 버튼이 값 칸에 | page와 같다 | page와 같다 | 디자인대로 안내는 값 칸, 버튼은 그 아래 |
| 남은 섹션이 없을 때의 select | 없다 | 비교하지 않음 | 비활성 | 비활성 (spec 글) |
| 샘플 조각의 글꼴 | `--ui-font` | `ui-font` | `ui-font` | 글꼴 설정의 글꼴 |
| 샘플 본문의 글 | 줄바꿈이 든 글과 조각 | 줄마다 행 | 줄마다 행 | 줄마다 새 `settingsPreviewLine` |
| 샘플 카드의 이름 | component 없는 글 | 같다 | 같다 | 새 `settingsPreviewName` |
| 세트가 없는 목록의 줄 | 있다 | 없다 | 없다 | 모든 host |
| 섹션 chip의 item | 섹션, 카드와 편집기가 같다 | `chip:<set>:<index>` | `chip:<set>:<index>`, 둘이 같다 | 카드는 `chip:`, 편집기는 `edit:` |
| 편집기의 `완료`의 item | 없다 | `done:<set>`, 카드와 같다 | `done:<set>` | 줄의 key인 `editor:<set>`, 카드에서는 세트 |

이름 없는 세트는 `(이름 없음)`을 보인다. 카드의 접근성 이름도 같은 글이므로 이 글은 상태에 있다.

영어 문서 표의 첫 네 줄이 필요한 rect 말고는 replay가 모든 rect와 맞는다. 통로 0에서 두 카드가 선을 공유하는 경우는 case가 없다. 한 case
파일의 길이 값은 모든 case에 같기 때문이다.

## settings-plugins

tree는 `settings-plugins.json` 하나이며 부분 `installed`, `browse`, 플러그인 페이지의 설치 전후 카드인 `before`와 `after`, `sections`를 가진다.
`settings-row`가 `box`가 `bare`인 묶음의 줄 `plugins`로 담고, `sections`는 상자의 한 줄이다.

| 부분 | page | mygo | gpuikit | 결정 |
| --- | --- | --- | --- | --- |
| 행의 배지 | 일곱 개 모두 | 일곱 개 모두 | `개발 빌드`, `필요한 플러그인 없음`, `불러오지 못함`이 없다 | 일곱 개 모두 (spec 글) |
| 없는 의존의 버튼 | id | id | id | 이름 (spec 글) |
| 없는 의존이 둘일 때의 key | 같은 key 둘 | 같은 key 둘 | 같은 key 둘 | key가 필요한 플러그인을 담는다 |
| core 행 | 플러그인 행, 알림은 여백 없는 상자의 줄 | 줄을 바꾸는 줄 위의 글, 실행 중인 업데이트는 자기 행 | 플러그인 행, 알림은 여백 없이 그 아래 | 플러그인 행, 작업과 알림은 머리 안 |
| core 행의 버튼 | ghost md, secondary sm | md, md | ghost md, secondary sm | sm, sm |
| 도구 줄의 자리 | 카드 위 | 업데이트 행 아래 | 카드 위 | 카드 위 (spec 글) |
| 보류된 작업의 동작 | 플러그인의 행 안 | 목록 위의 자기 행 | 행 안 | 행 안 (spec 글) |
| 맞는 것이 없다는 줄 | 여백 없음 | 설정 행 | 여백 없음 | 설정 행의 여백 |
| 찾아보기 행의 카드 | 없다 | 없다 | 없다 | 디자인대로 카드 |
| 설치한 것을 숨기는 스위치의 이름 | 접근성 이름뿐 | 같다 | 같다 | 디자인대로 보이는 글: 새 `settingsBrowseHide`, `settingsBrowseHideText` |
| 찾아보기의 설명 | 줄을 바꾼다 | 줄을 바꾼다 | 줄을 바꾼다 | 한 줄 (spec 글): 새 `settingsPluginAbout` |
| 찾아보기의 메타 줄 | 줄을 바꾸는 글 | 줄을 바꾸는 글 | `settingsPluginMeta` | `settingsPluginMeta` |
| 그 줄의 분류 | `전체`일 때 | 언제나 | `전체`일 때 | `전체`일 때 (spec 글) |
| 찾아보기의 버튼 `설치` | md | sm | md | sm (spec 글) |
| 다음 행의 버튼 | sm | md | sm | 디자인대로 md |
| 정보 행의 값 | 라벨 아래 | 라벨 아래 | 컨트롤 열의 글 | 컨트롤 열, 행 `필요`처럼 `set-text-sm`과 fg2 |
| 기여 | 여백 없는 상자의 줄 | 자기 상자 | page와 같다 | 상자의 첫 줄들, 여백 있음 |
| 행 `필요`의 버튼 | md | secondary sm | md | primary sm (spec 글) |
| 업데이트 버튼의 라벨 | `1.1.0 로 업데이트` | `1.1.0로 업데이트` | `1.1.0로 업데이트` | 빈칸 없이 (spec 글) |
| 행 `사용`의 컨트롤 | 컨트롤 열 | 컨트롤 열 | 그 안의 260 point 줄 | 컨트롤 열 |
| 좁은 목록 | 동작이 260 point를 지켜 300 point에서는 lead의 자리가 없다 | 같다 | 같다 | `bp-row-narrow` 아래에서는 동작이 lead 아래 |

찾아보기의 글은 행의 메타 줄을 두 가지로 말했다. 모든 host가 그리는 긴 쪽이 맞다. 새 `settingsPluginPage`는 페이지 부분들의 열이다. 일반
`Column`은 자기 간격을 가진다.

replay는 `slot`에서 멈춘다. slot을 쓰지 않는 부분은 engine과 손으로 비교했고, 차이는 모두 영어 문서의 표에 있는 필요한 것에서 나온다.

## setup

tree는 `setup.json` 하나이며 요약 아래에 part의 목록이 선다. `settings-row`가 넓은 행 `연동 상태`의 컨트롤 `setup`으로 담는다.

| 부분 | page | mygo | gpuikit | 결정 |
| --- | --- | --- | --- | --- |
| part | 설정 행: 왼쪽에 이름, 컨트롤 열에 파일 위의 배지 | 같다 | 같다 | 디자인의 이 목록(`.integ-row`)에서 만든 Status의 행 `settingsStatusRow` |
| 요약의 자리 | part 아래 | part 아래 | part 위 | 디자인대로 part 위 |
| 버튼의 순서 | `다시 확인`, `모두 설치` | `모두 설치`, `다시 확인` | `다시 확인`, `모두 설치` | `다시 확인`, `모두 설치` (spec 글) |
| 버튼의 자리 | 배지 뒤 | 배지 뒤 | 배지 뒤 | 디자인대로 줄의 끝 |
| 요약의 간격 | 4 point | 4 point | 4 point | 디자인대로 8 point |
| `모두 설치`의 크기 | md | sm | sm | sm (spec 글) |
| `다시 확인`의 아이콘 | 없다 | 없다 | `settings-refresh` | `settings-refresh` (spec 글) |
| `모두 설치됨`의 아이콘 | 없다 | 없다 | `badge-ok` | `badge-ok` (spec 글) |
| 버튼 `끄기` | secondary sm | secondary md | secondary sm | 디자인대로 ghost sm |
| 실패한 part의 라벨 | `오류` | 상태에는 오류 글, 배지에는 `오류` | `오류` | `오류`. 오류 글은 오류 표시로 간다 |

spec 글은 `core.settings-tab.setup-check`와 `core.settings-tab.setup-change`를 명령이라고 했다. 둘은 요소이고, 명령은 `core.setup.check`와
`core.setup.change`다.

part가 Status의 행이므로 `setupControl`과 `setupFile`은 어느 tree에도 없다. host가 이 영역을 그리면 없어진다.

필요한 것은 영어 문서와 같다.

## Chrome에서 잰 영역

`node packages/layout/css/region-styles.mjs settings`는 일곱 영역의 사례 71개를 `packages/layout/css/regions/settings.mjs`의 배치로 Chrome에
놓는다. 적힌 사각형 587개가 모두 Chrome과 같다. 비교에서 찾은 잘못은 다음과 같다.

| 자리 | 잘못 | 결정 |
| --- | --- | --- |
| `bp-row-narrow`보다 좁은 settingsPluginRow, settingsPluginPreviewRow | 세로로 쌓일 때도 lead가 `flex: 1 1 0`이라 높이가 없었고 버튼이 그 위에 놓였다 | lead의 높이는 내용의 높이다 |
| settingsAccountKind, settingsAccountKindBox | 110 point인 칸이 옆 칸에 밀려 줄었다(사례에서 94.8) | 칸은 폭을 지킨다 |
| settingsMenuItem의 끝 표시 | tree가 slot `end`를 적었고 해석기는 이를 거부한다 | 하나뿐인 자리이므로 `slot`을 적지 않는다 |
| 설치됨의 도구 행 | 거르기가 줄을 채우면 빈 채움 칸이 따로 한 줄을 차지해 8 point가 비었다 | 채움 칸은 끝으로 밀 버튼이 있을 때만 있다 |

`settingsThemeGrid`는 grid `repeat(auto-fill, minmax(theme-swatch-min-w, 1fr))`이다. 사례의 형식에 grid가 없으므로 이 부품의 사례 둘은
Chrome과 비교만 하고 `cases/regions-settings.json`에는 없다.

설정 영역에 손으로 쓴 CSS 규칙은 남아 있지 않다. `settings.css`에는 생성된 블록만 있다. tree로 그리면 없어지는 것은 생성된 CSS와, 각 host에서
부품을 조립하는 코드다.

### breakpoint 없이 접히는 행

행은 `flex-wrap`과 부분의 `flex-basis`로 접힌다. basis는 디자인의 폭에서 접히도록 정했다. 플러그인 행은 176 + 16 + 260 + 28 = 480, 설정 행은
116 + 16 + 160 + 28 = 320이다. 설정 행의 라벨과 컨트롤은 컨트롤이 260 point가 될 때까지 3 대 5로 늘어나며, 그 폭이 480이다. 사례는 700, 481,
480, 479, 320, 319 point를 둔다. `set-row-label-min`(116), `set-row-control-min`(160), `set-plugin-lead-min`(176)은 사례의 길이이고 아직 chrome
metric이 아니다. host는 아직 look의 breakpoint로 그린다.

플러그인 행과 그 preview는 모든 폭에서 디자인과 같고, 모든 행은 480 point부터 같다. 480보다 좁을 때 아래 자리는
[spec 글](../docs/spec/settings.ko.md)과 다르다. 접히는 행은 padding과 컨트롤의 자리를 바꾸지 못하기 때문이다.

| 행 | 디자인 | 접히는 행 |
| --- | --- | --- |
| 424 point의 select, 라벨 230 | 행 높이 36, 라벨 x 12 w 180, 컨트롤 x 204 w 208 | 행 높이 48, 라벨 x 14 w 155, 컨트롤 x 185 w 225 |
| 300 point의 거부된 주소 | 행 높이 86, 컨트롤 x 12 y 30 w 276 | 행 높이 90, 컨트롤 x 14 y 32 w 260 |
| 422 point의 플러그인 페이지 스위치 | 컨트롤 칸의 시작, x 204.09 | 칸의 끝, x 375 |
| 479 point의 글 한 줄과 넓은 행 | padding 4와 12 | padding 10과 14 |
