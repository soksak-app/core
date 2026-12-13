# 배치 엔진 밖의 카드 격자 (F2190)

[English](card-grid.md)

크기의 규칙은 `packages/soksak/docs/layout.md`의 R5다. 사본이 셋이다: `packages/soksak`(TypeScript), mygo의 `layout` package(Go),
gpuikit의 `layout` module(Rust).

## 순수 CSS가 주는 것

`node packages/placement/css/compare.mjs --seed 7 --count 300`은 무작위 tree를 flex style(`css/grid-css.mjs`)로 쓰고 Chrome과
라이브러리를 비교한다. style에는 plane의 크기가 필요 없다. 몫의 100배가 `flex-grow`, frame이 `flex-basis`, 안의 비용이 최소 크기다. px 크기는
비율대로 줄고 fixed card는 마지막에 줄며, px 크기 옆의 kid는 최소 카드 하나에서 자기 몫만큼을 최소로 가진다. 칸마다 tree 300개이고, 숫자는
0.25포인트 넘게 다른 tree의 수, 괄호는 그중 모든 cut이 비용을 담고 간격이 온전한 tree의 수다.

| tree | 1600 x 1000, gap 1 | gap 12 | 900 x 600, gap 1 | gap 12 | 200 x 150, gap 1 | gap 12 |
| --- | --- | --- | --- | --- | --- | --- |
| 몫 | 0 (0) | 0 (0) | 0 (0) | 0 (0) | 0 (0) | 8 (0) |
| px 크기 | 0 (0) | 0 (0) | 4 (0) | 6 (0) | 194 (24) | 228 (18) |
| group card | 0 (0) | 0 (0) | 0 (0) | 0 (0) | 12 (0) | 191 (0) |
| px 크기와 group card | 0 (0) | 8 (5) | 25 (13) | 51 (18) | 236 (7) | 271 (3) |

괄호 안의 tree 중 읽어 본 것(900 x 600, gap 1의 셋)은 아래 사례 B로, 방이 최소 카드 하나보다 작다. 나머지는 하나씩 읽지 않았다. 같은
곳의 가장 큰 차이는 0.03포인트이며 Chrome의 1/64 격자다. 이 style로 Taffy는 돌리지 않았다.

## 다른 사례 셋, gap 12, 최소 카드 126 x 96

| 사례 | 라이브러리 | CSS |
| --- | --- | --- |
| A. 900 x 600의 두 row. 각 row에 높이 400인 card와 card의 column이 있다 | row는 각각 294, card는 186 | row가 각각 412를 지켜 둘째가 plane을 벗어난다 |
| B. 80 x 600에서 폭 100인 card와 몫을 가진 card | 0과 68 | 0과 126이며 plane을 벗어난다 |
| C. 80 x 600에 나란한 card 여덟 | 간격이 80 / 7 = 11.43 | 간격이 12로 남아 마지막 card가 84에 선다 |

셋은 같은 일이다. cut의 방이 style이 요구하는 것보다 작고, R5는 plane을 정확히 덮는다. 답은 그 cut의 방에 달렸고 방은 위의 cut에서 나온다.
그래서 배치 전 단계는 root부터 아래로 tree의 크기를 모두 정해야 하며, 그러면 flex가 정할 것이 남지 않는다.

## 결정

1. 함수 하나 `sizes(tree, plane, gap, least, heads, frames)`가 R5의 보정이 아니라 R5 전체를 준다. 격자의 동작도 배치 없이 그 답이 필요하다.
   split, close, drag는 시험 tree의 크기를 정하고 최소 카드보다 작으면 거절한다(`soksak.ts`에서 `derive`의 호출부가 정의 밖에 15개다). 같은
   tree의 크기를 정하는 방법이 둘이면 넷째 사본이 된다.
2. style은 case의 두 번째 의견으로 남는다. 모든 cut에 방이 있는 case는 Chrome이 확인한다.
3. `lines(cards, gap)`이 rect에서 rule과 divider를 준다.

## 코드가 따르지 않는 R5의 규칙

"간격과 frame을 여전히 담지 못하는 cut은 축의 간격을 반으로 줄인다"고 하지만, `derive`는 상한을 준 간격이 원래 간격과 같으면 방이 없다고 알린
cut이 있어도 반복을 끝낸다(`soksak.ts:342`, `lay.go`와 `grid.rs`의 같은 반복). 사례 A는 간격 12가 온전한 채 끝난다. 반복이 돌았다면 원인이 px
크기인데 사례 A가 간격을 잃는다. 그래서 코드만이 아니라 규칙이 틀렸다. 간격은 모든 사슬의 간격, frame, head가 plane에 들어가는 가장 큰 `u`이고
원래 간격을 넘지 않으며, px 크기는 간격을 줄이지 않는다. tree와 plane에서 반복 없이 나오는 숫자 하나다.

## 사본과 호출부

| 사본 | 호출부 |
| --- | --- |
| `packages/soksak/src/geometry.ts`, `soksak.ts`의 `derive`, `lay`, `kidSizes` | `soksak.ts`. 그 위의 `dom.ts:334`, `plane.js:2270`, `group-tree.js`, `stored-layout.js`, `verify.js` |
| mygo의 `lay.go`, `geometry.go` | `grid.go`, `cuts.go`, `state.go`. 그 위의 `group_cards.go:95`, `:126` |
| gpuikit의 `geometry.rs`와 `grid.rs`의 크기 계산 절반 | `grid.rs`. 그 위의 `cards.rs:702`, `groups.rs:708` |
| `device-grid.js`, `device_grid.go`, `device_grid.rs` | `plane.js:2294`, `:2300`, `:2428`, `:2431`. `cards.go:41`. gpuikit의 호출부는 추적하지 않았다 |

`grid.go`와 `grid.rs`는 크기 계산 옆에 동작(split, close, drag, 대상 찾기)을 담는다. 두 함수는 크기 계산을 대신하고, 동작은 통째로 옮길
때까지 남는다.
