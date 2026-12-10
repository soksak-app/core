# Group card

[English](groups.md)

group card는 space grid의 사각형 하나를 가리키고 그 안의 card를 담는다. 이 명세는 space의 group tree, 각 level의 leader, group header, command `core.group.*`, `core.layout`, `core.grid`, `core.card.get`과 창 설명의 group member, `projects.json`에 저장되는 group tree의 형태, group 그리기, space의 모든 layout operation의 크기 규칙([크기 규칙](#크기-규칙))을 소유한다. space의 grid는 layout library의 규칙([soksak](../../packages/soksak/docs/layout.md))을 따른다. card command와 layout operation은 [layout에 대한 동작](cli.ko.md#레이아웃에-동작하기)을, 선언은 [노출](exposure.ko.md)을 따른다.

## 범위

card와 tab의 구조는 지금 그대로다. content card, 그 tab, card와 tab의 command, status, element는 계약을 유지하며, 저장되는 grid는 layout library의 slicing tree다. library는 group tree가 그것에 필요로 하는 각 추가를, 문서 안 card element의 순서(`SoksakView`의 `order`)처럼 그 이유와 함께 자기 문서에 적는다. space는 grid 하나를 유지한다. 더해지는 것은 group card 하나다. group card는 card 집합 둘레의 그 tree의 box이므로, 그 card들은 grid의 사각형 하나를 이룬다. 이 명세는 group card가 더하는 것과 기존 command가 group 안의 card를 제어하는 방법만 말한다. group 안의 content card는 다른 card와 같은 grid의 content card다.

## 모델

- space는 layout library의 grid 하나를 가지며, 그 state는 slicing tree `{root}`다([모델](../../packages/soksak/docs/layout.ko.md#모델)). 그 card는 content card와 window sidebar([external window sidebars](external-sidebars.ko.md))이고, 그 box는 group card다. grid의 line은 tree에서 도출되며, layout library의 R1이 모든 경계에 대해 말하듯 한 좌표에 선 두 cut의 두 line은 그려진 line 하나다.
- group card는 tree의 box `{box, data: {name, leader}, inner}`다. 식별자, 이름, leader, 그리고 member를 가진다. member는 그 `inner` node의 card와 box 가운데 그 안의 어떤 box도 담지 않은 것이며, `inner`가 cut이므로 둘 이상이다. 다만 소유된 group은 하나를 담을 수 있다([소유된 그룹](#소유된-그룹)). 각각은 content card 또는 group card다. window sidebar는 member가 아니다. 각 content card와 group card는 많아야 group card 하나의 member다. 어떤 group card의 member도 아닌 card는 root level의 member이며, root level의 member는 tree에서 어떤 box도 담지 않은 card와 box에서 window sidebar를 뺀 것이다.
- group card의 사각형은 tree에서 그 box의 사각형이며, 그것이 걸친 grid의 모든 line은 그 자신의 node의 line이므로 다른 어떤 card도 그 일부를 갖지 않는다. group card의 사각형은 그것을 담은 group card의 사각형 안에 놓인다.
- root level의 level은 0이고, group card의 member의 level은 그 group card의 level에 1을 더한 값이다. level은 tree에서 도출되며 저장되지 않는다.
- card의 식별자는 그 space에서 card 하나를 가리킨다. content card와 group card는 식별자를 한 sequence에서 받는다. 곧 `card-<n>`이며, `n`은 layout이 저장하는([저장](#저장)) 그 space가 낸 가장 큰 card 번호 `lastCard`보다 1 크다. 그래서 space는 끝난 식별자를 재시작 뒤에도 다시 내지 않는다. card는 group 안팎으로 옮겨도 식별자를 유지하며, card를 가리키는 모든 command(`core.layout.open`, `core.layout.select`, `core.layout.close`, `core.card.*`, `core.tab.move`, `core.group.*`)는 활성 space의 어느 level의 card든 받는다.
- group이라는 낱말 하나는 이름 `core.group.*`, `core.card.group-x`, `core.card.group-y`와 이 명세의 기록의 member `group`에서만 group card를 가리킨다. `core.picker` item의 member `group`과 창 snapshot의 groups는 원래 뜻을 유지한다.
- level의 reading order는 member를 card 또는 group card 사각형의 위쪽 좌표, 다음으로 왼쪽 좌표 순으로 정렬한다. 이 순서는 layout library의 R2가 요구하듯 배열 순서가 아니라 사각형으로 정해진다. card의 workbench order는 root level의 reading order이며, 각 group card는 그 member의 reading order 앞에 선다. page의 문서는 card element와 group card element를 workbench order로 담고, mygo는 그 순서로 element tree를 그리므로, element의 목록과 `Tab` key는 모든 host에서 그 순서를 따른다. layout library는 workbench가 주는 순서로 card element를 유지하고, 각 group card element는 그 안의 첫 상자 바로 앞에 선다.

### 그리는 사각형

layout library는 grid의 각 card의 사각형을 준다(R5). group card는 그 안 card를 두르는 frame이며, 저장된 tree는 그것을 member를 두르는 box로 담고, library는 그 box에서 frame을 얻는다(R5): 그 왼쪽, 오른쪽, 아래쪽마다 corridor 하나다. group card의 header가 그 frame 안 맨 위에 서므로 위쪽은 frame을 갖지 않는다. 그래서 두 상자 사이의 모든 거리는 gap이다: content card는 그것을 담는 각 group card의 frame 안쪽으로 gap 하나만큼, frame은 그것을 담는 frame 안쪽으로 gap 하나만큼, line 양쪽의 두 상자는 gap 하나만큼 떨어지므로, line의 corridor는 gap 하나에 그 위 frame마다 gap 하나를 더한 것이다. group card의 header는 그 frame 안 위쪽을 가로지르는 card head 높이(chrome metrics의 `head-h`, [layout 값](settings.ko.md#배치-값)) 한 줄이며, 위 line을 공유하는 group card의 header는 가장 바깥 것부터 아래로 쌓인다. header는 card처럼 layout의 상자이므로, corridor `gap`이 그것을 그 아래의 모든 상자, 곧 nested header, 테두리, card와 떼어 놓는다. 그래서 content card는 그것을 담고 그 첫 row line에서 시작하는 group card의 header 아래에 그려진다. 그 그리는 사각형은 library의 사각형을 `k` × (`head-h` + `gap`)만큼 아래로 옮기고 그만큼 줄인 것이며, `k`는 그런 group card의 수다. 한 line 위에서 그쪽 변이 같은 수의 frame 안에 서는 두 card는 같은 좌표에 그려진다. group card의 그리는 사각형은 그 frame이다: 그 line 사이의 사각형을 각 line에서 그 corridor와 그것을 담고 그 line에서 끝나는 group card마다 gap 하나만큼 줄이고, content card처럼 그것을 담고 그 첫 row line에서 시작하는 group card의 header만큼 아래로 옮기고 줄인 것이다. 그 header는 그 안 맨 위 `head-h` 높이의 한 줄이며 그 폭 전체에 걸친다. 최소 크기와 split이 비교하는 그리는 높이는 이 높이다. seam(gap 0, [값](settings.ko.md#값))에서 두 상자 사이의 gap은 둘이 공유하는 border width의 선 하나이며, frame과 header는 gap을 갖지 않는다: workbench는 library의 frames 옵션 `none`(R5)으로 plane을 놓으므로 frame은 아무것도 차지하지 않고, group card는 그 안 card의 사각형에 그려지며, line의 corridor는 그 line에서 끝나는 group card의 수와 상관없이 그 선 하나이고, header는 그 아래 상자를 `head-h`만큼만 아래로 옮긴다. header 자신의 아래 선이 둘 사이의 선이기 때문이다.

### 최소 크기

content card는 두 축에서 적어도 최소 크기로 그려진다. layout library는 자기 사각형에 대해 이 한계를 지킨다. header는 card를 짧게 그리므로, workbench는 각 operation(split, close, insert, move, balance, arrange, 경계 drag, group 변경)을 오늘의 drop 미리보기처럼 먼저 grid와 group tree의 복사본에 적용하고, 그 operation이 바꾸는 content card가 어느 축에서 최소 크기보다 작게 그려지면 그 operation을 거부한다. window 크기 변경이 이미 작게 남긴 card는 그 card를 바꾸지 않는 operation을 거부하지 않는다. 사각형이 바뀌는 node만 판정한다. 그려진 사각형이 그대로인 box는 그 안의 card가 바뀌어도 판정하지 않으므로, window 크기 변경이 최소 아래로 남긴 그 안의 card는 아무것도 거부하지 않는다. 거부가 밝히는 가장 깊은 node는 box 안의 node를 box보다 먼저 검사하는 tree의 깊이 우선 순회에서 최소 아래인 첫 node다. box는 그 안의 어떤 node도 최소 아래가 아닐 때만 밝혀지고, 서로를 담지 않는 node 가운데서는 순회의 첫 node가 밝혀진다. card의 위쪽 안에 그려지는 head는 그것이 가진 크기와 필요한 크기에서 뺀다. 밝혀진 node는 사람이 크기를 바꿀 수 있는 원인이며, 순회는 한 결과에 node 하나를 밝힌다. drop 미리보기와 drop 놓기는 같은 검사를 쓰므로, 검사가 거부하는 위치는 미리보기를 보이지 않고 놓아도 아무것도 바꾸지 않는다. 경계 drag는 library의 drag이며 모든 group을 가로질러 line 전체를 옮긴다. line 옆의 모든 content card가 적어도 최소 크기로 그려지는 마지막 위치에서 멈춘다. operation이 아닌 변경, 곧 window 크기 변경, `gap`, `size`, 글자 크기의 변경은 R5가 말하듯 grid의 비율을 다시 표현하고 아무것도 거부하지 않는다. 그때 card는 공간이 돌아올 때까지 최소보다 작게 그려진다.

workbench는 `minWidth`를 활성 tab의 grab 너비(`tab-grab-w`)를 메뉴 단계에서 머리가 지키는 가장 작은 너비로 정한다. 그 너비는 테두리 두 개, 머리 padding 두 개(`card-head-pad`), 머리의 lead, 머리 gap 두 개(`card-head-gap`), ⋯ 버튼(`card-button`), `tab-grab-w`의 합이다. lead는 tab 앞에 있는 요소인 accent dot(components spec의 `cardHeadDot`, 단계 `u-3`), 그 뒤의 머리 gap, 앞쪽 ham 버튼(`card-button`)이다. 머리의 fold와 tab strip의 공간도 같은 lead를 빼므로, 최소 너비의 머리도 활성 tab을 지킨다. 테두리는 선언된 theme들의 card 테두리 가운데 가장 넓은 값이므로 모든 theme에서 최소가 성립한다. `seam`이 선이면 card에 테두리가 없으므로 합은 상한이다. `packages/workbench/head-fit.js`의 `minimumCardWidth`가 `workbench.json`에서 이 값을 계산한다. 높이 최소 `minHeight`는 library 기본값 96포인트다. 유도는 가로 머리 장식에서 나오므로 높이에는 적용하지 않는다. group header가 필요로 하는 너비는 `minWidth`보다 작다: border를 포함한 head padding 둘, 보일 때의 activity icon과 그 gap, 이름의 grab 너비, head gap 하나와 ⋯ 버튼이며, choices와 tool은 자리가 모자라면 ⋯로 접힌다([소유된 그룹](#소유된-그룹)). group card는 자기가 가진 각 content card 이상으로 넓으므로, content card의 검사가 operation이 바꾸는 모든 group card의 header를 지킨다; `docs/spec/cases/layout/head.json`의 shared case가 `minWidth`에서의 group header fold를 모든 host에서 정한다.

plane의 최소 크기는 같은 몫(equal share)에서 따라온다. 같은 몫의 card는 축마다 (plane - corridor) / count로 그려지며, 여기서 count는 그 축에서 card 위의 cut들이 가진 kid 수의 곱이다. 그래서 tree가 필요로 하는 plane은 card들 중 count x 최소 크기의 최대에, 각 corridor를 그것을 담는 cut의 count와 곱한 값을 더한 것이다. group card의 frame corridor와 그 member 사이의 corridor는 옆의 형제 group마다 같은 몫으로 반복된다: 두 group card가 나란하면 둘을 두 번 센다. plane의 왼쪽과 오른쪽 끝에 놓인 두 group card는 바깥 corridor를 그 plane에서 빼고, window plane은 보이는 window sidebar와 그 gap, stage padding을 뺀 window이다. 예는 두 card와 세 card를 담은 group card 두 개가 한 행에 있고 최소 크기 126 point, gap 12 point인 경우다: plane은 6 x 126 + 9 x 12 = 864 point가 필요하고(group 사이 corridor 12, frame corridor 2 x 2 x 12, 안쪽 corridor 2 x 2 x 12), 190 point인 window sidebar 두 개 옆의 window는 864 + 2 x 190 + 3 x 12 + 2 x 1 = 1282 point가 필요하다.

## 크기 규칙

space의 layout을 바꾸는 모든 operation은 slicing tree에 대한 규칙 하나를 따른다. 그것은 두 primitive REMOVE와 ADD, 곧 layout library의 `withdraw`와 `insert`([add and remove](../../packages/soksak/docs/layout.ko.md#add-and-remove))의 조합이며, 모든 규칙은 저장된 tree의 fraction으로 일한다([cuts](../../packages/soksak/docs/layout.ko.md#cuts)). level은 tree의 cut이다. level의 kid는 level의 extent에서 그 level의 고정 비용을 뺀 것의 자기 fraction으로 그려진다. 고정 비용은 kid 사이의 corridor, 그 fixed card, 그 box의 head와 frame이며, workbench는 frame을 frames option `corridor`로, seam에서는 `none`으로 놓는다([그리는 사각형](#그리는-사각형)). fixed card, 곧 window sidebar는 point 단위의 크기를 유지하며 그 level의 비용이다. fixed card가 아닌 kid의 px 크기는 fraction을 받는 kid와 공간을 나누며 그 px 크기끼리 한 배율로 줄어들고, fraction을 받는 kid에게 최소 크기 하나를 남긴다. fraction을 받는 kid가 한 fraction을 가지면 level은 고르다. gap, head, 창의 변경은 모든 fraction을 유지하며, tree는 payer를 기록하지 않는다. 다른 나눔을 고르는 설정은 없다.

### 두 primitive

- REMOVE(X): X가 자기 level을 떠나고, 그 level의 fixed가 아닌 kid가 한 배율로 늘어 level을 채우므로 그 비율이 유지된다. kid 하나만 남은 level은 그 kid로 바뀌며, 그때 자기를 담은 level의 축을 따르는 cut인 kid는 그 level에 합쳐진다(canonical 병합). canonical 병합은 그려진 크기를 유지한다. 합쳐지는 모든 kid는 그려진 크기를 유지하고, px 크기를 유지하며 fixed card가 아닌 kid는 REMOVE의 배율이 그것을 줄이기 전에 그 그려진 크기로 쓰이며, fixed card는 비용으로 남는다. member 하나만 남은 group card는 operation이 commit될 때, 그 target이 정해진 뒤에 그 member로 바뀐다([닫기](#닫기)). root level의 마지막 content card는 제거되지 않는다.
- ADD(M, N, side). N은 card, box, 한 level의 이웃한 kid의 run, level, 또는 plane의 root이고 `a`는 side의 축이다.
  - 따라서: N을 담은 level이, 또는 N이 축 `a`의 level이고 side가 그 끝이면 N 자신이 축 `a`를 가지며, M은 N 옆 side 쪽에 들어간다. fraction을 받는 kid k개의 고른 level에서 M은 1/(k + 1)을 받고 모든 kid는 비율을 유지하므로 level은 고르게 남는다. 고르지 않은 level에서는 N만 지불한다. M은 N의 절반을 받고 다른 모든 kid는 fraction을 유지한다.
  - 가로질러: N은 N과 M을 side 쪽으로 담는 축 `a`의 새 level로 감싸지며, 각각 1/2이다.
- 거부: 사각형이 바뀌는 node가 head와 corridor를 고정 비용으로 한 재귀적 최소([최소 크기](#최소-크기)) 아래로 그려지면 operation은 거부되고 아무것도 바꾸지 않는다. 거부는 그런 node 가운데 가장 깊은 것을 그 content의 크기로 `card <id> would be <w>x<h>, below its minimum <w>x<h>`로 밝힌다([최소 크기](#최소-크기)의 규칙). 모든 operation이 이렇게 판정된다. split, group, ADD, move, exchange, close, dissolve, balance는 그런 결과를 거부하고, boundary move는 어떤 node도 최소 아래가 아닌 마지막 위치에서 멈춘다. 또 어떤 크기도 그 아래로 떨어지지 않는 최소 크기 0에서는 split이 넓이 없이 남길 card를 `card <id> would be <w>x<h> and have no area`로 밝힌다. group card의 생성은 box와 그 head를 포함하는 library의 operation 하나이며, 그 그려진 결과로 한 번 판정된다.

### 모든 operation은 조합이다

| Operation | 정의 |
| --- | --- |
| split 버튼, card X의 `core.layout.open {side}` | ADD(new, X, side) |
| card X의 side 쪽 group split 버튼, `core.group.create` | group card가 X의 자리와 fraction을 받고, 그 plane은 ADD(new, X, side)다 |
| card X의 side zone에 drop | ADD(moving, X, side) |
| 한 level의 kid i와 i + 1 사이 line 조각에 drop | ADD(moving, kid i, i + 1 쪽 side) |
| 한 level의 이웃한 kid 범위에 drop | ADD(moving, run, side) |
| plane 또는 group card의 plane의 가장자리에 drop | ADD(moving, 그 plane의 root, side) |
| group header 또는 group card의 tab에 drop | ADD(moving, group card의 plane의 root, right) |
| card X의 가운데 또는 tab strip에 tab | tab이 strip의 index에서, 가운데에서는 끝에서 X에 합류한다. tab 없이 남은 원래 card는 REMOVE된다 |
| content card X의 tab strip에 content card | card의 모든 tab이 그 순서대로 그 index에서 X에 합류한다. card는 REMOVE된다 |
| content card X의 가운데에 content card 또는 group card | 두 node가 layout library의 `exchange`로 자리를 바꾸고, 각 자리는 크기를 유지한다 |
| card, tab 하나인 card의 tab, group card의 close | REMOVE |
| tab 하나인 card의 tab, card, group card의 move | REMOVE(moving) 다음 target의 ADD, 변경 하나로 commit된다 |
| balance | 모든 level이 고르게 된다 |
| boundary drag | boundary 옆의 두 fraction만 바꾼다 |
| fullscreen | fullscreen인 card나 group card는 layout 변경을 거부한다. tab drag는 먼저 배치를 되돌린다 |

### target 찾기

- hit 영역은 현재 layout에 그려지고, 결과는 REMOVE(moving) 뒤의 tree에서 계산된다.
- 점의 사슬은 그리는 사각형이 점을 담는 저장된 tree의 node이며, root에서 가장 안쪽 card까지 각 box의 inner node를 거친다. cut 안에서 사슬은 cut의 축 위 점의 좌표를 담는 kid로 이어지며, 이웃한 두 kid는 그리는 사각형 사이 corridor의 가운데에서 cut을 나누므로, corridor나 frame에 있는 점도 card까지의 사슬을 가진다. side의 side stack은 사슬의 가장 안쪽 node와, 그 위에서 그 side 쪽으로 같은 화면 line에서 끝나는 각 node다. 곧 node의 box, 그 side 쪽 kid가 아래 node인 cut, 그 side의 축을 가로지르는 cut이다. side stack의 line은 가장 바깥 node의 가장자리이므로, line의 각 조각은 그 위에서 끝나는 level에 속하고, level을 넘어 이어지는 line은 각각 target을 가진 별개의 조각이다.
- side stack의 각 node는 window sidebar와 그것을 담은 cut을 빼고 그 side의 target이다. window sidebar를 담은 root cut은 plane의 content, 곧 window sidebar가 아닌 그 kid로서 target이다. 결과가 같은 target은 한 띠다.
- side의 띠는 gap과 관계없이 그 line 안쪽에 가장 바깥 node부터 각각 `drop-band` point 폭으로 선다(`workbench.json` chrome metric의 `drop-band`, 5, [배치 값](settings.ko.md#배치-값)). side가 가진 거리는 그 line에서 가장 안쪽 card의 그리는 사각형 가운데까지의 거리에서 `drop-band-margin`(3)을 뺀 것이며 적어도 1 point다. 그 거리가 side의 띠를 담지 못하면 그 side의 모든 띠가 한 비율로 그 거리를 띠 수로 나눈 폭으로 좁아지므로, 띠는 가운데 앞에서 끝나고 모든 띠와 가운데에 도달할 수 있다(I4). 위 line에서의 거리는 line과 점 사이의 tab strip과 group header를 빼며, 그것은 각각 자기 target이다.
- 점의 side는 점의 거리를 그 side가 가진 거리로 나눈 값이 가장 작은 side다. 고정된 띠 폭으로는 최소 크기의 card에서 모든 side에 도달할 수 없기 때문이다. 점의 거리가 그 side의 띠 폭 합보다 작거나, 점이 어느 content card에도 없고 group header 위에도 없으면 점은 그 side의 띠에 있다. 띠는 거리를 띠 폭으로 나눈 index의 띠이며 가장 바깥이 처음이고, 그 target은 ADD(moving, node, side)다.
- 띠에 없는 content card의 tab strip 위의 점은 점의 index에서의 그 card의 tab strip이다. index는 움직이는 tab을 뺀 그 card의 tab 가운데 그 가운데가 점 앞에 있는 tab의 수다. group card는 tab이 아닌 card를 담으므로 tab strip은 group card의 target이 아니다. 끌리는 group card에게 tab strip은 그 card 본문의 일부이므로, 그 위의 점은 그 card의 띠와 본문으로 정해지고 drop은 거부되지 않는다. group card의 header 위의 점은 side stack이 그 box에서 시작하는 그 group card의 왼쪽이나 오른쪽 side의 띠에 있고, 그렇지 않으면 ADD(moving, group card의 plane의 root, right)다. 띠에 없는 content card 본문의 점은 본문의 가장자리 몫 0.25로 정한다. 가운데에서는 card의 가운데이고, 바깥 4분의 1에서는 가장 가까운 side의 ADD(moving, card, side)다.
- run은 drag가 line에 들어온 점과 현재 점으로 고른다. drag가 line에 들어온 띠의 node가 그 anchor이며, drag가 그 line의 그 띠에 머무는 동안, node가 side의 축을 가로지르는 anchor의 cut의 다른 kid인 띠는 둘 사이 kid의 run, 곧 ADD(moving, run, side)다.
- <a id="빈-slot"></a>card나 group card의 box인 움직이는 node M의 빈 slot은 REMOVE(M)이 비우는 자리다. 곧 저장된 tree에서 M을 담은 cut C, C의 kid 가운데 M의 index i, M의 share다. target은 어느 side s든 ADD(M, s)이거나, M에 대한 `centre`이거나, K가 index i − 1의 C의 kid이고 s가 index i 쪽 C의 축의 side(x-cut의 `right`, y-cut의 `bottom`)인 ADD(K, s)이거나, K가 index i + 1의 kid이고 s가 index i − 1 쪽 side(`left`, `top`)일 때 빈 slot을 가리킨다. K는 그 식별자로, cut이면 그 member의 식별자로 가리킨다. 빈 slot에 대한 drop은 REMOVE(M)의 역이다. M은 그 share로 index i에 남고 모든 kid는 그 share를 유지하므로, 결과는 현재 layout과 같고 drop은 변경이 없으며 그 preview는 M의 그려진 사각형이다. cut이 없는 M, 곧 plane의 root에는 kid의 빈 slot이 없고 자기 target만 있다. cut이나 run의 kid 가운데 M을 나열하는 target은 REMOVE(M) 뒤에 남는 kid를 가리킨다.
- pointer가 끌리는 card 위에 있다는 이유로 제외되는 target은 없다. drop은 그 결과가 현재 layout과 같을 때 정확히 변경이 없다(I6).
- window sidebar 위의 점이나 어느 card나 box에도 없는 점은 target이 없다.

### 불변식

규칙은 생성된 layout, 모든 anchor, 모든 점에서 다음 불변식을 지킨다.

- I1 tiling: card가 빈틈이나 겹침 없이 plane을 덮는다.
- I2 최소: 바뀐 node가 재귀적 최소 아래에 있지 않다. 그렇지 않으면 operation은 거부되고 그 node를 밝힌다.
- I3 모든 anchor와 점에서 preview는 결과와 같다.
- I4 도달성: 현재 tree의 모든 (node, side), 모든 빈 slot, 모든 가운데, 모든 strip index는 같은 결과를 합친 뒤 그것을 고르는 anchor와 점을 가진다.
- I5 move는 모든 tab과 surface를 유지한다.
- I6 drop은 그 결과가 현재 layout과 같을 때 정확히 변경이 없다.
- I7 비율: ADD와 REMOVE는 그것이 넣거나, 빼거나, 고르지 않은 level에서 절반으로 나누지 않는 모든 kid의 fraction 비율을 유지한다. 고른 level은 그 안의 ADD나 REMOVE 뒤에도 고르게 남는다.
- I8 국소성: canonical 병합 뒤 원래 level과 target level의 subtree 밖의 사각형은 바뀌지 않는다.
- I9 command는 그것이 돌려준 identifier로 idempotent하다.
- I10 역: 방금 더한 node의 REMOVE는 고른 level의 fraction을 되돌리고, 옮긴 node를 그 빈 slot에 놓는 drop은 변경이 없다.

I1과 I2는 그려진 사각형으로, I7과 I10은 저장된 tree의 fraction으로 판정한다. layout library는 `docs/spec/cases/layout/invariants.json`의 생성된 layout에서 TypeScript와 Go로 I1, I2, I7, I8, I10을 검사한다. I3, I4, I5, I6, I9는 workbench에 관한 것이다.

## Leader

content card나 group card를 담는 각 level은 leader를 정확히 하나 가진다. leader는 그 member 하나이며 content card 또는 group card다. window sidebar는 leader가 되지 않으므로, 오늘 마지막 content card를 닫으면 남는 것처럼 window sidebar만 담은 root level은 leader가 없고 `leader: null`을 저장한다. 나중의 변경이 그 안에 넣는 첫 card가 그 leader가 된다.

- 새 group card는 `core.group.create`가 묶는 card를 leader로 삼으며, 그 옆의 새 card가 아니다. 새 space는 root level에서 reading order로 window sidebar가 아닌 첫 card를 leader로 삼는다.
- `core.group.create`가 level의 leader를 묶으면 새 group card가 그 card의 자리를 받으므로 그 level의 leader mark도 받는다.
- `core.group.leader {card}`는 `card`를 자기 level의 leader로 만든다. 다른 level은 바꾸지 않는다.
- level의 leader가 close나 다른 level로의 move로 level을 떠나면, reading order로 window sidebar가 아닌 남은 첫 member가 leader가 된다.
- group card를 풀 때 group card가 자기를 담은 level의 leader였으면 그 member의 leader가 그 level의 leader가 되고, 그렇지 않으면 그 level이 leader를 유지한다.
- group card는 자기 level의 leader이면서 자기 member 하나가 그 member들의 leader일 수 있다. 두 mark는 서로 독립이다.

leader는 mark다. command, focus, 그리는 순서를 바꾸지 않는다. `core.layout`과 `core.grid`는 모든 level에서 leader를 보고하며, member가 둘 이상인 level에서는 leader의 header가 card header의 기존 수단, 곧 header 버튼의 눌린 상태로 그것을 보인다([header](#header)).

## Header

header의 버튼은 그 header의 상자에 동작한다. content card header에서는 그 card, group header에서는 그 group card의 사각형이다.

| Header | Element | Command | 효과 |
| --- | --- | --- | --- |
| content card | `core.card.add` | `core.card.menu {card, menu: "add"}` | 지금처럼 card에 tab을 더한다 |
| content card | `core.card.split-x`, `core.card.split-y` | `core.card.menu {card, menu}` | 지금처럼 card 옆에 새 content card를 그 group 안에 둔다 |
| content card | `core.card.group-x`, `core.card.group-y` | `core.card.menu {card, menu}` | 새 card의 plugin menu를 연다. 그 item은 `group-x`이면 `side` `right`, `group-y`이면 `bottom`으로 `core.group.create {card, side, plugin, request}`를 실행해, card를 그 쪽으로 새 group의 member 둘로 나눈다 |
| content card | `core.card.leader` | `core.group.leader {card}` | card를 그 level의 leader로 만든다 |
| group card | `core.group.split-x`, `core.group.split-y` | `core.card.menu {card: <group>, menu}` | group card 사각형 옆에 새 content card를 그 group card를 담은 level에 둔다 |
| group card | `core.group.group-x`, `core.group.group-y` | `core.card.menu {card: <group>, menu}` | 새 card의 plugin menu를 연다. 그 item은 `group-x`이면 `side` `right`, `group-y`이면 `bottom`으로 `core.group.create {card: <group>, side, plugin, request}`를 실행해, group card의 사각형을 그 쪽으로 새 group의 member 둘로 나눈다 |
| group card | `core.card.leader` | `core.group.leader {card: <group>}` | group card를 그 level의 leader로 만든다 |
| group card | `core.group.fullscreen` | `core.card.fullscreen {card: <group>}` | group card를 작업 영역 전체에 보이거나 배치를 되돌린다 |
| group card | `core.group.close` | `core.group.menu {group}` | group의 닫기 menu를 연다 |

- split은 group을 만들지 않는다. content card의 split은 새 card를 그 card를 담은 group에 넣고, group card의 split은 그 group card를 담은 level에 넣는다.
- header는 결과와 방향으로 이름 지은 분할 버튼 넷을 가진다: split 버튼 좌우로 분할(`split-x`)와 상하로 분할(`split-y`)는 새 card를 그 상자를 담은 level에서 상자 옆에 두고, group split 버튼 그룹으로 좌우 분할(`group-x`)과 그룹으로 상하 분할(`group-y`)은 상자를 새 group의 member 둘로 나누며 새 card는 `right` 또는 `bottom` 쪽에 선다. 각 icon은 그 방향을 보인다: split 버튼의 icon은 세로선이나 가로선으로 잘린 상자를, group split 버튼은 같은 icon을 같은 쪽으로, 두 버튼을 함께 두른 틀 하나 안에 그린다. split 버튼이 그 split이 성공할 동안 켜지듯, group split 버튼은 그 상자의 그 쪽 `core.group.create`가 성공할 동안 켜지고 아니면 꺼진다. 상자의 크기 때문에 숨는 버튼은 없다. `core.card.menu`는 그 버튼의 누르기이므로, 비활성 버튼의 menu는 `card <id> cannot <menu>`로 거절되고 아무것도 열지 않는다. `core.card.menu`는 `add`, `split-x`, `split-y` 옆에 menu `group-x`와 `group-y`를 받고, 모든 menu의 item은 add menu의 plugin이다.
- group header는 add 버튼을 가지지 않는다: add 버튼 `+`는 어디에 서든 그것을 담은 card에 tab을 더하고, group card는 tab을 담지 않는다. group에 card를 더하는 것은 그 member 하나의 split이며, 그것이 새 card를 group에 넣고, group card는 그 split 버튼으로 그 사각형 옆에 나뉜다. `core.card.menu {card: <group>, menu: "add"}`는 `card <id> is a group; a group header has no add menu`로 거부된다.
- `core.card.leader`는 member가 둘 이상인 level의 모든 member header에 보인다. leader에서는 눌려(`aria-pressed` true) leader mark가 되고, 다른 member에서는 눌리지 않는다. member가 하나인 level은 보이지 않는다. 이것은 기존 card header 디자인의 head 버튼이다. leader가 아닌 member에서는 card tool의 header fit을 따르므로, tool에 너무 좁은 header는 그것을 tool menu(`core.card.tools`)에 담는다. leader에서는 header가 전체 화면 toggle을 남기는 동안 mark가 header에 남는다: tool이 맞지 않으면 전체 화면 toggle을 뺀 다른 tool이 tool menu로 옮겨 가고 mark는 전체 화면 toggle과 menu button 앞에 서며([card tool](example-model.ko.md#카드-도구)), header fit은 mark를 그것들과 함께 세고, tool menu는 mark를 담지 않는다. 탭에 남은 자리가 `tab-min-w`보다 좁으면 mark와 전체 화면 toggle은 탭보다 먼저 tool menu로 접히고([카드 탭](example-model.ko.md#카드-탭)), menu는 mark를 눌린 항목으로 담는다.
- group header는 기존 디자인의 card header다([card layout](example-model.ko.md)). head 높이 `head-h`(28 point, `docs/design/settings-projects-plugins.html`의 `.card-h` 디자인 높이), head 버튼, 그 icon, card header의 theme을 쓴다. tab strip 자리에 group 이름(`core.group.name`)을 보이고, 이름은 content card의 첫 tab이 서는 그 자리의 시작에 서고 그 글자는 그 tab의 제목처럼 tab의 padding `tab-pad-x`만큼 들어가며 자리가 좁으면 줄임표로 잘린다. head 버튼은 content card의 head 버튼 자리에 선다. `core.card.split-x`, `core.card.split-y`의 icon을 쓰는 `core.group.split-x`, `core.group.split-y`, `core.card.group-x`, `core.card.group-y`의 icon을 쓰는 `core.group.group-x`, `core.group.group-y`, 이어서 `core.card.leader`, `core.card.fullscreen`의 icon을 쓰는 `core.group.fullscreen`, 그리고 `core.card.close`의 icon을 쓰는 `core.group.close`다. group split 버튼, 곧 `core.card.group-x`, `core.card.group-y`와 group header의 그 버튼은 그 쪽의 split icon `card-split-x`나 `card-split-y`를 split 버튼의 크기로 그리고, 둥근 틀 하나가 tool row에서 두 group split 버튼을 함께 두른다. 틀은 `edge` 색의 굵기 `bw` 테두리이고, 반지름은 `card-group-frame-radius`, 틀과 버튼 사이의 padding은 `card-group-frame-pad`이며, 둘 다 `workbench.json`의 `chrome` metric이다. tool row와 틀은 버튼을 한 선에 가운데 맞추므로, 틀 안의 버튼은 다른 head 버튼의 가운데 선에 선다. 틀은 header 띠 안에 서고 그 테두리와 padding을 tool row의 너비에 더하며, header fit이 그것을 센다. 버튼, 그 icon, head 높이는 다른 head 버튼과 같다. group card가 더하는 icon은 leader mark의 icon(`card-leader`)뿐이며, 다른 card head icon과 함께 `workbench.json`의 icon에 선언된다. header는 card head의 header fit([카드 탭](example-model.ko.md#카드-탭), 공유 case `spec/cases/layout/head.json`)으로 접히며, 그 이름이 tab 하나의 자리에 서고 앞선 버튼은 없다: 버튼이 들어가지 않으면 header는 fullscreen toggle, leader의 leader mark와 tool menu 버튼 `core.card.tools`를 지키고, tool menu `core.card.tools {card: <group>}`가 다른 버튼을 그 순서로 담아 각각을 그 버튼처럼 실행한다. level은 `core.layout`과 `core.grid`에 보고되고 그려지지 않는다.
- `core.group.name`을 double-click하면 `core.rename.begin {kind: "group", id}`를 실행하고, 이름 입력 칸(`core.rename.input`)은 `core.group.rename`을 실행하는 `core.rename.commit`으로 확정한다. `core.rename.begin`은 `project`와 `space` 옆에 kind `group`을 받는다.
- group header의 이름 입력 칸은 project나 space tab의 이름 입력 칸이다: 같은 element이며, 높이 `bar-tab-root-h`, padding `bar-tab-root-pad`, radius `r-2`인 focus 색 `bw` 너비의 outline, 배경 `bg`, 그리고 focus 색을 `rename-selection-mix`만큼 `bg`에 섞은 선택 색을 light와 dark에서 쓰고, 칸이 열릴 때 글자가 크기를 지키도록 이름의 글자 크기 `text-small`을 쓴다. 칸은 이름의 자리를 차지한다: 그 글자가 이름의 글자가 시작한 곳에서 시작하므로, 칸은 이름의 시작보다 `bw`와 `bar-tab-root-pad`의 합에서 `tab-pad-x`를 뺀 만큼 앞에서 시작하고 이름이 끝난 곳에서 끝나며, header의 선 위 가운데에 서고 header의 높이는 `head-h`로 남는다.
- group의 닫기 menu는 picker이며, item은 `core.card.close {card: <group>}`을 실행하는 그룹 닫기와 `core.group.dissolve {group}`을 실행하는 그룹 풀기다. 소유된 group은 소유자 tab을 닫는 그룹 닫기만 둔다([소유된 그룹](#소유된-그룹)). 그 item은 `core.picker.item` 항목이며, `core.picker`는 card의 add menu를 보고하듯 제목 `그룹 메뉴`와 그 item으로 열린 menu를 보고한다. `core.picker`는 menu의 card를 이름하지 않는다. item의 member `group`은 grouped menu의 item의 card를 이름하고, 닫기 menu의 group card는 그 menu를 연 `core.group.menu`의 parameter `group`이며 layer는 그 닫기 button 아래에 선다. add menu의 card가 그 `core.card.menu`의 parameter인 것과 같다.
- 닫기 menu의 어느 item도 icon을 그리지 않으며, `core.picker`는 각 item의 `icon`을 false로 보고한다. card나 group card가 fullscreen인 동안 `core.group.menu`는 `core.card.menu`의 거부 `card <group>: the layout does not change while card <fullscreen card> is fullscreen; restore the arrangement first`로 거부되며 menu를 열지 않는다. `docs/spec/cases/group-close-menu.json`이 item과 거부를 밝히고, `packages/workbench/group-cards.js`, `packages/workbench-mygo/src/group_cards.go`, `packages/workbench-gpuikit/src/card_commands.rs`가 그 case를 실행한다. 결정과 이유:
  - card head의 menu 규칙은 tool의 item에 그 tool의 icon을 준다([카드 도구](example-model.ko.md#카드-도구)). 두 item은 group header의 닫기 button 하나의 동작이며, 그 button은 icon `card-close`를 그리고, dissolve를 나타내는 head tool은 없으므로 set의 어떤 icon도 그것을 이름하지 않는다. 그룹 닫기에만 icon을 주면 menu를 연 button의 icon을 반복하고, 그룹 풀기의 `card-split-x`는 dissolve가 아닌 분할을 보인다.
  - fullscreen인 card나 group card는 모든 layout 변경을 거부한다([모든 operation은 조합이다](#모든-operation은-조합이다)). card나 group card의 닫기와 dissolve가 똑같이 거부되며, group header의 닫기 button은 card head의 닫기 tool처럼 layout tool의 이유와 함께 비활성이다([카드 전체 화면](example-model.ko.md#카드-전체-화면)). 모든 item이 실패하는 menu는 window가 거부하는 동작을 보이므로, 그 menu를 여는 command는 `core.card.menu`처럼 menu가 열리기 전에 거부된다.

## Command

각 command는 그 변경을 보이는 배치 뒤에 답한다. `core.group.create`, `core.group.dissolve`, `core.group.rename`, `core.group.leader`, `core.group.menu`, `core.card.move`와 `core.card.get`은 활성이 아닌 space나 창의 어느 space에도 없는 card나 group card에 대해 [layout에 대한 동작](cli.ko.md#레이아웃에-동작하기)의 문구로 실패한다. card 도구의 card command는 보이는 space의 plane에 없는 card에 대해 `no card <id>`로 답한다([card 도구](example-model.ko.md#카드-도구)). card나 group card가 전체 화면인 동안의 layout 변경은 전체 화면 group card 안에서도 밖에서도 `card <id>: the layout does not change while card <shown> is fullscreen; restore the arrangement first`로 실패한다. 거부된 command는 아무것도 바꾸지 않는다. 오류 문구의 크기는 가장 가까운 point로 반올림한 정수 point의 그리는 크기이며 `<w>x<h>`로 쓴다.

### Group card의 사각형

group card `G`는 tree의 box이므로 layout library의 operation은 card에 하듯 그것에 동작한다([모델](../../packages/soksak/docs/layout.ko.md#모델)).

- `G`의 member는 그 box 안에서 자기 share를 유지하므로, `G`의 사각형이 바뀌면 member는 비율대로 새 사각형에 놓이고 `G` 밖의 어떤 card도 움직이지 않는다.
- `G`의 사각형을 `side` 쪽으로 나누는 것은 box를 card로 하는 library의 split(R4)이다. box와 새 card가 box의 사각형을 `side` 축의 가운데에서 나누고, 새 card가 `side` 쪽 절반을 받는다. kid가 같은 fraction을 받는 cut을 따라서는 같은 kid 하나가 더해진다([splitting](#splitting)). split은 box 옆으로의 새 card의 `insert`이므로 box 안의 tree가 유지된다.
- `G`의 close는 그 box를 그 cut에서 꺼낸다. `G`의 move는 그 box를 withdraw하고 member를 담은 채 target 옆에 insert한다.

| Command | Parameter | 결과 | 규칙 |
| --- | --- | --- | --- |
| `core.group.create` | `{card, side, plugin, params?, request?}` | `{group, card, tab}` | content card 또는 group card인 `card`를 새 content card와 묶는다. 새 card는 `card`를 `side`(`left`, `right`, `top`, `bottom`) 쪽으로 나눈 것에서 오며, content card는 library의 split(`splitToward`), group card는 사각형의 split이고, `plugin`의 tab을 `params`로 담는다. 새 group card는 다음 card 식별자를, 새 card는 그 다음 식별자를 받고, 이름 `그룹 <n>`을 받는다. `n`은 space의 어떤 group도 이름 `그룹 <n>`으로 갖지 않는 가장 작은 양의 정수다. group card는 그 level에서 `card`의 자리와 leader mark를 받고, member `card`와 새 card를 가지며 `card`가 그 leader다. 결과는 group card, 새 card, 그 tab을 가리키고, focus는 새 card로 옮긴다 |
| `core.group.dissolve` | `{group}` | `{dissolved: true}` | group card를 그것을 담은 level에서 그 member로 바꾼다. 그 box는 layout library의 `unwrap`으로 자리를 inner node에 내주므로, 모든 card는 그려진 너비를 유지하고 group 첫 row의 card는 group이 내놓은 header만큼 길게 그려진다. dissolve의 leader 규칙이 적용된다 |
| `core.group.rename` | `{group, name}` | `{group, name}` | group의 이름을 양끝 공백을 지운 `name`으로 정한다 |
| `core.group.leader` | `{card}` | `{card, group}` | content card 또는 group card인 `card`를 그 level의 leader로 만든다. header의 leader 버튼은 그 header의 card로 이것을 실행한다. `group`은 `card`를 담은 group card의 식별자이며, root level에서는 `null`이다 |
| `core.group.menu` | `{group}` | `null` | group의 닫기 menu를 열고, 열려 있으면 닫는다 |
| `core.card.move` | `{card, target, side, index?}` | `{card, target, side}`, exchange는 `{card}`, strip 합류는 `{card: <target>}`([정한 target](#idempotency)) | drop이 하듯 content card 또는 group card인 `card`를 `target`의 `side`(`left`, `right`, `top`, `bottom`) 옆, `target`의 level로 옮기거나, `side`가 `centre`이고 `target`이 group이면 그 group 안, 그 사각형의 오른쪽 가장자리로 옮긴다. `side`가 `centre`이고 `target`이 content card이면 `card`와 `target`은 layout library의 `exchange`로 자리를 바꾸고, 각 자리는 그 크기와 그 level의 leader 표시를 유지한다. 다시 적용한 exchange는 둘을 되바꾼다([정한 target](#idempotency)). `side`가 `strip`이고 `card`와 `target`이 content card이면 `card`의 모든 tab이 그 순서대로 `index`에서 `target`에 합류하고 `card`는 닫힌다. `index`는 0부터 `target`의 tab 수까지의 정수이며 `strip`에만 주어진다. move는 card 또는 member를 담은 group card의 box의 `withdraw`와, `target` 옆 또는 `centre`이면 group `target`의 member 옆 `right` 쪽으로의 `insert`다([add and remove](../../packages/soksak/docs/layout.ko.md#add-and-remove)). 그것이 떠나는 cut의 다른 kid가 비율에 따라 그 자리를 받는다. card는 식별자를 유지한다. level을 떠나는 card의 leader 규칙이 떠나는 level에 적용된다 |

grid의 모든 operation은 각 group card를 tree의 box 하나로 유지하므로, 어떤 operation도 group card를 사각형 하나가 아니게 남길 수 없다. content card의 split은 새 card를 그 card를 담은 group에 넣는데, split이 box 안의 card를 나누기 때문이다. content card를 최소보다 작게 그리는 operation은 거부된다.

거부는 각 command가 검사하는 순서로 다음과 같다.

| Command | 조건 | 문구 |
| --- | --- | --- |
| `core.group.create` | `card`가 window sidebar | `card <id> is a window sidebar; a group holds content cards and group cards` |
| `core.group.create` | `card`가 `side` 축에서 group이 더하는 frame과 corridor보다 넓지 않게 그려짐 | `card <id> cannot hold a group toward <side>: card <id> would be 0x<h>, below its minimum <mw>x<mh>`, `top`, `bottom` 쪽이면 `<w>x0` |
| `core.group.create` | content card가 최소보다 작게 그려짐 | `card <id> cannot hold a group toward <side>: card <c> would be <w>x<h>, below its minimum <mw>x<mh>`. `<c>`는 group이 최소보다 작게 그릴 가장 깊은 node이고 새 group card의 head 아래 content 크기로 나타나며, `<m>`은 최소 크기 |
| `core.group.create` | `request`가 1자보다 짧거나 128자보다 긴 문자열임. 문자열이 아닌 `request`는 params schema가 `invalid params for core.group.create`로 거부한다(`docs/spec/exposure.md#command-parameters`) | `core.group.create: request must be a string of 1 to 128 characters` |
| `core.group.create` | `plugin`이나 `params`가 거부됨 | 그 plugin이나 parameter에 대한 `core.card.split`의 문구([layout에 대한 동작](cli.ko.md#레이아웃에-동작하기)) |
| `core.group.dissolve`, `core.group.rename`, `core.group.menu` | `group`이 content card나 window sidebar | `card <id> is not a group` |
| `core.group.menu` | card나 group card가 fullscreen | `card <id>: the layout does not change while card <fullscreen card> is fullscreen; restore the arrangement first` |
| `core.group.rename` | 양끝 공백을 지운 이름이 1자 미만이거나 40자 초과 | `group name must be 1 to 40 characters: <name>`, `<name>`은 양끝 공백을 지운 이름 |
| `core.group.leader` | `card`가 window sidebar | `card <id> is a window sidebar and cannot lead a level` |
| `core.card.move` | `card`가 window sidebar | `card <id> is a window sidebar and does not move` |
| `core.card.move` | `target`이 window sidebar | `card <target> is a window sidebar; a card does not move beside it` |
| `core.card.move` | `target`이 `card` 안의 card | `card <id> cannot move into itself` |
| `core.card.move` | `side`가 `strip`이고 `card`가 group card | `card <id> is a group and holds no tabs` |
| `core.card.move` | `side`가 `strip`이고 `target`이 group card | `card <target> is a group and has no tab strip` |
| `core.card.move` | `side`가 `strip`이고 `index`가 0부터 `target`의 tab 수 밖 | `index <index> is outside the tabs of card <target>, 0 to <n>` |
| `core.card.move` | `strip` 아닌 `side`에 `index` | `index is given with side strip only` |
| `core.card.move` | `side`가 `centre`나 `strip`이고 `target`이 목록 | `card <id> moves to the <side> of one card, not of <targets>` |
| `core.card.move` | `side`가 `strip`이고 `index`가 없음 | `index is required with side strip` |
| `core.tab.move` | zone이 `centre`나 `strip`이고 `card`가 목록 | `tab <tab> moves to the <zone> of one card, not of <cards>` |
| `core.tab.move` | zone이 `strip`이고 `card`가 group card | `card <card> is a group and has no tab strip` |
| `core.tab.move` | zone이 `strip`이고 `index`가 없음 | `index is required with zone strip` |
| `core.tab.move` | `strip` 아닌 zone에 `index` | `index is given with zone strip only` |
| `core.tab.move` | zone이 `strip`이고 `index`가 0부터 `tab` 밖의 `card` tab 수 밖 | `index <index> is outside the tabs of card <card>, 0 to <n>` |
| `core.card.move` | layout이 move를 거부 | `card <id> cannot move to <side> of <target>` |
| 모든 operation | content card가 최소보다 작게 그려짐 | `card <id> cannot <operation>: card <c> would be <w>x<h>, below its minimum <mw>x<mh>` |

`<operation>`은 layout 거부 문구의 operation 문구다. 곧 `split toward <side>`, `close`, `move to <side> of <target>`이다. split과 group은 각각 layout library의 operation 하나이고, library는 그려진 결과를 한 번 판정한다. group은 library의 `group`이며, card 자리에 새 group card의 head를 가진 box를 놓고 그 안에 새 card를 더한다([add and remove](../../packages/soksak/docs/layout.ko.md#add-and-remove)). library의 거부는 operation이 최소보다 작게 그릴 가장 깊은 node를 content 크기로 가리키고, workbench는 operation 뒤에 그것을 `card <id> cannot split toward <side>: card <c> would be <w>x<h>, below its minimum <mw>x<mh>`로 두 workbench에서 같게 밝힌다. library가 어떤 최소에서도 거부하는 split, 곧 split이 더하는 corridor보다 좁게 그려진 card의 split은 `side` 축에서 절반에 남는 범위가 없는 card를 `card <id> cannot split toward <side>: card <id> would be 0x<h>, below its minimum <mw>x<mh>`(`left`, `right` 쪽)과 `<w>x0`(`top`, `bottom` 쪽)으로 밝힌다.

### Idempotency

같은 식별자로 같은 command를 두 번째 적용하면 같은 상태를 남기고 같은 결과를 돌려준다.

- `core.group.create {card, side, plugin, params}`는 `card`가 member가 정확히 `card`와 `N`인 group card `G`의 member이고, `N`이 `core.layout.open`의 규칙으로 `side` 쪽 `card`의 이웃이며, `N`이 `plugin`의 tab `T`를 `params`로 담으면 `{group: G, card: N, tab: T}`를 돌려주고 아무것도 바꾸지 않는다. `request`, 곧 한 요청의 식별자가 있으면 command는 대신 그 식별자로 멱등이다: space가 전에 답한 `request`의 반복은 첫 실행의 답을 돌려주고 아무것도 바꾸지 않으며, space가 답하지 않은 `request`는 위 규칙이 group을 찾는 곳에서도 command를 실행한다. workbench는 각 space의 요청의 답을 그 window가 열린 동안 지니며 어느 것도 저장하지 않는다. `core.card.menu`의 menu `group-x`와 `group-y`의 항목은 누를 때마다 새 `request`를 보내므로, 각 누름은 card를 한 번 묶고 두 번째 누름은 다시 묶는다.
- 이 창이 workbench 시작 뒤 푼 group card의 `core.group.dissolve {group}`은 `{dissolved: true}`로 답하고 아무것도 바꾸지 않는다. 창은 닫힌 tab을 기억하듯([layout에 대한 동작](cli.ko.md#레이아웃에-동작하기)) 자기가 푼 group card의 식별자를 기억한다. 이 실행에서 창이 풀지 않은 식별자는 tab의 반복 close처럼 재시작 뒤에도 layout에 없는 card의 문구로 실패한다. 식별자는 두 번 나오지 않으므로 그 식별자는 다른 card를 가리키지 않는다.
- 현재 이름으로의 `core.group.rename`, 현재 leader의 `core.group.leader`, 그리고 card가 이미 move가 두는 자리(`target`의 level의 member이며 `side` 쪽 그 이웃, 또는 `centre`이면 `target`의 member로서 그 사각형의 오른쪽 가장자리에서 위부터 아래까지 접하는 자리)에 있는 `core.card.move`, 그리고 `target`과 `side`가 `card`의 빈 slot([target 찾기](#target-찾기))을 가리키는 `core.card.move`는 layout을 부르지 않고 같은 결과를 돌려주므로 아무것도 바뀌지 않는다.
- move는 commit 뒤에 정한 target으로 답하므로, 답의 식별자로 되풀이하면 변경이 없다. `core.card.move`는 `{card, target, side}`로, `core.tab.move`는 `{tab, card, zone, index?}`로 답한다. side나 group card의 가운데로의 모든 move가 남기듯 commit 뒤 target 옆에 서는 card나 group card는 commit과 모든 수축 뒤의 그 [빈 slot](#target-찾기)으로 답한다. 곧 그것을 담은 cut에서 그 앞의 kid와 그쪽 side(x-cut의 `right`, y-cut의 `bottom`)이며, 그렇지 않으면 그 뒤의 kid와 `left`나 `top`이고, 각각 그 식별자나 cut의 member 식별자로 가리키며, 그런 kid가 없으면 card 자신과 `right`다. window sidebar는 move의 target이 아니므로 그런 kid가 아니다. `core.tab.move`는 가운데나 tab strip에서 card에 합류한 tab처럼 다른 tab과 card를 함께 쓰는 tab을 그 card와 zone `strip`, 그 tab list에서 tab의 index로 답하고, side로 옮긴 tab처럼 card의 유일한 tab을 그 card의 빈 slot으로 답한다. 첫 실행의 입력으로 되풀이하면 member로 수축한 group card처럼 commit이 끝낸 node를 가리킬 수 있으며, 경계에서 없는 card의 오류로 실패한다. content card의 가운데로의 move는 두 node를 exchange하고 두 번째 exchange는 되돌린다. 이는 toggle이며 되풀이가 찾을 결과 상태가 없으므로 idempotent하지 않고 `{card}`로 답하며, agent는 되풀이하기 전에 `core.layout`을 읽는다. `core.card.move`의 strip 합류는 `card`를 닫고 그 tab을 담은 card인 `{card: <target>}`로 답하며, 되풀이는 없는 `card`의 오류로 실패한다.
- `core.group.menu`는 `core.card.menu`가 card menu를 토글하듯 menu를 토글한다. `core.layout`은 바뀌지 않는다.

### Group card에 대한 card command

- `core.card.add-tab {card: <group>, plugin, params?}`는 tab을 담은 content card를 group 안, 그 사각형의 오른쪽 가장자리에 더한다. 곧 group의 member 옆 `right` 쪽으로의 layout library `insert`이므로 새 card가 group의 member가 되고 member의 tree가 유지되며([add and remove](../../packages/soksak/docs/layout.ko.md#add-and-remove)), content card와 같이 `{tab}`을 돌려준다.
- `core.layout.open {card: <group>, plugin, params?}`는 group 안의 content card 중에서 workbench order로 `plugin`과 `params`의 첫 tab을 고르고, 없으면 `core.card.add-tab`처럼 card를 더한다. `side`가 있으면 group card를 담은 level에서 그 사각형을 `side` 쪽으로 나눈다.
- 어떤 level의 card든 `core.layout.open {card, side, plugin, params?}`는 `side` 쪽 이웃을 `card`의 level의 member 중에서만 찾는다: 가장자리가 같은 line 위에 있고 같은 두 line에 걸친 다른 level의 card는 이웃이 아니므로, group의 마지막 card에서 group 가장자리 쪽으로의 open은 group 밖 card가 같은 tab을 가져도 그 card를 group 안에서 나눈다. `core.group.create`와 `side`를 가진 `core.layout.open`의 반복도 같은 규칙으로 card를 찾는다.
- `core.card.menu {card: <group>, menu}`는 group header의 split 또는 group split menu를 연다. content card의 menu가 content card에 실행하듯, 그 item은 group card에 `core.card.split`과 `core.group.create {card: <group>, side, plugin, request}`를 실행한다. group card의 menu `add`는 거부된다([header](#header)).
- `core.card.split {card: <group>, side, plugin}`은 사각형의 split으로 group card 사각형 옆에 새 content card를 둔다. 새 card는 group card를 담은 level의 member가 된다.
- `core.card.close {card: <group>}`은 group card를 그 안의 모든 card와 함께 닫는다. 그 box를 library의 close(R7)로 닫는다. `core.card.close`가 card 하나의 tab을 묻듯 수정된 각 tab을 먼저 묻고, 물은 모든 tab이 저장되거나 버려질 때까지 결과는 `closed: false`다.
- `core.card.focus {card: <group>}`은 workbench order로 group 안의 첫 content card에 focus를 둔다.
- `core.card.fullscreen {card: <group>}`은 group card를 그것이 space 전체인 것처럼 배치해 작업 영역 전체에 보인다. 그 box는 영역 크기의 plane의 root가 되어 space의 gap, 최소 크기, frame, head를 가지므로, 그 frame은 header를 맨 위에 두고 영역을 덮고 그 안의 cut의 각 kid는 [크기 규칙](#크기-규칙)이 말하듯 고정 비용을 뺀 extent의 자기 fraction으로 그려지며, 그 안의 각 content card와 group card는 [그리는 사각형](#그리는-사각형)이 space에 대해 말하듯 그것과 전체 화면 group card 사이에 있고 그 첫 row line에서 시작하는 group card의 header 아래에 자기 header와 함께 그려진다. 다른 모든 card는 전체 화면 content card처럼 빈 사각형으로 숨고, grid의 rule과 divider는 그려지지 않는다. grid는 바뀌지 않으며, group card의 두 번째 `core.card.fullscreen`은 배치를 되돌린다. group 안의 content card는 지금처럼 혼자 전체 화면이 된다. group card가 전체 화면인 동안 layout은 전체 화면 card의 규칙대로 group card 안에서도 밖에서도 바뀌지 않으며, 그 안 card의 focus는 전체 화면을 유지한다.
- `core.layout.balance`와 card 자동 정렬 command는 grid에 동작한다. `core.layout.balance`와 card 자동 정렬 command는 group이 있는 space에서도 없는 space에서도 slicing tree의 모든 cut의 모든 child에 같은 몫을 준다(layout library의 `even`, [cuts](../../packages/soksak/docs/layout.ko.md#cuts)). 각 group card는 자기 member의 tree를 담는 child 하나다. 그래서 tree의 apply가 준 weight를 초기화한다([배치 계획](cli.ko.md#배치-계획)). group card의 header와 frame은 그것을 담은 cut의 고정 비용이다. 각 child는 cut의 extent에서 그 비용과 corridor를 뺀 것의 자기 몫으로 그려지므로, `n`개 카드의 row는 어떤 순서의 split이 만들었든 `n`개의 같은 카드이고, group card는 그것을 담은 cut의 child 하나이며, group card의 content는 같은 몫의 다른 child의 크기로 그려진다. balance의 even 배치는 group이 없는 space에서 layout library의 `arrange("even")`를 실행하고, 그것은 `the layout cannot balance: no equal grid keeps every card at its minimum size`로 거부되며, 그것이 더하는 빈 card는 `lastCard` 다음 식별자를 받고 `lastCard`에 센다. 그래서 space의 card보다 위에서 끝난 식별자는 다시 나오지 않는다. group이 있는 space에서는 모든 card의 같은 grid가 group card의 사각형을 깨뜨리므로 `resize`처럼 `even`을 실행한다. content card를 최소 아래로 그릴 balance는 `the layout cannot balance: card <id> would be <w>x<h>, below its minimum <mw>x<mh>`로 거부되며 아무것도 바뀌지 않는다. divider의 gesture는 command를 실행한다: drag는 그 끝에서 끝난 위치로 `core.boundary.move`를, 화살표 key는 한 걸음 떨어진 위치로 그것을, double click, Enter, Space는 line을 이웃 line 사이 가운데에 두고 `{position}`으로 답하는 `core.boundary.center {axis, line}`를 실행한다. 두 command는 line을 그것이 만나는 line에 합치므로 두 line이 한 좌표에 서지 않으며, content card를 최소보다 작게 그릴 가운데 맞춤은 line을 그 자리에 둔다.

### Splitting

split은 새 card를 자기가 나누는 상자의 cut에 layout library의 `insert`처럼 더한다([add and remove](../../packages/soksak/docs/layout.ko.md#add-and-remove)): kid k개가 같은 fraction을 받는 cut을 따라서는 k + 1개의 kid가 각각 1/(k + 1)을 받으므로, 사람이 split한 card의 row는 고르게 남는다. fraction이 서로 다른 cut을 따라서는 새 card가 자기가 나누는 card의 fraction 절반을 받고 다른 kid는 모두 자기 fraction을 유지한다. 다른 나눔을 고르는 설정은 없다. split은 grid의 사각형이 아니라 그리는 사각형을 나눈다: 위쪽 절반이 header 아래에 서는 `top` 또는 `bottom` 쪽 split은, `bottom` 쪽 group split 버튼의 split은 언제나 그러한데, 새 line에서 자르고 그 line을 두 그리는 사각형이 header를 빼고 그것을 담은 group의 frame 안에서 같은 높이가 되는 곳에 놓으며, 그 line으로도 card가 최소보다 작게 그려질 때만 거부된다([최소 크기](#최소-크기)). `left` 또는 `right` 쪽 split과 위쪽 절반이 어떤 header 아래에도 서지 않는 split은 layout library처럼 나눈다. `side`가 있는 `core.layout.open`의 반복은 새 card를 `side` 쪽 이웃으로 찾으므로 그 idempotency가 유지된다.

### 닫기

group card는 member 하나를 담지 않는다. close, move, tab drop이 group card에 member 하나를 남기면, move의 target이 정해진 뒤 같은 변경에서 그 member가 그 group card를 담은 level에서 group card를 대신한다. 그 member는 group card의 자리와 leader mark를 받고 식별자를 유지하며, group card는 dissolve처럼 끝난다. group card의 box는 layout library의 `unwrap`으로 자리를 member에 내주고, 그것은 어떤 card도 작게 그리지 않으므로 이 대체는 거부되지 않는다. group card 안의 모든 card를 닫는 것은 group card의 close, 곧 `core.card.close {card: <group>}`다. grid의 마지막 card를 닫으려는 close는 layout의 마지막 card 규칙(layout library의 R7)을 따른다.

card나 group card의 box의 close는, 그 자체로든 move의 withdraw로든, layout library의 R7이 말하는 대로 그 node를 그 cut에서 꺼낸다. 같은 cut의 `fixed` 카드가 아닌 다른 kid가 한 인수로 그 share를 받으므로 그 비율이 유지된다. kid가 하나만 남은 cut은 그 kid로 바뀐다. 그래서 group 안의 card는 자기 level의 member에게 자리를 주고, root level의 card는 group을 키우지 않는다. group card는 그 card의 cut의 kid로서만 자라기 때문이다. 어느 것도 허용하지 않는 close는 그 원인과 함께 거부된다: `card <id> cannot <operation>: it is the last card of the layout`, 또는 `card <id> cannot <operation>: no kid of its cut can grow`.

## 이동과 drop

tab drag와 `core.tab.move`는 어느 level의 target이든 받고, drop은 크기 규칙의 [target 찾기](#target-찾기)로 정해진다. 그 target은 node를 side 쪽으로 하는 ADD, content card의 tab strip, 또는 그 가운데다. `core.tab.move {tab, card, zone, index?}`는 zone `strip`을 `index`와 함께 받는다. `index`는 tab이 떠난 뒤 `card`의 tab 목록에서의 자리이며 0부터 그 다른 tab의 수까지다. `core.tab.move {tab, card, zone}`과 `core.card.move {card, target, side}`는 ADD의 node를 `card`와 `target`으로 가리킨다. 곧 card나 box의 식별자, 또는 한 cut의 이웃한 kid가 담은 card와 box의 식별자 목록이며, layout library의 `insert`가 target을 받듯([add and remove](../../packages/soksak/docs/layout.ko.md#add-and-remove)) 그것이 cut의 모든 kid이면 그 cut을, 그렇지 않으면 그 run을 가리킨다. 그래서 drop은 group 없는 space의 card 사이처럼 group 안에서, 밖에서, 다른 group에서 모든 level의 모든 node의 모든 side를 포함한다.

- content card의 tab strip 위 tab의 drop은 tab을 점의 index에서 그 card로 옮기고, 그 가운데의 drop은 tab의 끝으로 옮긴다. 옮긴 tab은 그 card의 선택된 tab이다.
- ADD(node, side) 위 tab의 drop은 tab을 node 옆 side 쪽에 더한 새 card에 넣는다. card의 유일한 tab은 `move`로 그 card를 그리로 옮기고, card는 그 node의 level의 member가 된다.
- group card의 header 위 drop과, group `target`에 대한 `side` `centre`는 ADD(moving, group card의 plane의 root, right)다. 새 card나 옮긴 card는 `core.card.add-tab`이 두듯 group 안 그 사각형의 오른쪽 가장자리에 선다.

card의 유일한 tab은 지금처럼 그 card를 옮기며, card는 식별자를 유지한다. group card의 이름(`core.group.name`)을 누르고 끌면 group card를 옮긴다. 이름은 header의 control 밖을 채우는 button이다. drop은 tab처럼 결정되고, 놓으면 `core.card.move {card, target, side}`를 실행한다. content card 가운데의 drop은 group card와 그 card를 바꾸고, tab strip은 group card의 target이 아니다([target 찾기](#target-찾기)). 끌리는 node나 그 빈 자리를 가리키는 target은 빈 slot이며, pointer가 끌리는 card 위에 있다는 이유로 제외되는 target은 없다([target 찾기](#target-찾기)). 끄는 동안 `core.drag`는 그 drag를 `tab` `""`, `card`인 group card, 정해진 `target`, move가 group card에 주는 rectangle인 `preview`로 알린다. zone 없이 놓으면 아무것도 바꾸지 않고 오류를 보이지 않는다.

## Focus

focus ring은 어느 level의 content card 하나 위에 있고, keyboard는 [keyboard는 focus ring을 따른다](exposure.ko.md#키보드는-focus-ring을-따른다)가 말하듯 어느 group이 card를 담든 그것을 따른다. group card는 focus ring도 keyboard도 받지 않는다. group card에 대한 `core.card.focus`는 그 안의 첫 content card에 focus를 둔다. 어느 content card에도 속하지 않은 pointer 누르기는, web page가 focus를 받지 않는 곳의 누르기에서 활성 요소를 blur하듯 focus를 지운다. head 버튼, tool menu, rename field 밖의 group header, group card의 틀이나 body, 틈, seam, divider, plane의 빈 곳을 누르면 `core.card.focus {card: null}`이 실행된다. focus된 card를 닫으면 같은 방식으로 focus가 지워지고, 다른 card를 닫으면 focus는 그대로 있다([keyboard는 focus ring을 따른다](exposure.ko.md#키보드는-focus-ring을-따른다)). focus된 card가 없으면 어느 card도 ring을 보이지 않고, 창 설명과 `core.grid`의 모든 card의 `focused`는 card를 가리키지 않으며, space에 저장된 `focusedId`는 `null`이고, card가 다시 focus될 때까지 어느 surface도 keyboard를 받지 않는다([keyboard는 focus ring을 따른다](exposure.ko.md#키보드는-focus-ring을-따른다)). 그때 `current`를 지정하는 layout operation은 두 workbench 모두 `card current names no card: window <name> has no focused card`로 실패한다. head 버튼을 누르면 그 command가 실행되고 focus는 그 command가 바꾸는 만큼만 바뀌며, 창 sidebar를 누르면 focus가 남는다. override된 창 sidebar의 set이 focus된 card를 따르기 때문이다. focus를 받은 content card를 담은 group card는, 테두리가 `rail`로 남는 소유된 group([그리기](#그리기))을 빼고, 각각 focus를 담고 있음을 보인다. `focusInd`가 `border`인 동안([값](settings.ko.md#값)) 그 frame은 focus 색을 frame 색 `edge`에 `f^d`의 비율로 섞은 색을 받는다. `d`는 focus를 받은 card에서 그 group card까지의 level 수로, card를 직접 담은 group card에서 1이고, `f`는 `packages/workbench/workbench.json`의 chrome 값 `group-focus-fade`인 0.6이다. 그래서 가장 안쪽 group card는 focus를 60 percent로, 그다음은 36 percent로 보이고, 그 바깥 group card는 더 옅다. 이 표시는 frame이 이미 그리는 선의 색만 바꾸므로 선을 더하지 않는다. group card가 border를 그리지 않는 seam에서는, seam에서 content card의 focus ring이 card를 두른 선을 칠하듯 frame을 두른 plane의 선을 칠한다([그리기](#그리기)). 표시는 ring을 옮기는 draw에서 focus를 따르고, 더는 focus를 받은 card를 담지 않는 group card는 같은 draw에서 frame 색으로 돌아간다. `focusInd`가 `corner`인 동안에는 focus를 받은 card의 표시만 focus를 보인다. `Tab` key가 따르는 workbench element의 순서는 workbench order다. group card element와 그 header는 그 안의 card 앞에 선다. layout을 바꾸는 `core.card.move`는, 그것을 실행하는 group header drag의 놓기도, card의 유일한 tab을 놓으면 그 card에 focus를 주듯 옮긴 card에, group card이면 `core.card.focus`가 주는 card에 focus를 준다. 아무것도 바꾸지 않는 move는 focus를 그대로 둔다. 그래서 card를 group 안팎으로 옮겨도 focus는 그 card에 남는다.

## 상태와 조회

- `core.layout`은 layout의 저장 형태([저장](#저장))를 보고한다. `state`는 각 group card가 box이고 그 `data`가 이름과 그 member의 leader를 담는 grid의 tree이며, 그 옆의 `leader`는 root level의 leader이고, space가 home 없는 레이어를 가지면 `layers`는 그 탭들이다([소유 member](projects.ko.md#소유-member)). tree가 `core.layout`에서 group의 유일한 출처다. group card의 level은 그 box의 깊이이며, `core.grid`, `core.card.get`과 창 설명이 그것을 보고한다.
- `core.grid`는 layout이 지키는 content card의 최소 크기 `minimum` `{width, height}`를 알리고([최소 크기](#최소-크기)), grid의 card에 대한 값을 그리는 사각형과 함께 유지하고, 그것을 workbench order로 나열하며, 각 card에 그것을 담은 group card의 식별자이고 root level에서는 `null`인 member `parent`와, 자기 level의 leader인 card에서는 level의 유일한 member여도 `true`이고 다른 모든 card에서는 `false`인 member `leader`를 더한다. `cards`는 각각 `tabs`를 가진 content card만 담으므로 `cards`를 읽는 쪽은 한 모양을 본다. `tabs`의 각 tab은 `{tab, plugin, title, active, params, label, notice, footer, modified, error, program, layer, visible}`다. `tab`, `plugin`, `title`, `active`, `params`는 [창 snapshot](exposure.ko.md#창-snapshot)의 `layout`에 있는 tab의 member이고 같은 코드가 만들므로, `title`은 tab이 보이는 이름(보고된 label 또는 저장된 title)이고 `active`는 그 card의 활성 tab인지 알린다. `label`은 surface가 보고한 title 또는 `null`이며, `notice`, `footer`, `modified`, `error`는 [plugin](plugins.ko.md)이 정하는 표시 member이고, `program`은 tab의 program state다([program state](program-state.ko.md#보고)). `layer`는 [레이어](plugins.ko.md#layers)의 tab이면 `true`이고 다른 모든 tab은 `false`다. `tabs`는 레이어 tab을 home card에 card가 그리는 tab과 함께 `active` `false`로 나열한다. `visible`은 사람에게 지금 보이는 tab, 곧 plane이 그리는 card의 active tab이거나 보이는 레이어의 tab이면 `true`이고, 다른 모든 tab은 `false`다. 그래서 보이는 레이어의 tab은 `active` `false`이면서 `visible` `true`다. `active`는 card 안의 선택이라는 뜻을 그대로 지킨다. member `layers`는 보이는 space의 home 없는 [레이어](plugins.ko.md#layers)의 탭을 space의 순서로, 각각 `layer` `true`, `active` `false`인 `tabs`의 항목으로 나열하고, 없으면 비어 있다. 그래서 보이는 space의 각 탭은 카드나 `layers`에 한 번 나열된다. member `groups`는 group card를 workbench order로 나열하며, 각각은 그리는 사각형을 가진 `{id, x, y, w, h, parent, leader, group: {name, level, leader}}`이고, group card가 없는 space에서는 비어 있다. member `plane`은 창 안 plane의 사각형 `{x, y, w, h}`이고, card의 member `pane`은 창이 머리와 pane을 보이는 card 사이의 번호이며, 창이 보이지 않는 card에서는 `null`이다([card fullscreen](example-model.ko.md#카드-전체-화면)). settings tab이나 project home이 앞에 있는 동안 창은 plane의 card를 하나도 보이지 않는다: `plane`은 `{x: 0, y: 0, w: 0, h: 0}`이고 모든 `pane`은 `null`이다.
- `core.card.get {card}`는 어느 level의 card 하나를 읽으며, card 상태의 유일한 조회다. content card의 상태는 `{card, activeTab, tabs, groups}`다. `card`는 그 식별자, `activeTab`은 활성 tab의 식별자 또는 `null`, `tabs`는 tab 순서의 tab이며 각각 `{tab, plugin, status}`다. `status`는 그 tab의 status 값 객체로, 그 plugin이 `summary: true`로 선언한 status([노출](exposure.ko.md#항목-필드))이며, 선언하지 않은 plugin에서는 `{}`다. `groups`는 group 경로로, 그것을 담은 group card마다 가장 바깥부터 가장 안쪽까지 `{card, name}` 하나씩이며 root level에서는 `[]`이므로, 읽는 쪽은 경로를 `<name> > <name> > <name>`으로 보인다. group card는 `{card, groups, focus, group: {name, level, leader, members}}`를 돌려준다. `focus`는 focus를 받은 content card에서 그 group card까지의 level 수 `d`([focus](#focus))로, 그 card를 직접 담은 group card에서 1이고, focus를 받은 card가 group card 안에 없으면 `null`이다. `members`는 `core.layout`의 tree 형태의 member이며, content card는 식별자로, group card는 자기 node로 가장 안쪽 group까지 담는다. window sidebar는 `card <id> is a window sidebar`로 실패하고, 활성 space의 card가 아닌 식별자는 [layout에 대한 동작](cli.ko.md#레이아웃에-동작하기)의 문구로 실패한다.
- `core.card.get {card}`와 card를 가리키는 모든 command는 root level에서 group tree를 한 번 walk하여 card를 찾고, walk는 지나는 group card를 기록한다. walk가 식별자를 만나면 기록된 group card가 group 경로이고 그 node가 subtree다. walk가 만나지 않는 content card는 root level의 member다.
- [창 snapshot](exposure.ko.md#창-snapshot)과 `sok describe`의 `layout`은 root level member의 tree이며, 여기서 각 group card는 group `{name, level, leader, root}`를 가진 node이고 `root`는 root level의 tree를 저장된 tree의 root에서 읽듯 그 box의 inner node에서 읽은 그 사각형 안 member의 tree다. 각 content card node는 `core.grid`처럼 `parent`를 가지며, 각 level을 이끄는 member는 `leader: true`를 가진다. 여기에 `groups`를 더한다. 이것은 모든 group card를 workbench order로 한 번씩 그 그리는 사각형인 `frame`과 식별자로 된 member와 함께 나열하므로, 읽는 쪽은 각 group을 한 목록에서 이름으로 찾는다. `core.layout`은 저장 형태를 유지하며, 거기서 중첩된 group card는 그것을 담은 group card의 box 안의 box다.

## 소유된 그룹

플러그인은 자기 tab 하나가 만든 group을 소유한다. `core.layout.apply {group, tree, owner: true}`([평면의 그룹](cli.ko.md#평면의-그룹))는 그것을 부른 tab을 group card의 box data에 `owner`로 기록한다([저장](#저장)). 호출자는 view의 tab, 즉 surface가 창 layout의 tab인 `{kind: "surface", surface}`이다. `sok`과 service를 포함한 다른 호출자는 `owner needs a caller tab; <caller> is not a tab`으로 거부되며, `<caller>`는 surface 식별자 또는 호출자의 kind다. tab이 아닌 plugin의 surface, 예를 들어 그 [service](plugins.ko.md#services)는 대신 자기 plugin의 tab을 요청한다. `owner: "<tab>"`은 호출자가 tab `<tab>`의 plugin의 surface일 때 보이는 space의 layout에 있는 그 tab을 기록한다. 방의 service가 자기 방 tab의 group을 배치하는 경우다. tab은 자기 자신을 이름할 수도 있다. 그래서 소유자는 언제나 tab이고, group은 아래처럼 그 tab과 함께 끝난다. layout의 tab이 아닌 이름은 `owner <tab> is not a tab`으로, 다른 plugin의 surface인 호출자는 `owner <tab> is a tab of plugin <p>, not of the caller plugin <q>`로, plugin의 surface가 아닌 호출자인 core와 outside는 `owner <tab> needs a caller surface of its plugin`으로 거부된다. `owner`는 `true`나 한 글자 이상의 글인 tab 식별자만 받고 그 밖은 `owner must be true or a tab identifier`, `group`과 함께일 때만 받고 그 밖은 `owner needs group`이다. `core.layout.plan`도 같은 member를 같은 거부로 받으며 아무것도 바꾸지 않는다. 다른 tab이 소유한 group은 `group <g> is owned by <owner>`로 거부되고, 소유자의 apply는 `owner`가 있든 없든 그 기록을 유지한다. 이 거부들의 소유자는 `owner`가 이름하는 tab이다.

group은 소유자가 같은 space의 layout에서 card나 layer에 있는 tab이고 그 plugin이 load된 동안 소유된다. 소유자의 tab이 닫히거나 space를 떠날 때, 그 plugin이 꺼지거나 제거될 때, space가 여는 layout에 소유자가 없을 때(`owner-absent`, 재시작 뒤처럼) 소유가 끝난다. 그러면 group은 풀려난다. box는 `name`과 `leader`를 유지하고 `owner`, `tools`, `choices`, `choice`를 잃으므로 모든 도구를 가진 사람의 group이 되고, space의 다음 쓰기가 그렇게 저장한다. workbench는 이를 layout의 모든 변경 뒤, 저장된 layout을 읽을 때, load된 plugin이 바뀔 때마다 판정한다. 풀려남은 사람이나 plugin이 요청하는 변경이 아니므로 명령도 거부도 없다.

소유된 group은 member 하나를 담을 수 있다. group의 card를 한 번에 하나만 보이는 plugin이 그 주위의 group card를 유지하게 하기 위해서다. `core.layout.apply {group, tree}`는 group이 apply 뒤에 소유되면 split이 아닌 card 하나의 `tree`를 받는다. 곧 `group`이 space의 group card를 이름하고 요청이 `owner`를 담거나 group이 소유자를 기록하고 있을 때, 또는 `group`이 새 group card의 `{name, card}`이고 요청이 `owner`를 담을 때다. `core.layout.plan`도 그렇게 판정한다. 그러면 group의 box는 그 card를 `inner` node로 담는다. card 하나의 새 group card는 layout library의 wrap으로 만든다([add and remove](../../packages/soksak/docs/layout.ko.md#add-and-remove)). wrap은 head를 가진 box를 `card` 자리에 놓고 그 card 하나만 감싸며, 방이 member 하나로 시작하는 경우가 그렇다. 사람의 group은 member 둘 이상이라는 규칙을 유지하므로, 그 group에 대한 card 하나의 `tree`와 `tree` 안의 group은 여전히 `a group of the tree holds at least two cards`로 실패한다. member 하나인 소유된 group이 풀려나면 사람의 group이 될 수 없으므로, 풀려남은 닫기가 member 하나의 group을 남길 때처럼([닫기](#닫기)) 그 group을 member로 바꾼다. member는 box의 자리와 leader 표시를 받고, box의 `name`과 `leader`는 box와 함께 사라진다. 저장된 layout도 그렇게 열린다. 소유자가 없는 member 하나의 box는 그 member로 열린다.

소유된 group의 닫기 menu는 item 그룹 닫기 하나만 가지며, 이는 `core.tab.close {tab: <owner>}`를 실행한다. 소유자 tab을 닫아 group을 풀고, member는 사람의 group으로 남는다. 소유자가 자기 group을 배치하므로 그룹 풀기는 내놓지 않는다. 소유자만 하는 다른 변경은 [F1976](../features.ko.md)이 거부한다.

소유자는 멤버 card에 badge를 붙인다. 예를 들어 멤버의 진행 `2/4`나 사람을 기다리는 멤버의 `확인 필요`다. `core.card.badge {card, text, tone?}`는 소유자 group 안의 어떤 깊이의 content card `card`의 머리에 글을 붙이고, `text` null은 그것을 지운다. badge는 tone `tone`의 view component kit의 Badge([view component kit](plugins.ko.md#view-component-kit))이며, tone은 `ok`, `warn`, `err`, `acc`, `neutral` 중 하나이고 없으면 `acc`다. design의 멤버 card 머리처럼 머리의 끝, tab 다음과 card 도구 앞에 선다. `text`는 앞뒤 공백을 뺀 1에서 12 글자다. 호출자는 [평면의 그룹](cli.ko.md#평면의-그룹)의 `owner`가 이름하는 소유자 tab이므로, plugin은 자기가 배치한 card만 표시한다. badge는 소유자의 것이며 tab member가 아니다. tab의 `notice`와 `footer`가 그 tab의 plugin 것인 것과 같다. 소유된 group을 떠난 card, 풀려난 group, 새 소유자는 badge를 잃는다. badge는 창이 쥐고 저장하지 않으므로 소유자는 재시작 뒤 다시 붙인다. `core.grid`는 각 content card에 `badge`, `{text, tone}` 또는 `null`을 보고한다. 명령은 이 순서로 거부한다. 보이는 space의 content card가 아닌 card는 `no card <id>`, 소유된 group에 없는 card는 `card <id> is in no owned group`, 소유자가 아닌 호출자는 F1976의 글인 `card <id> belongs to the group <g> of <owner>; only its owner changes it`, null이 아니거나 공백을 뺀 뒤 1에서 12 글자의 문자열이 아닌 text는 `badge text must be 1 to 12 characters`, 다섯 중 하나가 아닌 tone은 `badge tone must be ok, warn, err, acc or neutral`. 보이는 것과 같은 badge는 아무것도 바꾸지 않는다.

소유자는 그룹 머리줄에서 멤버 배치 방법을 내놓는다. 예를 들어 방의 탭으로, 펼치기, 레이어로이고, 사람은 그곳에서 하나를 고른다. `core.group.choices {group, choices, choice}`는 머리줄이 보이는 순서대로 배치 이름인 `choices`와 group이 지금 보이는 배치인 `choice`를 group card `group`의 box data에 저장한다([저장](#저장)). `choices` null은 둘을 지우며, 그때 `choice`는 없거나 null이다. 호출자는 badge와 같이 소유자 tab이다. 명령은 이 순서로 거부한다. 보이는 space의 group card를 가리키지 않는 식별자는 group 명령의 글로([Command](#command)), 사람의 group은 `group <id> has no owner`, 소유자가 아닌 호출자는 `group <id> belongs to <owner>; only its owner changes it`, null도 아니고 앞뒤 공백 없는 1에서 40 글자의 서로 다른 이름 둘 이상의 목록도 아닌 `choices`는 `choices must be two or more different names of 1 to 40 characters`, `choices`의 하나가 아닌 `choice`나 `choices`가 null일 때 null이 아닌 `choice`는 `choice <value> is not one of the choices`이며, `<value>`는 값의 JSON 글이다. 저장된 것과 같은 값은 아무것도 바꾸지 않고 쓰지 않는다.

box가 `choices`를 가진 group card의 머리줄은 view component kit의 Segmented([view component kit](plugins.ko.md#view-component-kit))를 그 끝, 이름 다음과 머리 버튼 앞에 그린다. 클럽하우스 canvas `Main.dc.html`의 그룹 머리줄이 멤버 배치를 그리는 것과 같다. `choices`의 이름마다 그 순서대로 segment 하나를 두고, `choice`의 segment가 눌린 상태이며, 접근성 이름 배치의 group인 element `core.group.choices` 하나에 담는다. 머리줄 접힘은 이름 앞의 activity icon을 세듯이 Segmented의 너비와 머리 간격 하나를 이름을 이끄는 element로 센다. 그래서 Segmented는 남은 채 머리 버튼이 먼저 도구 메뉴로 접힌다. 이름의 잡기 너비(`tab-grab-w`)와 ⋯가 그 옆에 더는 들어가지 않으면 Segmented가 ⋯ 메뉴로 접힌다: 메뉴는 다른 항목 앞에 선택지마다 항목 하나를 보이고 `choice`의 항목을 활성으로 두며, 항목을 고르면 그 segment처럼 `core.group.choice {group, choice}`를 실행한다. 그래서 머리줄은 카드 밖으로 나가지 않는다. `docs/spec/cases/layout/head.json`의 공유 사례가 그 단계 `choices` `bar` 또는 `menu`를 모든 host에서 같은 너비로 정한다. 각 segment는 params `{group, choice}`를 가진 element `core.group.choice`이고, 누르면 `core.group.choice {group, choice}`를 실행한다. 이 명령은 소유자에게 배치를 요청할 뿐 스스로 아무것도 바꾸지 않는다. 아무것도 저장하지 않고, host event `group-choice` `{group, choice}`를 소유자 tab의 view에 보낸다. view는 `exposure-request`처럼 `runtime.native.on("group-choice")`로 그것을 구독한다. 소유자는 멤버를 배치하고 새 `choice`를 `core.group.choices`로 저장하며, 그것이 눌린 segment를 옮긴다. 구독하지 않은 view는 아무것도 받지 않고, 이미 눌린 segment를 누르면 아무것도 보내지 않는다. 명령은 이 순서로 거부한다. 보이는 space의 group card를 가리키지 않는 식별자는 group 명령의 글로, 사람의 group은 `group <id> has no owner`, `choices`가 없는 group은 `group <id> offers no choices`, 그 하나가 아닌 `choice`는 `choice <value> is not one of the choices`. 사람이 머리줄에서 고르듯 어떤 호출자도 실행할 수 있다. 풀림은 `owner`와 함께 `choices`와 `choice`를 지우므로 풀린 group의 머리줄은 Segmented를 보이지 않는다.

## 저장

`projects.json`의 space layout([persistence](projects.ko.md#저장))은 group card를 box로 가진 grid의 tree를 `state`로, space가 낸 가장 큰 card 번호를 `lastCard`로, root level의 leader를 `leader`로 저장한다. `lastCard`는 tree의 모든 card 식별자의 번호 이상인 양의 정수다. `leader`는 root level의 member의 식별자이거나, root level이 window sidebar만 가지는 동안 `null`이다. box의 `data`는 `{name, leader, owner?, tools?, choices?, choice?}`이며 다른 member는 가지지 않는다. `name`은 group의 이름이고 `leader`는 그 member 하나의 식별자다. 선택 member는 plugin이 소유한 group의 member다(`projects.json` 형식 5, [저장 데이터 형식](installation.ko.md#저장-데이터-형식)). `owner`는 소유자 tab의 식별자로 한 글자 이상의 텍스트다. `tools`는 소유자가 group의 card에 보이는 card 도구로, tool row의 action인 `add`, `x`, `y`, `gx`, `gy`, `leader`, `fullscreen`, `close` 중 서로 다른 이름의 목록이며 비어 있을 수 있다. `choices`는 소유자가 group header에 내놓는 배치 값으로, group 이름을 읽는 것처럼 양 끝에 공백이 없는 1~40자의 서로 다른 이름 두 개 이상의 목록이다. `choice`는 현재 값으로 `choices` 중 하나다. `tools`, `choices`, `choice`는 `owner`가 있을 때만, `choice`는 `choices`가 있을 때만 가진다. `owner`가 없는 box는 사람의 group이다. workbench는 이 member를 그대로 저장하고, 이름 바꾸기, leader 바꾸기와 group의 다른 모든 변경에서 유지한다. 소유자, 도구, 선택지가 group에서 무엇을 바꾸는지는 그것을 쓰는 항목이 적는다. level은 box의 깊이가 주므로 저장되지 않는다. 이 member 곁에 space layout은 `focusedId`, `named`, `sidebars`, `windowSidebars`를 가지며([persistence](projects.ko.md#저장)), 다른 member는 가지지 않는다.

저장된 layout은 이 형태로만 읽힌다. 각 거부는 [persistence](projects.ko.md#저장)가 저장된 layout에 대해 말하듯 space의 거부다. 그 space를 여는 것은 실패하고 프로젝트 홈 미리보기가 오류를 보이며, registry와 다른 space는 계속 읽힌다. 각 거부의 앞머리는 `projects.json: project <root> space <space>: `이며, `<level>`은 `root` 또는 `group <id>`다.

| 발견 | 문구 |
| --- | --- |
| layout library가 거부하는 tree, 이전 형태 `{xs, ys, cards}` 포함 | `checkState`의 오류 |
| 이전 형태의 group 목록인 `groups`를 저장한 layout | `layout stores groups, the group list of the earlier form; the group cards are boxes of state` |
| 이전 형태의 창 사이드바 너비인 `railWidth`나 `edgeWidth`를 저장한 layout | `obsolete window sidebar state` |
| `state`, `leader`, `lastCard`, `focusedId`, `named`, `sidebars`, `windowSidebars` 밖의 member를 저장한 layout. 단 `groups`, `railWidth`, `edgeWidth`는 위의 문구를 가진다 | `layout stores <members>, which a space layout does not hold`. member는 이름 순서로 `, `로 나뉜다 |
| `data`가 다른 형태이거나 `name`, `leader`, `owner`, `tools`, `choices`, `choice` 밖의 member를 가진 box | `layout stores the group <id> with the data <value>, which is not {name, leader, owner?, tools?, choices?, choice?}` |
| 다른 형태의 이름 | `group <id> stores the name <value>, which is not 1 to 40 characters` |
| 한 글자 이상의 텍스트가 아닌 `owner` | `group <id> stores the owner <value>, which is not a tab identifier` |
| `owner` 없는 `tools`, `choices`, `choice`, 이 순서로 처음 것 | `group <id> stores <member> without an owner` |
| 서로 다른 card 도구의 목록이 아닌 `tools` | `group <id> stores the tools <value>, which is not a list of different card tools` |
| 다른 형태의 `choices` | `group <id> stores the choices <value>, which is not a list of two or more different names of 1 to 40 characters` |
| `choices` 없는 `choice`, 또는 그 중 하나가 아닌 `choice` | `group <id> stores the choice <value>, which is not one of its choices` |
| window sidebar를 담은 box | `group <id> holds the window sidebar <side>` |
| `owner`가 없고 `inner`가 cut이 아닌 box | `group <id> holds fewer than two cards` |
| `leader`가 없는 layout, 또는 content card나 group card를 담는 level의 `null` `leader` | `level <level> has no leader` |
| 자기 level의 member가 아닌 leader | `level <level> names the leader <id>, which is not a member of that level` |
| leader인 window sidebar | `level <level> names the window sidebar <id> as its leader` |
| `lastCard`가 없는 layout, 또는 양의 정수가 아니거나 tree의 card 식별자 번호보다 작은 `lastCard` | `layout stores lastCard <value>, which is not the largest issued card number` |

tree는 어떤 이전 release에도 없는 형태다. `projects.json`은 format 3을 가지고, format 2 파일은 `<file>: projects.json: format must be 3`로 거부된다([저장 데이터 형식](installation.ko.md#저장-데이터-형식)). 이전 파일을 바꾸는 migration은 없다. 형식으로 거부된 파일은 거부된 space와 달리 통째로 거부된다. 그 파일은 registry, 화면 상태, space, plugin의 project 데이터(`plugins`)를 담으므로 그 어느 것도 읽히지 않으며, 파일의 모든 쓰기는 그 오류로 실패한다. 이전 형태의 파일은 남지 않는다. layout을 담은 repository의 모든 파일, 곧 case file, fixture, application의 `environment.json`은 그 reader가 그 형태를 읽게 하는 변경에서 tree 형태로 쓰인다. `docs/spec/cases/layout/groups.json`의 layout case가 저장 검사, 그리는 사각형, command와 그 거부, 사각형 operation, drop 결정, group card의 전체 화면 배치를 말하며, `packages/workbench`의 test와 `packages/workbench-mygo`의 Go layout model은 같은 파일을 실행한다.

## 그리기

group card는 기존 card 디자인의 container 하나로 그린다. 그 테두리는 그 그리는 사각형([그리는 사각형](#그리는-사각형)) 위의 card border와 radius이고, 그 header는 그 사각형 맨 위의 `head-h` 띠로, 폭 전체에 걸친 theme과 chrome metrics의 card header이며 그 이름과 head button은 content card head의 모양을 갖고 자기 상자를 갖지 않는다. 테두리의 선과 radius는 card의 border가 그 head를 두르듯 card 전체를 두르고 header의 양 끝 위에 그려지므로, header는 테두리의 둥근 위 모서리를 지키고, header의 내용은 content card head의 내용처럼 선 안쪽 `card-head-pad`에서 시작한다. header는 모든 gap에서 content card head처럼 그 아래 선을 그린다: gap이 있으면 `edge`로, seam에서는 `rule`로 그린다. `docs/spec/cases/group-look.json`의 공유 case가 group card의 색을 정하고, 두 workbench가 그 case를 실행한다. 테두리는 그 옆의 모든 상자에서 gap 하나만큼 떨어지므로 어떤 card도 header도 덮지 않는다. group card는 theme의 한 규칙으로 card의 token에서 색을 얻고, `docs/spec/cases/group-look.json`의 공유 case가 이를 정한다: 그 header는 모든 level에서 content card head의 색인 `card`로 그리고, header 아래 선은 위에서 말한 content card head 아래 선이며, 그 몸통, 곧 테두리 안에서 member를 둘러싼 영역과 그 사이 gap은 stage 색 `bg`를 `card`에 비율 `f^n`만큼 섞어 각 channel을 반올림한 색이다. `n`은 group card의 member의 level로 plane의 group card는 1이고, `f`는 `packages/workbench/workbench.json`의 chrome 값 `group-fill-fade` 0.6이다. 그래서 plane의 group card 몸통은 `bg` 60 퍼센트, 그 안 group card 몸통은 36 퍼센트이고, 더 깊은 level마다 `card`에 한 걸음씩 가까워지며, 이는 각 theme과 mode에서 같고 마지막 level이 없다. 테두리는 `edge`의 card border이고, focus 표시가 그것을 칠한다([focus](#focus)). 소유된 group, 곧 그 상자가 그것을 배치하는 plugin의 tab을 `owner`로 기록한 group의 테두리는 대신 모든 level에서 `rail`로 그린다. 그래서 방처럼 plugin이 배치하는 group은 사람이 만든 group과 구분되어 보인다. focus 표시는 그것을 칠하지 않고, `docs/spec/cases/group-look.json`의 공유 case가 그 색을 `frame`으로 정한다. group card는 가장 바깥 것부터 안쪽으로 채우므로, nested group card는 그것을 담은 group 안에서 자기 몸통의 영역이 되고, 그 테두리가 끝나는 곳을 보인다. grid의 rule, line, divider는 header를 가로지르지 않는다: 각 rule과 divider의 grab 영역은 group card의 그리는 header를 가로지를 곳에서 잘리므로, group 안 line의 divider는 쌓인 header 아래에서 시작한다. header의 너비 안에 선 line은 아무리 가늘어도 그 header를 가로지르므로, 1 point의 rule은, plane 전체를 가로지르는 line의 rule도, 그것이 지나는 모든 header에서 잘린다. 그 stretch를 담는 가장 안쪽 group card가 담은 nested group card의 header에서도 그렇다. header 옆의 line이 그 끝에 1 point 이하로 걸치면 가로지르지 않는다. divider의 그려진 각 stretch, 곧 두 header 사이나 header와 그 line의 끝 사이의 부분은 그 자체로 grab area이며, stretch가 `sp-grip-length` 길이를 담는 동안 그 가운데에 그 길이의 grip을 그린다. 쌓인 두 header 사이의 한 gap 길이 stretch처럼 더 짧은 stretch는 pointer를 받고 grip을 그리지 않으므로, 어떤 grip도 header에 들어가지 않고 한 line의 grip은 사람이 보는 stretch의 가운데에 선다. divider의 첫 stretch는 divider의 key를 지니고, 다음 stretch마다 그 key 뒤에 colon과 그 index를 붙인다. `docs/spec/cases/layout/groups.json`의 공유 case가 divider의 그려진 stretch와 그 grip을 정하고, 세 workbench가 그 case를 실행한다. group card 안 line의 rule은 그것을 담는 가장 안쪽 group card의 테두리 안, 그 header 아래에서만 그려지며 stage padding에 걸치지 않는다. 모든 group card 밖의 rule은 테두리를 가로지를 곳에서 잘리며, 그런 rule만 plane 가장자리에서 stage padding에 걸친다. group card 안의 content card는 기존 디자인의 card로 그 그리는 사각형에 그린다([그리는 사각형](#그리는-사각형)). grid는 header 밖에서 오늘처럼 경계선과 divider(`sp-rule`, `sp-divider`)를 그린다: space를 가로지르는 line 집합 하나이므로, divider는 그 line 전체를 모든 group을 지나 옮긴다. rail은 오늘처럼 focus된 content card와 그 override된 window sidebar를 두른다([override context와 rail 테두리](external-sidebars.ko.md#오버라이드-컨텍스트와-레일-보더)). 두 workbench는 [native surfaces](native-surfaces.ko.md#인수-기준)의 수용 기준이 요구하듯 group 테두리, 채움, header를 card chrome과 native 화면과 같은 그리기와 transaction에서 그린다. 프로젝트 홈의 layout 미리보기는 오늘처럼 grid를 그리고, 각 group card를 그 안 pane을 두르는 테두리로 그린다. seam에서 group card는 card처럼 자기 border와 radius를 그리지 않는다: 그것을 두른 선은 그것과 옆 상자 사이의 plane 선이거나 plane 가장자리의 stage 선이고, 그 header 아래 선은 seam에서 card head 아래 선처럼 색 `rule`의 header 아래 선이다. seam의 각 선은 한 번 그려지며, 그 각 구간은 한 그리기가 소유한다: focus 표시, 곧 focus를 받은 content card의 focus ring이나 그것을 담은 group card의 표시([focus](#focus))는 그것이 표시하는 상자 바깥의 선을 칠하고, 표시된 상자 여럿이 끝나는 구간은 그중 가장 안쪽 상자가 소유한다. 그래서 focus를 받은 card의 ring이 그 group card의 표시 위에, nested group card의 표시가 그것을 담은 group card의 표시 위에 선다. 어떤 표시도 소유하지 않는 구간은 plane 선의 색을 지킨다. seam에서 소유된 group은 표시처럼 그 상자 바깥의 선을 `rail`로 칠하고, 그 group card의 표시처럼 그 선을 소유한다.

## 노출

`packages/workbench/exposure.json`의 선언이다. 이 표의 설명은 같은 이름의 기존 항목 설명을 대신한다.

| 종류 | 이름 | 설명 |
| --- | --- | --- |
| command | `core.group.create` | Groups a card with a new content card toward side. |
| command | `core.group.dissolve` | Replaces a group card with its members in the level that holds it. |
| command | `core.group.rename` | Renames a group card. |
| command | `core.group.leader` | Makes a card the leader of its level. |
| command | `core.group.menu` | Opens or closes the close menu of a group header. |
| command | `core.card.move` | Moves a content card or a group card beside a card of any level, or into a group, as a drop does. |
| command | `core.card.fullscreen` | Shows a content card or a group card across the work area, or restores the arrangement. |
| status | `core.layout` | The stored form of the current space layout with the level of each group node, or null. |
| status | `core.grid` | The current grid as today, each card with the group card that holds it, and the group cards with their rectangles. |
| command | `core.card.get` | Reads the state of one content card of any level with its group path, or one group card. |
| element | `core.group` | The frames of the group cards in workbench order. |
| element | `core.group.header` | The headers of the group cards in workbench order. |
| element | `core.group.name` | The names in the group headers in workbench order; a double-click renames. |
| element | `core.activity.group` | The activity icons before the names of the group headers that have an activity, in workbench order ([activity](activity.ko.md#그리기)). |
| element | `core.group.split-x` | The vertical split buttons of the group headers in workbench order. |
| element | `core.group.split-y` | The horizontal split buttons of the group headers in workbench order. |
| element | `core.group.group-x` | The group split buttons toward right of the group headers in workbench order, enabled while the group card can be split into a new group toward right. |
| element | `core.group.group-y` | The group split buttons toward bottom of the group headers in workbench order, enabled while the group card can be split into a new group toward bottom. |
| element | `core.group.fullscreen` | The fullscreen buttons of the group headers in workbench order. |
| element | `core.group.close` | The close buttons of the group headers in workbench order; each opens the close menu of its group. |
| element | `core.card.group-x` | The group split buttons toward right of the content card headers in workbench order, enabled while the card can be split into a new group toward right. |
| element | `core.card.group-y` | The group split buttons toward bottom of the content card headers in workbench order, enabled while the card can be split into a new group toward bottom. |
| element | `core.card.leader` | The leader buttons of the card and group headers of levels of two or more members in workbench order; pressed on the leader. |

`core.rename.begin`은 `project`와 `space` 옆에 kind `group`을, `core.card.menu`는 menu `group-x`와 `group-y`를 선언한다. 모든 element는 `createBinder`로 bind되며, `core.workbench.audit`은 그 어느 것도 unbound로 나열하지 않는다.

## 결정

- space는 grid 하나를 유지하고, group card는 그 tree의 box다. 한 group 안에서든, 두 group에서든, group을 지나서든 한 좌표에 선 두 cut의 두 seam은 line 하나를 그린다. 그 위의 두 card는 같은 좌표에 그려지고, 보통 card 사이처럼 drag 한 번이 그 위의 모든 seam을 옮기며, 각 seam은 자기 cut에 남는다. group card마다 child grid를 두는 것은 거부되었다. 두 grid는 line 하나를 그릴 수 없으므로, group을 가로질러 이어지는 이음매가 두 좌표에 놓이고 두 line으로 drag된다.
- group tree는 card의 data가 아니라 grid 옆에 저장된다. group card는 grid의 card가 아니기 때문이다. 그것은 자기 cell을 갖지 않고 그 안 card의 cell만 가진다. grid는 정확히 layout library의 상태로 남고, grid를 읽는 모든 쪽은 그것을 바뀌지 않은 채 읽는다.
- 모든 group card는 grid의 사각형 하나를 정확히 덮는다. group card의 header, 테두리, drop 결정, 전체 화면은 사각형 하나를 필요로 하며, 그것을 깨는 operation은 깨는 group과 함께 거부되므로, tree는 상자 하나가 아닌 cell을 가리키지 않는다.
- group card는 container 하나다: 그 테두리가 header와 member를 담고, 모든 상자는 옆 상자에서 gap 하나만큼 떨어진다. 양쪽 card에서 gap 절반씩 떨어진 corridor 가운데의 테두리는 모든 content card의 변을 grid의 line 위에 두었지만, group을 상자가 아니라 card 사이의 선으로 그렸고, nested 테두리와 그것을 담은 테두리가 한 line에 겹쳤다. layout library는 frame을 각각 line의 corridor 안 gap 하나로 가지므로(R5), 거리는 gap으로 남고 slot의 합은 여전히 plane이다. 한 line에서 이웃보다 적은 frame 안에 선 card는 그 line에 더 가까이 서며, 이것이 고른 gap의 값이다.
- group card는 몸통에 card를 담은 card로 그린다: 그 header는 card의 head와 그 선이고, 그 몸통은 group card가 focus를 담은 표시가 `group-focus-fade`로 한 걸음씩 옮기듯 level마다 `group-fill-fade`만큼 stage에서 card 쪽으로 옮긴다. level마다 따로 둔 theme 색과 그것을 stage에 섞는 설정은 group의 title bar와 몸통을 자기만의 한 회색으로 그리고 그 사이에 얇은 선을 그어, group이 다른 종류의 물체로 보였고 nested group은 회색을 되풀이했다. 이제 group card의 색은 card의 token에서 나오므로, 어느 깊이에서도 모든 theme과 mode에서 group과 그 card가 한 디자인으로 보이고, 어떤 theme도 group의 색을 따로 선언하지 않는다. plane의 모든 header가 한 종류의 control이므로 header는 모든 level에서 card head의 색을 지키고, 몸통은 member가 서는 표면이므로 한 걸음을 받는다. header는 폭 전체에 걸치고 rule이나 divider는 header를 가로지르지 않는다: header를 가로지른 rule이나 divider는 bar를 두 header로 보이는 조각으로 잘랐다. nested 테두리는 그것을 담은 테두리 안쪽으로 gap 하나만큼 선다.
- group card는 layout library의 tree의 box이므로, group card의 split, close, move는 그 box에 대한 library의 operation이며 member는 그 안에서 share를 유지한다. 이전 형태는 group tree를 grid의 line 옆에 두고 operation마다 group card를 card 하나로 만들었다. 그러면 line의 operation이 group card를 사각형 하나가 아니게 남길 수 있었고, 두 group이 우연히 함께 쓰는 line은 둘 다 옮겼으므로, grid의 tree가 group을 가진다.
- 그리는 최소는 library의 option이 아니라 workbench가 drop 미리보기가 drop을 검사하듯 grid와 tree의 복사본에서 검사한다. header를 아는 것은 workbench뿐이기 때문이다.
- group은 언제나 member를 둘 이상 담는다. `core.group.create`는 card를 한 side 쪽 새 card와 묶으므로 group은 command 하나로 두 번째 card와 함께 만들어진다. member 하나가 남으면 그것이 group card를 대신한다. split 버튼처럼 group split 버튼은 그 방향을 이름으로 가지므로, 사람이 새 card의 쪽을 고르고 그 이름이 card가 나뉜다고 말한다. 상자의 긴 축을 쓰던 group 버튼 하나는 방향을 숨겼다. 이름은 결과의 배치, 좌우(나란히)와 상하(위아래)를 말한다: 세로와 가로는 자르는 선의 방향으로도 card의 배치로도 읽혀, 한 이름이 두 split을 뜻했다.
- group card는 새 식별자를 받고, 그것이 묶는 card는 식별자와 tab을 유지한다. 그 card를 가리키는 모든 저장 참조, tab session, command가 계속 그것을 가리키기 때문이다. group card는 그 level에서 card의 자리와 leader mark를 받는다. card가 서 있던 자리에 서기 때문이다.
- root level의 leader는 `leader`로, group card member의 leader는 그 node에 저장된다. level은 node의 깊이에서 도출되고 저장되지 않으므로, 어떤 저장 값도 tree와 어긋날 수 없다.
- tree는 중첩되어 저장된다. group card의 member는 그 node에 있다. tree의 주된 조회는 card 식별자 하나에서 그 조상 경로 전체와 subtree 전체로 가는 것이기 때문이다. 중첩 형태에서 subtree는 저장된 node 자체이고 경로는 그것까지의 walk이므로 조립이 없다. card마다 parent 식별자를 가진 기록 하나씩의 평면 형태는 거부되었다. 중첩 형태가 구성으로 지키는 참조 검사가 필요하고, 파일은 어느 형태든 통째로 쓰이기 때문이다.
- workbench는 식별자 index가 아니라 tree의 walk 한 번으로 card를 찾는다. index는 card의 포함 관계를 두 번째로 가지며 모든 move가 그것을 고쳐야 하므로 tree와 어긋날 수 있다. space는 card를 수십 개 담으므로 조회마다 walk 한 번은 잴 만한 비용이 없다.
- `projects.json`은 format 3을 받는다. group card를 box로 가진 grid의 tree는 format 2 파일에 없는 상태이며, 저장 형식 규칙은 새 format 번호를 요구하고 migration을 두지 않는다.
- card 식별자는 기존 형태 `card-<n>`으로 남고, layout이 저장하는 `lastCard`에서 workbench가 낸다. 그래서 재시작을 지나도 식별자는 두 번 나오지 않는다. 무작위 식별자는 content card 식별자의 형태를 바꾸므로 거부되었다. 저장된 식별자에서 도출한 번호는 가장 큰 번호의 card가 끝난 뒤 끝난 식별자를 다시 내므로 거부되었다.
- kid가 같은 fraction을 받는 cut의 split은 모든 kid에 1/(k + 1)을 준다. 이것이 layout library `insert`의 규칙이므로, split한 card만 나누는 것과 grid를 balance하는 것 사이를 고르는 설정은 없다: grid 전체의 balance는 split이 건드리지 않은 card를 바꾸었고, 고른 row는 규칙 자체로 고르게 남는다.
- drop은 가장 안쪽 box 하나가 아니라 한 화면 line을 공유하는 side의 띠로, 가장 바깥 node부터 정해진다. 가장 안쪽 box는 pointer 아래의 box에만 side를 주었으므로, card와 같은 line에서 끝나는 level, 중첩된 group의 cut, plane의 root와 만나는 점이 없었고 kid의 run은 target이 없었다. 띠는 card가 그것을 담는 동안 표준 폭을 유지하고 그렇지 않으면 한 비율로 좁아지며, side는 거리를 그 side가 가진 거리로 나눈 값으로 고른다. 고정 폭으로는 한 line에 중첩된 side가 많은 최소 크기의 card에서 모든 side에 도달할 수 없기(I4) 때문이다.
- group card는 group으로서 전체 화면이 된다. 사람은 card 하나를 보이듯 작업의 상자 하나를 보이므로, 그 사각형이 그 안의 모든 card와 header와 함께 작업 영역을 덮는다. 전체 화면인 동안 layout은 전체 화면 card의 규칙 하나대로 그 안에서도 밖에서도 바뀌지 않는다.
- group card의 전체 화면 배치는 그 box를 작업 영역 plane의 root로 배치하므로, 그 안의 cut의 각 kid는 space에서처럼 고정 비용을 뺀 extent의 자기 fraction을 받는다. page는 box의 line을 모든 corridor가 gap을 지키는 채로 영역에 선형으로 늘였다. 그래서 header 아래의 두 card를 같은 fraction으로 나눈 box는 gap 24의 600 point 영역에서 두 card를 264와 232 point 높이로 그렸다. header는 고정 비용인데 늘이기가 그것을 line과 함께 늘였기 때문이며, Go layout model은 두 card를 모두 248 point 높이로 그렸다. 크기 규칙은 extent가 바뀌어도 모든 fraction을 지키므로 늘이기는 결함이었고, 세 workbench는 box를 plane으로 배치한다.
- group card는 focus ring을 받지 않는다. ring은 surface의 keyboard를 쥐는데 group card에는 surface가 없기 때문이다. group card의 focus는 그 첫 content card로 간다.
- focus를 받은 card를 담은 group card는 frame에 그것을 보이며, level마다 `group-focus-fade`만큼 옅어진다. 중첩된 group에서 card 하나의 ring만으로는 지금 일하는 곳을 어느 group이 담는지 보이지 않고, 모든 frame에 온전한 색의 ring을 그리면 어느 card가 keyboard를 쥐는지 보이지 않기 때문이다. 비율은 0.6이므로 card에서 두 level 위의 frame도 focus 색의 36 percent를 받는다. 이 표시는 frame의 선 색을 바꾸고 자기 선을 그리지 않는다. seam에서 frame 옆에 두 번째 선이 있으면 선이 seam보다 두꺼워지기 때문이다.

review는 다음 반론에 답했다.

- leader의 `create`는 그 level에 member가 아닌 leader를 남긴다: group card가 card의 leader mark를 받는다.
- close 뒤 window sidebar만 남은 root level에는 leader가 될 card가 없다: card가 들어올 때까지 그 `leader`는 `null`이다.
- 실행 안에서든 재시작 뒤든 다시 쓰인 식별자는 반복 dissolve가 다른 group을 풀게 한다: workbench는 모든 식별자를 저장된 `lastCard`에서 낸다.
- window 크기 변경이 card를 그리는 최소보다 작게 남기는 동안 모든 operation이 거부될 것이다: card를 바꾸는 operation만 검사되고, drop 미리보기와 놓기는 같은 검사를 쓴다.
- card가 이미 가진 자리로의 `core.card.move`는 그것을 닫고 다시 넣어 px 크기를 바꿀 것이다: layout을 부르지 않고 결과를 돌려준다.
- 사각형의 split은 그것이 대응시키는 line에 대해 같음이 필요하다: 좌표는 R1이 요구하듯 허용 오차 없이 숫자로서 같으며, group 밖의 card가 쓰는 line은 움직이지 않는다.
- 옮긴 card가 떠나는 group 옆으로의 move는 group이 대체될 때 target을 잃을 것이다: target은 대체 전에 정해지고, card는 group을 대신하는 card 옆에 놓인다.
- `core.card.get`은 member `leader`로 card 상태를 다시 정의할 것이다: card 상태는 유지되고 `groups`만 더해진다. leader는 `core.layout`과 `core.grid`에 보고된다.
- 낱말 group은 이미 picker group과 snapshot group을 가리킨다: group 하나는 이 명세가 나열하는 이름과 member에서만 group card를 가리키며, kit term 목록이 새 term을 받는다.
- 저장된 group의 거부는 파일 전체의 거부로 읽힐 수 있다: 그것은 space의 거부이며, 형식 거부만 파일을 거부한다.
- format 상승은 registry와 plugin의 project 데이터를 잃는다: release가 그것을 말하며, layout을 다른 파일로 옮기는 것은 `projects.json`의 형태도 바꾸고 같은 손실을 주므로 거부되었다.
- group 안의 close는 group 밖의 card에게 card의 자리를 줄 수 있다: 결과를 검사하여 group과 함께 거부하므로, tree는 상자 둘의 group card를 갖지 않는다.
- nested group card의 테두리는 한 변을 공유하는 곳에서 한 line으로 그려져 nesting을 숨겼고, 바깥 group의 header를 가로지르는 divider를 그렸다: 각 level은 자기 채움을 가지고, header는 어떤 rule도 가로지르지 않는 한 줄이다.
- header 아래 card의 bottom 쪽 split은 grid의 사각형을 나눠서, 위쪽 절반이 header만큼 잃고 들어맞는 card의 group이 최소 미만으로 거부되었다: split은 그리는 사각형을 새 line에서 나누므로 두 절반이 같은 높이로 그려진다.
- header가 그 아래 card나 nested header에 바로 붙어 그려져서, 다른 모든 상자 쌍을 떼어 놓는 corridor 없이 상자가 맞붙었다: header 뒤에는 card처럼 gap이 온다.
- layout library의 balance는 배치를 유지한다고 여겨졌지만 card를 다른 line에 놓을 수 있고, group이 있는 space의 balance가 group card를 다른 group의 cell 위에 두었다. 그것을 대신한 모든 slot의 같은 몫은 모든 line index를 유지했으므로, 절반씩 만든 row는 그 line의 절반들로 남았고 header를 가진 group card는 그 member를 형제보다 짧게 그렸다. balance는 child가 card와 group card인 tree에서 모든 cut의 모든 child에 같은 몫을 준다. 그래서 어떤 cut도 group card를 가로지르지 않고, group card의 header는 그 몫 안에 있으며, 결과는 배치를 만든 operation의 순서가 아니라 배치에 달려 있다. balance와 boundary 가운데 맞춤을 포함한 grid의 모든 결과는 같은 group 사각형 검사를 거치며, seed가 정해진 무작위 operation 순서가 매 단계 뒤에 불변식을 검사한다.
- 반론: 모든 child의 같은 몫은 중첩된 group card 안의 card를 바깥 group 옆의 card보다 짧게 그린다. 각 header가 자기 group card의 몫 안에 있기 때문이다. 답: 몫은 cut의 child의 몫이고, 사람은 그것을 group card의 사각형으로 본다. content card를 최소 아래로 그릴 balance는 모든 operation처럼 거부되며 그 card를 밝힌다.
- 거부된 split이나 group은 거부 문구가 content card를 가리키도록 최소 없이 다시 실행되었다. library가 group card가 box와 head를 더하기 전에 split을 판정했기 때문이다. 두 번째 실행은 library의 답을 우회한다. group은 box와 그 head를 포함하는 library의 operation 하나이고, library는 최소보다 작은 가장 깊은 node를 그려진 크기로 가리키므로 한 번의 실행이 거부를 준다.
- page는 card의 element를 layout library가 만든 순서로 나열하고 모든 group card element를 모든 card 앞에 두었으므로, `core.card.*` element의 목록과 `Tab` key가 배치가 아니라 split의 이력을 따랐고, mygo는 workbench order를 따랐다. 원인은 library의 card element 삽입이므로, library는 host가 주는 순서, 기본으로 grid의 reading order로 card element를 유지하고, workbench는 workbench order를 준다. 반론: 순서를 바꾸면 element를 옮기므로 focus를 잃고 frame을 다시 load한다. 답: library는 자리가 순서와 맞지 않는 element만 옮기며 focus를 가진 element는 옮기지 않고, page의 card는 frame이 아니라 native view를 담는다.

크기 규칙은 다음과 같이 정해졌다.

- space의 모든 layout operation은 크기 규칙 하나, 곧 저장된 tree에 대한 REMOVE와 ADD의 조합([크기 규칙](#크기-규칙))을 따르며, 이 규칙은 layout operation의 manual(F961)에서 골랐다. 그것은 operation마다의 규칙을 대체한다. 뺀 card는 fill order에 따라 이웃 하나에 공간을 주었고, split은 split한 card만 반으로 나눴고, 놓인 card는 더 얇은 이웃의 절반을 가졌으므로, 같은 크기의 row가 operation마다 같지 않게 되었고 경우마다 자기 분기가 필요했다. 규칙 하나로 고른 row는 모든 add와 remove 뒤에도 고르게 남고, 방금 더한 node의 remove는 fraction을 되돌리며, 모든 operation은 case 한 벌이 TypeScript와 Go에서 검사하는 조합이다. 규칙은 저장된 tree를 유일한 형태로 함께 가진다. space layout, `environment.json`의 grid(`{root}`), `core.layout`의 보고는 tree만 담으며, split한 card를 나누는 것과 grid를 balance하는 것 사이를 고르던 설정 `cardSplit`은 제거되었다.
- 모든 규칙은 fraction으로 일한다. kid는 자기 level의 extent에서 고정 비용, 곧 corridor, fixed card, box의 head와 frame을 뺀 것의 자기 fraction으로 그려지며, gap의 변경은 모든 fraction을 유지한다. fixed card는 그 level의 비용이고, fixed card가 아닌 kid의 px 크기는 fraction을 받는 kid와 나누며 그들에게 최소 크기 하나를 남긴다. 그러면 operation이 kid 안에 더하거나 빼는 비용을 fraction을 받는 kid가 내고, fixed card는 그 전과 뒤에 같은 크기로 그려지기 때문이다.
- group card의 생성은 그 그려진 결과로 판정하는 library의 operation 하나이고, 거부는 operation이 최소 아래로 옮기는 가장 깊은 node를 그 content의 크기로 밝힌다. 최소 없이 다시 실행하는 두 번째 run은 library 대신 답했고 결코 그려지지 않는 크기를 밝혔기 때문이다.
- canonical 병합은 그려진 크기를 유지한다. kid가 px 크기를 유지하는 cut에 fraction을 받는 kid를 들이는 합침은 fixed card가 아닌 각 px kid를 REMOVE가 그것을 줄이기 전에 그 그려진 크기로 쓴다. 더 크게 그려졌던 px kid가 저장된 크기로 돌아가면 그 안의 card가 넓이 없이 남았기 때문이다.

크기 규칙의 review는 다음 반론에 답했다.

- 반론: 사각형에서 tree를 읽는 규칙은 line이 우연히 맞춰질 때 결과가 바뀐다. 답, 받아들임: 저장된 layout은 canonical tree이고 사각형은 그것에서 나온다.
- 반론: 모든 operation에서 고르게 남는 고른 level은 모든 layout에 대한 불변식 하나로 기술할 수 없다. 답, 받아들임: I7은 각 primitive가 유지하는 비율을 기술한다. 고름은 고른 level에서 그것으로부터 따라 나오며, I10은 역을 기술한다.
- 반론: move가 지나가는 동안 member 하나인 group card는 drop target을 가질 수 없다. 답, 받아들임: group card는 target이 정해진 뒤 operation이 commit될 때 줄어든다.
- 반론: card마다의 최소는 중첩된 group card의 header와 gap을 놓친다. 답, 받아들임: 최소는 header와 gap을 고정 비용으로 재귀적으로 계산되며, 거부는 그 node를 밝힌다.
- 반론: 사람이 고르지 않게 크기를 정한 card에 drop할 때 같은 몫은 그 크기 조정을 없애므로, drop은 어디서나 target의 절반을 가져야 한다. 답, 일부 받아들임: 모든 add에 규칙 하나가 성립하지만, 고르지 않은 level에서는 target만 절반을 내고, 고른 level에서 split 버튼과 agent open은 같은 몫으로 넣는다. 반복된 split이 고르게 남기 때문이다(F957).
- 반론: 제거 뒤 tree에서 계산한 target은 pointer 아래에서 움직인다. 답, 받아들임: hit 영역은 현재 layout에 그려진다. 결과만 제거 뒤에 계산되며 빈 slot이 target이다.
- 반론: 한 화면 line 위의 중첩된 side는 구별할 수 없다. 답, 받아들임: 그것은 깊이 순서의 띠를 받고, 같은 결과는 한 띠를 공유하며, run은 drag가 line에 들어온 anchor로 고르고, 표준 폭에 너무 작은 card는 그 띠를 한 비율로 좁힌다.
- 반론: group header의 drop은 side가 필요하고, drop의 side에 대한 비율 규칙은 모양에 따라 다르게 정한다. 답, 받아들임: 조합 표는 group card의 header와 tab을 나열하며, 그것은 group card에 대한 `core.card.move` `centre`의 side인 그 plane의 root 오른쪽 끝에 더하고, 비율 규칙은 남지 않는다.
- 반론: 가장자리 drop은 새 card에 preview가 보이는 zone의 크기를 줄 수 있다. 답, 거부함: M은 언제나 그것이 들어간 level의 같은 몫을 받는다. 둘로 된 새 level은 1/2을 주므로 가장자리도 다른 모든 add와 같은 규칙을 따른다.
- 반론: 사람이 크기를 정한 고르지 않은 level은 모든 kid가 add를 낼 때 그 크기 조정을 잃는다. 답, 받아들임: 고르지 않은 level에서는 N만 내고, 다른 모든 kid는 크기를 유지한다.
- 반론: level이 줄어들 때 원래와 target level 밖의 변경을 배제할 수 없다. 답, 받아들임: I8은 canonical 병합 뒤의 국소성을 기술한다.
- 반론: I7과 I10은 I1, I2처럼 그려진 크기로 판정할 수 있다. 답: 그려진 비율은 저장된 비율이 아니다. cut은 kid에게 fraction을 주기 전에 고정 비용을 먼저 빼고, 그 비용은 gap, head, node 주변의 kid에 따라 바뀐다. 그래서 그려진 비율의 기준은 fraction이 정확한 layout을 실패로 판정하고, 비용을 상쇄하도록 fraction을 고쳐 쓴 layout만 통과시켰다. I7과 I10은 저장된 tree의 fraction으로 판정하고, I1과 I2는 그려진 사각형으로 판정한다.
