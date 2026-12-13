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
