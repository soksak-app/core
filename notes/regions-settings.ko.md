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
