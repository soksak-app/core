# work 묶음의 region (F2190)

[English](regions-work.md)

region home, work-empty, card, group, plane, work-area, document를 cb596f3f6c에서 읽었다. 각 행은 host끼리 또는 host와 spec이 어긋난
곳과 그 결정이다. tree는 `docs/spec/regions`에, case는 `docs/spec/cases/regions`에 있다.

## work-empty

| 어긋남 | 위치 | 결정 |
| --- | --- | --- |
| body가 줄과 button을 담기에 낮을 때 page와 mygo는 줄을 밖으로 넘기고 button을 남긴다. gpuikit은 column에 내용 높이를 주어 아무것도 넘어가지 않고 둘 다 잘린다 | `components-card.js:208`, `components_work.go:104`, `components_work.rs:430` | spec대로 button만. `workEmptyState`와 `workPlaceholder`가 `grow`를 가지므로 column은 모든 host에서 body의 높이다 |
| button의 줄이 host마다 inline style 상자다 | `components-card.js:213`, `components_work.go:105`, `components_work.rs:447` | component `workEmptyAction` |
| button의 item: mygo와 gpuikit은 card, page는 없음 | `components_work.go:112`, `cards.rs:2042`, `components-card.js:214` | 빈 card가 동시에 둘일 수 있으므로 card. region은 한 행의 목록 `bodies`를 받고 그 key가 item이다 |
| 이유 `host`는 page만 안다 | `plane.js:608` | tree에 둔다. mygo와 gpuikit은 네이티브 host가 있어 보내지 않는다 |

spec에 높이를 적었다: 19 + 13 + 10 + 30 = 72포인트.

## home

| 어긋남 | 위치 | 결정 |
| --- | --- | --- |
| gpuikit은 고정한 프로젝트가 없어도 제목 최근을 보인다 | `home_page.rs:82`; `home.js:262`, `home_page.go:79` | spec대로 고정한 줄이 있을 때만 |
| gpuikit은 마지막으로 연 날을 보이지 않는다 | `home_page.rs:248` | spec대로 스페이스 수 아래에 날이 선다 |
| mygo는 날을 24시간으로, page는 달력 날로 센다. 6일 23시간 전에 연 프로젝트가 한쪽은 6일 전, 다른 쪽은 날짜다 | `home_page.go:88`; `day-label.js:3` | 현지 시각의 달력 날. 2일에서 6일 전이 <n>일 전 |
| 경로 줄과 주소 줄의 button이 host마다 28포인트다. 한쪽은 spec이, 다른 쪽은 디자인이 작은 button이다 | `home.js:268`, `components_home.go:160`, `home_page.rs:123` | 둘 다 작은 button, 24포인트 |
| 두 답의 item: page는 없음, mygo는 `<id>`와 `<id>:yes`, gpuikit은 `<id>:no`와 `<id>:yes` | `home.js:198`, `components_home.go:246`, `home_page.rs:220` | `<id>:no`와 `<id>:yes` |
| 줄이 없는 목록이 host마다 테두리 두 줄짜리 상자다 | `home.js:95`, `home_page.go:33`, `home_page.rs:159` | 그리지 않는다. tree는 `entries`를 받고 비어 있지 않은 동안 목록을 그린다 |
| 줄의 role이 page는 손으로 쓴 option, 네이티브는 group이다 | `home.js:193` | holder가 listbox이므로 option. component에 이 role이 필요하다 |
| spec의 label Git 저장소 가져오기가 대문자다 | `projects.md` | host와 디자인의 label git 저장소 가져오기 |

spec은 줄보다 긴 경로를 말하지 않았다. 경로는 줄의 남은 폭을 쓰고 그 안에서 줄바꿈하며, button은 자기 폭을 지킨다.

## work-area

| 어긋남 | 위치 | 결정 |
| --- | --- | --- |
| 설정 탭이 앞에 있을 때 page는 프로젝트 탭의 열을 남기고 줄은 없앤다. mygo와 gpuikit은 둘 다 없앤다 | `components-shell.js:104`, `bar-tabs.js:150`; `shell.go:1583`; `shell.rs:12636` | `top`의 탭처럼 둘 다 남는다. 설정 탭은 space row와 stage의 자리를 쓴다 |
| 프로젝트 탭의 줄이 page에서는 work screen 안에, 네이티브에서는 열들의 아래에 있다 | `components-shell.js:104`; `components_work.go:31`, `components_work.rs:73` | 안에, space row와 stage 아래에 둔다. 창에서 탭의 자리는 하나이므로 줄 옆에 열이 서지 않는다 |
| seam에서 stage와 오른쪽 열, 아래 줄, 상태 표시줄 사이의 선이 host마다 두 줄이다 | `app.css:243`, `cards.go:25` | 한 줄. spec은 각 변의 한 줄을 요구하면서 네 변 중 둘만 적었다 |

tree는 `left`의 열, `workScreen`, `right`의 열을 가진 `workArea`다. work screen은 설정 탭 또는 space row와 stage를 담고, 그 아래에
`bottom`의 줄을 담는다. 손으로 계산한 rect이며 영역 1200 x 700, 열 64, space row 31, 줄 35(region project-column과 space-row의 숫자),
`bw` 1이다.

| 상태 | space row | 간격이 있는 stage | seam의 stage |
| --- | --- | --- | --- |
| `top` | 0, 0, 1200, 31 | 0, 31, 1200, 669 | 0, 30, 1200, 671 |
| `left` | 64, 0, 1136, 31 | 64, 31, 1136, 669 | 63, 30, 1137, 671 |
| `right` | 0, 0, 1136, 31 | 0, 31, 1136, 669 | 0, 30, 1137, 671 |
| `bottom` | 0, 0, 1200, 31 | 0, 31, 1200, 634 | 0, 30, 1200, 636 |

tree는 아직 쓰지 않았다. 잎이 모두 다른 region(project-column, space-row, plane, settings-frame)인데 surface spec에는 region에 자리를 주는
node가 없고, `planeStage`도 kind가 아니다.

## tree 하나로 카드 격자를 나타낼 수 있는가

격자 라이브러리(`packages/soksak`)와 flex tree를 깊이 3의 무작위 tree에서 비교했다(행마다 300개에서 card 하나짜리를 뺀 것. 한 번 쓰는
script이고 저장소의 도구가 아니다). flex tree에서 cut은 간격 `u`의 row나 column, 몫을 가진 kid는 그 weight의 `fill`, group card는
padding `[head-h + gap, u, u, u]`의 column이다.

| tree | 1600 x 1000, gap 12 | 900 x 600, gap 12 |
| --- | --- | --- |
| 몫만 가진 card | 2.8e-13포인트 | 2.3e-13 |
| group card 포함 | 4.6e-13 | 2.3e-13 |
| px 크기 포함, plane이 담는 경우 | 2.6e-13 | 1.7e-13 |
| px 크기 포함, 전체 | 30개에서 어긋나고 최대 402포인트 | 92개에서 어긋남 |

- **자리는 된다.** tree 하나가 card와 group card의 rect를 간격, frame, head까지 준다. group card의 flex 기준은 자기 padding이므로 같은
  몫은 새 key 없이 frame 안에서 같은 크기다. engine은 1.8e-4포인트 안에서 같다(f32로 센다).
바뀐 결정: engine은 CSS만 받으므로 세 추가는 engine에 넣지 않는다. plane에 방이 있는 동안 몫의 100배가 첫째를, 최소 크기가 둘째를
대신하고, 크기와 선은 engine 밖의 함수 둘이 된다(`notes/card-grid.md`, branch feat/card-grid-F2190). 처음에 쓴 추가는 다음과 같다.

- **engine에 세 가지가 더 있어야 한다.** flex가 아니라 R5의 규칙이다.
  1. 한 holder의 fill weight는 합이 1 이상이어야 한다. 반올림으로 합이 1보다 조금 작아지면 card가 밀린다. 셋이 선 row(몫 0.498, 0.256,
     0.246)는 gap 1에서 간격 2포인트를 잃고, gap 12에서 잰 가장 큰 어긋남은 42포인트다. engine spec의 6단계대로 합으로 나누면 된다.
  2. fill kid는 안의 비용(간격, head, frame, px 크기)보다 작지 않고, 형제가 나머지를 나눈다.
  3. 몫을 가진 kid에 최소 하나(폭 126, 높이 96)를 남기지 못하는 px 크기는 한 배율로 줄고, px 크기만 있는 단계는 방에 맞춰 늘거나 줄며,
     fixed card는 마지막에 준다. 한 축의 간격은 그 축의 길이를 선의 수로 나눈 값을 넘지 않고, 모든 cut이 담을 때까지 반으로 준다.
     이것은 배치 전에 tree 전체를 도는 단계다.
- **rule, divider, mark는 cut의 node로는 안 된다.** 선은 cut 하나가 아니라 plane의 것이다. gap 12에서 800 x 500 card의 고른 2 x 2 격자는
  divider `x:1:0` 하나가 `{800, 0, 12, 1012}`에 서서 두 seam을 함께 끈다. row 둘이 가지면 `{800, 0, 12, 500}`과 `{800, 512, 12, 500}`의
  둘이 된다. rule의 pixel은 같다. `{805.5, 0, 1, 1012}`는 간격의 가운데 `(12 - 1) / 2 = 5.5`이고, card보다 간격의 반만큼 더 가는 두
  rule은 506에서 만난다. virtual rule은 다른 cut의 card를 가로지른다. 그래서 선은 풀린 card rect에서 나오는 engine의 두 번째 함수
  `lines(cards, gap) -> rules, dividers`이며, `geometry.ts`, `geometry.go`, `geometry.rs`의 사본 셋을 하나로 만든다.
- **seam 선의 가장 안쪽 mark.** gap 0에서 간격 `u`는 `bw`이고 frame은 0이다. mark는 card나 group card의 상자를 사방으로 `bw`만큼 키운
  것이다. card `{801, 0, 800, 500}`의 mark는 `{800, -1, 802, 502}`이고 그 왼쪽 변이 rule `{800, 0, 1, 1001}`이다. 한 선에서 끝나는
  mark들은 그 변이 같으므로 가장 안쪽은 마지막에 칠한 것이다. rule, 바깥 group card부터 안쪽으로 mark, focus를 가진 card의 ring
  순서다. tree는 순서로 이것을 나타내며, holder를 바깥으로 넓혀 덮는 anchor가 필요하다.

그래서 plane은 자리의 tree 하나이고, 선은 engine의 답에서 나와 그 위에 그려진다. plane의 spec은 이 추가의 형태가 정해진 뒤에 쓴다.

## engine과 generator에 필요한 것

| key | component | 이유 |
| --- | --- | --- |
| 다른 region에 자리를 주는 node | work-area | 열, space row, plane, 설정 탭이 region이다 |
| holder 규칙으로 주는 0보다 작은 `margin` | `planeStage` | seam에서 stage가 각 막대의 선을 공유한다 |
| kind | `cardFrame`, `cardHead`, `cardTab`, `cardBody`, `cardTabStrip`, `groupCard`, `groupName`, `planeDropLabel`을 뺀 plane의 부품, document의 부품 | `generate-components.mjs`의 `SPEC_DRAWN_FAMILIES`가 뺀다 |
| `margin` | `workEmptyLine`, `workPlaceholderLine`(아래, token `size`), `homeBrand`(아래, `home-brand-below`) | 줄 아래의 자리 |
| `justify: center` | `workEmptyState`, `workPlaceholder`, `workEmptyAction` | body의 가운데 |
| column의 `wrap`과 함께 쓰는 `reverse` | `workEmptyState` | 낮은 body에 button이 남는다 |
| holder의 `cross`로 놓는 fill의 `maxWidth` | `homePanel`(`home-w`) | launcher가 가운데에 선다 |
| `columns`(`mark`, `fr`, `auto`, `auto`) 또는 `fr` 칸을 `homeRowMain`의 grow로 | `homeRow` | 가운데 칸이 나머지를 쓴다 |
| `alignSelf: start` | `homeRowName` | 누르는 자리가 이름이다 |
| text의 `grow: 1` | `homeRowQuestion` | button이 끝에 선다 |
| 잘리거나 줄바꿈하는 text의 `shrink` | `homeEntryValue`, `homeRowName` | 긴 글이 형제의 자리를 남긴다 |
| 가장 안쪽 press만 실행 | `homeRow`와 그 button | 지금은 고정 button을 누르면 프로젝트도 열린다(`spec-surface.js:881`) |
| 선택 상태를 가진 role `option` | `homeRow` | listbox의 줄 |
