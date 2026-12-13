# Chrome에서 읽은 배치 엔진의 사례

[English](README.md)

배치 엔진(`packages/layout`, [spec surface의 배치](../../../docs/spec/spec-layout.ko.md), F2183)은 CSS 스타일의 트리를 받고, 그 답의 기준은
Chrome이다. 이 폴더에는 트리를 headless Chrome에서 배치하는 도구와 그 도구가 쓴 사례가 있다. 여기의 도구는 어떤 엔진도 알지 못한다.
사례는 트리, 자리, 잎의 크기, Chrome의 사각형이다.

## 사례

`cases/<set>.json`은 `{summary, source, chrome, cases}`이며 `chrome`은 측정한 버전이다. 사례는 `{name, seat, tree, measure, rects}`이다.

- `tree`: 노드 `{id, style, children}`. `style`은 CSS 이름을 가진 CSS longhand 속성을 담는다(속성과 값의 목록은 `style.mjs`). 숫자는 px
  길이이고, `flex-grow`, `flex-shrink`, `aspect-ratio`에서는 단위 없는 숫자이다. 문자열은 키워드나 백분율(`"50%"`)이다. 각 노드는
  `display`, `box-sizing`, `position`을 적는다. 적지 않은 다른 속성은 CSS 초깃값을 가진다.
- `seat`: 트리를 담는 블록의 정해진 크기 `{w, h}`. 축의 값이 null이면 내용의 크기이다. 트리는 시작점에 맞추는 flex 행의 항목으로 자리의
  시작점에 선다.
- `measure`: 내용이 있는 각 잎의 `{id: [width, height, least]}`. 내용의 너비와 높이, 그리고 가장 긴 단어의 너비이며 잎은 그보다 좁아지지
  않는다. `least`가 없으면 내용은 줄어들지 않는 상자이다.
- `rects`: `{id: {x, y, w, h, content}}`. 자리를 기준으로 한 반올림하지 않은 border box이고, 상자가 없는 노드(`display: none`)는 null이다.
  `content`는 `overflow-y: scroll`인 노드에 있으며, CSSOM View의 `scrollHeight`이다. 테두리 안에서 스크롤하는 것의 높이이고 자신의 높이보다 작지 않다. 스크롤바는 자리를
  차지하지 않는다.

Chrome은 각 길이를 1/64 px로, 테두리를 정수 px로 자른다. 사례의 사각형에는 이 자름이 없다. `measureFine`이 사례를 64배 크기로 배치하고 그
사각형을 64로 나눈다. 반올림하지 않는 엔진은 각 숫자를 사례의 1/64 px 안에서 준다.

## 도구

- `chrome.mjs`: `measure(cases)`가 Chrome의 사각형을, `measureFine(cases)`가 격자의 자름이 없는 사각형을 준다.
- `import-taffy.mjs <taffy의 checkout>`은 taffy의 flexbox fixture(MIT, `LICENSE-taffy`)로 `cases/taffy.json`을 쓴다. border-box 사각형을
  다른 Chrome이 준 taffy의 `tests/xml`과 비교하고 다른 점을 모두 출력한다. 자리를 차지하는 스크롤바가 있는 fixture와, 사례에서는 고정
  높이의 내용이 되는 줄바꿈 글이 있는 fixture이다.
- `region-styles.mjs [--write] [--drop] [<group>...]`는 workbench 구역의 사례가 적은 사각형을 Chrome의 사각형과 비교한다. 각 부품의 CSS는
  `regions/<group>.mjs`에서 읽고 페이지의 부품이 필요 없으므로, 호스트가 구역을 그리기 전에도 비교한다. 새 그룹은 자기 표를 그곳에 더하고,
  `layout-css-regions.test.mjs`가 그 표를 Chrome과 맞춘다. `--write`는 `cases/regions-<group>.json`을 쓰고, `--drop`은 선언을 하나씩 뺐을 때
  달라지는 사각형을 센다. 표는 부품을 prop의 함수로 적거나 데이터로 적는다. 데이터는 `layout`, prop의 `modifiers`, slot의 자리를 가진 `parts`,
  컨테이너의 폭보다 좁을 때의 `below`이다. grid처럼 사례의 형식에 없는 값을 쓰는 사례는 비교만 하고 쓰지 않으며, `--write`가 그 이름을 출력한다.
- `random.mjs <seed> <count>`는 무작위 트리의 입력을 출력한다. 시드만이 트리를 정한다. `reduced`는 실패한 입력을 여전히 실패하는 가장 작은
  입력으로 줄인다.
- `find.mjs [--write] [--module <file>] <seed> <count>`는 엔진이 Chrome과 다른 사각형을 주는 무작위 트리를 가장 작은 트리로 줄여 종류별로
  출력한다. `--write`는 새로운 종류마다 사례 하나를 `cases/found.json`에 더한다.
- `engines.mjs`는 엔진을 실행한다. Node의 wasm32 모듈과 native crate(`examples/layout_solve.rs`)이다. 프로그램으로 실행하면 입력의
  각 줄에 대한 native crate의 답을 출력한다.

## 사례가 확인하는 것

`packages/workbench/test/layout-css-cases.test.mjs`는 Node의 모듈과 native crate로, `packages/layout/tests/css_cases_test.rs`는 native
crate로, `packages/workbench-mygo/src/layout_css_cases_test.go`는 wazero의 모듈로 사례를 실행한다. 각 숫자는 Chrome의 1/64 px 안에 있다.
`refused.json`은 엔진이 거부하는 글과 오류가 말하는 단어를 담는다. 무작위 트리는 같은 입력이 같은 바이트를 다시 주는 것, native crate와 모듈의
두 실행이 같은 바이트를 주는 것, 키의 순서가 아무것도 바꾸지 않는 것, 답을 위치와 크기로 다시 넣어도 사각형이 바뀌지 않는 것을 확인한다.
