# 하나의 layout engine으로 배치하는 workbench region (F2190)

[English](workbench-regions-plan.md)

목표: workbench의 모든 region을 tree 하나에서 그리고, page, mygo, gpuikit에서 `packages/layout`으로 배치한다. 수는
`scripts/check-workbench-regions.mjs`가 센다(region 25개, `docs/spec/workbench-regions.json`).

## 1. 지금 다른 것

5d42ddc042에서 잰 값: 손 배치 호출은 page 35, mygo 214, gpuikit 225이고, 생성된 component의 배치 호출은 2416, 1853, 2470이다. 각 host에
남은 것은 두 가지다.

- 생성된 component 밖의 배치 호출. 기록이 센다.
- 조립: 어떤 component가 어떤 component를 어떤 순서와 어떤 글로 담는지. 기록은 세지 않는다. 계정 행은 `settings-account-list.js`의
  `accountRow`, `components_settings.go`의 `drawAccountRow`, `components_settings.rs`의 `account_row`가 각각 조립한다. r15 capture에서
  행의 padding은 gpuikit 14 point, page는 없음이고, 두 native의 모델 추가 버튼에는 `+`가 두 번 나온다.

둘 다 없어지면 그 region은 끝난다.

## 2. region의 정의

`docs/spec/regions/<region>.json`은 surface spec(`docs/spec/plugin-ui.ko.md`)이다. `docs/spec/components`의 kind로 된 node 하나다. 각 host의
renderer는 이미 그런 tree를 풀어 생성된 component로 그리고, dispatcher는 이미 workbench kind(`settingsAccount`, `controlsButton`)를 가지고
있으므로 renderer를 새로 쓰지 않는다.

- 숫자: gap, padding, 크기, grow, anchor는 각 component의 look에 token으로 있고 generator가 `kinds.json`에 쓴다. region tree는 자기
  길이를 갖지 않는다.
- 상태: host는 자기 model에서 JSON 값 하나를 region에 준다. 상태에 따른 글은 tree(`Switch`)에 있어 어떤 host도 label을 쓰지 않는다.
- 명령: press, select, commit은 core의 명령과 params를 적고, host는 자기 registry에서 실행한다. plugin도 service도 관여하지 않는다.
- 자리: terminal card, native view, plugin surface는 engine이 사각형을 주는 leaf 하나이고, host가 거기에 view를 놓는다.

surface spec에 더하는 것. region과 plugin에 같이 쓴다.

| 추가 | 이유 |
| --- | --- |
| `Each`가 prop `key`를 받는다. 그 아래 node의 row key다 | 행의 element는 item(계정 id, 모델 행)으로 가리킨다 |
| 값 `{"draft": "<expose>"}`은 같은 행의 field에 친 글을 읽는다 | 설정 버튼은 key field의 글을 보낸다 |
| `commit.on`이 `input`을 받는다 | 식별자 field는 치는 동안 오류를 보인다 |
| controls의 field kind가 `now`에서 시작하는 draft를 갖는다 | `controlsTextInput`은 저장된 값을 보인다 |
| `settingsAccountKind`가 `tip`을 받는다 | kind 값은 label을 tooltip으로 보이는데 지금은 host마다 손으로 감싼다 |

## 3. Case

`docs/spec/cases/regions/<region>.json`은 상태, 자리, token 길이, leaf box와 그려진 node의 사각형과 item을 가진다. 모든 host는 자기
renderer로 tree를 풀어 정확히 같은 사각형을 얻어야 한다. leaf box는 case가 주므로 tree와 배치만 비교하고 글꼴은 비교하지 않는다. 같은
글꼴은 F2181이다. 그다음 app을 `scripts/measure-host-screens.mjs`로 잰다.

## 4. engine에 필요한 것 (F2183에 요청함)

settings-accounts: host가 보내는 `width`와 `height` token, 행 look의 `wrap: true`, 내용 높이의 자리. 뒤의 region: 지금 table이 버리는 look
key인 margin, justify, push, fixed, shrink, 최대 크기, 축이나 변별 padding, grid column, breakpoint, `place` anchor, 글과 간격으로 된 높이.

## 5. 순서

| 단계 | Region | 이유 |
| --- | --- | --- |
| 1 | settings-accounts | 화면의 위치 finding이 가장 많고(mygo 61, gpuikit 53) native view가 없으며 engine key가 셋만 필요하다 |
| 2 | settings-rows, settings-frame, settings-look, settings-plugins, setup | 같은 page의 나머지라 page가 자리 하나가 된다. breakpoint |
| 3 | sidebar, status-bar, space-row, project-column, title-bar | plane 둘레의 막대. 축별 padding, push |
| 4 | work-empty, home, toasts, notice-center, picker, dialogs, layers, debug | overlay와 화면. grid와 anchor |
| 5 | card, group, plane, work-area, document | native view의 자리 |

region마다: case를 먼저 쓰고 세 renderer에서 red를 본다. 그다음 각 host가 tree를 그리고, 손 조립과 손 배치를 지우고 기록을 낮추고
(`--write`), `engine`을 true로 둔다. `engine`은 모든 host가 그 region을 배치할 때만 true다.

## 6. 결정

- 계정 행과 새 계정은 설정 행의 padding(`settingsRowPad`) 안에 선다. `docs/spec/settings.ko.md`가 넓은 control을 그렇게 정한다. r15의 기준인
  page는 계정 행을 padding 없이 그리므로 page를 바꾼다.
- 모델 추가 버튼은 icon `settings-plus`와 label `모델`을 가진다. 버튼 `추가`가 icon과 label을 가지는 것과 같다.

## 7. tree의 형식으로서의 A2UI

A2UI 0ceb6de783, `@a2ui/web_core` 0.18.0(Apache-2.0)을 node 26에서 실행했다. A2UI 자신의 conformance case는 900개 중 900개가 통과하고,
1,149개는 agent 쪽 일이라 그 runner가 건너뛴다. resolver의 unit test 230개도 통과한다. 그다음 script가 우리 tree를 protocol 1.0의 component로
바꾸고 우리 kind를 catalog로 썼다. script에는 build한 A2UI clone이 필요해 이 저장소의 test가 맡을 수 없다. 그래서 결과와 함께 저장소 밖의 clone
옆에 둔다.

바꾼 tree는 우리 page renderer와 같은 node를 같은 글자와 같은 순서로 그린다. settings-accounts의 상태 셋(7, 52, 54 node)과 clubhouse 방의 4줄과
40줄(46, 274 node)이다.

| 규칙 | A2UI | 확인 방법 | 우리에게 |
| --- | --- | --- | --- |
| state의 값, 행의 값 | `{"@path"}`, 절대 경로 또는 행 기준 | 실행 | `/`, `item:/`와 뜻이 같다 |
| 해석된 param을 가진 event | 누를 때 해석하는 `event.context` | 실행 | 같다 |
| 값으로 만든 글자 | catalog의 함수 | 실행 | `format`과 같다 |
| 행의 key | 없다. template은 `key`를 거부하고, 위에 행을 넣으면 node가 다른 행의 것이 된다 | 실행 | resolver로는 불가능하다. 우리 kind의 member `key`는 형식에는 맞지만 resolver가 무시한다 |
| 입력한 글자 | data model에 쓴다 | 실행 | 다르다. 그 글자 없이 행을 다시 보내면 사라진다. catalog의 함수가 host의 draft를 읽을 수 있어 형식에는 담을 수 있다 |
| `when`, `Switch` | 없다 | 실행 | 각 kind의 속성 `visible`과 아무것도 그리지 않는 node. 숨긴 node도 해석하므로 보이는 52개에 135개를 해석한다 |
| 다른 자식 옆의 `Each` | 거부한다. 자식 목록은 모두 고정이거나 template 하나다 | 실행 | 아무것도 그리지 않는 node |
| 행에서 계산한 경로 | 거부한다 | 실행 | draft를 host가 가지는 동안 필요 없다 |
| host가 그리는 본문(`slot`, `Region`) | id로 부르는 자식. data로 고르는 자식은 거부한다 | 실행 | kind의 이름 있는 자식이 `slot`을 대신한다. tree 안의 tree는 형식이 없다 |
| 긴 목록의 window | 없다. template은 10,000행까지 그린다 | 실행 | 우리 kind의 member와 우리 resolver |
| 행 하나의 추가, 제거, 이동 | 없다. `null`은 행을 비우고 `-`는 거부하므로 목록 전체를 보낸다 | 실행 | message로는 불가능하다. 우리 `ui.patch`를 유지한다 |
| revision, stale, inert | 찾지 못했다 | 읽기만 함 | 우리 protocol을 유지한다 |
| node 수와 byte의 상한 | 목록 상한 외에는 찾지 못했다 | 읽기만 함 | 우리 상한을 유지한다 |
| 같은 data에서 자기 안의 같은 참조는 cyclic이다 | 상태가 `cyclic`인 placeholder | A2UI의 case 실행 | `Region`에 받아들인다 |
| 값이 바뀌지 않은 node는 알리지 않는다 | | A2UI의 case 실행 | 우리 resolver의 시간이 필요로 할 때만 받아들인다 |

부하가 있는 기계에서 갱신 한 번과 tree 순회 한 번의 CPU 시간이다. 한 행은 node 넷이고 값은 중앙값이다.

| 갱신 | A2UI 100행 | A2UI 1,000행 | 우리 page renderer 100행 | 우리 1,000행 |
| --- | --- | --- | --- | --- |
| 첫 구성 | 40 ms | 319 ms | 재지 않음 | 재지 않음 |
| 한 행의 글자 하나 | 0.4 ms | 4.8 ms | 매번 tree 전체 | 매번 tree 전체 |
| 모든 행이 새 값 | 8.6 ms | 30 ms | 0.7 ms | 5.7 ms |
| 위에 행 하나 추가 | 4.2 ms | 34 ms | 매번 tree 전체 | 매번 tree 전체 |

기준은 16 ms다. mygo와 gpuikit 안의 시간은 재지 않았다. A2UI에는 Rust 구현이 없고 우리 crate는 아직 없다.

| 선택 | 우리 tree를 담는가 | 비용 | 위험 |
| --- | --- | --- | --- |
| A. A2UI 형식과 그 case를 통과하는 우리 Rust resolver | 담는다. key, 조건, window, draft, tree 안의 tree는 우리 member로 둔다 | 모든 tree를 바꾼다(방은 5.8 KB에서 9.5 KB가 되고 id로 펼쳐진다). message, 함수, 검증 규칙도 Rust로 쓴다 | 버전. 0.9 이후 형식이 두 번 바뀌었고, 0.14부터 0.18까지 두 달에 호환을 깨는 항목이 40개다 |
| B. 우리 문법과 우리 Rust resolver, 맞는 규칙만 받아들임 | 담는다 | `slot`과 `Region` | 밖에서 오는 위험이 없다 |
| C. A2UI의 TypeScript resolver 그대로 | 못 담는다. 행의 key와 입력한 글자를 잃는다 | mygo와 gpuikit에 JavaScript engine이 필요하다 | 1,000행에서 기준을 넘는다 |

권고는 B다. C는 실행 결과 두 가지로 탈락한다. A는 다른 A2UI renderer가 읽지 않는 member로만 우리 tree를 담는다. 그래서 우리 tree가 다른 곳에서
그려지지 않고, 형식을 바꿔도 교환의 이득이 없다. trial이 한 방향의 변환은 기계적이므로, agent가 보낸 A2UI를 받는 surface가 필요하면 경계에
변환기를 더하면 되고 resolver는 바뀌지 않는다.

실행하지 않은 것: 우리 tree를 쓴 A2UI 0.9.1(자신의 case만 실행), A2UI의 renderer, 부분 tree의 streaming.

## 8. slot과 tree 안의 tree의 문법

- `slot`은 자식의 member이고 holder의 slot 이름을 준다. `Each`와 `Switch`는 자신의 `slot`을 그리는 node에 넘기고, 자신의 `slot`이 있는 node는 그것을
  유지한다. holder의 kind에 없는 이름은 mount에서 거부한다. `slot`이 없는 자식은 본문의 자식이다.
- `{"kind": "Region", "name", "state"}`는 그 자리에 tree `name`을 그린다. `state`는 값 하나 또는 값의 object이고, 그 tree 안의 `/`는 이것을
  읽는다. 자리의 행 key는 유지한다. node 자신은 element를 그리지 않고 `when`과 `slot`을 가진다.
- 공유 부분도 같은 kind다. `docs/spec/regions/parts/<name>.json`의 tree에 값의 object를 `state`로 준다. 두 번째 규칙은 없다.
- tree가 없는 이름은 mount에서 거부한다. 설정의 하위 행처럼 tree가 자신을 가질 수 있다. 자기 안에서 같은 이름이 같은 state를 가지면 그릴 때
  거부한다.
- event slot의 `command`는 값이다.

renderer는 아직 이 member를 읽지 않는다. 하나의 resolver가 case를 먼저 red로 두고 처음으로 읽는다.
