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
