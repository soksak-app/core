# Spec surface renderer

[English](spec-renderer.md)

이 명세는 workbench가 spec plugin의 surface를 그리는 방법을 정한다. spec plugin의 surface는 composition이 `{"kind": "spec"}`이고, 그 내용은 plugin이 데이터로 선언한 vocabulary kind의 tree다. workbench는 그 tree를 자기 renderer로, workbench를 그리는 것과 같은 generated component로 그린다([하나의 spec에서 만드는 component](host-parity.ko.md#하나의-spec에서-만드는-component)). web view, plugin code, plugin native code는 관여하지 않는다. plugin의 logic은 그 service에서 실행되고([service](plugins.ko.md#services)) renderer에는 state만 준다. state를 나르는 message는 spec surface protocol의 것이고, 이 문서는 renderer가 그 값으로 하는 일을 정한다. mygo와 gpuikit workbench가 먼저 구현하고 page workbench가 뒤따른다.

## Shadow tree

mount된 각 spec surface는 shadow tree 하나를 가진다. 그것은 surface spec, 현재 state와 그 revision, windowed list의 row, 로컬 입력 상태, 그리고 tree가 inert인지다. 그린 tree는 spec, state, 로컬 입력 상태의 순수 함수다. 같은 세 값은 재시작, 다시 읽기, 복원 뒤에도 같은 tree를 그린다.

- revision이 현재 revision보다 크지 않은 state는 아무것도 바꾸지 않는다. 그래서 다시 보낸 state는 해가 없다.
- patch는 그 base가 현재 revision일 때만 적용된다. 아니면 그 어느 것도 적용되지 않고 renderer는 service에 전체 state를 요청한다. patch의 op는 JSON Pointer 경로 위의 RFC 6902 `add`, `remove`, `replace`, `move`다. 다른 op는 patch를 거부한다.
- renderer는 두 tree를 diff하지 않는다. key가 있는 row는 적용을 거쳐도 그 key를 유지하므로 host는 그 key의 element를 유지한다.

## Node 해석

node는 그려지기 전에 state에 대해 해석된다.

- `/`로 시작하는 문자열 prop 값은 state를 가리키는 JSON Pointer이고, `item:/`로 시작하면 list의 현재 row를 가리키는 pointer다. 아무것도 가리키지 않는 pointer는 값이 없다. 객체 `{"text": "..."}`는 그 글자 그대로다. 그 밖의 값은 literal이다.
- `when`은 그 test가 성립하는 동안만 node를 남긴다. `eq`, `ne`, `in`은 pointer의 값을 literal과 비교하고, `empty`는 값 없음, 빈 글자, 빈 list, 빈 객체에서 성립하며, `not`은 test를 뒤집는다.
- `Switch`는 `on`의 값이 이름 붙인 case를 그리고, 없으면 `default`를, 그것도 없으면 아무것도 그리지 않는다.
- `format` template은 각 `{name}`을 해석된 prop `name`으로 바꾼다.
- event slot의 params도 node를 그릴 때 같은 방식으로 해석된다.

## Dispatcher

dispatcher는 해석된 각 node를 그 kind의 generated component, 곧 workbench가 그리는 code로 그린다. kind는 두 출처 중 하나가 dispatcher에 등록한다. 앱의 generated code(core kind와 번들 plugin의 kind), 또는 실행 중 설치된 plugin이면 plan interpreter다. 두 출처는 dispatcher에 같은 해석된 node를 주므로, kind는 어느 출처에서든 같게 그려진다. 어느 출처도 등록하지 않은 kind는 아무것도 그리지 않는다. dispatcher는 그것을 surface의 gap으로 기록하고 error `ui <surface>: kind <kind> has no component in <host>`를 kind마다 한 번 보고하며, surface는 다른 node를 계속 그린다. 어떤 workbench도 kind를 손으로 그리지 않는다.

## Spec surface의 element

renderer는 surface spec이 선언한 element 이름(`expose`)을 surface가 mount될 때 그 surface에 등록하고 unmount될 때 지운다. service는 아무것도 등록하지 않는다([service](plugins.ko.md#services)). spec surface의 element는 그 event slot의 선언된 command를 해석된 params로 command registry를 통해 실행한다. window snapshot은 spec surface의 element를 surface마다 한 group으로, 그려진 element만 나열한다. list의 window 밖 row는 item이 없다.

## 로컬 입력

`Field`나 `TextArea` node는 host 자체의 글자 widget이다. 그래서 조합, 선택, 클립보드, 되돌리기는 설정 field처럼 host에 남는다. widget의 draft는 shadow tree 안에 surface, element 이름, row key로 있고, state 적용은 그것을 유지한다. draft는 node의 `commit {command, valueName, on}`으로만 plugin에 보내진다. `on`에 `enter`가 있으면 Enter가 commit하고, `blur`가 있으면 focus를 잃을 때 commit하며, 입력기 조합 중의 Enter는 아무것도 commit하지 않는다. commit은 slot의 params와 `valueName` 아래의 draft로 command를 실행하고, draft는 plugin이나 agent가 `core.ui.field.set`으로 다시 정할 때까지 남는다.

## Windowed list

모든 `List`는 windowed다. 짧은 list와 긴 list에 mechanism은 하나다. list의 `rows` pointer가 가리키는 state는 첫 row부터의 첫 window의 row를 담는다. list의 `length` pointer가 있으면 그것이 row 수를 담고, 없으면 state에 있는 row 수가 길이다. renderer는 보이는 row 둘레의 window, 곧 보이는 row와 양쪽에 한 화면씩의 overscan을 최대 512 row까지 그린다. renderer가 갖지 않은 window의 row는 추정 높이의 빈 row로 그리며 spinner도 timer도 없고, renderer는 빠진 범위를 그 범위가 진행 중인 동안 한 번만 service에 요청한다. revision이 현재 revision보다 작은 reply는 버리고, 512 row를 넘는 reply는 거부한다. 새 state는 state에서 온 row를 바꾸고 이전 reply의 row를 버린다.

## 한도와 부하

renderer는 한도를 넘는 update를 거부하고, 마지막 정상 tree를 유지하며, 거부를 기록한다.

| 한도 | 값 | 거부 |
| --- | --- | --- |
| surface마다 그리는 node | 5000 | `ui <surface>: <n> nodes exceed the cap 5000` |
| surface마다 state byte | 4194304 | `ui <surface>: state of <n> bytes exceeds 4194304` |
| patch마다 op | 4096 | `ui <surface>: patch of <n> ops exceeds 4096` |
| reply마다 row | 512 | `ui <surface>: rows reply of <n> exceeds 512` |

renderer는 surface의 update를 host frame마다 최대 한 번 적용한다. frame 전에 온 update는 revision 순서로 함께 적용된다. core status `core.ui.load`는 plugin마다 그 surface, update 수, 적용 수, 이유별 거부, 그린 node 수, state byte를 나열하므로, plugin의 부하를 code를 읽지 않고 볼 수 있다.

## Service 종료

plugin의 service가 끝나면 그 surface의 tree는 그려진 채로 inert가 된다. 어떤 element도 command를 실행하지 않고, commit은 아무것도 실행하지 않으며, 모든 element는 window snapshot에서 `inert: true`를 보고한다. error 표시는 그 실패를 위치 `ui <plugin>`으로 보여 준다. service는 선언된 재시작 규칙으로 다시 시작하고, tree는 다음에 적용되는 state로 다시 살아난다.
