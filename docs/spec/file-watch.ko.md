# File watch

[English](file-watch.md)

이 계약은 core 의 file watch library 를 정의한다. 한 process 가 file 의 변경을 알기 위해 쓰는 Go package 하나(`packages/watch/go`)와 Rust crate 하나(`packages/watch/rust`)이며, 둘은 하나의 contract case 묶음을 지킨다. file 을 감시하는 process 는 저마다 자기 언어의 library 로 system 을 직접 감시하므로, 어떤 process 도 변경을 알기 위해 다른 process 를 기다리지 않는다. 두 library 의 어떤 부분도 C 를 쓰지 않는다. 구현과 검증은 [features](../features.ko.md)에서 추적하며, 이 계약을 승인해도 구현이 확인되지는 않는다.

## Watches

- watch 는 절대 경로의 집합과 recursion 여부를 가진다. 절대 경로가 아니거나 정리되지 않은 경로(`.` 또는 `..` 요소, 반복되거나 끝에 붙은 separator)는 그 경로를 밝힌 error 로 거부되고, 경로가 없는 watch 도 거부된다.
- watch 의 답은 system 이 그 모든 경로를 잡은 뒤에 온다. 그래서 답 뒤에 한 번 읽는 reader 는 그 뒤의 어떤 변경도 놓치지 않는다.
- 같은 경로 집합과 같은 recursion 은 같은 watch 를 준다. 답마다 watch 의 reference 하나를 세고 unwatch 마다 하나를 놓는다. 마지막 unwatch 는 watch 와 그 watch 만 잡고 있던 system watch 를 놓는다.
- 경로의 system watch 는 그것이 필요한 모든 watch 가 reference count 로 공유한다. 그래서 경로를 공유하는 두 watch 는 그 경로의 system watch 하나를 잡고, 하나의 unwatch 뒤에도 다른 하나는 계속 감시한다.
- folder 의 watch 는 그 항목과 그 안에 바로 있는 file 의 내용을 다룬다. folder 의 recursive watch 는 그 아래의 모든 folder 와 file 을 다루며, 나중에 만들어지거나 옮겨 들어온 folder 도 포함한다. file 의 watch 는 그 file 의 내용과 생성, 삭제, 교체를 다룬다.

## Events

- event 는 경로가 바뀐 watch 를 밝힐 뿐 다른 것은 말하지 않는다. 무엇이 바뀌었는지는 reader 가 읽는다. 여러 변경이 event 하나가 될 수 있고, 한 변경이 event 여럿이 될 수 있다.
- 감시하는 경로의 변경마다 그 변경 뒤에 event 가 온다. 그래서 event 에서 읽으면 그 변경이 보인다.
- 마지막 unwatch 가 돌아온 뒤에는 어떤 event 도 그 watch 를 밝히지 않는다.

## Missing and replaced paths

- 없는 경로는 가장 가까운 존재하는 ancestor 를 통해 감시하고, 그 경로가 나타나면 그 ancestor 아래 어느 깊이에서든 watch 가 넘겨받는다. 그 경로가 나타나는 것도 변경이다.
- 지워진 경로는 가장 가까운 존재하는 ancestor 를 통해 다시 감시하고, 그 경로에 다시 만들어진 file 이나 folder 는 다시 감시된다. 위로 rename 해서 바꾼 file(atomic replace)은 새 file 로 감시된다.

## Resources

- watcher 는 자기 watch 의 system watch 만 잡는다. close 는 모든 system watch 를 놓고 event 전달을 끝낸다.
- 감시하는 folder 와 file 마다 descriptor 를 잡는 backend 는 watcher 가 시작할 때 process 의 open descriptor soft limit 를 hard limit 까지 올린다. Go runtime 이 process 시작 때 하는 것과 같다. macOS 의 application 은 soft limit 256 으로 시작한다.

## Backends

각 언어의 각 platform backend 는 contract case 가 고른다. fsnotify 나 현재의 `notify` 같은 library, core 가 쓰는 fork, core 의 code 등 각 후보는 실제 file 조작으로 같은 case 를 돌리고, case 마다 결과를 기록한다. library 는 통과하는 부분에 쓰고, core 의 code 는 어떤 후보도 통과하지 못한 case 만 맡으며, 각각 library 가 실패한 case 이름으로 밝힌다. fork 는 case 가 보여 준 upstream 결함이 있을 때만 남는다. 어떤 code 도 한 backend 의 의미를 가정하지 않는다. case 는 계약이 약속하는 event 를 적고, 각 backend 는 그것을 지키거나 선택되지 않는다. 어떤 backend 도 polling 하지 않고, 어떤 backend 도 C 를 쓰지 않는다.

## Cases

case 는 `docs/spec/cases/file-watch/cases.json` 에 있다. Go package 는 `packages/watch/go/tests` 에서, Rust crate 는 `packages/watch/rust/tests` 에서, 같은 규칙을 가진 언어별 runner(`runner_test.go`, `runner_test.rs`)로 platform 의 실제 backend 에 대해 case 를 돌린다. 후보 backend 는 같은 backend interface 를 통해 같은 runner 로 판정한다. 그 interface 는 `watch(paths, recursive)`, `unwatch(watch)`, `close()`, 그리고 각 event 의 watch 를 받는 함수다.

- 각 case 는 실제 경로로 가리킨 자기만의 새 folder 에서 새 backend 로 돈다.
- operation step 은 file 을 직접 바꾸거나(folder 만들기, file 쓰기, file 을 열고 닫지 않은 채 덧붙이기, rename, 삭제) watch 를 바꾼다(watch, unwatch). runner 가 직접 수행하며, 다른 process 는 쓰지 않는다.
- expectation `changed` 는 직전 expectation 이후의 operation 이 시작된 뒤에 그 watch 를 밝힌 event 가 case file 의 bound 안에 오고, 그 event 에서 읽은 case folder 가 그 operation 의 결과를 보일 때 통과한다. 그 뒤 runner 는 case file 의 settle 시간 동안 event 가 오지 않을 때까지 오는 event 를 받아 두어, 다음 변경을 그 변경의 event 로만 판정한다. 두 시간 모두 event 를 기다리는 bound 다.
- expectation `quiet` 는 operation 뒤 bound 안에 그 watch 를 밝힌 event 가 없을 때 통과한다. expectation `same` 은 두 답이 같은 watch 일 때 통과한다. expectation `released` 는 case 가 열어 둔 file 을 빼고, process 가 case 의 첫 watch 전과 같은 수의 descriptor 를 잡고 있을 때 통과한다.
- case 가 `descriptorLimit` 를 밝히면 그 case 동안 process 의 open descriptor soft limit 를 그 값으로 두고, 끝난 뒤 되돌린다.
