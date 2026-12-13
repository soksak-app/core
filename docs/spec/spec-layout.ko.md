# Spec surface layout

[English](spec-layout.md)

이 명세는 spec surface(`spec-renderer.ko.md`)의 각 node가 서는 자리를 정한다. node의 자리는 tree의 layout, seat의 크기, text의 측정 크기로부터
solver 하나가 계산한 숫자다. page, mygo, gpuikit은 같은 solver를 돌리고 각 node를 계산된 rectangle에 절대 배치한다. 어떤 host도 spec
surface를 자기 layout engine으로 배치하지 않으므로, 같은 입력은 모든 host에서 같은 rectangle을 준다. host가 주는 입력은 text의 측정뿐이며,
같은 font가 같은 측정을 주는지는 별도의 검사다(F2181).

## Node의 layout

drawn tree의 각 node는 generator가 component의 look(`components/*.json`)과 node의 props로 쓴 layout을 가진다. 모든 field는 값을 가지며
host에 맡기는 값은 없다.

| Field | 값 | 뜻 |
| --- | --- | --- |
| `axis` | `row`, `column` | node가 children을 쌓는 축(main axis), 다른 축은 cross axis |
| `padding` | `[top, right, bottom, left]` points | node의 box와 children 사이의 공간 |
| `gap` | points | flow에 선 두 child 사이의 공간 |
| `cross` | `start`, `center`, `end`, `stretch` | 자기 cross 크기를 주지 않는 child의 main axis 가로 방향 자리 |
| `width`, `height` | `{px: n}`, `"content"`, `{fill: w}` | holder 안에서 각 축의 크기: 고정 길이, 내용, 또는 holder가 main axis에 남긴 공간의 가중치 w > 0 몫 |
| `min` | `[width, height]` points | 각 축의 최소 크기 |
| `scroll` | `none`, `y` | scroll y node는 children을 무한 높이로 배치하고 자기 높이로 보여 준다 |
| `border` | `[top, right, bottom, left]` point | 각 변의 border 폭, padding 바깥 |
| `margin`, push | `[top, right, bottom, left]` point | box 바깥 자리. push node는 main axis의 남은 자리를 자기 앞에 둔다 |
| `justify` | `start`, `center`, `between` | main axis에서 flow children의 자리 |
| `align` | 없음, 또는 `cross`의 값 | holder의 main axis를 가로지르는 이 node의 자리, holder의 `cross`보다 앞선다 |
| `basis` | 없음, point 또는 `content` | fill이 시작하는 main 크기, 없으면 0. basis가 있는 fill은 그보다 작아질 수 있다 |
| `shrink` | 예 또는 아니오 | children이 자리보다 많이 필요할 때 main axis에서 `min`까지 줄어드는지 |
| `max` | `[폭, 높이]` point | 각 축의 최대 크기 |
| `wrap`, `line_gap` | 예 또는 아니오, point | children이 holder 폭에서 줄로 나뉜다. 두 줄 사이 간격이며 없으면 `gap`이다 |
| `reverse` | 예 또는 아니오 | flow children이 main axis의 끝에서부터 선다 |
| `columns` | 없음, 또는 track들 | children이 grid에 한 줄씩 선다. track은 길이, content 폭, 자리의 몫, 또는 최소 길이 이상인 같은 폭의 column들이다 |
| `place` | 없음, 또는 `[top, right, bottom, left]` offset | node가 flow 밖에서 holder border 안쪽으로부터의 offset에 서고, offset이 없는 축에서는 가운데 선다 |
| `anchor` | 없음, 또는 edge가 `top`, `bottom`, `left`, `right`인 `{edge, offset}` | anchor node는 holder의 flow 밖에서 holder padding 안쪽 그 edge로부터 offset에 선다 |

holder의 cross axis에서 `fill`은 그 child에 대한 `cross` `stretch`처럼 holder의 cross 공간 전체를 뜻한다.

### Component의 layout

Component는 배치를 spec의 field `layout`에 적는다. 각 part와 modifier도 `layout`을 가지며, `items`는 component의 모든 child의 배치다. 이 field는
layout engine의 입력 데이터이며 stylesheet가 아니다. 이름과 뜻은 shorthand가 아닌 CSS 속성을 따른다. 속성과 keyword의 목록은
`packages/layout/css/style.mjs` 하나뿐이고, 형식은 `component-layout.schema.json`에 있다. 색, 테두리의 색, 모서리, 그림자, 글꼴은 `look`에 남는다.
`scripts/component-layout.mjs`가 이 field를 읽으며, 모르는 속성, shorthand, 모르는 길이, 틀린 keyword를 파일과 경로를 밝히고 거부한다.

| 값 | 뜻 |
| --- | --- |
| keyword, `"50%"`, `0` | CSS가 읽는 그대로다. `flex-grow`, `flex-shrink`, `aspect-ratio`는 0 이상의 수를 받는다 |
| `"u-3"` 같은 이름 | chrome metric, scale의 단계, 또는 선 두께 `bw`의 길이 |
| `{"prop": name}` | node의 prop이 가진 수 |
| `{"share": name}` | 선언된 비율을 퍼센트로 |
| `{"sum": [...], "less": [...]}` | 앞의 길이의 합에서 뒤의 길이를 뺀 값 |
| `{"times": [...], "negative": true}` | 곱. `negative`가 있으면 음수 |

`layoutParams`는 layout만 읽는 prop을 적는다. Modifier는 prop이 맞는 동안 자기가 적은 속성을 바꾼다. Generator는 component의
layout을 `packages/layout/kinds.json`의 그 kind에 `{holder, layout, items, parts, modifiers}`로 쓴다. 이때 look의 배치 key는 쓰지 않으므로, 한
kind의 배치는 하나뿐이고 engine은 그것만 읽는다. `layoutTokens`에는 layout이 읽는 길이와 비율의 이름이 있다. 아직 layout을 적지 않은 component의
kind는 look에서 나온다.

Component의 자리는 layout이 정하므로, `layout` 옆의 field `place`는 거부한다. `scripts/component-layout.mjs`의 `PLACE_KEPT`는 host나 view 문서의
kit이 아직 `place`로 자리를 정하는 component의 닫힌 목록이며, 각각 이유가 있다. 그것을 끝내는 commit이 목록에서 이름을 뺀다.

Workbench의 region을 tree로 옮기는 commit은 그 region의 손으로 쓴 CSS도 함께 지운다.

## Solver

`solve(tree, seat, measure)`는 tree, seat 크기 `{w, h}`, 그리고 leaf node(text, field)의 내용 크기 `{w, h}`를 최대 `width` 폭으로 주는
`measure(node, width)`로부터 seat 기준 각 node의 rectangle `{x, y, w, h}`를 돌려준다. root는 seat를 차지한다: `{0, 0, seat.w, seat.h}`.
`h`가 null인 seat, 곧 scroll하는 page 안 region의 seat는 content의 높이를 갖고, root의 rectangle이 그 높이를 준다.
rectangle이 정해진 각 holder는 다음 단계로 children을 배치하고, 각 child도 같은 방법으로 자기 children을 배치한다.

0. solver가 읽기 전에 leaf의 각 측정 크기를 축마다 다음 1/64 point로 올린다. Chrome LayoutUnit의 grid이며, Chrome은 측정한 text 폭을
   다음 1/64로 올려 배치한다(`packages/workbench/test/layout-unit.test.mjs`가 잰다). engine이 모든 host의 측정을 이렇게 올리므로, 한
   host의 shaper가 25.840332, 다른 host가 25.84375를 주는 text는 둘 다 25.84375에 선다.
1. holder의 공간은 rectangle에서 padding을 뺀 것이다. `main`은 main axis 길이, `crossRoom`은 cross axis 길이다.
2. anchor child는 flow를 떠난다. 나머지가 순서대로 flow children이다.
3. 각 flow child의 cross 크기: cross axis의 `{px}`, `fill`이거나 holder의 `cross`가 `stretch`이면 `crossRoom`, 아니면 내용 cross 크기(4단계).
   그 축의 `min` 이상, `crossRoom` 이하.
4. node의 한 축 내용 크기: leaf는 알려진 폭 또는 holder 공간을 `width`로 한 `measure(node, width)`, holder는 flow children 내용 크기를
   축 방향으로 더한 값(가로 방향은 최댓값)에 gap과 padding을 더한 값.
5. main 크기가 `{px}`나 `"content"`인 flow child는 그 길이(`min` 이상)를 갖는다. `used`는 그 합에 모든 flow children 사이 gap
   (`gap × (n - 1)`)을 더한 값이다.
6. 남는 공간은 `free = max(0, main - used)`이고, scroll `y` holder도 자기 높이를 main 길이로 같게 계산한다. 가중치 `w`인 각 `fill`
   child는 0부터 `free × w / W`(W는 가중치 합)를 갖되 `min` 이상이다. 그래서 scroll 안의 fill child는 scroll 높이를 갖고, 더 큰 내용은
   넘쳐서 scroll의 content가 된다. page의 `overflow-y: auto` flex column과 같다(Chrome 측정: 높이 400 scroll에서 내용 120과 520일 때 모두
   fill 400, scroll 높이 520). fill child는 고정 child나 내용 child의 공간을 빼앗지 않는다.
7. flow children은 공간의 시작부터 main axis를 따라 앞 child와 gap 다음에 선다.
8. 가로 방향으로 child는 holder의 `cross`에 따라 공간의 시작, 가운데(`(crossRoom - size) / 2`), 끝에 선다. `stretch`와 `fill`은 시작에서
   공간 전체로 선다.
9. anchor child는 각 축에서 내용 크기(또는 `{px}`, `fill`이면 공간)를 갖고 holder padding 안쪽 자기 edge로부터 `offset`에 선다. 다른 축은
   8단계대로 선다.
10. wrap holder의 줄과 columns의 줄은 holder의 남은 높이를 똑같이 나누고, 각 child는 자기 줄 안에서 `cross`대로 선다. reverse
    holder의 줄은 시작에 모인다.
11. scroll `y` holder는 자기 rectangle을 유지한다. children은 7, 8단계 자리에서 scroll offset을 뺀 곳에 서고, solver는 rectangle과 함께
    content 높이를 돌려준다.

모든 숫자는 frame factor 1의 window point다. solver는 반올림하지 않으며 host는 칠할 때만 device pixel로 반올림한다.

## Drawn tree

host는 engine에 layout node가 아니라 drawn tree를 보낸다. 각 drawn node의 kind, path, props, children, seat, kinds table
(`packages/layout/kinds.json`, generator가 각 component의 look과 modifier로 쓰고 그 이름의 목록 `tokens`를 함께 쓴다: scale의
step, chrome metric, theme 길이)이 이름 붙인 각 token의 point 길이, 각 leaf의 box다. engine은 각 kind의 look과 prop이 성립하는
modifier의 look을 읽고, component의 length parameter를 이름하는 높이나 폭은 node의 그 prop 길이로 두고, `square` node의 폭은 고정 높이와 같게
하고, border가 있는 각 변의 padding에 border 폭 `bw`를 더하고, root들을 생성된 root `cardSpecSurface`에 놓는다. List는 각 child를
`<path>/row/<index>`의 row part에 넣는다. windowed list는 `<path>/scroll`의 scroll 안에서, 그리지 않은 앞뒤 row의 space
`<path>/before`, `<path>/after` 사이에 선다.

holder 폭에 따른 look(`ranges`, component의 breakpoint)은 holder의 자리가 그 폭보다 좁을 때 성립하고, 성립하는 것 중 가장 좁은 것을
쓴다. page의 cascade처럼 modifier의 look이 그 위에 놓인다. padding은 쓰는 변만 이름하므로 한 변의 modifier는 다른 변을 남긴다.
generator는 table에 쓰이지도, 아무것도 배치하지 않는 목록에도, 이유를 적은 component의 빈틈 목록(`scripts/generate-components.mjs`의
`ENGINE_GAPS`)에도 없는 look key를 만나면 멈춘다.

### Leaves

leaf의 box는 그 생성 component가 그리는 box다. 모든 host는 engine이 이끄는 다음 한 절차로 잰다.

1. host는 각 leaf의 element를 holder에서 떼어 자기 content 폭에서 크기를 읽고 path별 `measure`로 준다. windowed list의 space는 폭 0과
   그것이 대신하는 row들의 높이를 갖는다. engine은 measure가 없는 leaf를 거절한다.
2. engine이 푼다. 답에서 leaf의 폭이 자기 폭과 다르면 높이가 그 폭을 따를 수 있으므로(감긴 text, 여러 줄 field) 답은 그런 각 leaf의
   폭을 path별로 담은 `ask`를 갖는다.
3. host는 물어본 각 leaf를 그 폭에서 재어 `[폭, 높이]`를 path별 `heights`로 주고 다시 푼다. heights를 가진 input의 답에는 `ask`가
   없고, 그 rectangle이 배치다.

### Placement

각 host는 모든 node를 holder box 기준, holder border 안쪽의 rectangle 자리에 absolute box로 그리고, 어떤 node도 자기 flex로 배치하지
않는다. `scripts/check-spec-layout.mjs`는 이름 붙인 adapter 밖 renderer의 layout 호출을 거절한다. scroll `y` holder는 content 높이의
space를 가져 content가 scroll된다.

### Workbench regions

`workbench-regions.json`은 workbench의 모든 region(title bar, sidebar, 설정의 계정)을 그 region이 그리는 생성된 component, 그리고 region을
손으로 배치하는 각 host 함수와 그 layout 호출 수와 함께 적는다. `scripts/check-workbench-regions.mjs`는 어떤 region도 이름 붙이지 않은 손
배치 함수와 component를 거절하고, 기록보다 큰 수를 거절한다. 기록된 수는 내려가기만 한다. `engine`은 모든 host에서 사각형이 solver에서 나오는
region에서 true다.

### The recorded placement

각 host는 status `core.ui.layout`을 선언한다. `surfaces`는 그려진 각 spec surface의 마지막 배치이며 surface 순서다. 각 항목은 surface id인
`surface`, engine의 정확한 마지막 input인 `input`(`drawn`, `seat`, `lengths`, `measure`, `heights`), `rects`나 거절의 `error`를 담은
`answer`, host가 마지막 frame에서 배치한 각 path의 box `[x, y, w, h]`를 scroll이 없을 때 seat 기준으로 담은 `drawn`을 갖는다. 거절은
host의 error이기도 하다.

`scripts/compare-spec-layout.mjs`는 `sok`으로 host들의 status를 읽어 단계별로 비교한다. input의 key, 답, 그리고 각 host의 그려진 box와 그
host 자신의 답 순서다. 숫자는 32-bit float로 같아야 하고 허용 오차는 없다. web view는 길이를 1/64 단위로 가지므로
page host의 box는 rectangle을 그 격자로 내린 값이다. 처음 다른 단계가 원인이다. 다른 input은 그것을 준 host의
결함, 같은 input에서 다른 답은 engine module의 결함, 답과 다른 box는 그 host 배치의 결함이다.

## Cases

`cases/spec-layout-solver.json`은 layout node를, `cases/spec-layout-drawn.json`은 drawn tree를 seat, 측정, 기대 rectangle과 함께
갖는다. native crate, page module, mygo module은 이를 정확히 낸다. `cases/spec-layout.json`은 각 case를 spec tree, seat 크기, 이름 붙은
node의 기대 rectangle로 갖고, 각 host는 자기 측정으로 engine rectangle에 tree를 그려 0.5 point 안에서 낸다.
