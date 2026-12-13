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

tree는 `docs/spec/regions/work-area.json`이다. stage는 plane이 아니라 이 region에 속한다. 어느 막대와 선을 공유하는지 여기서 알기 때문에
프로젝트 탭의 자리가 state에 한 번만 있다. `planeStage`는 `place`, `seam`, `inset`을 받는다. `inset`은 stage의 선과 plane 사이의 공간으로,
갭에서 그 선을 뺀 값이며 seam에서 0이다. tree가 없는 이름의 `Region`은 mount에서 거부되므로 설정 탭은 `settings-frame` tree가 생길 때까지
`Seat`이고, 그 뒤 그 `Region`이 된다.

## card

| 차이 | 위치 | 결정 |
| --- | --- | --- |
| 카드 사이드바의 control이 page와 mygo에서는 도구 틀 안에 있고, gpuikit에서는 틀 앞에 있으며 모든 단계에서 자리를 지킨다 | `plane.js:4167`; `cards.go:370`; `components_cards.rs:372` | 틀의 첫 button이다. 도구와 함께 ⋯로 접힌다. 최소 너비 126의 카드에는 탭의 잡는 부분과 ⋯의 자리만 있으므로 control 넷이 남을 수 없다 |
| `example-model.md`는 쪽이 접혀 있는 동안 control이 header에 남는다고 적는다 | 같음 | head가 도구를 보이는 동안 남는다. 그 글은 head가 아니라 쪽의 접힘을 말하며, tree를 쓸 때 그 문장을 더한다 |
| ⋯ 옆에 남는 도구: page는 도구 줄의 틀을 투명한 테두리로 남겨서 strip이 `fitHead`가 세는 것보다 2 좁다. native는 button을 head의 항목으로 그린다 | `app.css:337`; `cards.go:374`; `components_cards.rs:489` | head의 항목이다. `fitHead`는 테두리를 세지 않는다 |
| 보이는 탭이 없는 head: page에서는 ⋯가 ≡ 바로 뒤에 서고 native에서는 줄 끝에 선다 | `app.css:328`, `:335`; `cards.go:336`; `components_cards.rs:348` | 줄 끝이다. strip은 탭 없이 줄의 나머지를 갖는다 |
| head와 상태 줄보다 낮은 카드: page와 mygo는 둘에 같은 몫을 주고, gpuikit은 head를 그대로 두고 상태 줄을 그 위에 겹친다 | `app.css:251`, `cards.go:169`; `components_cards.rs:2960` | CSS grid의 행처럼 각자의 높이까지 같은 몫이다. tree에서 바뀌었다: 각자 높이에 비례해 준다. 상태 줄은 양옆 사이드 사이에 있고 flex는 형제끼리만 공간을 나누기 때문이다 |
| focus의 모서리 표시: page는 surface 둘레, native는 surface와 카드 사이드바의 둘레이며 mygo는 두께 1을 코드에 적는다 | `chrome-metrics.js:35`; `shell_statuses.go:439`; `cards.rs:669` | surface 둘레(`settings.md`: body 바깥). 두께는 `focus-mark-t` |

native의 사이드바 배치와 page의 grid는 같다: 왼쪽과 오른쪽은 head부터 바닥까지 서고 상태 줄은 그 사이에 있다.

손으로 센 rect. 갭이 있는 400 x 300 카드(각 변의 선 1), 도구는 추가, 분할 둘, 쌍, 전체 화면, 닫기, 탭 하나 92 x 25, 상태 줄 22:

| 부분 | Rect |
| --- | --- |
| 선을 포함한 head | 1, 1, 398, 28 |
| 점 | 11, 11.5, 6, 6 |
| ≡ | 25, 4.5, 20, 20 |
| strip | 53, 1, 174, 27 |
| 탭 | 53, 2, 92, 25 |
| 도구 줄: 3 x 20, 쌍 2 x 20 + 1 + 2 + 2, 2 x 20, 갭 1 다섯, padding 2, 테두리 2 | 235, 0.5, 154, 28 |
| surface | 1, 29, 398, 248 |
| 상태 줄 | 1, 277, 398, 22 |
| 왼쪽 200과 접힌 오른쪽 6이 있을 때: 왼쪽, surface, 상태 줄, 오른쪽 | 1, 29, 200, 270; 201, 29, 192, 248; 201, 277, 192, 22; 393, 29, 6, 270 |
| 높이 42의 같은 카드: head, surface, 상태 줄 | 바뀜: 높이 27.5에서 head는 1, 1, 398, 14.5, 상태 줄은 1, 15.5, 398, 11 |

도구 줄은 27의 head 안에서 높이가 28이라 head가 위아래를 반 point씩 자른다. head가 29이면 틀이 온전하다.

tree는 `docs/spec/regions/card.json`이다.

- 도구는 `Each`의 행이 아니라 각자 하나의 node다. element의 key는 반복의 key를 따르는데 `core.card.add`의 key는 카드이기 때문이다.
- 접힌 도구, 숨은 탭, 접힌 toggle은 `hidden`이다. 자리를 차지하지 않고 지금의 각 host처럼 element로 남는다. host는 리더 button과 전체 화면을
  `tools`와 `kept` 중 한 곳에만 준다.
- `cardMiddle`, `cardColumn`, `cardSideColumn`, `cardSideRow`는 새 component로, page의 grid와 native의 계산이 대신하던 상자다. `cardTabName`은
  탭의 글자이며 지금은 `cardTab`이 안에서 그린다.
- surface의 상자는 padding 없는 본문이다. `cardBody` look의 padding은 page가 그 안에 그리는 내용의 것이다.
- 상태 줄의 알림은 그 region에 tree가 생길 때까지 `Seat`이다.

## group

세 host의 rect가 같다: header는 카드 위쪽의 `head-h`이고, 틀은 그 위에 그리며, header의 padding은 `card-head-pad`와 틀의 선이다. seam에서는 그
선이 없다. 접힘은 이름을 탭 하나로 보는 `fitHead`다. card 표의 두 줄, 남는 도구와 ⋯는 여기에도 적용된다.

손으로 센 rect. 갭이 있는 400 x 300 그룹 카드, 도구는 분할 둘, 쌍, 전체 화면, 닫기: header 0, 0, 400, 28; 도구 줄은 256에서 너비 133; 이름은
11에서 너비 237; activity icon(icon 13, gap은 글자 크기의 절반인 5.5)이 있으면 이름은 앞 padding 없이 29.5에서 시작하고 너비가
218.5다.

tree는 `docs/spec/regions/group.json`이다. 그룹 카드 안의 카드는 plane의 부분이다. 이름, 이름 변경 칸, 주인의 선택 항목이 도구 앞에 선다.

## plane

카드, 그룹 카드, 선, divider는 `soksak-placement`가 준다(`notes/card-grid.md`, branch feat/card-grid-F2190). 그 둘레의 부분:

| 차이 | 위치 | 결정 |
| --- | --- | --- |
| page는 plane이 device pixel에서 시작하고 끝나도록 stage에 padding을 주고, native는 inset에 놓는다 | `app.css`의 `planeGutter`, `device-grid.js`; `components_cards.go:420`, `components_cards.rs:1998` | inset뿐이다. engine은 point를 주고 각 host는 다른 모든 region처럼 그리는 가장자리를 반올림한다. 한 region의 padding은 그 카드를 engine의 rect에서 옮긴다 |
| seam의 stage가 위의 선과 왼쪽 열의 선 위에 놓인다 | `app.css:243`, `components_cards.go:765` | work-area에서 정한 대로 각 이웃의 선 위에 놓인다 |

손으로 센 rect. stage 1200 x 669: 갭 12에서 plane은 12, 12, 1176, 645이고 stage의 선은 inset 안에 있다. seam에서는 1, 1, 1198, 667이다.

tree는 `docs/spec/regions/plane.json`이고 그리는 순서대로 선, 그룹 카드, 카드와 창 사이드바, rail, divider, drop preview다.

- 각 부분은 카드 격자의 rect를 받는 하나의 component인 `planeSeat` 안에 서서 그것을 채운다. 그래서 선, 카드, 사이드바에 배치 prop이 따로
  필요 없고, host가 tree를 그리면 `planeRailBox`는 쓰이지 않는다.
- `planeFocusMark`는 카드의 surface를 두르고 `planeDropLabel`은 layer의 drop target의 이름이므로(`plane.js:4573`) 둘 다 tree에 없다. 앞은
  region card로, 뒤는 layers로 간다.
- 카드와 그룹 카드는 region card와 group이다. 창 사이드바는 그 카드의 state로 그리는 region sidebar다.
- divider의 drag(`core.boundary.move`, `core.boundary.center`)는 `planeDivider`에 남는다. spec에는 drag의 event가 없다.

## document

창 전체의 상자 하나이고, 배경은 모든 부분 뒤의 같은 상자다. 세 host가 같다. 1200 x 700의 창에서 둘 다 0, 0, 1200, 700이다. `viewTheme`와
`surfaceModuleHost`는 아무것도 배치하지 않는다: 앞은 token을 나르고, 뒤는 surface의 자리에 host가 그리는 본문 `{"kind": "Seat"}`이다.

tree는 `docs/spec/regions/document.json`이다. 배경, 제목 표시줄, 홈 또는 작업 영역, 상태 표시줄이며 각각 state의 자기 부분으로 그리는 region이다.
맨 위 층(toast, 메뉴, dialog, 알림 센터)은 창 위에 서며 이 흐름의 부분이 아니다.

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
| `Region`과 `Seat` node, 자식의 `slot` | work-area | 열, space row, plane, 설정 탭이 region이다 |
| `flex-shrink: 0` | document 안의 `chromeBar`, `statusBar` | 낮은 창에서도 막대가 높이를 지킨다 |
| 0보다 작은 `margin` | `planeStage` | seam에서 stage가 각 막대의 선을 공유한다 |
| kind | `cardFrame`, `cardHead`, `cardTab`, `cardTabName`, `cardBody`, `cardTabStrip`, `groupCard`, `groupName`, `planeDropLabel`을 뺀 plane의 부품, document의 부품 | `generate-components.mjs`의 `SPEC_DRAWN_FAMILIES`가 뺀다 |
| `margin` | `workEmptyLine`, `workPlaceholderLine`(아래, token `size`), `homeBrand`(아래, `home-brand-below`) | 줄 아래의 자리 |
| `justify-content: center` | `workEmptyState`, `workPlaceholder`, `workEmptyAction` | body의 가운데 |
| column의 `flex-wrap: wrap-reverse` | `workEmptyState` | 낮은 body에 button이 남는다 |
| `width: 100%`와 `max-width`, holder의 `align-items: center` | `homePanel`(`home-w`) | launcher가 가운데에 선다 |
| `homeRowMain`의 `flex: 1 1 0`과 `min-width: 0` | `homeRow` | 가운데 칸이 나머지를 쓴다 |
| `align-self: flex-start` | `homeRowName` | 누르는 자리가 이름이다 |
| `flex-grow: 1` | `homeRowQuestion` | button이 끝에 선다 |
| `flex-shrink: 1`과 `min-width: 0` | `homeEntryValue`, `homeRowName` | 긴 글이 형제의 자리를 남긴다 |
| `flex-shrink: 1`과 `min-height: 0`이 있는 `flex-basis` | `cardHead`(`head-h`), `cardMiddle`과 `cardStatus`(`foot-h`) | 낮은 카드는 높이를 head와 상태 줄에 나눈다 |
| 0보다 작은 `margin-right` | `groupHead` 안의 `activityIcon` | 그 gap은 글자 크기의 절반으로 head의 gap보다 작다 |
| 가장 안쪽 press만 실행 | `homeRow`와 그 button | 지금은 고정 button을 누르면 프로젝트도 열린다(`spec-surface.js:881`) |
| 선택 상태를 가진 role `option` | `homeRow` | listbox의 줄 |
