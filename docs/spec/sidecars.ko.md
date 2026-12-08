# 사이드카

[English](sidecars.md)

승인된 영속 서비스 계약은 [영속 서비스](persistent-services.ko.md)가 정의한다. 그 프로세스 소유권·전송·종료·복구 규칙은 `transport: "persistent"`를 선언한 모든 사이드카에 적용된다. 다른 stdio 사이드카 도메인은 각 수명주기를 유지한다. [기능 상태](../features.ko.md)는 구현과 앱 검증을 별도로 기록한다.

사이드카는 셸 세션처럼 한 영역의 기능을 담은 네이티브 프로세스다. 플러그인은 네이티브 호스트를 통해 사이드카를 사용하고, 호스트는 메시지를 전달하되 본문을 해석하지 않는다. 사이드카 구현 하나를 Wails와 Tauri가 함께 사용한다.

## 선언과 시작

사이드카는 자기 repository에 있고 `package.json`과 `sidecar.json` 파일을 가진 프로그램이다([Repository](plugins.ko.md#repository)). `package.json`의 `name`이 사이드카를 식별한다(예: `@soksak/sidecar-shell`). [`validateSidecar`](../../packages/plugin-api/index.js)가 이 파일을 검사한다.

| 필드 | 의미 |
| --- | --- |
| `executable` | 빌드된 실행 파일의 sidecar 안 경로. Windows의 확장자는 적지 않는다([실행 파일](#실행-파일)) |
| `displayName` | 필수 프로세스 표시 이름으로 형식은 `soksak://sidecar/<id>`이며 `<id>`는 소문자 식별자 한 요소다. 사이드카는 자기 versioned `sidecar.json`에서 build time에 embed한 이 값을 운영체제 프로세스 identity에 적용한다. package dependency 이름과 실행 파일 경로와는 별개이며, 호스트는 이 값을 child environment에 설정하지 않는다. |
| `protocol` | 메시지 형식 버전. 현재 버전은 `1` |
| `helpers` | 선택 필드. 헬퍼 프로그램 목록. 각 항목은 `name`(헬퍼 `package.json`의 `name`)과 `executable`(헬퍼 폴더 안의 경로)을 가진다 |
| `events` | 선택 필드. sidecar의 event catalog 파일의 패키지 안 경로([logging](logging.ko.md#catalog)). 릴리스는 그 파일을 담는다 |
| `replay` | 화면을 만드는 sidecar의 선택 필드 `{role, executable, inputs}`. `role`은 event 파일의 role(소문자 낱말), `executable`은 sidecar 안의 재생 실행 파일 경로([replay](replay.ko.md#재생-실행-파일)), `inputs`는 재생 입력의 종류(`output`, `write`, `resize`, `selection`, `viewport`, `theme`)마다 그것을 저장하는 event 이름이며, 이름은 `sidecar.`로 시작하는 계층 `sidecar`의 이름이다([replay](replay.ko.md#기록)) |
| `processes` | surface를 위해 프로세스를 시작하는 sidecar의 선택 필드 `true`([프로세스 identity](#프로세스-identity)). 호스트는 그런 sidecar에만 process query를 보낸다. 없으면 그 sidecar는 surface를 위한 프로세스를 시작하지 않는다 |
| `grant` | 아니오 | `true`: 사이드카가 [폴더 grant](#폴더-grant) 요청을 처리하며, 그 작업을 사이드카 자신의 규칙으로 판단한다([폴더 grant](#폴더-grant)). 없으면 처리하지 않는다. |

플러그인은 페이지가 사용하는 사이드카를 version 범위와 함께 `plugin.json`의 `dependencies`로 선언한다([플러그인](plugins.ko.md#pluginjson)). 설치는 각 사이드카의 release를 설정 디렉터리에 푼다.

`sidecar.json`은 사용자 데이터가 아니라 버전이 지정된 release의 manifest다. 다른 사이드카 release를 설치하면 그 버전 패키지를 별도 설치 경로에 풀고 설치 선언을 그 패키지로 갱신한다. 필수 manifest 필드를 추가한 release는 package와 의존 plugin의 버전 범위를 함께 갱신하며, 설치가 이전 manifest를 새 manifest로 교체한다. 현재 reader는 `displayName`이 없는 이전 manifest를 파일 경로와 누락 필드를 표시해 거부한다. 이름을 추정하거나 두 manifest 형식을 함께 읽지 않는다. `protocol`은 wire message protocol이며 manifest 버전을 나타내지 않는다.

설치기는 이미 존재하는 sidecar version 폴더를 덮어쓰지 않는다. plugin을 제거하면 해당 package 폴더와 더 이상 설치된 plugin이 선언하지 않는 sidecar 폴더를 정리하며, 다시 설치할 때 선택된 release를 추출한다. 이는 설치된 package 파일을 교체하며 project 문서를 삭제하지 않는다. plugin은 package 폴더 밖에 자체 데이터를 저장할 수 있으므로 sidecar 교체를 위해 제거하기 전에 선언된 저장 계약을 확인한다.

호스트는 설치된 플러그인에서 사이드카를 찾는다([설치된 plugin 제공](installation.ko.md#설치된-plugin-제공)).

1. `plugins/installed.json`이 켜진 플러그인과 그 기록된 폴더, 각 사이드카와 그 기록된 폴더를 나열한다.
2. 각 플러그인 폴더의 `plugin.json`이 그 사이드카를 나열한다.
3. 각 사이드카 폴더의 `sidecar.json`이 그 사이드카의 `executable` 경로, `protocol`, 필수 `displayName`을 지정한다.

호스트는 plugin 작업마다 사이드카를 다시 선언하며([변경 적용](installation.ko.md#변경-적용)), 폴더가 바뀐 사이드카를 교체한다. 호스트는 그 폴더 안의 `executable`을 실행한다. 설치된 사이드카는 다음 경우 거부된다: `sidecar.json`이 없거나 parse되지 않을 때, `installed.json`에 그 version이 없을 때, `protocol`이 `1`이 아닐 때, `displayName`이 없거나 `soksak://sidecar/` 뒤에 소문자 identifier 하나가 아닐 때, `transport`가 없지도 `persistent`도 아닐 때, `executable`이 sidecar 안의 경로가 아닐 때, persistent `executable`의 basename을 앞서 선언된 persistent 사이드카가 쓸 때. 거부된 사이드카는 선언되지 않는다. 호스트는 사이드카를 선언할 때 application log의 `sidecar declaration` place에 `sidecar <name>: <error>`를 기록하고, 그 사이드카에 대한 요청은 `sidecar <name>: <error>`로 실패한다. `<error>`는 관련 파일의 경로로 시작한다. 호스트는 다른 사이드카를 선언하고 시작하므로, 설치된 사이드카 하나가 application을 멈추지 않는다. 어떤 reader도 이전 형식의 `sidecar.json`을 변환하지 않는다. configuration directory가 없는 호스트의 persistent 사이드카는 호스트의 오류이며, 선언이 실패한다. 호스트가 시작할 때 `installed.json`이나 사용 중인 plugin의 `plugin.json`을 읽거나 검사할 수 없으면, 호스트는 `installed plugins` place에 `installed plugins: <error>`를 기록하고 사이드카를 선언하지 않은 채 시작한다. `/installed-plugins.json`은 같은 오류를 담고, 페이지가 그 오류를 보여 준다([설치된 plugin 제공](installation.ko.md#설치된-plugin-제공)). 페이지가 사이드카에 처음 요청을 보내면 사이드카를 시작한다. 어떤 플러그인도 선언하지 않은 사이드카에 대한 요청은 `sidecar <name> is not declared by any plugin`으로 실패하고, 호스트가 사이드카를 종료한 뒤의 요청도 실패한다.

호스트는 표준 입출력을 쓰는 사이드카를 새 프로세스 그룹의 leader로 시작하므로, 사이드카가 시작한 프로세스는 그 그룹을 떠나지 않는 한 그 그룹에 속한다. Windows에서 프로세스 그룹은 마지막 handle이 닫힐 때 프로세스를 끝내는 job object이고(`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`), 그룹의 프로세스는 생성될 때부터 job에 있다: platform은 job을 먼저 만들고, 그 다음 `CreateProcessW`와 Windows 10 이후에 있는 attribute `PROC_THREAD_ATTRIBUTE_JOB_LIST`로 프로세스를 만들며, `PROC_THREAD_ATTRIBUTE_HANDLE_LIST`는 프로세스의 세 표준 handle만 상속할 handle로 정한다. Go와 Rust의 표준 라이브러리는 프로세스 시작 때 job을 지정하지 못하며, 나중에 job에 넣으려고 멈춘(suspended) 채 시작한 프로세스는 호스트가 그 둘 사이에 끝나면 멈춘 채 어떤 job에도 없이 남았다. 그러므로 사이드카가 시작한 각 프로세스는 그 job에 속하고, 어느 순간에 끝나는 호스트도 그중 어느 것도 남기지 않는다. Windows에서 호스트의 모든 프로세스 그룹 시작이 이 길을 간다: 표준 입출력의 사이드카, [setup](cli.ko.md#애플리케이션-안의-에이전트)의 `sok setup environment`, program 실행. 그곳에서 강제 종료 신호는 job의 끝(`TerminateJobObject`)이고, 종료 신호는 job 프로세스의 top-level 창에 `WM_CLOSE`를 보내며, 사이드카가 호스트의 console을 함께 쓰면 사이드카의 console 프로세스 그룹에 `CTRL_BREAK_EVENT`를 보낸다. 둘 다 전달되지 않는 그룹은 SIGTERM handler가 없는 프로세스가 그 신호에 끝나듯 끝낸다. 그 끝은 handler가 없는 console 프로세스가 `CTRL_BREAK_EVENT`에 끝날 때의 exit code `STATUS_CONTROL_C_EXIT`(0xC000013A)를 주므로, Windows에서 그 code의 종료가 종료 신호에 의한 종료이고, `WM_CLOSE` 뒤에 프로세스가 고른 code 같은 다른 종료는 그 code에 의한 종료다. 사이드카의 끝은 그 프로세스의 종료이고, 호스트는 그것을 출력의 끝이 아니라 운영체제(자식 프로세스의 wait)에서 안다. 사이드카가 시작해 그 표준 출력이나 표준 오류를 상속한 프로세스는 사이드카가 끝난 뒤에도 그 파이프를 열어 두기 때문이다. 사이드카 프로세스가 종료하면 호스트는 사이드카의 프로세스 그룹을 강제 종료 신호로 끝내고, 그 순간 사이드카의 표준 출력과 표준 오류에 있는 것을 읽은 뒤 두 읽기를 끝낸다. Windows에서 두 출력은 호스트가 overlapped I/O로 읽는 named pipe다. 기다리는 anonymous pipe의 읽기는 끝낼 수 없기 때문이다. 그래서 파이프를 열어 둔 프로세스는, 그룹을 떠난 프로세스도, 사이드카의 끝을 붙잡지 않고 나중 쓰기로 호스트에 쓰지 않는다. 호스트는 사이드카 프로세스를 reap 하지 않고 그 종료를 읽은 뒤 그룹을 끝내고, 그 끝 뒤에 프로세스를 reap 한다. reap 전까지 leader 의 pid 는 자기 그룹만 가리키고 다른 프로세스를 가리키지 않으며, 그룹이 끝난 뒤 호스트는 그 그룹에 다른 신호를 보내지 않는다. 그룹 신호는 그룹의 프로세스 가운데 zombie도 아니고 종료 중도 아닌 각 프로세스에 전달되고, 어느 프로세스에도 전달되지 않으면 시스템은 leader가 reap된 뒤에도 EPERM으로 거절한다. 그래서 호스트는 시스템의 프로세스 테이블에서 그룹의 어떤 프로세스도 실행 중이 아니면 EPERM을 그룹의 끝으로 받고, 그룹의 프로세스가 실행 중일 때의 EPERM은 그 프로세스들을 밝히는 error(`operation not permitted; running: pid <pid>, ...`)로 보고한다. 중지는 멈추는 각 사이드카의 표준 입력을 닫고 그 프로세스 그룹에 종료 신호(SIGTERM)를 보낸다. 사이드카는 둘 중 어느 것이든 중지로 받아 마지막 쓰기 뒤에 끝나야 한다. 종료 신호를 처리하는 사이드카는 시작한 쓰기를 마친 뒤 끝난다. 중지의 종료 신호가 프로세스를 끝낼 때 호스트가 아직 사이드카의 표준 입력에 쓰지 않은 줄은 쓰이지 않는다. 호스트는 그 줄에 대해 `info` level로 `sidecar <name>: the stop ended the process before a line was written`를 쓰고 error 줄은 쓰지 않는다. 사이드카의 중지를 끝내는 time limit은 없다. 그 끝은 프로세스의 종료다. 그 종료까지 호스트는 사이드카의 표준 출력과 표준 오류를 읽으므로, 끝나면서 하는 사이드카의 쓰기는 막히지도 실패하지도 않는다. 앱의 quit이 실행하는 중지는 멈추는 각 프로세스의 종료와 각 persistent service 연결의 끝으로 끝나고, 호스트는 각 프로세스에 대해 `info` level로 `sidecar <name>: the quit waits for the exit of process <pid>`를 쓴다. 애플리케이션은 그 끝 뒤에 끝나고, 두 번째 quit 요청은 남은 것을 강제 종료한다([프로세스 생명주기](hosts.ko.md#프로세스-생명주기)). 그 밖의 중지, 예를 들어 plugin 작업 뒤 사이드카를 없애거나 바꾸는 선언은 바로 반환한다. 아직 종료하지 않은 프로세스는 멈추는 중으로 남고, 그 종료 때 호스트가 회수하며 아래 규칙대로 그 종료를 쓴다. 멈추는 중인 프로세스는 사이드카 이름이 아니라 그 프로세스에 속한다. 같은 사이드카의 시작은 그 사이드카의 멈추는 프로세스를 기다리지 않고, 새 프로세스는 멈추는 프로세스의 출력, 표면, 종료 기록을 함께 쓰지 않는다. 중지는 먼저 main thread를 기다리는 사이드카의 image present와 그 뒤의 image present를 모두 `the host is stopping its sidecars`로 거부한다. image를 present하는 read thread는 main thread를 기다리고, 두 host의 exit는 main thread에서 중지를 실행하므로, 어떤 read thread도 자기 사이드카의 끝을 기다리는 thread를 기다리지 않는다. 멈추는 동안 0이 아닌 종료 상태나 중지의 종료 신호가 아닌 신호로 끝난 사이드카는 로그에 `sidecar <name>: exited while stopping: <exit>`로 쓴다. 호스트가 강제 종료한 프로세스와, [실패](#실패) 뒤 호스트가 출력을 더 읽지 않은 프로세스에는 이 줄을 쓰지 않는다. `<exit>`는 두 호스트에서 `exit status <code>`나 `signal <number>`다. 신호가 없는 Windows에서는 exit code를 부호 없는 32-bit 수로 쓴 `exit status <code>`다. 호스트는 사이드카를 멈춤으로 표시하고, persistent service 의 endpoint 줄이나 hello 답을 기다리는 시작을 끝내며, 실행 중인 프로세스를 멈춘다. 그 뒤에 끝나는 시작은 아무것도 등록하지 않고 자기가 시작한 프로세스를 자기 스레드에서 이 규칙대로 멈추며, 그 시작을 기다린 요청은 멈춤 뒤의 요청처럼 실패한다. 종료의 멈춤은 그보다 먼저 시작된 각 시작, 예컨대 reader 스레드에서 끊긴 persistent 연결을 되살리는 시작이 끝난 뒤에 반환하고, quit 멈춤은 그 뒤에 끝난다. 둘 다 기다리는 각 시작마다 `sidecar <name>: the stop waits for its start`를 `info` 수준으로 쓴다. 그래서 그런 시작이 시작한 프로세스는 멈춤보다 오래 남지 않는다. 그 밖의 멈춤은 시작을 기다리지 않는다.

`sidecar.json` 파일을 가진 패키지만 실행 가능한 사이드카이고, 사이드카 repository의 다른 패키지는 그 사이드카가 사용하는 공유 라이브러리와 헬퍼다.

### 실행 파일

`sidecar.json`의 실행 파일 경로, 곧 `executable`, `replay.executable`, 각 helper의 `executable`은 Windows의 확장자 없이 빌드된 program을 가리키며, `sidecar.json` 하나가 모든 platform의 release에 쓰인다. macOS와 Linux에서 경로의 file은 그 경로 자체다. Windows에서는 그 경로에 `.exe`를 붙인 것이다. host는 `<folder>/<executable>.exe`를 시작하고, `sok debug replay`는 replay executable을 `.exe`를 붙여 시작하며, installer는 `windows-x64`와 `windows-arm64` release에 `.exe`를 붙인 file이 있기를 요구한다([사이드카 release](installation.ko.md#sidecar-release)). persistent service의 service folder와 service pipe는 `.exe` 없는 선언 경로의 base name으로 이름 지어지므로, 모든 system에서 같은 이름을 가진다([서비스 전송](persistent-services.ko.md#서비스-전송)). 마지막 segment가 대소문자와 관계없이 `.exe`로 끝나는 선언 경로는 `validateSidecar`, installer, 그리고 sidecar를 선언할 때의 host가 `<file>: <field> <path> names the extension .exe, which Windows adds`로 거부한다. Windows에서는 `<name>.exe.exe`를, 다른 system에서는 그 build가 쓰지 않는 file 이름을 가리키기 때문이다. host와 `sok debug replay`는 두 host도 쓰는 `sok`의 platform(Go platform의 `ProgramFile`, Rust platform의 `program_file`)으로 file을 정하고 정확히 그 file을 시작하며, 다른 확장자는 찾지 않는다.

이유:

- build 도구가 그 이름을 쓴다. `go build`는 `GOOS`가 `windows`일 때 main package의 실행 파일을 `<name>.exe`로 이름 짓고, cargo는 Windows target의 binary를 `<name>.exe`로 이름 짓는다(`std::env::consts::EXE_SUFFIX`). 그래서 Windows용 sidecar build는 별도 규칙 없이 선언한 이름에 `.exe`를 붙인 file을 쓴다. 출력 이름을 정하는 build, 예를 들어 `go build -o`는 Windows용으로 `<name>.exe`를 쓴다.
- Windows는 program file을 전체 이름으로만 시작한다. `CreateProcessW`는 `lpApplicationName`에 확장자를 가정하지 않는다. 그렇지 않으면 두 host는 서로 다르게 고르는 library에 선택을 맡기게 된다. Rust 표준 library는 그 확장자가 없는 program 경로에 `.exe`를 붙이고 다른 것은 시작하지 않는다. Go의 `os/exec`는 확장자 없는 절대 경로를 `PATHEXT`의 각 확장자(`.COM`, `.EXE`, `.BAT`, `.CMD` 등) 순서로 찾으므로, Rust host가 아무 file도 시작하지 않는 곳에서 `<name>.com`을, 또는 `cmd.exe`를 거쳐 `<name>.bat`과 `<name>.cmd`를 시작한다. 그래서 host가 `.exe`를 직접 정하고, `cmd.exe`가 program의 명령줄 규칙과 다른 규칙으로 인자를 읽는 batch file은 결코 sidecar가 되지 않는다.
- Tauri는 application의 sidecar(`bundle.externalBin`)를 확장자 없는 경로로 선언하고 Windows에서는 `.exe`를 붙인 file을 시작한다. 같은 규칙이다.

거부한 선택:

- `sidecar.json`에 system마다 `executable` 항목을 두는 것: manifest가 program 하나에 값 여러 개를 가지고, `validateSidecar`, installer, host가 platform key를 읽어야 하며, service folder와 service pipe의 이름이 되는 base name이 system마다 달라질 수 있다.
- 모든 system에서 `.exe`를 붙여 선언하는 것: macOS와 Linux는 program을 `.exe`로 이름 짓지 않고, 각 release가 다른 system의 file 이름을 담게 된다.
- process library의 해석에 맡기는 것: 위와 같이 Go와 Rust는 확장자 없는 경로를 다르게 해석한다.

## 메시지

메시지 하나는 한 줄의 JSON 객체다. 표준 출력의 사이드카 메시지는 줄바꿈으로 끝나고 줄바꿈 앞이 최대 67108864 byte(64 MiB)다. 두 호스트가 이 한도를 사용한다. 이 한도는 데이터베이스 schema snapshot 같은 수 MB 메시지를 열 배 이상의 여유로 담고, 호스트가 메시지 하나에 잡는 메모리를 제한한다. 호스트는 읽는 동안 한도를 적용한다. 메시지 하나에 대해 한도와 줄바꿈보다 많이 버퍼링하지 않는다.

| 방향 | 메시지 |
| --- | --- |
| 호스트 → 사이드카 | 페이지 요청은 `{"surface": id, "root": 경로, "cids": [id, …], "body": 값}`. `cids`는 요청이 입력을 이어받을 때만 있고 그 입력들의 상관 식별자 목록이다([logging](logging.ko.md#event)). 요청을 기록하는 사이드카는 이를 자기 event에 옮긴다. `root`는 호스트가 그 표면을 처음 보낼 때 소유 창의 프로젝트 디렉터리다. 사이드카는 root와 표면으로 세션을 찾을 수 있으므로, 창의 프로젝트가 바뀐 뒤에도 그 표면의 이후 요청은 이 root를 유지한다 폴더 grant가 있는 페이지 요청은 session이 아니다. 그 요청은 grant된 폴더를 `root`로 싣고, 표면의 root는 그대로 둔다([폴더 grant](#폴더-grant)). |
| 호스트 → 사이드카 | Persistent `retain` reconciliation 밖에서 논리 표면이 모든 프로젝트 레이아웃에서 제거되거나 그 창이 닫히면 표면의 root를 담은 `{"surface": id, "root": 경로, "closed": true}`를 그 표면에 요청을 보낸 사이드카 프로세스에만 보낸다. 받은 적이 없는 사이드카는 알림을 받지 않는다. 프로젝트 레이아웃이 표면을 보유한 채 native view만 제거하면 stdio 세션은 닫지만 영속 서비스 세션은 유지한다 |
| 호스트 → 사이드카 | 사이드카 메시지에 대한 호스트의 답은 `{"surface": id, "root": 경로, "body": 값}`이다. [그림 봉투](#그림-봉투)에 대한 답과 screen 메시지에 대한 답([그림 영역](native-surfaces.ko.md#그림-영역))이 이에 속한다. `root`는 그 표면이 그 사이드카 프로세스에 보낸 마지막 요청의 root이고, 표면이 닫힌 뒤에도 같다. 그래서 사이드카는 요청의 세션을 찾는 것처럼 답의 세션을 찾는다. 프로세스가 받은 적 없는 표면이면 그 표면 세션의 root이고, 세션이 없으면 빈 root이다 |
| 사이드카 → 호스트 | `{"surface": id, "cids": [id, …], "body": 값}`. `cids`는 선택이며 메시지가 답하는 요청들의 상관 식별자 목록이다. `error` member를 가진 객체인 body는 실패한 요청을 밝힌다. host는 이런 메시지를 event `host.sidecar.reply`로 저장한다([결과 형식](logging.ko.md#결과-형식)) |
| 사이드카 → 호스트 | 닫힌 표면의 세션, 프로세스, 감시 같은 자원을 놓은 뒤 `{"surface": id, "closed": true}`, 놓지 못했으면 `{"surface": id, "closed": true, "error": 문장}` |
| 호스트 → 사이드카 | `{"process": pid, "request": n}`, process query([프로세스 identity](#프로세스-identity)). `processes`를 선언한 sidecar에만 보낸다. `request`는 호스트가 그 sidecar의 그 프로세스에 대해 되풀이하지 않는 양의 정수다 |
| 사이드카 → 호스트 | sidecar가 프로세스 `pid`를 surface `id`를 위해 시작했으면 `{"process": pid, "request": n, "surface": id, "started": ms}`, 아니면 `{"process": pid, "request": n, "surface": null}`. `started`는 sidecar가 그 프로세스를 시작할 때 process table에서 읽은 시작 시각이며 Unix epoch 이후 millisecond다 |

호스트는 표면에 처음 요청을 보낸 창을 기록하고, 사이드카 메시지를 그 창에만 `sidecar-message` 이벤트 `{sidecar, surface, cids, body}`로 전달한다. `sidecar`는 사이드카 `package.json`의 `name`이고, `cids`는 메시지 줄이 밝힐 때 있다. 다른 창이 같은 표면에 보낸 요청은 실패한다. 애플리케이션이 종료되면 호스트는 각 사이드카의 표준 입력을 닫고 프로세스 종료를 기다린다.

호스트는 사이드카의 메시지 줄 하나를 member들로 한 번 decode하고, 메시지 body를 member들로 한 번, body의 member `image`를 member들로 한 번 decode하며, 이 member들로 줄을 dispatch한다: persistent 서비스의 응답, `closed`에 대한 답, detach된 image, image 요청, image frame, 또는 소유 창에 갈 메시지. 그 안의 member 값 하나를 읽는 일은 이 dispatch의 일부다. 두 호스트는 이 decode를 세므로, member `image`가 없는 메시지는 decode 두 번, 있는 메시지는 세 번이 든다.

호스트는 사이드카 프로세스마다 요청을 보낸 모든 표면을 그 프로세스가 끝날 때까지 기억한다. 그런 표면 중 소유 창이 없어진 표면의 메시지는 버린다. 호스트가 표면을 제거하고 `closed`를 보낸 뒤, 사이드카가 `closed`에 답하기 전에 보낸 것이다. 호스트는 그런 메시지를 본문과 함께 info 수준의 `sidecar <name>: message for surface <surface> discarded: the sidecar sent it before its answer to closed: <body>`로 로그에 쓴다. 소유 창이 없는 다른 메시지는 그것을 설명할 답을 기다리는 `closed`가 없으므로 warn 수준의 `sidecar <name>: message for surface <surface> dropped: no window owns the surface: <body>`로 쓴다. 같은 표면의 후속 요청은 그 답을 받기 전에 보낼 수 있다. Host는 close 답 전에 이미 buffer에 있던 줄을 포함해 표준 출력 메시지를 현재 surface owner에 전달한다. Wire에는 surface와 선택적 request `cids`가 있으며 별도의 session generation은 없다. sidecar 출력 끝의 line feed 없는 줄은 쓰다가 끝난 process가 남긴 것으로 메시지가 아니다. 출력은 연결처럼 거기서 끝나고 host는 그 줄의 크기를 기록한다. 실행 중인 사이드카가 보낸 폐기 전송 그림에는 `closed`로 답한다([그림 소비](native-surfaces.ko.md#그림-영역)). 호스트가 표준 입출력 사이드카를 중지하기 시작한 뒤 받은 전송 그림은 응답 없이 취소한다. 호스트는 취소를 기록하고 사이드카 process가 끝나기를 기다린다. process 종료가 사이드카 소유 전송 그림 자원을 해제한다. 애플리케이션 연결이 끊겨도 실행을 유지하는 지속 service는 `close-owner`가 끝날 때까지 연결을 유지하고, `shutdown`을 보내 transport를 닫기 전에 폐기 전송 그림에 `closed`로 답한다.

Persistent layout reconciliation은 `retain`으로 누락된 session을 닫고 `retained`를 기다리며([persistent services](persistent-services.ko.md#종료와-복구)) surface별 `closed` envelope를 요구하지 않는다. `host.sidecars.closing`은 전송한 surface별 `closed` envelope 중 answer를 기다리는 것만 추적한다.

사이드카는 받은 모든 `closed`에 답한다. 닫힌 뒤 다시 보내고 답이 오기 전에 다시 닫힌 표면은 보낸 `closed`마다 답을 기다리는 닫기를 하나씩 가지며, 답 하나가 그중 하나를 마친다. 호스트는 `closed`를 보낸 때부터 응답까지 그 표면을 애플리케이션 상태 `host.sidecars`에 사이드카와 표면 순으로 정렬한 `{closing: [{sidecar, surface}]}`로 두고, 목록이 바뀌면 감시하는 연결에 알린다. `error`가 있는 응답은 호스트 로그에 `sidecar <name>: close <surface>: <error>`로 쓴다. 그 표면에는 받을 소유 창이 없다. 사이드카 프로세스가 끝나거나 지속 연결이 끊기면 호스트는 그 사이드카의 표면을 목록에서 뺀다. 그 세션은 프로세스와 함께 끝났거나 service가 기록된 닫기를 스스로 마치기 때문이다. 호스트가 사이드카를 멈출 때는 표준 입출력 사이드카의 표면을 목록에서 뺀다. 그 프로세스는 끝나기 때문이다. 그 사이드카는 끝나면서도 그 닫기에 답한다. 호스트는 각 답을 받아들이고, `error`가 있는 답은 위와 같이 로그에 쓰며, 그 답을 실패로 다루지 않는다. 지속 service는 호스트가 중지 전에 보낸 닫기에 close-owner 응답보다 먼저 답하므로, 호스트는 각 답이 오거나 연결이 끝날 때까지 그 표면을 두며 그 답은 실패가 아니다. 호스트가 그 프로세스에 한 번도 보내지 않은 표면의 메시지는 [실패](#실패)다. 지속 transport는 애플리케이션 프로세스를 넘어 세션을 유지하므로 service가 이 애플리케이션 프로세스가 아직 보내지 않은 표면에 보낼 수 있다. 그래서 지속 transport는 소유 창이 없는 표면의 메시지를 버린다.

사이드카 요청 body의 동작 선택자는 기존 전송 세부사항이다. 플러그인 manifest는 그 wire 표기를 복사하지 않고 읽기 쉬운 `background.operation` 이름을 선언하며, 워크벤치가 하나의 전송 경계에서 해당 사이드카 요청으로 보낸다. 동작 누락과 사이드카 오류는 실패이며 대체하거나 버리지 않는다.

Host는 state mutation을 직렬화하는 동안 각 immutable `host.sidecars` 값을 enqueue한다. 따라서 빠른 answer가 pending-close 전이를 없애거나 notification 순서를 뒤집을 수 없다. Status read는 하나의 state 및 declaration snapshot에서 closing과 outdated service를 관측한다. Notification consumer는 전달받은 값만 enqueue하며 sidecar state를 읽거나 window registry를 잠그지 않는다. Window UI invalidation은 sidecar state lock 밖에서 실행한다. Lock 안에서 값을 만들고 나중에 발행하는 방식은 mutation 순서를 보존하지 못하며 지연된 UI task에서 state를 다시 읽는 방식은 일시적인 값을 보존하지 못한다. Declaration 교체와 그 version-change 발행은 같은 state lock으로 직렬화한다. 거절된 declaration은 값을 바꾸지 않으며 표시되는 status가 같은 declaration은 변경을 보내지 않는다. Stale connection 종료는 현재 connection을 제거하거나 알릴 수 없다. Version-only 변경과 현재 connection 종료의 outdated 제거는 pending close와 독립적으로 발행한다. Stop은 running 항목을 제거한 뒤 발행한다. Authoritative retain은 누락된 일반 owner를 제거한 뒤 변경된 owned-session count를 발행하며 plugin 및 state session은 명시적인 lifecycle을 유지한다. Owner가 제거된 surface ID를 재사용하면 process가 그 ID를 기억하더라도 복원된 count를 발행한다. 표시되는 status 변경이 없는 반복 operation은 발행하지 않는다.

사이드카는 `sidecar.json`에 메시지 형식을 `message: {form, operationField}`로 선언한다. `form`은 `json-object`이고, `operationField`는 요청 본문에서 작업을 고르는 문자열 필드 이름이다. `hostReadOperations`가 있는 `sidecar.json`은 `<path of sidecar.json>: hostReadOperations is removed`로 거절되며, installed document는 사이드카 의존마다 `message`만 담는다. `@soksak/plugin-api`는 이 선언을 `validateSidecar`로 검사한다.

## Surface의 프로세스

sidecar가 surface를 위해 시작하는 프로세스(탭의 session의 shell 등)는 환경에 `SOKSAK_CONFIG_DIR`를 담는다. 그래서 그 안에서 시작한 `sok`과 agent는 그 애플리케이션에 연결한다([에이전트의 창](cli.ko.md#에이전트의-창)). 그 값은 surface의 요청을 보낸 애플리케이션의 설정 디렉터리이며, 표준 입출력 sidecar이면 자기 환경의 `SOKSAK_CONFIG_DIR` 값이고 호스트가 sidecar를 시작할 때 그 값을 설정하며, 지속 서비스이면 요청을 보낸 연결의 `client`다([서비스 전송](persistent-services.ko.md#서비스-전송)). surface를 위해 프로세스를 시작하는 모든 sidecar는 자기 환경이 가진 값을 대신해 그것을 설정한다. session이 재연결을 넘어 유지하는 프로세스는 시작 때의 값을 유지한다. 각 sidecar는 surface를 위해 시작한 프로세스로 이 의무를 자기 repository에서 테스트한다.

프로세스의 surface는 그 환경의 변수가 아니다. 환경은 모든 자손에게 복사되고, surface의 process tree를 떠난 자손도 그것을 유지한다. 분리된 뒤 나중에 다른 surface의 프로세스를 위해 command를 실행하는 background server가 그런 자손이다. 그래서 환경 안의 값은 복사가 일어난 surface를 가리키지, 그것을 읽는 프로세스의 surface를 가리키지 않는다. 프로세스의 surface는 그 parent process의 사슬에서 온다([프로세스 identity](#프로세스-identity)).

### 프로세스 identity

프로세스의 surface는, 그 프로세스의 조상 가운데 parent가 sidecar인 가장 가까운 조상을 sidecar가 시작한 surface다. Endpoint method `agent.surface`([메서드](exposure.ko.md#메서드))가 연결의 프로세스에 대해 그것을 답한다:

1. 호스트는 연결의 프로세스를 호출자가 보내는 값이 아니라 socket에서 읽는다(macOS에서 `SOL_LOCAL`과 `LOCAL_PEERPID`, Linux에서 `SOL_SOCKET`과 `SO_PEERCRED`로 `getsockopt`, Windows에서 named pipe의 `GetNamedPipeClientProcessId`).
2. 호스트는 그 프로세스 자신부터 parent process들을 따라가며, 각각의 parent와 시작 시각을 process table에서 읽는다(macOS에서는 `sysctl` `kern.proc.pid`. 이것은 `sudo` 조상처럼 다른 사용자의 프로세스도 설명하며, `proc_pidinfo`는 그것을 거부한다. Linux에서는 `/proc/<pid>/stat`의 4번째와 22번째 field이며, millisecond 단위 시작 시각은 `/proc/stat`의 `btime`에 1000을 곱하고 시작 tick에 1000을 곱해 `sysconf(_SC_CLK_TCK)`로 나눈 값을 더한 것이므로, 모든 reader가 같은 값을 계산한다. Windows에서는 `NtQuerySystemInformation`이 `SystemProcessInformation`에 답하는 목록의 `InheritedFromUniqueProcessId`와 `CreateTime`이며, 이것은 `OpenProcess`가 권한 상승하지 않은 process에게 거부하는 다른 account의 프로세스도 설명한다). 따라가기는 parent가 호스트의 실행 중인 sidecar의 프로세스인 첫 프로세스 A에서 멈춘다. 그 sidecar는 호스트가 시작한 표준 입출력 sidecar이거나 연결의 지속 서비스다. 표가 나열하지 않는 parent나 자식보다 나중에 시작한 parent는 사슬의 parent가 아니며, 따라가기는 parent가 없는 프로세스에서처럼 거기서 끝난다. Windows는 parent가 끝난 뒤에도 프로세스의 parent id를 유지하고 그 id를 나중 프로세스에 주지만, macOS와 Linux는 끝난 parent의 자식을 다른 프로세스에 넘긴다.
3. 그 sidecar가 `processes`를 선언하면 호스트는 A에 대한 process query를 보낸다. sidecar는 surface를 위해 시작한 각 프로세스를 시작 시각과 함께, 그 프로세스를 가리킬 수 있는 process query에 답하기 전에 기록하고, 그 프로세스를 reap할 때 지운다. sidecar는 page 요청을 기다리지 않고 process query에 답한다. A는 sidecar의 살아 있는 자식이므로, 답은 같은 id를 가졌던 이전 프로세스가 아니라 sidecar가 시작한 프로세스를 가리킨다.
4. 호스트는 연결의 프로세스부터 A까지 모든 프로세스의 parent와 시작 시각을 다시 읽는다. 그것들이 바뀌지 않았고 답의 `started`가 A의 시작 시각과 같으면 답을 받아들이고 `{surface}`를 답한다.

요청은 error 1014와 다음 text 가운데 하나로 실패하며, `sok`은 요청의 프로세스와 함께 그것을 보고한다:

| 경우 | Text |
| --- | --- |
| 사슬의 어떤 프로세스도 호스트의 실행 중인 sidecar를 parent로 갖지 않는다. surface에서 분리된 background server의 프로세스, terminal multiplexer server나 `nohup`이 parent를 바꾼 프로세스, 다른 애플리케이션의 프로세스가 그렇다 | `process <pid> is not a process of a surface: no parent process of it is a running sidecar of the application that started it for a surface` |
| parent인 sidecar가 `processes`를 선언하지 않았다 | `process <pid> is a process of sidecar <name>, which declares no processes of surfaces` |
| sidecar의 helper처럼 답의 `surface`가 `null`이다 | `process <pid> is not a process of a surface: sidecar <name> did not start process <A> for a surface` |
| 확인하는 동안 parent나 시작 시각이 바뀌었거나 `started`가 다르다 | `process <pid> changed while its surface was checked` |

답을 기다리는 일은 sidecar에 보내는 모든 요청처럼 답이나 sidecar의 실패([실패](#실패))로 끝난다. 프로세스 identity는 호스트의 platform code(`platform/darwin`과 Rust language host library의 `platform/linux`)이며, Windows 호스트는 `not implemented on windows`로 답한다.

#### Review

네 번의 review가 이 결정에 대한 반론을 근거로 판단했다.

- 결함: 자기 shell command를 공유 background server에서 실행하는 agent가 다른 탭에서 `sok message send`를 실행했다. 그 server는 자신을 처음 시작한 terminal에서 분리되며 그 terminal의 환경을 유지한다. `sok`은 그 환경에서 첫 terminal의 surface와 설정 디렉터리를 받아, 다른 애플리케이션의 `sok`으로 자신을 교체하고 첫 surface로 보냈다. 그 server는 client들이 server가 시작할 때 물려받은 환경을 쓰며 client별 환경을 제공하지 않는다고 문서에 밝힌다. server는 각 command의 환경에 thread identifier를 넣지만, 선언된 어떤 interface도 그 identifier를 client process에 대응시키지 않는다. server의 내부 log database는 thread identifier와 process identifier를 가진 행을 저장하지만 client의 warning 경로만 그것을 쓰며, 한 기계에서 측정한 37개 thread 가운데 client process의 행을 가진 것은 없었다. 그래서 그것은 interface가 아니다. 그런 agent의 표준 방법은 공유 server 없이 실행하는 것이며, 그러면 그 command들은 탭의 shell의 자손이 된다. `sok`의 거부 text가 그 방법을 밝힌다.
- 받아들임: identity는 사슬에서만 오고 `SOKSAK_SURFACE`는 없앤다. 두 번째 값은 사슬과 같거나(중복) 다르기(낡음) 때문이다. 호스트가 다른 프로세스의 시작 환경을 읽는 대신 sidecar가 자기가 시작한 프로세스에 대해 답한다. 시작 환경은 프로세스의 memory이고, 일부 프로세스에서는 거부되며, 프로세스가 바꿀 수 있기 때문이다. 보고 대신 query를 쓴다. 보고는 `sok`의 요청과 다른 channel로 가서 그보다 늦게 도착할 수 있기 때문이다. 답은 자기 줄 형태를 갖는다. surface가 null인 줄은 sidecar를 실패시키기 때문이다. 답의 시작 시각과 사슬의 두 번째 읽기를 둔다. pid는 따라가기와 답 사이에, 또는 sidecar가 관찰하지 못한 reap 뒤에 다시 쓰일 수 있기 때문이다. 여러 thread를 가진 sidecar를 위해, 답 전에 기록하고 page 요청을 기다리지 않고 답한다. query를 모르는 sidecar는 그것으로 실패하므로 `sidecar.json`에 `processes`를 둔다. `agent.surface`는 surface만 답하고 창은 `surface.window`에 남는다. `sok`을 `SOKSAK_CONFIG_DIR`의 애플리케이션의 `sok`으로 교체하는 일은 자리를 유지하고, 교체한 `sok`이 먼저 `agent.surface`를 묻는다. 교체 전에 확인하면 교체가 피하려는 바로 그 `sok`으로 묻게 되기 때문이다. terminal multiplexer나 `nohup`이 parent를 바꾼 경우는 거부 text에 이름을 밝힌다.
- 거부함: 답을 기다리는 일의 시간 제한. 그 기다림은 sidecar에 보내는 모든 요청처럼 답이나 sidecar의 실패로 끝나며, timer가 그것을 판단하게 되기 때문이다. 이전 답을 유지하는 오래 사는 `sok mcp`의 요청마다 사슬을 다시 확인하는 일. 각 요청이 다시 묻고, 사슬이 더는 자기 sidecar로 이어지지 않는 프로세스는 더는 그 surface에 속하지 않기 때문이다. `sok`의 endpoint case를 window check로 옮기는 일. 그 case들은 호스트가 실제 구현에 대해 실행하는 공유 contract case이며, 따라가기 자체는 호스트에서 실제 프로세스로 테스트하기 때문이다.

호스트는 표준 입출력 sidecar와 지속 서비스를 모두 `SOKSAK_CONFIG_DIR`를 자기 설정 디렉터리로 설정해 시작한다. login shell의 환경이 무엇을 가졌든 그렇다. 설정 디렉터리 없이 만든 호스트는 `logs` 폴더도 없으며([로그](#로그)), 자기 sidecar를 `SOKSAK_CONFIG_DIR` 없이 시작한다. 호스트는 모든 sidecar의 환경을 자기 환경이 아니라 읽어 둔 login shell의 `environment`([애플리케이션 안의 에이전트](cli.md#agents-in-the-application))에서 shell이 process마다 정하는 `PWD`, `OLDPWD`, `SHLVL`, `_`를 빼고 만든다. 그래서 애플리케이션을 시작한 process의 변수, 예를 들어 agent의 session 변수는 sidecar와 surface의 process에 전달되지 않고, sidecar는 무엇이 애플리케이션을 시작했든 같은 환경을 갖는다. 호스트는 또 모든 sidecar를 자기 실행 파일의 폴더, 곧 application bundle이 `sok`을 담는 폴더([명령줄](cli.md))를 `PATH`의 첫 항목으로 두고, 그 뒤에 그 폴더를 뺀 자기 `PATH`의 항목을 두어 시작한다. 환경은 `PATH` 항목을 하나만 가진다. 호스트는 login 환경의 `PATH`를 platform의 이름 규칙으로 찾는다. macOS와 Linux에서는 정확한 이름이고, 환경 이름이 대소문자를 가리지 않고 logon 환경이 `Path`라고 부르는 Windows에서는 대소문자와 관계없는 이름이다. 호스트는 그런 첫 항목을 새 목록으로 바꾸되 그 항목의 이름을 그대로 두고, 그런 다른 항목은 모두 버리며, 그런 항목이 없으면 `PATH`를 더한다. 그래서 sidecar가 시작하는 모든 프로세스와 그 안의 agent는 path entry 없이 그 애플리케이션의 `sok`을 실행한다. plugin과 sidecar는 이 값을 설정하지 않는다. 호스트는 시작할 때 설치된 sidecar의 channel을 만들면서 그 폴더를 event `host.sidecar.path` 하나로 기록한다. `folder`는 `PATH` 맨 앞에 두는 폴더이고, `sok`은 그 폴더에 있는 application bundle의 `sok`이다. 이 event는 class `lifecycle`의 level `info`이므로, policy가 그 level을 저장할 때 log에 남는다([정책](logging.ko.md#정책)). 애플리케이션 업데이트 전에 시작한 세션은 서비스가 교체될 때까지 시작할 때의 `PATH`를 유지한다. 호스트는 fixture sidecar(`docs/spec/cases/sidecars/fixture.go`)의 환경을 테스트한다.

같은 시작에서 설정 디렉터리를 가진 macOS와 Linux 호스트는 `<설정 디렉터리>/sok`을 자기 번들의 `sok`, 곧 event `host.sidecar.path`의 `sok`을 가리키는 symbolic link로 만들며, 그 이름이 담던 것을 대신한다. 링크는 같은 폴더에 `.sok-<pid>.tmp`라는 이름으로 만든 뒤 `sok` 위로 rename하므로(Go의 platform 동작 `LinkSok`, Rust의 `link_sok`), 읽는 쪽은 이전 링크나 새 링크를 찾는다. 쓸 수 없는 링크는 place `sok link`의 오류로 기록되고, 애플리케이션은 시작한다. Surface의 프로세스는 번들을 가리키는 경로 없이 링크를 `"$SOKSAK_CONFIG_DIR/sok"`으로 실행하며, 그러면 지금 그 설정 디렉터리를 가진 애플리케이션의 `sok`이 시작한다. Sidecar가 가진 `PATH`나 변수는 그 sidecar를 시작한 호스트의 `sok`을 가리키고 지속 서비스는 그 호스트보다 오래 살므로, 이전 번들이 시작한 서비스의 세션은 이동이나 삭제로 사라진 `sok`을 가리킬 수 있다. 링크는 그 디렉터리를 가진 호스트가 시작할 때마다 다시 쓴다. 세션 재시작 hook이 이것을 실행한다([세션 재시작 hook](agent-roles.ko.md#세션-재시작-hook)). 설정 디렉터리가 없는 호스트는 링크를 쓰지 않는다. Windows 호스트도 링크를 쓰지 않는다. Windows는 symbolic link를 만드는 권한을 가진 사용자이거나 Developer Mode일 때만 symbolic link를 만들고, 보통 사용자는 둘 다 갖지 않으므로, Windows의 `LinkSok`과 `link_sok`은 `<설정 디렉터리>/sok`을 그대로 두고 아무것도 기록하지 않는다. hook은 그 경로에서 실행 파일을 찾지 못하므로 sidecar의 `PATH`가 처음 가리키는 `sok`을 실행한다. Windows에서 받아들이지 않은 것: hard link는 update가 실행 파일을 바꾼 뒤에도 이전 파일을 가리키고 다른 volume의 파일을 가리킬 수 없으며, 복사본은 이전 프로그램을 유지하고, command script는 hook이 `sok`이라는 이름으로 찾지 못한다.

## 실패

표준 입출력을 쓰는 사이드카는 다음 경우에 실패한다.

- 메시지 한도보다 긴 줄을 보낸다.
- 문자열 `surface`와, `body`나 true인 `closed`를 가진 JSON 객체가 아니고 process query의 답(member `process`를 가진 줄)도 아닌 줄을 보낸다.
- 호스트가 자기에게 보내지 않은 process query의 답이나, query와 다른 프로세스를 가리키는 답을 보낸다.
- 호스트가 닫고 있지 않고, 중지가 목록에서 그 닫기를 빼지도 않은 표면의 `closed`에 답한다.
- 호스트가 그 프로세스에 한 번도 보내지 않은 표면의 메시지를 보낸다.
- 표준 출력 읽기가 실패한다.
- 호스트가 사이드카를 종료하는 중이 아닐 때 프로세스가 종료하거나 표준 출력이 끝난다.

실패 뒤의 프로토콜 상태는 정의되지 않으므로 호스트는 그 프로세스의 메시지를 더 읽지 않는다. 호스트는 프로세스를 실행 중인 사이드카에서 제거하고 그 프로세스 그룹에 강제 종료 신호를 보낸 뒤 프로세스의 종료를 기다린다. 그다음 실패를 로그에 쓰고, 그 프로세스에 요청을 보냈고 아직 소유 창이 있는 각 표면의 소유 창에 `sidecar-failure` 이벤트 `{sidecar, surface, reason}`을 전달한다. `reason`은 원인을 밝히는 텍스트로 `message exceeds 67108864 bytes`, `invalid message: <parser 오류>`, `unknown surface <surface>`, `unexpected close answer for <surface>`, `read: <오류>`, `output closed: <exit>` 중 하나다. `<exit>`는 [선언과 시작](#선언과-시작)의 종료 규칙과 같은 형식이다. 실패한 프로세스가 답하지 않은 요청은 답을 받지 않고, 페이지는 대신 실패를 관측한다.

프로젝트를 보여 주지 않는 창에서 세션이 없는 표면으로 온 페이지 요청은 거절한다. 세션에는 프로젝트의 root가 있어야 하기 때문이다. 페이지는 프로젝트가 닫힌 뒤 잠시 살아 있으며 이 경우가 그때다. 이미지 분리처럼 호스트가 보내는 전송은 그대로 서비스에 전달되고 세션을 시작하지 않는다.

실패 뒤의 전송은 시작 규칙을 따른다. 재시작 한도가 멈추지 않는 한 그 사이드카에 대한 다음 요청이 새 프로세스를 시작한다. 새 프로세스에는 실패한 프로세스의 세션이 없으므로 세션을 유지하는 페이지는 세션을 다시 연다. 각 표면은 소유 창과 첫 root를 유지한다.

재시작 한도는 두 transport의 사이드카에 적용된다. 표준 입출력 사이드카의 실패는 위의 것이고, 영속 서비스의 실패는 [영속 서비스](persistent-services.ko.md#서비스-전송)이 적는 것이다. 호스트는 각 실패의 시각으로 사이드카의 실패를 센다. 시각은 실패 event가 도착할 때 잡으며, timer는 돌지 않는다. 새 실패보다 300초 넘게 앞선 실패는 세지 않는다(sliding window). 네 번째 실패가 세어지면 호스트는 로그에 `error: sidecar <name>: restart limit: 4 failures within 300 s`를 쓰고, `{sidecar}`를 가진 event `host.sidecar.restart-limit`을 level `error`로 쓰며, 그 사이드카의 재시작을 멈춘다. 멈춘 사이드카에 대한 요청은 표면이 실패한 프로세스에 보냈든 나중에 열렸든 어느 표면에서 오든 프로세스를 시작하지 않는다. 호스트는 `error: sidecar <name>: restart limit: request for <surface> refused`를 쓰고, 표면의 소유 창에 `{sidecar, surface, reason: "restart limit"}`인 `sidecar-failure`를 전달하며, 전송은 `sidecar <name>: restart limit`로 실패한다. 거부된 전송의 `sidecar-failure` 전달은 표준 입출력 transport의 보고다. 영속 서비스는 [영속 서비스](persistent-services.ko.md#서비스-전송)이 적는 대로 거부된 전송을 연결 알림으로 보고한다.

멈춤을 푸는 것은 사람의 두 행위뿐이다. 표면을 여는 것과 plugin을 사용하는 것이다. 호스트가 `plugin.json`의 `dependencies`에 그 사이드카를 적은 plugin의 표면을 만들거나, 사람이 그런 plugin을 사용하면, 호스트는 그 사이드카의 실패 기록을 지우고 `{sidecar, surface}`(사용이면 `{sidecar, plugin}`)인 event `host.trace.sidecar.restart-reset`을 level `debug`로 쓰며, 다음 요청이 프로세스를 시작한다. 이미 열린 표면의 요청은 멈춤을 풀지 않으며, 그 사이드카를 적지 않은 plugin의 표면을 만드는 것도 풀지 않는다. 두 행위가 사이드카 멈춤을 푸는 트리거다.

호스트가 사이드카를 종료하는 동안 출력의 끝은 실패가 아니다. 멈추는 동안의 다른 실패는 호스트 로그에 `sidecar <name>: failed: <reason>`으로 쓰고, 중지 뒤의 전송은 실패해 페이지가 세션을 다시 열 수 없으므로 호스트는 실패 이벤트를 보내지 않는다. 그다음 [선언과 시작](#선언과-시작)의 종료 규칙이 프로세스를 끝낸다. 멈추는 동안이든 아니든 실패 뒤 호스트가 사이드카의 출력을 더 읽지 않으면 파이프의 자기 쪽 끝을 닫으므로, 사이드카의 이후 쓰기는 막히지 않고 실패한다. 재시작 한도를 뺀 이 실패 규칙은 표준 입출력 transport에 적용된다. 영속 transport는 [영속 서비스](persistent-services.ko.md)이 정의하는 대로 연결 끊김을 알린다.

## 로그

사이드카는 표준 오류의 한 줄을 글 기록 `<time> <level> <layer> <where>: <text>`([진단](diagnostics.ko.md#형태))로 쓰며 layer는 `sidecar`, `<where>`는 자기 이름이다. 호스트가 표준 입출력으로 시작한 사이드카는 아무 글이나 써도 되고, 호스트가 표준 오류의 각 줄을 읽어 level `info`의 기록으로 쓴다. 호스트는 그 기록의 마지막을 사이드카의 종료 기록보다 먼저 쓰므로, 사이드카의 중지는 그 뒤에 끝난다. 영속 서비스는 호스트로 파이프를 열지 않으므로 형식을 스스로 쓰며, 파일 `logs/<실행 파일 이름>.log`에는 그 형식의 기록만 있다.

호스트는 표준 입출력 sidecar든 지속 서비스(`--service-dir`도 받는다)든 모든 sidecar를 인자 `--log-dir <config-dir>/logs`(event 파일의 폴더)와 함께 시작한다. [event 계약](logging.ko.md#파일)을 따르는 sidecar는 그 폴더에 event 파일 `<role>-<boot>.jsonl`을 쓰고, 인자 없이 시작된 sidecar는 event 파일을 쓰지 않는다. 설정 디렉터리 없이 만든 호스트에는 그 폴더가 없으므로 인자를 넘기지 않는다.

## 폴더 grant

plugin 페이지는 plugin이 폴더 grant를 선언한 경우에만 sidecar를 거쳐 project 밖의 폴더를 읽는다. grant가 없으면 페이지 요청의 `root`는 지금처럼 창의 project다.

### 선언

`plugin.json`은 `grants`를 선언한다([plugin.json](plugins.ko.md#pluginjson)): `[ {"sidecar": "<패키지>", "setting": "<키>"} ]`.

- `sidecar`는 plugin의 `dependencies`에 있는 패키지 하나를 가리키며, 그 sidecar는 `sidecar.json`에 `grant: true`를 선언한다.
- `setting`은 컴포넌트가 `Folder`이고 범위가 `global`인 plugin 설정 하나를 가리킨다. 그래야 어떤 project 범위도 grant된 root의 폴더를 바꾸지 못한다([settings](settings.ko.md)).
- `dependencies`에 없는 `sidecar`, `sidecar.json`이 `grant: true`를 선언하지 않은 `sidecar`, 전역 `Folder` 설정이 아닌 `setting`, 같은 `sidecar`와 `setting` 쌍의 반복, 그리고 객체의 배열이 아닌 `grants`(`null` 포함)는 manifest를 읽을 때 거부된다. 거부는 grant의 것이며, plugin의 다른 요청은 바뀌지 않는다. 각 grant 요청은 거부 문구로 실패한다. 거부 문구는 [거부](#거부) 표에 있다.

sidecar는 `sidecar.json`에 `grant`를 선언한다([선언과 시작](#선언과-시작)). `true`이면 폴더 grant 요청을 처리한다는 뜻이며, 없으면 처리하지 않는다. host는 grant가 이름 댄 설치된 sidecar의 `sidecar.json`을 manifest를 읽을 때 읽고, `grant: true`를 선언하지 않으면 그 grant를 거부한다. host는 어떤 sidecar의 작업 이름도 알지 않으므로, grant 요청의 작업은 아래 규칙에 따라 sidecar가 판단한다.

### 요청

페이지 요청은 `setting` 키로 grant 하나를 가리킨다. 그 요청에 대해 host는 다음을 한다.

1. 요청 시점에 전역 범위의 설정 값을 읽는다. 그래서 바뀐 값은 다음 요청부터 적용된다.
2. 아래 거부 중 하나가 해당하면 요청을 거부한다.
3. `{"surface": id, "root": 폴더, "grant": true, "body": …}`을 sidecar에 보낸다. 여기서 `폴더`는 값의 실제 경로이고, `body`는 페이지 요청의 본문이다.

`grant: true`를 선언한 sidecar만 `grant` 멤버를 받는다. 다른 sidecar는 [메시지](#메시지)의 메시지를 그대로 받으므로, protocol 버전 1은 그들에게 바뀌지 않는다.

grant 요청은 session이 아니다. 그 `root`는 grant된 폴더이고, 표면의 root는 처음 보낼 때의 project로 남으며([메시지](#메시지)), sidecar는 이 요청을 위해 session을 만들거나 바꾸지 않고, host는 이 요청에 대해 `closed` 메시지를 보내지 않는다. sidecar는 모든 경로를 project 요청과 같이 요청의 `root`에 대해 해석한다. host는 grant 요청의 답을 그 표면의 창에 전달한다. 창이 표면을 닫을 때까지 표면의 창을 기록하므로, 표면에 session이 없어도 그 표면의 답은 protocol 위반이 아니다.

grant 요청은 watch, snapshot, 선택 같은 상태를 갖지 않는다. 그래서 두 요청 사이에 폴더가 사라지면 그다음 요청만 실패한다.

grant된 폴더는 사용자가 전역 설정에 저장한 값이며, 그 grant는 사용자가 명시적으로 고른 것이다. plugin은 설정을 이름 댈 뿐 자기 폴더를 이름 댈 수 없다. grant는 저장된 값만 읽는다. 설정 페이지가 기본값을 보여 주지만 저장하지 않은 설정은 grant를 `folder is not set`으로 거부한다.

grant 요청도 모든 sidecar 요청과 같이 표면이 다른 창에 속하면 실패한다([메시지](#메시지)). 표면의 소유자는 요청을 보내기 전에 검사한다.

### grant 요청에 대한 sidecar 규칙

`grant: true`인 sidecar는 grant 요청에 `list`, `read`, `readBytes`, `git` 작업으로만 응답한다. `git` 작업은 `--no-optional-locks`로 실행하는 `git status`이므로 `.git/index`를 바꾸지 않는다. 그 밖의 작업, 곧 쓰거나, 만들거나, watch하거나, snapshot을 유지하거나, 선택이나 펼침 상태를 유지하는 작업은 `grant request refuses operation <작업>` 문구로 거부한다. 이 거부는 sidecar의 dispatch가 내며, 요청을 그 문구로 실패시킨다.

### 거부

| 거부 | 발생 위치 | 문구 |
| --- | --- | --- |
| `grant`의 설정 키가 그 요청이 이름 댄 sidecar에 대해 plugin의 `grants`에 없다 | host, 전송 전 | `plugin <id> grant <키>: not declared` |
| `grants`가 배열이 아니거나 그 항목이 객체가 아니다(`null` 포함) | host, manifest를 읽을 때 | `plugin <id>: grants must be an array`, `plugin <id>: grant must be an object` |
| grant에 `sidecar`와 `setting` 밖의 필드가 있다 | host, manifest를 읽을 때 | `plugin <id> grant: unknown field <필드>` |
| grant의 `sidecar` 또는 `setting`이 문자열이 아니다 | host, manifest를 읽을 때 | `plugin <id>: grant sidecar is not a name`, `plugin <id>: grant setting is not a name` |
| grant의 `sidecar`가 plugin의 dependency가 아니다 | host, manifest를 읽을 때 | `plugin <id>: grant sidecar <name> is not a dependency` |
| grant의 `setting`이 전역 `Folder` 설정이 아니다 | host, manifest를 읽을 때 | `plugin <id>: grant setting <키> is not a global folder setting` |
| grant가 `sidecar`와 `setting` 쌍을 반복한다 | host, manifest를 읽을 때 | `plugin <id>: grant <sidecar> <키> is repeated` |
| 올바른 JSON이지만 member의 형식이 grant manifest 형식으로 decode되지 않는다(잘못된 형식의 member) | host, manifest를 읽을 때 | `<file>: plugin.json does not parse: <decoder error>` |
| grant의 설치된 sidecar에 설치된 version이 없다 | host, manifest를 읽을 때 | `plugin <id>: grant sidecar <name> has no installed version` |
| grant의 설치된 sidecar의 `sidecar.json`을 읽거나 parse할 수 없다 | host, manifest를 읽을 때 | `plugin <id>: grant sidecar <name> declaration is not readable` |
| grant의 sidecar가 `sidecar.json`에 `grant: true`를 선언하지 않았다 | host, manifest를 읽을 때. 전송 때 다시 확인한다 | `sidecar <name>: does not serve folder grant requests` |
| 설정이 없거나 비어 있다 | host | `plugin <id> grant <키>: folder is not set` |
| 값이 절대 경로도 `~/`로 시작하는 경로도 아니다(`~user/` 포함) | host | `plugin <id> grant <키>: <값> is not an absolute path` |
| 값이 문자열이 아니다 | host | `plugin <id> grant <키>: <type> is not an absolute path`. `<type>`은 JSON 타입 이름 `number`, `boolean`, `array`, `object`다 |
| home 폴더를 알 수 없다. grant 검사는 모든 값에 home 폴더가 필요하다 | host | `plugin <id> grant <키>: the home folder is unknown` |
| 값이 2048자보다 길다([settings](settings.ko.md)) | host | `plugin <id> grant <키>: folder value is longer than 2048 characters` |
| 폴더가 없거나 디렉터리가 아니다 | host | `plugin <id> grant <키>: <경로> is not a directory` |
| 폴더를 없어서가 아닌 이유, 예컨대 권한 오류로 읽을 수 없다 | host | `plugin <id> grant <키>: <경로> cannot be read: <오류 문구>` |
| 폴더의 실제 경로가 파일 시스템의 root 또는 home 폴더이거나, 설정 디렉터리이거나 그 안에 있다(plugin 데이터 폴더는 그 안에 있다). home 폴더 안의 폴더는 grant할 수 있다. root는 parent가 없는 실제 경로다. Rust host는 `Path::parent()`가 none을 줄 때, Go host는 `filepath.Dir`가 경로 자신을 줄 때 root로 읽는다. macOS와 Linux에서는 `/`이고, Windows에서는 문자로 이름한 각 volume의 root(`D:\`), UNC share의 root(`\\server\share\`), GUID로 이름한 volume의 root(`\\?\Volume{<id>}\`)다. 그래서 한 text와의 비교로는 모든 system의 root를 이름하지 못한다 | host | `plugin <id> grant <키>: <경로> is not grantable` |
| 폴더의 실제 경로가 UTF-8이 아니다 | host | `plugin <id> grant <키>: the real path is not UTF-8` |
| 요청의 surface에 확정된 프로젝트가 없다 | host, view의 요청에 대해 | `mounted surface <surface> has no committed project` |
| 요청의 view source가 현재가 아니다. surface가 요청의 generation에 view를 갖지 않는다. surface가 닫혔거나 generation이 retired다 | host, view의 요청에 대해 | `view source <surface> generation <generation> is retired` |
| 요청이 요청의 generation이 아닌 source generation을 가진 view에서 왔다 | host, view의 요청에 대해 | `mounted surface <surface> requires viewSidecarSend with its original source generation` |
| `sidecarSend`가 view webview에서 왔다. view는 `viewSidecarSend`로만 보낸다 | host, view의 요청에 대해 | `view sidecar sends require their original source generation` |
| 요청의 `source`가 비어 있다 | host, view의 요청에 대해 | `viewSidecarSend requires a non-empty source` |
| 요청의 `surface`가 비어 있다 | host, view의 요청에 대해 | `viewSidecarSend requires a non-empty surface` |
| 요청의 `sidecar`가 비어 있다 | host, view의 요청에 대해 | `viewSidecarSend requires a non-empty sidecar` |
| 요청의 `generation`이 0이다 | host, view의 요청에 대해 | `viewSidecarSend source generation must be positive` |
| 요청의 `generation`이 JavaScript safe integer 한도를 넘는다 | host, view의 요청에 대해 | `viewSidecarSend source generation exceeds the JavaScript safe integer limit` |
| 요청의 `surface`가 그 `source`와 다르다 | host, view의 요청에 대해 | `surface <source> cannot send to sidecar surface <surface>` |
| 요청의 `grant`가 빈 이름이다 | host, view의 요청에 대해 | `viewSidecarSend grant must be a non-empty name` |
| 작업이 쓰거나, 만들거나, watch하거나, 상태를 유지한다 | sidecar, grant 요청에 대해 | `grant request refuses operation <작업>` |
| `readBytes` 또는 `writeBytes` 요청의 파일이 32 MiB보다 크다 | sidecar | `file is <size> bytes, above the 33554432-byte limit: <path>` |
| 경로가 `..` 또는 대상이 폴더 밖인 symlink로 폴더를 벗어난다 | sidecar | `path "<path>" leaves the root` |
| 직계 항목이 10000개를 넘는 폴더, 모든 `list` 요청 | sidecar | `list has more than 10000 entries` |

모든 거부는 그 문구로 요청을 실패시키며, 그 문구는 오류 표시 경로([logging](logging.ko.md#event))로 표시된다.

### grant 작업의 sidecar 계약

- `list`는 폴더의 직계 자식만 돌려주며, 하위 항목은 돌려주지 않는다. 직계 항목이 10000개를 넘는 폴더는 grant 요청만이 아니라 모든 `list` 요청이 실패한다. sidecar는 두 요청을 구별할 수 없기 때문이다.
- symbolic link는 대상이 `root` 안에 있을 때만 따라간다. 그렇지 않으면 `list`는 대상이 아니라 링크 자신의 정보를 보고한다.
- `readBytes`는 최대 32 MiB의 파일 내용을 응답한다. 이는 sidecar가 `readBytes`와 `writeBytes`에 이미 강제하는 제한이며, base64는 약 43 MiB로 줄 제한 64 MiB 아래에 머문다([메시지](#메시지)).
- grant 요청의 읽기 작업은 아무것도 쓰지 않는다.

### 범위

이 grant는 사용자가 설정한 폴더 하나의 읽기를 다룬다. project 밖의 쓰기, watch, 위에 없는 작업은 나중의 결정이 필요하다.

### 검토 기록

두 차례의 적대적 검토가 처음 제안을 판단했다. 아래 각 이의는 인용된 파일과 줄을 확인한 뒤 답했다.

- 요청마다 `root`를 바꾸는 것은 root 규칙과 충돌한다(수용): grant 요청은 session이 아니고, 표면의 root는 바뀌지 않는다.
- 경로가 root를 벗어난다는 거부가 `sidecars.md`에 없었다(수용): 그 거부는 sidecar의 `resolve`에 있으며, 발생 위치와 함께 표에 적었다.
- 범위가 root와 어긋날 수 있다(수용): grant 설정은 전역 범위만 허용한다.
- grant 멤버가 wire에 실리면 protocol 1이 깨질 수 있다(부분 수용): 멤버는 `grant: true`를 선언한 sidecar에만 보내므로 다른 sidecar는 바뀌지 않는다.
- `list`가 root 밖의 symlink를 따라갔다(수용): 위 계약은 root 안의 링크만 따라간다.
- session 중 폴더가 사라지는 경우(수용): 상태를 갖지 않으므로 다음 요청이 거부된다.
- 거부가 발생 위치를 밝히지 않았다(수용): 위 표가 각 발생 위치를 적는다.
- grant 밖의 작업이 다뤄지지 않았다(수용): sidecar가 쓰기, 생성, watch, 상태 유지 작업을 거부한다.
- 작업 이름이 host에 하드코딩될 어휘였다(수용): host는 작업 이름을 알지 않으며, sidecar가 자기 작업을 판단한다.
- `readBytes`가 64 MiB 줄 제한을 넘을 수 있었다(수용): sidecar가 파일을 이미 32 MiB로 제한하며, 그 base64는 줄에 들어간다. 첫 제안은 어떤 코드도 강제하지 않는 16 MiB를 적었고, 이 절이 그것을 바로잡는다.
- 계정 폴더와 home 또는 root 폴더를 grant할 수 있었다(수용): 설정, 데이터, root 폴더의 거부를 둔다.
- `grants`에 행과 sidecar 연결이 필요했다(수용): 각 grant는 `grant: true`를 선언한 dependency sidecar 하나를 가리킨다.
- `list`가 제한이 없었다(수용): 직계 항목 10000개, 모든 `list` 요청.
- protocol 1은 주장만 있었고 보이지 않았다(수용): `grant` 멤버는 grant를 선언한 sidecar에만 가므로 다른 sidecar는 바뀌지 않는다.
- files sidecar의 `..` 검사, root 안 symlink 검사, 요청마다의 존재 검사에는 이의가 없었다.

## 페이지 인터페이스

`page.sidecar(name)`은 사이드카 이름을 받아 `send(surface, body, cids)`, `on(surface, fn)`, `onFailure(surface, fn)`을 반환한다. `cids`는 요청이 잇는 입력의 상관 식별자이며, host 호출 `sidecarSend`가 이를 요청 줄에 넘긴다([logging](logging.ko.md#상관-식별자)). `on`은 그 사이드카와 표면의 `sidecar-message` 이벤트마다 `fn(body, cids)`를(event가 `cids`를 밝히지 않으면 빈 `cids`로), `onFailure`는 그 사이드카와 표면의 `sidecar-failure` 이벤트마다 `fn(reason)`을 호출한다. 둘 다 구독 등록 후 완료되는 promise를 반환한다. 페이지는 첫 요청 전에 구독한다. 애플리케이션 문서에서 한 사이드카와 표면의 첫 `on`은 host 호출 `sidecarListen`으로 main page를 등록하고 host가 그것을 적용한 뒤 완료되며, host는 main page가 듣는 쌍에만 `sidecar-message`를 보낸다([sidecar route](native-surfaces.ko.md#view-표면)). 한 사이드카의 전송은 호출한 순서대로 host에 전달되고, 실패한 전송은 호출자를 reject하되 이후 전송을 막지 않으며, 표면 문서는 `page.report({level, where, text})`로, 메인 페이지는 host 호출 `report`로 `error workbench sidecar <name>: send failed: <reason>`을 애플리케이션 로그에 쓴다. 표면의 문서는 `page.report({level, where, text})`로 layer page의 기록을 쓴다(메인 페이지의 host 호출 `report`도 같은 일을 한다).

애플리케이션 문서에서 워크벤치는 첫 사이드카 요청을 보내기 전에 `sidecar-failure` listener 하나를 설치한다. 이 listener는 view·background 세션이 워크벤치를 통해 그 사이드카와 표면에 등록한 실패 handler를 호출한다. 등록된 handler가 없으면 워크벤치는 실패를 페이지 오류로 보고한다. 창에 `error` 이벤트를 보내고, 이 이벤트가 실패를 애플리케이션 로그에 쓰고 애플리케이션 오류 알림에 표시한다.

## 그림 봉투

[영역](native-surfaces.ko.md#그림-영역)에 그림을 제공하는 사이드카는 호스트에 그림 봉투를 보낸다.

```json
{
  "surface": "surface-id",
  "body": {
    "image": {
      "name": "region-name",
      "generation": 2,
      "raster": 7,
      "token": {
        "kind": "iosurface-global",
        "id": 12345,
        "nonce": "base64-encoded-16-bytes"
      },
      "width": 800,
      "height": 600,
      "scale": 1.0,
      "format": "bgra8",
      "sequence": 1
    }
  }
}
```

호스트는 봉투를 검증하고 `op` 필드가 없는 응답을 반환한다.

| 상황 | 응답 | 의미 |
| --- | --- | --- |
| 영역이 선언되지 않았거나 세대가 끝났거나 발신자가 권한이 없음 | `{"image": {"error": "notAttached", "name": "...", "generation": ..., "raster": ..., "sequence": ...}}` | 현재 선언 합성에 영역이 없거나 다른 세대·사이드카에 속함 |
| 형식이나 토큰 종류가 지원되지 않거나 논스가 잘못됨 | `{"image": {"error": "unsupported", "name": "...", "generation": ..., "raster": ..., "sequence": ...}}` | 형식은 `bgra8`, 토큰 종류는 플랫폼의 종류, 곧 macOS에서는 `iosurface-global`, Linux에서는 `memfd`, Windows에서는 `section`이어야 함. macOS에서 논스는 base64 디코딩하면 정확히 16바이트여야 하고, Linux에서 memfd는 seal `F_SEAL_SHRINK`와 `F_SEAL_GROW`를 가져야 하며, Windows에서 handle은 paging file을 쓰는 section을 가리켜야 함 |
| IOSurface를 찾지 못했거나 접근 거부됨, Linux에서 봉투와 함께 descriptor가 오지 않음, 또는 Windows에서 공급자로부터 handle을 복제할 수 없음 | `{"image": {"error": "notFound", "name": "...", "generation": ..., "raster": ..., "sequence": ...}}` | IOSurface 조회 실패 또는 권한 거부. Linux에서는 descriptor가 없거나 열려 있지 않음. Windows에서는 공급자 process를 열 수 없거나 그 값의 handle이 없음 |
| 선언한 크기가 IOSurface의 실제 크기와 맞지 않음 | `{"image": {"error": "size", "name": "...", "generation": ..., "raster": ..., "sequence": ...}}` | 봉투의 가로와 세로가 IOSurface의 실제 픽셀 크기와 같아야 함. Linux에서 memfd와 Windows에서 section은 정확히 `width × 4 × height` 바이트를 담아야 함 |
| 그림 배율이 창의 백킹 배율과 다름 | `{"image": {"error": "scale", "name": "...", "generation": ..., "raster": ..., "sequence": ...}}` | 그림은 창의 현재 백킹 배율로 그려져야 함 |
| 세대, 래스터 리비전, 시퀀스 또는 예상 크기가 오래됨 | `{"image": {"error": "stale", "name": "...", "generation": ..., "raster": ..., "sequence": ...}}` | 프레임이 현재 래스터를 교체할 수 없음 |
| 성공, `copy` 방식 | `{"image": {"consumed": {"name": "...", "generation": ..., "raster": ..., "sequence": ...}}}` | 호스트가 전송 픽셀을 호스트 소유 불변 표시 저장소로 복사함 |
| 성공, `lease` 방식 | `{"image": {"leased": {"name": "...", "generation": ..., "raster": ..., "sequence": ...}}}` | 호스트가 전송 그림, 곧 macOS에서는 IOSurface를, Linux에서는 memfd를, Windows에서는 section을 쥐고 그것을 보임 |

논스는 IOSurface에 붙은 16바이트 값이고, 호스트는 전역 식별자로 표면을 찾을 때 이를 이용해 표면의 정체성을 검증한다. Linux에서 토큰은 식별자와 논스가 없는 `{"kind":"memfd"}`다. 그림은 공급자가 자기 persistent 연결에서 봉투의 줄과 함께 `SCM_RIGHTS` ancillary data로 보내는 sealed memfd의 descriptor다([Linux의 image frame](native-surfaces.ko.md#linux의-image-frame)). Windows에서 토큰은 `{"kind":"section","handle":<value>}`다. 그림은 paging file을 쓰는 section이고, `handle`은 공급자 process 안에서 그 section을 가리키는 handle의 값이며, 호스트는 그 process에서 handle을 복제한다([Windows의 image frame](native-surfaces.ko.md#windows의-image-frame)). 세대는 페이지 부착 하나를, 래스터 리비전은 정확한 네이티브 크기·배율 하나를 식별하고, 순서 번호는 그 쌍 안에서 증가한다. 호스트는 응답에 셋을 모두 포함한다.

호스트는 권한 있는 공급자에게 영역 이름, 세대, 래스터 리비전, 정확한 픽셀 크기, 배율을 담은 `configure` 본문을 보낸다. 공급자는 페이지 위치에서 이 값을 계산하면 안 된다. 호스트는 region의 부착 때와 바뀔 때마다 그 [그리기](native-surfaces.ko.md#그림-영역) 상태도 `{"image":{"drawing":{"name":"region-name","generation":2,"drawing":false}}}`로 공급자에게 보낸다. 공급자는 그리기 상태가 아닌 region에 아무것도 그리거나 보내지 않고, region이 다시 그리기 상태가 되면 화면이 바뀌지 않았어도 raster를 하나 그리며, 이 message에는 답이 없다. `copy` 방식에서 공급자는 보낸 전송 표면을 `consumed`나 오류가 올 때까지 수정하거나 재사용하면 안 된다. 호스트는 이 가변 전송 표면을 표시 레이어에 직접 연결하지 않으며, `consumed` 전에 완료한 복사가 재사용 경계다. `lease` 방식에서 호스트는 `leased`로 답한 표면을 더 쥐지 않게 될 때 `{"image":{"released":{"name","generation","raster","sequence"}}}`로 답하고, 공급자는 호스트가 쥐지 않았고 `IOSurfaceIsInUse`가 비었다고 보고하는 표면에만 그린다([그림 lease](native-surfaces.ko.md#그림-영역)). `released`에는 답이 없다.

호스트가 native image region을 닫으면서 sidecar session은 유지할 때는 native region을 닫은 뒤 해당 region의 supplier에 `{"image":{"detach":{"request":"opaque-id","name":"region-name","generation":2}}}`를 보낸다. Supplier는 해당 generation의 render ownership, 요청된 image, 대기 중 configuration을 해제한 뒤에만 답한다. 미해결 transfer image는 기존 transfer 소유권 규칙에 따라 짝이 맞는 `consumed` 또는 오류 응답, 혹은 연결 종료까지 유지한다. Detach는 surface session과 process를 유지하고 headless 상태로 두므로 image 없는 `open`이 같은 session을 이어갈 수 있다. Supplier는 `image.detached`에 다음 결과 중 하나를 담는다.

| 상황 | 결과 | 상태 변경 |
| --- | --- | --- |
| 현재 설정된 image 이름과 generation이 정확히 일치 | `{ok: true, result: "detached"}` | 해당 image ownership과 configuration을 없애고 session 및 transfer lease 유지 |
| 같은 generation을 이미 detach했고 새 owner가 없음 | `{ok: true, result: "alreadyDetached"}` | 없음 |
| 해당 surface에 image, request, configuration이 없음 | `{ok: true, result: "alreadyAbsent"}` | 없음 |
| 요청 image는 일치하지만 아직 configuration이 없음 | `{ok: true, result: "detached"}` | request를 지우고 detached generation을 기록하며 session 유지 |
| 요청 image 이름이 현재 image와 다름 | `{ok: false, error: "imageNameMismatch"}` | 없음 |
| 요청 generation이 현재 또는 마지막 retired generation보다 오래됨 | `{ok: false, error: "staleGeneration", currentGeneration}` | 없음 |
| 요청 generation이 설정된 attachment보다 더 새로움 | `{ok: false, error: "futureGeneration", currentGeneration}` | 없음 |
| request id를 다른 surface, image 이름 또는 generation에 이미 사용함 | `{ok: false, error: "requestMismatch"}` | 없음 |

Persistent supplier는 client 종료 후에도 request ledger를 유지할 수 있으므로 request identifier는 application 재시작 간에도 고유해야 한다. 모든 결과는 opaque `request`, `name`, `generation`도 그대로 담는다. 같은 tuple이며 더 새 image owner가 생기지 않았을 때만 request id 재전송에 기존 결과를 돌려주며, 다른 tuple로 재사용하면 `requestMismatch`다. 호스트는 정확한 request id, sidecar, surface, image 이름, generation으로 응답을 연결하며 다른 surface, owner, request, generation의 응답은 기다리는 요청을 완료할 수 없다. 호스트는 JSON root, `image` 내부, acknowledgement object 내부의 무관한 member를 materialize하지 않고 선언된 경로의 `image.detached`를 인식한다. 더 깊은 무관한 member가 있어도 응답 처리를 막거나 원본 acknowledgement를 일반 메시지로 전달하지 않는다. 호스트는 응답의 각 member를 있고 선언된 type일 때만 읽고, 그렇지 않은 응답은 pending detach가 계속 기다리게 둔 채 member를 밝히는 `sidecar <sidecar>: <text>` 오류로 거부한다: `image.detached`가 object가 아니면 `image detach acknowledgement has no object payload`, `request`가 없거나 비었거나 문자열이 아니면 `image detach acknowledgement has no request id`, 그리고 request id와 함께 `image detach acknowledgement <request> has no image name`, 양의 정수가 아닌 `generation`은 `... has no valid generation`, 없거나 boolean이 아닌 `ok`는 `... has no boolean result`, 있으나 문자열이 아닌 `result`나 `error`는 `... has no string result`나 `... has no string error`, `currentGeneration`이 음이 아닌 정수가 아닌 거부는 `... has no valid current generation`이다. Page 시작은 reload가 만든 detach 응답을 기다리지 않는다. barrier는 surface마다 적용되므로, 답하지 않는 supplier 하나는 자기 image의 surface만 붙잡고 창의 다른 surface는 모두 곧바로 시작한다. 호스트는 page를 not ready로 표시하고 각 detach를 보낸 다음 [시작 문서](native-host.md#page-start)를 만든다. 시작 문서의 `pendingSurfaces`는 pending detach가 있는 surface를 byte 순서로 나열한다. 한 surface의 마지막 pending detach가 끝날 때까지 호스트는 main page에서 오든 view에서 오든 그 surface의 `imageAttach`와 그 surface에 대한 page의 모든 sidecar send를 `image detach sidecar <sidecar> surface <surface> image <name> generation <generation> request <request> is pending`으로 거부한다. 이 거부는 대체 owner로부터 supplier를 지키는 장치이고, page는 이것에 의존하지 않는다. 같은 sidecar, surface, image 이름의 detach가 pending인 동안의 reload는 두 번째 detach를 보내지 않는다. 더 새 generation이 attach되었을 수 없기 때문이다. 호스트는 image마다 pending detach를 하나까지만 갖는다. pending detach는 다음 가운데 먼저 오는 것으로 끝난다: 그 응답, 모든 sidecar 종료처럼 surface를 `sidecar-failure`로 실패시키는 supplier 연결 종료, tab이 닫혀 끝나는 surface session. detach에는 한도가 없다. 연결이 열린 채 답하지 않는 supplier는 아무 event도 보내지 않으므로, 그 detach는 연결이 끝나거나 tab이 닫힐 때까지 그 image의 surface만 붙들고, 호스트는 detach가 기다리는 동안 아무것도 기록하지 않는다. 한 surface의 마지막 pending detach가 응답이나 supplier 연결 종료로 끝나면 호스트는 창 event `image-detach-ended {surface, error}`를 보낸다. surface의 모든 detach가 성공했으면 `error`는 `null`이다. 그렇지 않으면 image 이름의 byte 순서로 각 image의 실패를 `; `로 이어 붙인다. 거부는 `image detach sidecar <sidecar> surface <surface> image <name> generation <generation> request <request> rejected: <reason>`이고 supplier가 현재 generation을 알리면 뒤에 ` (current generation <n>)`가 붙는다. supplier 종료는 `image detach sidecar <sidecar> surface <surface> image <name> generation <generation> request <request> ended: the supplier connection ended`이다. 호스트는 event가 전하는 실패를 log에 기록하지 않는다. page가 그 실패를 error display로 보여 주고, error display가 application log에 쓰기 때문이다. page가 ready를 알리기 전에 일어난 event는 ready를 알릴 때 보낸다. page 시작은 이전 page가 받지 못한 event를 버리고 그 실패를 application log에 쓴다. surface session 종료는 tab이 닫힌 것이므로 event를 보내지 않는다. page는 event가 올 때까지 `pendingSurfaces`의 surface를 배치하거나 mount하지 않고 background session도 열지 않는다. 기다리는 동안 tab은 surface phase `loading`을 보인다. `error`가 있는 event 뒤에는 tab이 그 text와 함께 phase `error`를 보이고 그 page가 도는 동안 mount되지 않는다. 다음 page 시작은 그 surface의 pending detach를 나열하지 않으므로 그 surface를 mount한다. page는 `pendingSurfaces`에 없던 surface의 event를 무시한다. tab은 만들어질 때 새 surface id를 받는다. page는 random id가 저장된 layout의 tab, page가 앞서 만든 tab, `pendingSurfaces`의 붙잡힌 surface를 가리키는 동안 id를 다시 뽑으므로, pending detach와 persistent session은 자기가 가리키는 surface의 tab만 붙잡는다.

## 테스트

각 사이드카는 자기 디렉터리에서 테스트를 실행한다. 각 호스트는 `tests/sidecars_test.*`(macOS에서만 성립하는 Go case는 `tests/platform/darwin/system/sidecars_test.go`, [허용 차이](hosts.ko.md#허용-차이) 행 H70)에서 추적되는 사이드카 fixture 프로그램(답이 제어 입력에서 나온다)으로 전달, 메시지 한도, 실패 전달과 스테이징된 선언 파일을 통한 해석을 검사하고 실제 사이드카를 실행하지 않는다.
