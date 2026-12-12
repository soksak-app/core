# 하나의 spec으로 정하는 spec surface 레이아웃 (F2183)

[English](spec-layout-plan.md)

기준: integrate/round4 92785c563b. 목표: page, mygo, gpuikit이 spec surface
(clubhouse ui/room.json 등)의 모든 노드를 생성된 하나의 규칙으로 배치하고,
공유 케이스가 그려진 것뿐 아니라 배치된 rect를 검사한다. 규칙 출처:
docs/spec/spec-renderer.md, docs/spec/plugin-ui.md,
docs/spec/components/generic.json, card.json의 look.

## 1. 목록

자세한 표(규칙, page/mygo/gpuikit file:line, 같음/다름, spec에 맞는 쪽)는
영문판 spec-layout-plan.md 1절에 있다.

- 규칙 20개. 16개는 세 호스트 모두 생성 코드이고 텍스트상 같다.
- 4개가 다르다: R1, R2(루트와 레이어 자리, 호스트마다 손 코드), R9(scroll의
  최소 높이), R10(mygo의 fill basis).
- room.json의 composer는 루트가 flex column이고 그 안의 fill Column이 자랄 때
  (page, mygo) 아래에 서고, 그렇지 않을 때(gpuikit, R1) 내용 아래에 선다.
- 사실: gpuikit `fill`에는 flex가 없다. 추측: composer를 위에 그린 tauri,
  wails 앱은 F2177이 page 루트에 높이를 주기 전 빌드였다. page의 S1
  케이스로 판정한다.
- 지금 어떤 케이스도 rect를 검사하지 않는다.

## 2. 메커니즘

- kind별 스타일은 이미 각 컴포넌트의 `look`에서 생성된다. 어긋남의 원인은
  호스트마다 트리 둘레에 손으로 쓴 자리(R1, R2, R17, R19)와, 하나의 look
  키(grow, scroll, fill)를 생성기 안에서 프레임워크마다 따로 번역한 데 있다.
- 생성: generate-components.mjs의 레이아웃 표 `LAYOUT` 하나가 각 레이아웃
  키를 프레임워크별 출력으로 옮기고, 모든 emitter가 그 표를 읽는다.
- 생성: 루트 자리. 모든 호스트가 트리를 생성된 cardSpecSurface 안에
  그린다. 자리 자체(카드 slot, 레이어 frame, section)는 크기만 주는 얇은
  손 어댑터로 남는다.
- 손 어댑터로 유지: windowed list(측정, 스크롤, 보고). 호스트의 스크롤 상태와
  이벤트를 읽기 때문이다. 그 상자들은 생성 컴포넌트이고 계산은 공유
  케이스가 있는 specListRows다.
- 호스트별 `specLayout(node)` 함수는 두지 않는다. 같은 look을 두 번 갖게
  되기 때문이다. kind의 생성 컴포넌트가 곧 그 노드의 specLayout이다.

## 3. 케이스

docs/spec/cases/spec-layout.json: 각 케이스는 spec 트리, surface 크기,
이름 붙은 노드의 기대 rect {x, y, w, h}(빠진 키는 검사하지 않음)를 갖는다.
기본 scale(글자 13, radius 6: u-2 4, u-3 6, u-4 8, u-6 12; bw 1;
set-badge-h 20)로 계산하고 호스트는 0.5pt 안에서 비교한다.

## 4. 전환 순서

1. R1/R2 루트 자리(모든 자리에서 생성된 cardSpecSurface).
2. R10 fill basis, R9 scroll 최소 높이(각각 LAYOUT 한 줄).
3. R12/R14 고정 버튼 옆 fill 입력의 행 나눔.
4. 밴드와 정렬(이미 같음, 케이스로 지킨다).

## 5. 개정: 숫자 배치 모델 하나와 solver 하나

자세한 내용은 영문판 5절. 요약: 6a4baeb40c에서 7개 케이스가 세 호스트 모두
통과하지만, 여전히 세 flex 엔진(CSS flex, mygo ui, taffy)의 기본값을
호스트마다 매핑으로 고정하는 구조라 다시 어긋날 수 있다. spec surface에서는
엔진을 쓰지 않고, 명시적인 숫자 규칙(stack 축, padding, gap, cross 정렬,
자식 크기 px/content/fill 가중치, anchor)만으로 rect를 계산하는 순수 함수
solver를 docs/spec/spec-layout.md에 단계별로 정의하고 JS, Go, Rust에 같게
구현한다. 호스트 입력은 텍스트 측정뿐이고, 각 노드를 계산된 rect에 절대
배치한다.

## 6. 개정: 엔진 하나, 구현 하나

영문판 6절 요약: 세 이식(5절)은 여전히 구현 셋이다. Rust crate
`packages/layout` 하나가 gpuikit이 이미 쓰는 taffy 0.15.1을 감싸 tree, seat,
측정으로 rect를 한 번에 준다. gpuikit은 native로, page는 wasm32로(브라우저),
mygo는 같은 .wasm을 wazero로(cgo 없음)쓴다. 모든 호스트는 rect에 절대 배치한다.
텍스트는 2단계에서 cosmic-text 0.19와 같은 폰트로 crate 안에서 잰다. native와
wasm은 비트 단위로 같아야 한다. 오프라인 확인: taffy 0.15.1, cosmic-text 0.19.0,
swash, wasm32 target은 있음. wazero는 Go 모듈 캐시에 없어 한 번 받아야 한다.
5절의 세 이식은 이 개정이 도착하기 전에 만든 것이며 crate로 대체한 뒤 지운다.
