# File watch

[English](file-watch.md)

이 계약은 core 의 file watch library 를 정의한다. 한 process 가 file 의 변경을 알기 위해 쓰는 Go package 하나(`packages/watch/go`)와 Rust crate 하나(`packages/watch/rust`)이며, 둘은 하나의 contract case 묶음을 지킨다. file 을 감시하는 process 는 저마다 자기 언어의 library 로 system 을 직접 감시하므로, 어떤 process 도 변경을 알기 위해 다른 process 를 기다리지 않는다. 두 library 의 어떤 부분도 C 를 쓰지 않는다. 구현과 검증은 [features](../features.ko.md)에서 추적하며, 이 계약을 승인해도 구현이 확인되지는 않는다.

## Watches

- watch 는 절대 경로의 집합과 recursion 여부를 가진다. 절대 경로가 아니거나 정리되지 않은 경로(`.` 또는 `..` 요소, 반복되거나 끝에 붙은 separator, Windows 에서는 `/`)는 그 경로를 밝힌 error 로 거부되고, 경로가 없는 watch 도 거부된다. 정리된 경로는 platform 의 separator 로만 요소를 나눈다. Windows 에서는 Go 의 `filepath.Clean` 과 Rust `Path` 의 component 가 경로를 다시 쓰는 대로 `\` 이다.
- watch 의 답은 system 이 그 모든 경로를 잡은 뒤에 온다. 그래서 답 뒤에 한 번 읽는 reader 는 그 뒤의 어떤 변경도 놓치지 않는다.
- 같은 경로 집합과 같은 recursion 은 같은 watch 를 준다. 답마다 watch 의 reference 하나를 세고 unwatch 마다 하나를 놓는다. 마지막 unwatch 는 watch 와 그 watch 만 잡고 있던 system watch 를 놓는다.
- 경로의 system watch 는 그것이 필요한 모든 watch 가 reference count 로 공유한다. 그래서 경로를 공유하는 두 watch 는 그 경로의 system watch 하나를 잡고, 하나의 unwatch 뒤에도 다른 하나는 계속 감시한다.
- folder 의 watch 는 그 항목과 그 안에 바로 있는 file 의 내용을 다룬다. folder 의 recursive watch 는 그 아래의 모든 folder 와 file 을 다루며, 나중에 만들어지거나 옮겨 들어온 folder 도 포함한다. file 의 watch 는 그 file 의 내용과 생성, 삭제, 교체를 다룬다.

## Events

- event 는 경로가 바뀐 watch 를 밝힐 뿐 다른 것은 말하지 않는다. 무엇이 바뀌었는지는 reader 가 읽는다. 여러 변경이 event 하나가 될 수 있고, 한 변경이 event 여럿이 될 수 있다.
- 감시하는 경로의 변경마다 그 변경 뒤에 event 가 온다. 그래서 event 에서 읽으면 그 변경이 보인다.
- 접근은 변경이 아니다: 감시하는 경로를 열고, 읽고, 목록을 읽고, 닫는 일은 event 를 주지 않는다. 그래서 event 마다 읽는 reader 는 자기에게 다른 event 를 주지 않는다.
- 마지막 unwatch 가 돌아온 뒤에는 어떤 event 도 그 watch 를 밝히지 않는다.

## Missing and replaced paths

- 없는 경로는 가장 가까운 존재하는 ancestor 를 통해 감시하고, 그 경로가 나타나면 그 ancestor 아래 어느 깊이에서든 watch 가 넘겨받는다. 그 경로가 나타나는 것도 변경이다.
- 지워진 경로는 가장 가까운 존재하는 ancestor 를 통해 다시 감시하고, 그 경로에 다시 만들어진 file 이나 folder 는 다시 감시된다. 위로 rename 해서 바꾼 file(atomic replace)은 새 file 로 감시된다.

## Resources

- watcher 는 자기 watch 의 system watch 만 잡는다. close 는 모든 system watch 를 놓고 event 전달을 끝낸다.
- watcher 는 자기가 system watch 를 잡은 경로를 답한다(Go 의 `Held`, Rust 의 `held`). 몇 개의 watch 가 공유하든 경로마다 한 번씩, 순서대로다. folder watch 의 folder 와 recursive watch 아래의 각 folder, 감시하는 file 의 folder, 없는 경로의 가장 가까운 존재하는 folder 다. system 이 무엇을 잡고 있는지 알아야 하는 reader(진단 기록 등)는 여기서 읽는다.
- 감시하는 folder 와 file 마다 descriptor 를 잡는 backend 는 watcher 가 시작할 때 process 의 open descriptor soft limit 를 hard limit 까지 올린다. Go runtime 이 process 시작 때 하는 것과 같다. macOS 의 application 은 soft limit 256 으로 시작한다.
- Go package 는 process 가 `New` 에 넘기는 함수, 곧 그 process 의 goroutine 입구로 자기 goroutine 을 시작한다. 그래서 watcher 의 panic 은 그 process 의 다른 goroutine 의 panic 처럼 회복되고 기록된다([logging](logging.ko.md)). Rust crate 는 이름 있는 thread 를 시작하며, 그 panic 은 process 의 panic hook 이 기록한다.

## Backends

각 언어의 각 platform backend 는 contract case 가 고른다. fsnotify 나 현재의 `notify` 같은 library, core 가 쓰는 fork, core 의 code 등 각 후보는 실제 file 조작으로 같은 case 를 돌리고, case 마다 결과를 기록한다. library 는 통과하는 부분에 쓰고, core 의 code 는 어떤 후보도 통과하지 못한 case 만 맡으며, 각각 library 가 실패한 case 이름으로 밝힌다. fork 는 case 가 보여 준 upstream 결함이 있을 때만 남는다. 어떤 code 도 한 backend 의 의미를 가정하지 않는다. case 는 계약이 약속하는 event 를 적고, 각 backend 는 그것을 지키거나 선택되지 않는다. 어떤 backend 도 polling 하지 않고, 어떤 backend 도 C 를 쓰지 않는다.

| 언어 | macOS | Linux | Windows |
| --- | --- | --- | --- |
| Go | fork `github.com/min-0-max/fsnotify` v1.10.1-soksak.3 의 fsnotify, kqueue | fsnotify, inotify(fork 의 inotify code 는 1.10.1 의 것과 같다) | fork 의 fsnotify, ReadDirectoryChangesW |
| Rust | core 의 kqueue code(`src/platform/darwin/kqueue.rs`) | `notify` 9.0.0 의 INotifyWatcher(`src/platform/linux/inotify.rs`) | `notify` 9.0.0 의 ReadDirectoryChangesWatcher(`src/platform/windows/read_directory_changes.rs`) |

macOS 에서 case 는 다음과 같이 골랐다.

- FSEvents 는 backend 가 아니다. `notify` 9.0.0 과 8.2.1 의 FsEventWatcher 는 writer 가 열어 둔 file 에 두 번째로 덧붙인 내용에 event 를 주지 않고(`append-to-an-open-file-in-a-subfolder`, `append-to-an-open-file-of-a-watched-file`), 다른 경로의 watch 가 stream 을 다시 시작하는 동안 한 watch 의 event 를 잃는다(`a-new-watch-keeps-the-events-of-a-watch-that-exists`). kernel 의 kqueue 는 잡은 file 의 쓰기를 모두 알리므로, 두 언어 모두 kqueue 로 감시한다.
- Go: fsnotify 는 홀로 감시하는 folder, 열린 file 에 덧붙이기, atomic replace 의 case 를 통과한다. fsnotify 1.10.1 은 folder 가 알린 직후 지워진 file 의 이름을 잃어서, 나중에 같은 이름으로 만든 file 이 event 를 주지 않는다(`a-file-created-and-removed-at-once-many-times` 와 `delete-and-create-again-in-a-watched-folder` 가 library 를 거쳐서도, 홀로도 매번 실패했다). fork 는 등록을 직렬화하고 등록 때 link count 가 0 인 file 을 놓아서 그 case 를 통과한다. backend 는 새 항목을 등록하기 전에 그 Create 를 보내기도 해서, Create 를 읽은 쪽이 등록 전에 한 쓰기나 지우기는 event 를 주지 않았다(`delete-and-create-again-in-a-watched-folder` 가 일부 CI 실행에서 실패했고, [host contract](host-contract.ko.md#contract-cases) 의 `a-write-at-the-event-of-a-created-file-gives-an-event`). fork release v1.10.1-soksak.2 는 항목을 먼저 등록한다. fork 는 fsnotify release 가 그 변경들을 담을 때까지 남는다.
- Rust: 어떤 Rust library 도 kqueue case 를 통과하지 못한다. `notify` 9.0.0 과 8.2.1 의 KqueueWatcher 는 홀로 감시하는 folder 의 file 쓰기에 event 를 주지 않고(`write-to-a-file-of-a-folder-that-is-watched-alone`) 곧바로 만들고 지운 file 의 이름을 잃으며(`a-file-created-and-removed-at-once-many-times`), Rust host 의 file 하나 kqueue watcher 는 folder 를 감시하지 않는다. crate 는 자체 kqueue code 를 가진다. 이 code 는 fsnotify 처럼 잡은 folder 를 그 file 과 함께 등록하고, 등록마다 자기 token 을 싣는다.
- 두 library 는 계약의 나머지를 system watch 위에서 맡는다. 어떤 후보도 그것을 갖지 않기 때문이다. recursive watch 의 folder recursion, 가장 가까운 존재하는 folder 를 통한 없는 경로의 감시, folder 를 통한 file 의 감시, 같은 경로와 recursion 의 같은 watch, system watch 의 reference count, 절대 경로가 아니거나 정리되지 않은 경로의 거부, 그리고 descriptor limit 올리기다. kqueue backend 는 감시하는 folder 와 file 마다 descriptor 를 잡고, `notify` 의 KqueueWatcher 는 application 의 limit 에서 `a-recursive-watch-of-a-large-tree` 를 실패한다.


Linux 에서 case 는 다음과 같이 골랐다. 각 후보는 홀로 library 로서, 각 library 는 자기 backend 위에서 arm64 Linux 6.18 kernel 과 ext4 의 case folder 로 돌았다. 18 case 중 통과 수: fsnotify 1.10.1 upstream 5, fork 5, `notify` 8.2.1 의 INotifyWatcher 8, 9.0.0 의 것 9, Go library 18, Rust library 18 이며, 두 번의 실행에서 같았다.

- Go: fsnotify 는 홀로 감시하는 folder, 감시하는 file 의 열린 file 에 덧붙이기, folder 안에서 지우고 다시 만들기, 곧바로 만들고 지운 file, 덧붙이기를 보는 watch 옆의 새 watch 의 case 를 통과한다. fork 는 kqueue backend 만 바꾸므로 Linux 에서 upstream 과 fork 는 같은 code 이고 case 마다 같은 결과를 냈다. Go package 는 macOS 를 위해 fork 를 두고 Linux 에서는 그 inotify code 를 돌린다.
- Rust: `notify` 9.0.0 의 INotifyWatcher 는 fsnotify 가 통과하는 홀로 감시하는 folder 의 case 를 모두 통과하고, 자기 recursion 으로 하위 folder 의 덧붙이기, rename, 답 직후의 쓰기도 통과한다. 8.2.1 은 하나만 빼고 같은 case 를 통과한다. recursive watch 의 unwatch 가 다른 watch 가 잡은 그 아래 folder 의 watch 까지 지운다(`two-watches-that-share-a-path-then-one-unwatch`). crate 는 9.0.0 으로 감시하고 자체 inotify code 를 두지 않는다. library 가 실패하는 case 가 남지 않았기 때문이다. crate 는 `notify` 에 file 의 open 을 요청하지 않는다. 두 version 모두 기본으로 open 마다 알리고, event 마다 case folder 를 읽는 runner 의 reader 는 읽을 때마다 event 를 만들었다. 첫 실행에서 8.2.1 의 INotifyWatcher 는 `a-new-watch-keeps-the-events-of-a-watch-that-exists` 에서 그런 event 를 끝없이 읽고 다음 watch 에 답하지 않았으므로, 후보 실행은 library 처럼 아무것도 쓰지 않는 access 를 모두 무시한다.
- 두 library 는 Linux 에서도 macOS 처럼 file 을 그 folder 를 통해 감시한다. file 의 inotify watch 는 inode 를 따르므로, atomic replace 나 file 을 지우고 다시 만들면 이미 없는 file 에 남는다(`atomic-replace-of-a-watched-file`, `delete-and-create-again-of-a-watched-file`, 모든 후보가 실패).
- inotify 는 감시하는 folder 마다 descriptor 를 잡지 않으므로, Linux 에서 descriptor limit 은 recursive watch 를 막지 않는다. 후보는 `a-recursive-watch-of-a-large-tree` 를 recursion 이 없어서(fsnotify), 그리고 unwatch 뒤의 descriptor 가 첫 watch 전보다 적어서(`notify`) 실패하고, 두 library 는 통과한다.

Windows에서 두 library는 ReadDirectoryChangesW로 감시한다. 이것은 library 이전에 Rust host가 Windows에서 쓰던 각 언어의 watcher이며, case는 아직 그곳의 다른 candidate를 판단하지 않았다. case folder를 NTFS에 둔 Windows 10의 case는 다음을 보였다.

- Go: fsnotify 1.10.1은 ReadDirectoryChangesW에 항목의 이름과 마지막 쓰기 시각만 요청한다. ReadDirectoryChangesW의 문서가 밝히듯 system은 file이 disk에 쓰일 때에만 마지막 쓰기 시각의 변경을 감지하며, writer가 열어 둔 file에 덧붙이기는 bound 안에 event를 주지 않았다(`append-to-an-open-file-of-a-watched-file`, `append-to-an-open-file-in-a-subfolder`, `a-new-watch-keeps-the-events-of-a-watch-that-exists`, 그리고 `delete-and-create-again-of-a-watched-file`, `delete-and-create-again-of-a-recursive-folder`, `missing-file-appears-several-levels-deep`, `missing-folder-appears-several-levels-deep`의 덧붙이기). 크기도 요청하는 `notify` 9.0.0의 ReadDirectoryChangesWatcher는 그중 앞의 다섯 case를 통과했고, 그 runner가 나머지 둘의 watch에 `/`가 든 경로를 주어 crate가 그것을 거부했다. fsnotify의 Remove는 경로를 folder로 풀므로, 부모 밖으로 rename되거나 지워진 잡은 folder의 Remove는 `GetFileAttributes`의 error로 실패하고 그 folder의 handle을 남겼다(`rename-into-and-out-of-a-watched-folder`, `delete-and-create-again-of-a-recursive-folder`). fork release v1.10.1-soksak.3은 크기도 요청하고, 경로가 감시하는 folder를 가리키지 않으면 Remove의 watch를 그것이 추가된 경로로 찾는다.
- Go의 `os.Open`, `os.ReadFile`, `os.ReadDir`은 Windows에서 file이나 folder를 `FILE_SHARE_DELETE` 없이 열므로, 그런 handle이 열린 동안 그 항목의 삭제는 `ERROR_SHARING_VIOLATION`으로 실패하고, 삭제가 항목을 잡은 동안 그런 열기도 실패한다. fork로 돌린 실행에서 `a-file-created-and-removed-at-once-many-times`는 Go runner의 reader가 읽던 file의 삭제에서, `delete-and-create-again-of-a-recursive-folder`는 case가 지우던 folder의 읽기에서 실패했다. Go package는 Windows에서 recursive watch의 folder를 `FindFirstFile`로 읽고, Go runner는 case folder를 `os.Root`로 읽는다. 둘 다 Rust의 `std::fs`처럼 삭제를 공유한다.
- ReadDirectoryChangesW는 잡은 folder 안의 변경을 알리고 folder 자신의 rename은 알리지 않으므로, 두 library는 잡은 folder의 rename을 그 부모의 watch로만 안다.
- ReadDirectoryChangesW는 감시하는 각 folder마다 handle을 쥐고 Windows에는 열린 handle의 soft limit이 없으므로, library는 한도를 올리지 않고 case의 runner도 정하지 않는다. runner는 `NtQueryInformationProcess`와 `ProcessHandleInformation`으로 읽은 process의 file handle을 case의 descriptor로 센다. `GetProcessHandleCount`는 Go runtime이 열어 두는 thread와 event 같은 모든 종류의 handle을 세므로, 마지막 unwatch 뒤의 그 수(Go case에서 첫 watch 전보다 6개에서 24개 많았다)는 watch가 handle을 남겼는지 말하지 않는다.

## Cases

case 는 `docs/spec/cases/file-watch/cases.json` 에 있다. Go package 는 `packages/watch/go/tests` 에서, Rust crate 는 `packages/watch/rust/tests` 에서, 같은 규칙을 가진 언어별 runner(package `packages/watch/go/cases`, 그리고 feature `cases` 로 build 하는 crate 의 module `cases`)로 platform 의 실제 backend 에 대해 case 를 돌린다. 후보 backend 는 같은 backend interface 를 통해 같은 runner 로 판정한다. 그 interface 는 `watch(paths, recursive)`, `unwatch(watch)`, `held()`, `close()`, 그리고 각 event 의 watch 를 받는 함수다.

`make measure-watch-candidates` 는 그것이 도는 platform(macOS 또는 Linux)의 모든 후보와 두 library 에 대해 case 를 돌리고 `build/watch-candidates/<platform>/table-<platform>.md` 를 쓴다. 표는 후보별 각 case 의 결과, 통과한 case 의 수, 각 실패의 이유이며, 각 실행의 출력이 그 옆에 남는다. 후보는 `packages/watch/candidates` 의 project 다. fsnotify upstream(`go.mod`)과 fork(`go.fork.mod`)를 판정하는 Go module 하나, 그리고 `notify` 9.0.0 과 8.2.1 을 platform 의 각 backend 로, macOS 에서는 Rust host 의 file 하나 kqueue watcher 의 사본도 판정하는 독립 Rust workspace 하나다. `go.sum`, `go.fork.sum`, `Cargo.lock` 이 그 의존성을 고정한다. sidecar 의 watcher 는 같은 case file 로 그 sidecar 의 저장소에서 판정한다.

- 각 case 는 실제 경로로 가리킨 자기만의 새 folder 에서 새 backend 로 돈다.
- case file 의 경로는 `/` 로 요소를 나누고, runner 는 그 요소를 platform 의 separator 로 잇는다.
- operation step 은 file 을 직접 바꾸거나(folder 만들기, file 쓰기, file 을 열고 닫지 않은 채 덧붙이기, rename, 삭제) watch 를 바꾼다(watch, unwatch). runner 가 직접 수행하며, 다른 process 는 쓰지 않는다.
- expectation `changed` 는 직전 expectation 이후의 operation 이 시작된 뒤에 그 watch 를 밝힌 event 가 case file 의 bound 안에 오고, 그 event 에서 읽은 case folder 가 그 operation 의 결과를 보일 때 통과한다. 그 뒤 runner 는 case file 의 settle 시간 동안 event 가 오지 않을 때까지 오는 event 를 받아 두어, 다음 변경을 그 변경의 event 로만 판정한다. 두 시간 모두 event 를 기다리는 bound 다.
- expectation `quiet` 는 operation 뒤 bound 안에 그 watch 를 밝힌 event 가 없을 때 통과한다. expectation `same` 은 두 답이 같은 watch 일 때 통과한다. expectation `held` 는 backend 가 잡았다고 답한 경로가 step 의 경로와 같고 각각 한 번일 때 통과한다(`.` 은 case 의 folder 다). expectation `released` 는 case 가 열어 둔 file 을 빼고, process 가 case 의 첫 watch 전과 같은 수의 descriptor 를 잡고 있을 때 통과한다.
- case 가 `descriptorLimit` 를 밝히면 그 case 동안 process 의 open descriptor soft limit 를 그 값으로 두고, 끝난 뒤 되돌린다.
