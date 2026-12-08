# 검증 계약

[English](verification.md)


공통 창 검사 준비는 실행 파일 경로를 선언하고 아무것도 빌드하지 않는다. 모든 실행 파일을 명시하면 기본 플랫폼 탐색과 독립적으로 동작한다. 창 검사는 view의 콘텐츠를 그 콘텐츠를 가진 plugin의 공개 값에서 읽고, 보이는지는 host의 presentation 상태로 판별한다. 검증 pipeline에서 글자 인식은 실행되지 않는다.


창 검사 세션은 클립보드를 변경할 수 있는 동작 전에 `open(t, app, { clipboard: true })`로 보존 소유를 명시한다. 복사 단축키·fixture 직접 쓰기·터미널 선택 해제·허용된 OSC 52 출력은 소유가 필요하다. 무관한 세션은 클립보드를 읽거나 복원하지 않는다. 소유 획득 실패는 검사를 실패시키며 보존을 건너뛰지 않는다. 연결·실행 슬롯 정리를 준비 전에 등록하고 준비 실패 시 즉시 실행하며 준비 오류와 정리 오류를 함께 보존한다.

보존은 검사 전에 pasteboard의 모든 item을 format별로 저장하고 검사 뒤에 다시 쓰며(`pasteboard.mjs`), 그 뒤 pasteboard가 저장한 것과 다르면 restore가 검사를 실패시킨다. macOS는 system을 통해 NSPasteboard의 모든 type을 읽고, Windows는 하나뿐인 clipboard의 모든 format을 user32, kernel32, gdi32로 직접 읽는다(`platform/windows/pasteboard.mjs`). 각 format의 global memory의 byte, metafile format의 bit, 그리고 change count로 clipboard sequence number를 읽는다. Windows는 DIB에서 CF_BITMAP과 CF_PALETTE를 합성하므로, DIB가 있는 읽기는 둘을 빼고 DIB의 restore가 둘을 다시 준다. clipboard가 data를 주지 않는 handle인 format은 macOS의 읽을 수 없는 type처럼 읽을 수 없는 것으로 나열되고 검사의 diagnostic에 이름이 남는다. Windows에는 이름 있는 pasteboard가 없으므로 그 test는 사람의 clipboard를 저장하고 복원한다(`test/platform/windows/system/pasteboard.test.mjs`).


View-drag benchmark는 캡처 드래그와 세 번째 드래그의 cadence와 시간을 측정값으로 기록하며, 그 값에 기준을 판정하지 않는다. 캡처 드래그가 실패하면 benchmark는 세 번째 드래그와 수치 기록 전에 멈춘다(`a structurally invalid captured drag prevents the third drag and metric publication`, `e2e/test/view-drag-case.test.mjs`). 녹화는 실패한 check의 증거로 남고, 녹화의 계약(쓴 still, 시각, gap, 잃은 still)은 capture check가 판정한다. B3 writer의 선택 조건과 실패 판정 규칙은 유지한다.

## 범위와 증거

View display acceptance는 content case마다 설치되고 활성화되어 있어야 하는 그 view plugin을 열고 실제로 연 tab을 식별한다. 연 각 plugin은 선언된 readiness를 검사하고 content verifier를 돌려주는 명시적 content case를 요구한다. Case가 없으면 plugin과 tab 식별자를 밝히며 실패한다. Colour variation만으로 plugin content를 입증할 수 없다. Missing case를 거부하는 것은 acceptance 기준을 낮추지 않고 false pass를 제거한다.

view의 content verifier는 녹화가 끝난 뒤, view가 자기 namespace에 노출하고 view가 보이는 text를 답하는 content read에서 고정된 예상 콘텐츠를 읽는다. 검사가 command와 document region의 이름을 정하며, 그 값은 그 region이 보이는 동안 읽는다. core 검사는 plain view probe fixture의 `probeplain.content.read`를 읽으며, 그것은 document region `page`의 줄 `Plain view probe content`를 답한다. 녹화는 실패한 check의 증거로 남고, 녹화의 계약(쓴 still, 시각, gap, 잃은 still)은 capture check가 판정한다. Content verifier 없이 readiness만 제공하는 case는 거부한다.

어떤 검사도 녹화의 still에서 terminal background를 sample하지 않는다. 녹화의 계약(쓴 still, 시각, gap, 잃은 still)은 capture check가 판정한다. 실패한 check의 녹화가 증거로 남는다. 검사는 session finalization까지 성공한 뒤에만 멈춘 녹화를 제거한다.

작업 상태 정본은 [기능 상태](../features.ko.md)다. 소스 파일 목록은 구조적 증거일 뿐 기능 동등성이나 애플리케이션의 정상 동작을 판정하지 않는다.

Feature-link audit 자체 검사는 실제 audit module을 실행한다. 변경 전 module이 같은 assertion을 통과한 뒤, 격리한 복사본에서 error를 기록하는 effect 또는 response 하나를 제거한다. 이 두 error 누락 case는 해당 assertion의 실패를 요구한다. Load error, 중단 또는 baseline 실패는 이 두 case의 검출 근거가 아니다. 이는 audit 자체의 error 계약을 검증하며 목록에 든 제품 file의 동작을 검증하지 않는다.

현재 inventory와 checklist 합계는 정본 입력에서 산출하고 문서에 수동 관리하는 개수로 반복하지 않는다. 부모와 자식 checklist row는 각각 센다. 필요한 과거 근거 문구 검사는 문서 gate에 속하며 해당 기록이 있을 때 양쪽 번역에 적용한다. 제품 동작 검증으로 세지 않는다.

### 요구사항 시나리오 목록

다음 표는 시나리오 audit이 검사하는 제한된 요구사항 범위를 선언한다. 구현과 test 연결에서 행 전체가 삭제되어도 발견하도록 연결 목록과 별도로 둔다. 두 번역은 같은 순서의 key를 유지해야 한다. 모든 제품 요구사항 목록이 아니며 범위를 추가하려면 이 계약과 기존 `FEATURE_LINKS` inventory의 소유 연결을 함께 변경한다.

<!-- requirement-scope:start -->
| Key | 필수 계약 |
| --- | --- |
| `execution-results` | 완전하고 비어 있지 않은 선택 test 결과만 승인한다. |
| `execution-selection` | 선언한 Node argument를 보존하고 실행 전에 미지원 문법이나 해석되지 않은 path를 거부한다. |
| `execution-inputs` | command 결과를 원래 input에 연결하고 변경을 거부하며 재시도를 보존한다. |
| `modified-close` | save가 대기하거나 실패하면 수정한 tab을 유지하고 깨끗한 상태로 재시도한 뒤 닫기를 허용한다. |
| `layout-transitions` | 거부 이후 복구를 포함해 공개 연산의 승인과 거부 전이를 검사한다. |
| `candidate-publication` | checkout의 파일과 일치하지 않는 release 파일 집합을 거부한다. |
<!-- requirement-scope:end -->

범위에 포함된 feature는 고유한 requirement key 하나를 선언한다. 기존 소유 test 참조에 assertion이 검사하는 차원인 `normal`, `failure`, `race`, `recovery`를 선언한다. 정상과 실패에는 반드시 test가 필요하다. 경합이나 복구에 test가 없으면 해당 계약에 근거한 구체적인 비적용 이유가 필요하며, test가 없다는 이유로 비동기 상태 전이를 제외할 수 없다. 한 test가 여러 차원을 다루려면 assertion이 각각을 실제로 검사해야 한다. 복구는 거부된 상태가 의도한 다음 연산으로 진행하거나 실패 cleanup이 요구대로 완료되는 것이다. 새 fixture가 따로 통과한 것으로 상태 복구를 입증하지 않는다. 차원 누락, 알 수 없거나 반복된 key·차원, 중복 시나리오 참조, 잘못된 기존 구현·test 참조는 `make check-tests`를 실패시킨다.

모든 행은 `darwin`, `linux`, `win32` 적용 상태를 선언한다. `required`는 그 플랫폼의 실행 근거가 계속 필요하다는 뜻이며, `unavailable`에는 구현상의 이유와 검증을 재개할 조건이 모두 필요하다. 이번 실행의 OS가 다르다는 이유로 플랫폼을 사용할 수 없다고 선언하지 않는다. 생성한 보고서는 연결된 시나리오를 미실행으로, 필수 플랫폼을 미검증으로 표시하며 사용할 수 없는 플랫폼도 미검증 상태로 남긴다. 이 구조 검사는 실행 결과를 읽지 않고 범위 백분율을 부여하지 않으며 application이나 publication acceptance를 승인하지 않는다. 검토자는 시나리오 tag를 소유 assertion과 대조하고 실제 실행은 기존 runner와 acceptance gate가 판정한다.

modified-close 행은 거부된 응답으로 나타낸 file-write 실패 경계를 포함하여 core 소비자의 modified 상태 보고와 save 응답만 소유한다. 파일 저장과 PTY wire 구현은 독립 저장소의 요구사항과 test가 담당하며 core는 그 구현을 읽거나 범위를 검증했다고 주장하지 않는다. Layout 식별자와 topology 비교는 이 전이 범위와 함께 해당 소유 test에서 유지한다. Capture 행은 sampler와 현재 native capture 의존성을 설명한다. Lifecycle의 경합 시나리오는 stop 이후 final audit 이전에 도착한 application 오류를 다루며 병렬 또는 반복 finalization은 검증하지 않는다. Candidate publication은 report 검증을 설명하고 native application 실행 결과를 뜻하지 않는다.

Core test 소유권은 독립적으로 선언된 core package를 따른다. Root `e2e` package가 window check와 `e2e/fixtures/` 아래 설치 가능한 payload를 소유한다. Fixture의 `package.json`은 설치 payload를 설명하며 별도의 core test 소유자를 만들지 않는다. E2E test는 자기 fixture manifest와 source를 읽을 수 있다. Core package test는 계속 E2E fixture 파일을 읽을 수 없고, E2E test도 다른 core package의 구현 경로를 읽을 수 없다.

문서 검사는 작업 ID 중복 금지와 대기(`[ ]`), 진행(`[~]`), 완료(`[o]`), 임시 우회(`[!]`) 상태만 사용하도록 요구한다. `[!]` 항목은 두 번역 모두에 비어 있지 않은 원인과 재시도 조건을 기록한다. 양쪽 번역의 체크리스트 ID·순서·들여쓰기·상태는 같아야 한다. 문장은 번역하되 작업 상태가 달라서는 안 된다. 변경 기록과 번역은 같은 구역, 구역마다 같은 항목 수, 위치마다 같은 작업 ID와 코드 조각을 가져야 한다.

추가 작업은 구현 전에 같은 체크리스트에 우선순위와 완료 기준을 기록한다. 완료 작업은 상태와 증거 범위를 유지한다. 후속 이슈는 완료 작업을 재개하거나 다른 체크리스트를 만드는 대신 숫자 접미사로 연결한 새 식별자를 쓴다.

워크스페이스 패키지, 빌드 매니페스트, 구현 언어, 공개 명령·상태·설정·호스트 연산을 발견한다. 지원하는 모든 기능을 명시적인 구현 진입점, 동작 테스트 식별자, 기대 결과, 필수 검증 수준에 연결한다. 저장소 목록에서 실행 가능한 구현 언어를 도출하며, 언어 어댑터 매니페스트가 실행 가능한 구현 언어를 빠뜨리거나 구현이 없는 언어를 선언하면 `make check-tests`가 실패해야 한다. 각 언어 어댑터는 이름이 있는 테스트를 실행하고 실제 수, 실패, 건너뜀, 취소, todo, 충돌, 시간 초과를 같은 결과 계약으로 보고한다. 현재 JS/TS·Rust·Go·Objective-C·C·셸의 증거 의무는 같다. 공용 네이티브 검사는 각 호스트를 거친 통합 검사를 대체하지 않는다. 호스트 비교는 같은 기대 결과를 사용하며, 둘 다 똑같이 잘못된 결과도 실패한다. Wails와 Tauri 호스트 테스트는 실행하는 [호스트 계약 사례](host-contract.ko.md)를 선언하고, `make test-hosts`는 두 호스트의 테스트를 실행해 호스트 범위의 사례에 통과한 테스트가 없으면 실패한다. `make test-native`가 이 검사를 실행하므로, 어느 호스트에든 통과하는 테스트가 없는 사례를 남기는 호스트 변경은 네이티브 게이트에서 실패한다.

구현·테스트 누락, 미등록 빌드 대상, 해석 불가 참조, 필수 테스트 실행 제외, 테스트 0개, 필수 검사 생략, 오래된 증거, 충돌, 시간 초과는 해당 게이트를 실패시킨다. 감사 자체 테스트로 이 실패들을 입증한다. 동작 변이 검사는 구현을 무동작으로 바꾸거나 필수 효과·응답을 제거하고 대응 테스트의 실패를 요구한다. 파일 이름과 소스 패턴으로 동작을 입증하지 않는다.

발견한 Node test file, 반복 선택, JS/TS 언어 case는 동일한 file 소유 실행 근거와 승인 규칙을 사용한다. 성공한 file wrapper나 command exit만으로는 부족하며 empty file, 등록 전 exit, 선택한 test 없음, skipped case, todo case, cancel, fail은 실패한다. Node가 test 합계에서 제외하는 skipped 또는 todo suite도 실패한다. folder가 test file의 system을 정한다. 깊이와 관계없이 `platform/<os>/` 아래의 file은 그 system(`darwin`, `linux`, `windows`)에서만, `platform/unix/` 아래의 file은 macOS와 Linux에서 발견되므로, 다른 system의 실행은 그것을 skip으로 보고하지 않고 제외한다. `platform/<os>/system/` 아래의 file은 그 system의 실제 facility가 필요한 system owner이다. 중첩한 선택 case는 실제 실행에 성공하면 통과하며 이름 선택 밖의 case는 요구하지 않는다. JS/TS 언어 case는 실행할 test entrypoint를 `testFiles`에 선언하고 모든 선언 file은 자체 summary를 제공해야 한다. Rust 언어 결과는 모든 target summary를 합산하므로 나중에 통과하거나 빈 target이 앞선 fail이나 ignored case를 숨길 수 없다. Support module이 있는 package script는 명시한 glob으로 test entrypoint를 선택한다. Directory argument는 모든 JavaScript file을 선택하는 Node 동작을 유지하며 선택한 모든 file은 test evidence를 제공해야 한다. Node test contract가 없는 command는 command-result 의미를 유지한다.

Go 언어 결과는 이름이 있는 통과 및 실패 test를 실행한 case로 센다. Test file이 없는 package는 output과 package skip을 별도 event로 내보내며, 선택한 다른 package의 test를 실행하는 run의 판정을 바꾸지 않는다. 이름이 있는 test의 skip은 실패한다. 이름 filter가 아무 test도 선택하지 않은 성공 package를 포함하여, 실행한 test가 없는 선택도 실패한다.

선언한 Node script는 유지보수되는 Yarn shell parser를 통해 argument 경계를 보존한다. Literal argument, quoting, escaping과 `&&` command chain을 지원하며 shell은 실행하지 않는다. Node test command 하나 앞의 `pnpm` 준비 command와 기존의 마지막 `pnpm -r test` 선언만 허용한다. Variable, substitution, backtick, redirection, pipeline, background command와 잘못된 문법은 명시적으로 실패한다. Literal dollar sign은 parser 요구대로 single quote 또는 backslash escape를 사용한다. Node name 및 skip pattern은 붙인 value와 분리한 value를 모두 받는다. 각 glob 및 directory를 포함한 모든 선언 path는 적어도 하나의 test file에 대응해야 하며 유효한 다른 path가 누락된 선택을 숨길 수 없다. 실제 child 실행은 선택한 case가 실행됐고 제외한 case는 실행되지 않았음을 입증해야 한다.

Presentation wait의 unit check는 queue completion reaction이 실행될 task를 가질 때까지 presentation을 미완료 상태로 둔다. 현재 layout의 미완료 result와 다음 queued layout의 미실행을 함께 검사하고 presentation을 완료시킨 뒤 둘 다 끝나야 한다. Await 누락은 이 check를 실패시켜야 하며 promise completion이 전파될 수 있기 전의 관찰은 wait를 입증하지 않는다.


증거에는 기능·테스트, 검증 수준, 언어·호스트·플랫폼, 미커밋 내용까지 포함한 소스·테스트 해시, 빌드 옵션, 실행 파일·사이드카 해시, 기대·실제 결과, 경과 시간을 기록한다. 의존 내용이 바뀌면 이전 증거는 무효다. 구조 범위·동작 검증·배포 승인은 별도 결과다.

언어 증거 recorder(`scripts/test-evidence.mjs`)는 이 필드를 schema 1로 저장한다. `runWithEvidence`는 command 시작 전에 소스·테스트·의존성·dirty 작업 트리·빌드 옵션·프로세스 input을 기록하고 완료 후 비교한다. Input이 바뀌거나 읽을 수 없으면 acceptance가 실패하며 record는 원래 input snapshot, 실제 command 결과와 input 오류를 보존한다. 나중에 읽은 hash를 앞선 command가 검증한 구현으로 기록하지 않는다. `collectEvidence`는 한 시점의 metadata만 수집하며 command가 그 input으로 실행되었음을 입증하지 않는다. `make test-language`는 선언된 실행 언어 case마다 실행에 연결된 record를 출력한다. `--evidence-file PATH`를 전달하면 record를 보존하고, 이후 실행은 불변 input snapshot이 같을 때만 번호가 붙은 시도를 추가한다. 최초 실패를 보존하고 오래되거나 잘못된 record는 거부한다. 실행 중인 host·sidecar가 필요한 경우 PID와 실행 파일 경로를 받는다. 플랫폼 process API가 파일 내용 hash 전후에 같은 canonical 실행 파일을 반환해야 한다. 무관한 파일, 종료한 process, 사용할 수 없는 식별 정보는 명시적으로 실패한다. macOS에서는 공개 `proc_pidpath` API가 kernel 경로를 제공한다. `scripts/platform/platform.js`의 dispatcher는 조회를 요청할 때만 native 구현을 선택한다. Metadata만 사용하는 코드는 다른 플랫폼에서도 import할 수 있으며 미지원 조회는 operation 경계에서 명시적으로 실패한다. 이 모듈은 선언된 운영체제 이름(Node `win32`는 `windows`)으로 sidecar release key를 제공하고 알 수 없는 운영체제나 architecture를 거부한다. 공통 acceptance fixture는 플랫폼을 명시하며 실제 kernel 조회와 adapter 검사는 `scripts/test/platform/darwin/`에 둔다. 빈 process 목록은 해당 case가 소유한 실행 중 process가 없다는 명시적 증거다.

## Language parity

core는 한 계약의 구현을 서로 비교할 수 있도록 여러 계약을 둘 이상의 언어로 구현한다. 한 계약의 구현은 한 구조를 유지하며, `make check-host-files`는 자기 목록이 아니라 이 표의 pair에서 그것을 강제한다. 각 pair는 자기가 읽는 [허용 차이](hosts.ko.md#허용-차이)의 표, 그 표에서 왼쪽과 오른쪽 package의 열, 그리고 행의 글자를 이름한다.

| Left | Right | Table | Columns | Rows |
| --- | --- | --- | --- | --- |
| `packages/host/go` | `packages/host/rust` | Language table | Go, Rust | H |
| `packages/sok/go` | `packages/sok/rust` | Language table | Go, Rust | C |
| `packages/watch/go` | `packages/watch/rust` | Language table | Go, Rust | W |
| `packages/host/wailsv3` | `packages/host/tauriv2` | Framework table | Wails, Tauri | H |
| `packages/host/wailsv3` | `packages/host/mygo` | Framework table | Wails, mygo | H |
| `packages/host/wailsv3` | `packages/host/gpuikit` | Framework table | Wails, gpuikit | H |
| `apps/wailsv3` | `apps/tauriv2` | Framework table | Wails, Tauri | A |
| `apps/wailsv3` | `apps/mygo` | Framework table | Wails, mygo | A |
| `apps/wailsv3` | `apps/gpuikit` | Framework table | Wails, gpuikit | A |

pair의 규칙:

1. 같은 파일. `.go`와 `.rs` 파일은 확장자를 뺀 경로로, 다른 파일은 경로로 비교한다. 한쪽에만 있는 파일은 허용 차이의 행이 그것을 이름할 때만 통과한다.
2. test된 module. module은 test 파일이 아니고 함수를 선언하는 `src/`의 source 파일이다. 첫 줄이 자기 언어의 generated code 표준 header(Go는 `// Code generated ... DO NOT EDIT.`, Rust는 rustfmt가 인식하는 `// @generated`)인 파일은 generator의 check가 검증하고 사람이 고치지 않으므로 module이 아니다. 각 module `src/<folder>/<module>`은 양쪽 모두 자기 package에서 그 옆의 `src/<folder>/`, `tests/<folder>/`, 또는 `tests/<folder>/<module>/`에 자기 언어의 `<module>_test` test 파일을 가지며, 다른 folder의 test 파일은 세지 않는다. check는 그것이 없는 module을 모두 나열하므로, test 없는 함수와 module 없는 test 모두 실패다.
3. 같은 level. 한 module의 두 test 파일은 같은 build 조건으로 실행된다. Go 파일의 build tag(`//go:build`)는 Rust 파일의 feature(`cfg(feature = ...)`)와 같으므로, 한쪽에서 unit tier로 실행되는 test가 다른 쪽에서 진단이나 end-to-end tier에서만 실행되지 않는다. 한 module의 두 파일도 같은 조건으로 build된다. 한쪽이 Go 파일의 `//go:build` 줄이나 Rust 선언 `mod <name>;` 또는 그 파일의 `cfg(feature = "diagnostics")`로 진단 build에서만, 또는 진단 없는 build에서만 build하는 module은 다른 쪽도 같은 조건으로 build한다. 그래서 test hook이 한 host의 release build에만 있는 일이 없다. `make check-host-files`는 두 파일이 다른 조건으로 build되는 Go와 Rust pair의 각 module을 나열하고, 다른 쪽의 같은 module test 파일이 다른 조건으로 실행되는 pair의 각 test 파일을 나열한다. Go test 파일은 자기 `//go:build` 줄로 실행되고, Rust test 파일은 자기 파일, 자기 선언 `mod <name>;`, 그 선언을 가진 파일의 `cfg(feature = "diagnostics")`와 자기 Cargo test target의 `required-features`로 실행된다.
4. 한 case 집합. 한쪽이 실행하는 계약 case(`// contract: <id>`)는 계약이 한 언어에 배정한 case가 아니면 다른 쪽도 실행한다. `make check-host-files`는 pair의 한 package 파일이 선언하고 다른 package에 세는 어떤 파일도 선언하지 않는 각 case를 나열한다. 단, [contract cases](host-contract.ko.md#contract-cases)에서 그 case의 scope가 다른 package의 host를 하나도 이름하지 않으면 나열하지 않는다. contract cases가 정의하지 않은 case에는 그런 scope가 없다. language package는 자기 파일을 센다. framework adapter나 application은 그 host의 contract run이 세는 파일을 센다([검사](host-contract.ko.md#검사)): 그 host의 adapter와 application의 파일, test가 그것을 link하는 각 host에 세어지는 그 언어의 language host library와 `sok`의 파일, 그리고 main page 없는 window의 host call 입구인 workbench의 host-call test. 따라서 한 host의 adapter가 test하고 다른 host의 language host library가 framework port 없이 구현하고 test하는 case는 두 host가 모두 실행하며, 다른 host의 adapter는 자기 사용만 test한다.

pair는 core 계약의 구현이고 허용 차이는 host 명세의 행이므로, check는 계약의 owner와 함께 core에 있다. kit은 모든 repository가 실행하는 check를 둔다([repositories](plugins.ko.md#repository)). workbench는 그 package가 생기는 대로 이 표에 들어온다([workbench implementations](hosts.ko.md#workbench-implementations)).

## CI와 release 소유권

언어와 host job은 필요한 toolchain과 잠긴 의존성을 설치하고 자기 output을 build하며 소유 검사를 실행한다. Wails job은 Rust를 요구하지 않고 Tauri job은 Go를 요구하지 않는다. 필요한 frontend 생성과 native library는 각 host의 직접 prerequisite으로 유지한다. 공유 setup 절차는 각 job 안에서 독립 실행한다. Cache는 선택적인 가속 수단이며 다른 job이 제공하는 설치나 필수 build output이 아니다.

Host-equivalence job은 비교에 필요한 모든 언어와 toolchain을 설치하고 잠긴 의존성을 직접 받으며 두 host와 그 contract 선언의 정적 비교를 실행한다. host suite를 다시 실행하지 않는다. 언어 job에 의존하지 않고 그 build output을 내려받지 않는다. Cross-toolchain JavaScript harness 검사는 이 job에 속하며 순수 JavaScript package 검사는 별도로 유지한다. 지정 scope는 필수 skip이나 누락 owner 없이 전체 test inventory를 보존한다. 각 host job은 자기 host의 coverage를 보고한다. 한 host의 contract audit은 다른 host의 결과를 읽지 않으므로, cross-host equivalence는 정적 비교와 두 host job이 함께 required 판정에서 성공하는 것이다. 두 host를 한 job에서 실행하면 같은 run 설정을 같은 flag로 build하고 host마다 같은 판정에 이른다. 그 실행은 Wails release build가 쓰지 않는 Rust deployment 변수를 Go build에 더하고, 두 suite를 한 queue에 넣어 부하만 더할 뿐 더 검사하는 것이 없다. Tauri host job은 다른 job의 Rust build처럼 `CARGO_INCREMENTAL=0`을 설정한다.

의존성을 받은 뒤 build와 check stage는 offline으로 실행한다. CI는 저장소가 선언한 Node와 pnpm 버전을 설치하고, local build의 build environment 검사는 major version만 비교한다. 또한 Go는 module/workspace 선언, Rust는 정확하게 선언된 toolchain을 따른다. Windows에서 Rust target `x86_64-pc-windows-msvc`의 linker는 선언된 toolchain이 함께 주는 lld-link인 `rust-lld`이며, 저장소의 `.cargo/config.toml`이 이를 지정하며, test가 저장소 밖에 쓰는 Rust package는 `rust-toolchain.toml`처럼 그 file도 가진다. rustc는 link.exe에서처럼 찾은 MSVC와 Windows SDK의 library를 이 linker에 준다. MSVC의 linker인 link.exe는 machine의 Visual Studio 설정이 허용하면 link 뒤 약 16초 동안 실행되는 Visual Studio의 telemetry server인 VCTIP.EXE를 시작하고, 어떤 process 변수도 이를 끄지 못한다. 그래서 link.exe로 Rust를 build하는 test는 어떤 machine에서는 그 process를 자기 [group](#process-groups)에 남기고 다른 machine에서는 남기지 않는다. `ring`과 `vswhom-sys`의 build script가 crate `cc`로 실행하는 MSVC의 C compiler인 cl.exe도 같은 server를 시작하고, MSVC target에는 다른 C compiler가 없으므로 C를 compile하는 build는 여전히 이를 시작한다. 그런 build는 make target과, command가 남긴 member를 끝내는 command supervisor에서 실행되며, 어떤 Node test도 C를 compile하지 않는다. Frozen pnpm lock, Cargo.lock과 Go module sum을 계속 검사한다. Offline 검사는 누락된 의존성을 받거나 lock을 갱신하지 않으며 빠진 input을 밝히고 실패한다.

Release host별 job은 자체 bundle을 build하고 audit하며 release file를 만든다. Release는 registry를 읽지 않는다. [registry 검사](registry.ko.md#검사)는 `core.json`이 나열하는 core version을 그 plugin을 검사하지 않고 나열하므로, release의 어떤 job도 registry를 검사하지 않는다. 최종 판정은 독립 equivalence를 포함한 모든 필수 job의 성공을 요구한다. 게시는 후보 release의 push에서, 모든 필수 job이 성공한 뒤 실행된다. 게시는 같은 run의 release file이 checkout의 release file과 정확히 같은지 검사하며, `scripts/candidate-acceptance.mjs files`로 각 후보 host의 bundle과 실행 파일 식별값을 release file에서 계산한다. CI가 후보를 증명한다. 후보 전체의 unit test와 structure check는 같은 attempt의 필수 job에서 실행된다. Window check와 native end-to-end test는 make로 로컬에서 실행하며 게시의 조건이 아니다.

명시적으로 선택한 registry index에는 고정한 SHA-256을 지정할 수 있다. Digest를 지정하면 정확히 소문자 hexadecimal 64자리여야 하고 비어 있지 않은 명시적 index URL이 필요하며 JSON parsing 전에 받은 bytes와 비교한다. 불일치는 acceptance 실패다. 기본 public-index 검사와 digest 없는 명시적 index는 기존 동작을 유지한다.


CI와 release job은 저장소의 다른 workspace 저장소를 checkout하지 않는다. 저장소는 하위 계층을 게시된 release로만 소비하며, manifest가 그 release를 고정한다. 다른 저장소의 source로는 소비하지 않는다. core는 plugin이나 sidecar를 소비하지 않는다. CI나 release job은 자기 저장소의 단위 테스트와 구조 검사만 실행한다. End-to-end 검사는 실행 중인 애플리케이션, 프레임을 표시하는 display, 또는 사람이 필요하며 make로 로컬에서만 실행한다.

## 제한된 실행

E2E 실행기는 시험 child를 시작하기 전에 비어 있지 않은 `SOKSAK_RUN_ID`와 `SOKSAK_RUN_FOLDER`를 함께 요구한다. 누락되거나 일부만 있는 metadata는 실행기 경계에서 실패한다. 실행기는 전달받은 두 값을 child에 그대로 전달하며 id나 폴더를 만들어내지 않는다. 따라서 모든 window-check child를 해당 run과 감사 출력에 연결할 수 있다.

독립 실행하는 각 케이스에 자체 타임아웃을 둔다. 기본값은 순수 단위 동작 10초, 네이티브 프로세스 동작 30초, 앱 동작 60초다. 더 오래 필요한 케이스는 제한과 구체적 사유를 선언한다. 빌드 시간은 별도로 보고하며 테스트 결과로 세지 않는다. 전체 스위트 타임아웃이 케이스별 제한을 대체하지 않는다. 케이스 안의 어떤 대기도 자기 제한이나 주기를 갖지 않는다: native 검사는 대기를 끝내는 callback, notification, key-value 변경을 기다리고, 그 run loop 는 그 event 로 깨어나며, event 가 오지 않는 대기는 케이스의 제한만이 끝낸다. 어떤 일이 일어나지 않았다고 판정하는 검사는 그 일이 일어났을 시점 뒤에 오는 event 에서 판정하고, 시간 뒤에 판정하지 않는다.

검사는 결과를 경과 시간이 아니라 event로 판정한다. 무엇이 일어나는지 보는 검사는 그것을 보이는 event를 기다리고, 그 대기의 상한은 멈춘 검사를 끝낼 뿐이며, 실행기가 케이스마다 제한으로 끝내는 검사는 자기 상한을 두지 않는다. 무엇이 일어나지 않는지 보는 검사는 그것을 일으킬 수 있는 것이 더 없는 event를 먼저 기다린 뒤 막지 않고 확인한다. microtask에서 도는 일에서 그 event는 microtask queue의 끝이다(`packages/workbench/test/support/drained.mjs`의 `drained`): 일이 검사가 쥔 step을 기다리는 동안, 빠진 wait는 거부하는 step을 몇 microtask 뒤에야 일으키고, module이 그 step에서 선언하는 event는 wait가 있든 없든 같은 순간에 오므로 queue의 끝을 대신할 수 없다. queue의 끝은 settle이 아니다: settle은 turn의 수를 짐작하고, event loop는 queue의 끝을 queue된 모든 microtask와 그것들이 queue하는 모든 microtask 뒤의 지점으로 정한다. timer나 input과 output을 기다리는 일은 포함하지 않으며 그 검사는 자기 event를 기다리고, `setImmediate`를 대체하는 검사에서는 대체한 immediate가 그 microtask보다 먼저 돌므로 실패한다. queue의 끝에서 아직 남은 asynchronous resource를 관찰해도 그런 일을 찾지 못한다. Node는 이미 실행된 timer의 끝을 그 timer보다 늦게 알리기 때문이다. sleep, 검사가 polling하는 시간 창, 경과 시간 비교는 어떤 결과도 판정하지 않는다. 대기는 제품이 그 상태에 event를 주지 않을 때에만 상태를 polling하고, 검사가 그 사유를 밝힌다. 창 검사나 harness에서 그런 대기의 sleep은 [timers](logging.ko.md#timers)의 `timer bound <event>: <reason>`로 그 한도를 밝히며, `make check-app-tests`가 `scripts/check-timers.mjs`의 parser로 이것을 읽는다. 시간으로 정한 제품 규칙은 검사가 정하는 clock이나 한도 같은 입력으로 검사에 들어가며, 검사가 잰 시간이 아니라 그 한도에서 제품이 알리는 끝이 판정한다. Benchmark는 경과 시간을 재고 보고한다.

실행기는 시작 이벤트, 실행 중 최소 5초마다 진행 이벤트, 최종 통과·실패·시간 초과·취소 이벤트를 출력한다. 모든 이벤트에 케이스와 경과 밀리초를 담는다. 자식의 표준 출력과 오류를 그대로 공개한다. 명령의 성공 종료는 명령 실행 증거일 뿐 테스트 실행이나 단언 통과를 입증하지 않는다. 언어별 어댑터가 발견한 테스트 식별자와 결과를 별도로 검증해야 한다. 비어 있거나 생략된 실행으로 필수 테스트를 검증할 수 없다. 재시도하더라도 최초 실패를 남긴다.

명령 감독기는 명시적 식별자, 실행 파일·인자, 작업 디렉터리, 양의 타임아웃을 받는다. 셸을 사용하거나 없는 실행 파일을 몰래 대체하거나 비정상 종료를 성공으로 바꾸지 않는다. 시간 초과·취소 시 자신이 실행한 명령의 프로세스 그룹만 종료하고 정리를 기다린다. 성공한 감독 명령의 자손이 남아서는 안 된다. 독립적으로 실행 중인 검사 앱이나 영속 사용자 세션은 종료하지 않는다.

## Process table

어떤 source도 `ps`, `kill`, `pgrep`, `lsof`를 subprocess로 시작하지 않는다. `make check-process-tools`가 추적되는 모든 Go, Rust, Node source에서 그런 시작을 찾는다. process tool은 실행 중에 바뀌는 표를 읽고, 자기 process를 그 표에 더하며, 호출하는 쪽마다 다시 parse하는 text를 준다. host는 native library로 process를 읽고 `kill(2)`로 signal을 보내며, test는 자기 child를 그 wait status로 판정한다.

Node에는 process table interface가 없으므로, Node check와 script는 하나의 module로 표를 읽는다. 그 module은 `packages/window-check/platform/platform.mjs`의 `processes(fields)`, `workingDirectory(pid)`, `countPerformanceCpuTime(pids)`이며, platform의 module을 load한다:

- `platform/darwin/processes.mjs`는 관리되는 foreign function library인 koffi로 system libSystem의 C 함수를 호출한다. 표는 `sysctl` `KERN_PROC_ALL`, 인자는 `KERN_PROCARGS2`, executable은 `proc_pidpath`, resident size와 CPU time은 `proc_pidinfo` `PROC_PIDTASKINFO`, physical footprint와 그 lifetime peak(`ri_phys_footprint`와 `ri_lifetime_max_phys_footprint`, `footprint` 도구가 출력하는 `phys_footprint`와 `phys_footprint_peak`), runnable time(`ri_runnable_time`, thread가 CPU에서 실행되거나 CPU를 기다린 시간이므로 대기 시간은 runnable time에서 CPU time을 뺀 값이다), count의 performance core CPU time(`ri_user_ptime`과 `ri_system_ptime`)은 `proc_pid_rusage` `RUSAGE_INFO_V6`, working directory는 `PROC_PIDVNODEPATHINFO`로 읽는다. check는 footprint를 이 module로 읽고 `footprint` 도구를 시작하지 않는다. 그 도구는 process의 모든 memory region을 읽으며 WebContent process에서 몇 분 동안 실행된 적이 있고, 동기 시작은 check의 event loop도 멈추므로 check의 시간 한도가 그것을 끝내지 못한다. system interface가 주지 않는 process의 memory 범주를 측정할 때만 그 도구를 시작한다.
- `platform/linux/processes.mjs`는 procfs와 sysfs를 읽는다: 표와 CPU time(clock tick으로 나눈 `utime`과 `stime`)은 `/proc/<pid>/stat`, 인자는 `cmdline`, executable은 `exe`, working directory는 `cwd`, resident size(`VmRSS`)와 peak(`VmHWM`)는 `status`, footprint는 `smaps_rollup`, 각 thread의 CPU 대기는 `task/<tid>/schedstat`에서 읽고, performance core의 CPU time은 perf event로 세며, performance CPU는 sysfs의 `devices/cpu_core/cpus`와 각 CPU의 `cpu_capacity`에서 읽는다.
- `platform/windows/processes.mjs`는 koffi로 kernel32, ntdll, shell32를 호출한다. 표는 `CreateToolhelp32Snapshot`과 `Process32FirstW`, `Process32NextW`, command line은 `NtQueryInformationProcess` `ProcessCommandLineInformation`이며 `CommandLineToArgvW`가 C runtime의 규칙으로 인자로 나눈다. executable은 `QueryFullProcessImageNameW`, resident size(`WorkingSetSize`)와 footprint(`PrivateUsage`)와 그 peak(`PeakPagefileUsage`)는 `K32GetProcessMemoryInfo`, CPU time은 `GetProcessTimes`, core의 efficiency class는 `GetSystemCpuSetInformation`, working directory는 `NtQueryInformationProcess` `ProcessBasicInformation`과 process parameter의 `CurrentDirectory`를 읽는 `ReadProcessMemory`에서 읽는다.

Linux에서 각 값은 kernel이 보관하는 범위에서 macOS 값의 의미를 가진다:

- `footprintBytes`는 `/proc/<pid>/smaps_rollup`의 `Anonymous`와 `Swap`의 합이다. macOS의 `phys_footprint`는 process가 dirty하게 만들고 그 process만 가진 memory를 resident, compressed, swapped 상태와 관계없이 세고, system이 버리고 다시 읽는 file의 clean page는 뺀다. Linux에서 그 memory는 anonymous memory와 그 swapped page다. `VmRSS`는 고르지 않았다. 그것은 executable과 shared library의 resident page를 세는데, `phys_footprint`는 그것을 빼고, 그것을 map하는 모든 process가 공유하기 때문이다. shared memory(shmem, memfd, tmpfs)의 page도 뺀다. procfs는 그 page를 map하는 각 process에 세기 때문이다. kernel은 `smaps_rollup`을 읽을 때 process의 mapping에 걸쳐 합하고, 그 process에 대한 ptrace read 권한(`PTRACE_MODE_READ`)이 있는 process에만 주므로, 다른 사용자 process의 행에는 footprint가 없다.
- `peakFootprintBytes`는 `/proc/<pid>/status`의 `VmHWM`, 곧 resident set의 peak이다. kernel은 process의 anonymous memory의 peak을 보관하지 않기 때문이다. 이것은 footprint가 빼는 file page를 세고 swapped page는 세지 않으므로, Linux에서는 `footprintBytes`의 peak이 아니고, process의 page가 충분히 swap out되면 그보다 낮다.
- `runnableSeconds`는 `cpuSeconds`에 살아 있는 각 thread의 CPU 대기, 곧 `/proc/<pid>/task/<tid>/schedstat`의 두 번째 값(`run_delay`, nanosecond)을 더한 값이므로, macOS와 같이 대기는 `runnableSeconds`에서 `cpuSeconds`를 뺀 값이다. kernel은 thread의 대기를 그 thread가 살아 있는 동안만 보관하므로, 이 값에는 끝난 thread의 대기가 없고, thread가 끝난 뒤 읽은 값은 그 전에 읽은 값보다 낮을 수 있다.

`smaps_rollup`이 없는 kernel(Linux 4.14 이전)이나 `schedstat`이 없는 kernel(`CONFIG_SCHED_INFO` 없음)은 그것이 필요한 field의 읽기를 그 file을 밝히는 error로 실패시킨다.

performance core의 CPU time은 구간에 걸쳐 세며 표의 field가 아니다: `platform.mjs`의 `countPerformanceCpuTime(pids)`는 process `pids`의 count를 시작하고 `{read, close}`를 돌려준다. `read()`는 살아 있고 system이 이 사용자에게 세도록 허락하는 각 pid로부터 count가 시작된 뒤 그 thread가 performance core에서 실행된 초로의 `Map`을 주고, `close()`는 count를 끝내고 그것이 가진 것을 놓는다. macOS에서 count는 `proc_pid_rusage` `RUSAGE_INFO_V6`의 `ri_user_ptime`과 `ri_system_ptime`의 합에서 시작 때의 값을 뺀 값이다.

Linux는 task의 CPU time을 그것을 실행한 CPU별로 보관하지 않는다: `/proc/<pid>/stat`, `/proc/<pid>/sched`, `schedstat`, taskstats와 cgroup v2의 `cpu.stat`은 task나 group의 시간을 모든 CPU에 걸쳐(`sum_exec_runtime`) 주고, cgroup v1의 `cpuacct.usage_percpu`만 그것을 CPU별로 나누는데, process가 아니라 cgroup에 대해서다. kernel은 한 CPU에서의 task 시간을 perf event로만 센다: `pid`가 thread이고 `cpu`가 CPU인 `perf_event_open(2)`는 thread가 그 CPU에서 실행되는 동안만 세고, software event `PERF_COUNT_SW_TASK_CLOCK`은 그것이 실행된 nanosecond를 센다. `perf stat`은 같은 `task-clock` event를 세고, hybrid Intel processor에서는 `cpu_core`와 `cpu_atom` PMU의 event를 따로 보고한다(kernel의 `tools/perf/Documentation/intel-hybrid.txt`). 그래서 `platform/linux/processes.mjs`는 `perf_event_open` system call로 각 process의 각 thread와 각 performance CPU마다 task-clock event 하나를 연다. glibc에 그 wrapper가 없고 perf event를 여는 관리되는 npm package가 없으므로(npm registry에서 `perf_event_open`의 유일한 package인 `cpu-perf-counters`의 마지막 release는 2021년이다) koffi가 libc의 `syscall(2)`로 그것을 호출하고, `read()`는 process의 event들의 count를 합한다:

- performance CPU는 `/sys/devices/cpu_core/cpus` file이 있으면 그 CPU들이다: kernel은 hybrid Intel processor의 performance core에 PMU `cpu_core`를, efficiency core에 `cpu_atom`을 등록한다. 그렇지 않고 `/sys/devices/system/cpu`의 CPU들의 `cpu_capacity`가 다르면 가장 높은 capacity의 CPU들이며, scheduler는 그 capacity를 가장 빠른 core에 준다(`Documentation/scheduler/sched-capacity.rst`). 그렇지 않으면 모든 core가 한 종류이고 performance core이며, 각 thread의 event 하나가 모든 CPU에서 센다(`cpu` -1).
- 각 event는 `inherit`와 `inherit_thread`(Linux 5.13)를 설정하므로, 세는 thread가 나중에 시작한 thread는 시작한 thread의 event에 세어지고 child process는 세어지지 않는다. 이는 process의 thread를 포함하고 child를 포함하지 않는 macOS의 값과 같다. kernel은 상속된 event의 count를 그 event의 read에 합한다.
- 각 event는 `exclude_kernel`과 `exclude_hv`를 설정한다. `perf_event_open`은 kernel에서 세는 event에 `CAP_PERFMON`이나 2보다 작은 `kernel.perf_event_paranoid`를 요구하기 때문이다. task-clock count는 두 mode 모두의 CPU 시간을 가지며, 두 flag는 그 sample만 바꾼다.
- `CAP_PERFMON`이 없는 process는 trace할 수 있는 thread(`PTRACE_MODE_READ_REALCREDS`)에만 event를 열므로, macOS와 같이 다른 사용자의 process는 map에 없다. 이 사용자의 process에 대한 거부는 `kernel.perf_event_paranoid`를 밝히는 error다: Debian과 Ubuntu의 kernel이 쓰는 2보다 큰 값은 `CAP_PERFMON` 없는 모든 count를 금지하므로, CI의 `linux-node` job은 test 전에 그것을 2로 설정한다.
- count는 `/proc/<pid>/task`의 thread를 읽고, 그 event를 열고, thread를 다시 읽는다. thread가 다르면 process의 event를 닫고 다시 연다. 그 사이에 세지 않는 thread가 시작한 thread는 빠지고, 세는 thread가 시작한 thread는 두 번 세어지기 때문이다. 100번의 열기마다 thread가 다른 process는 error다. 각 thread는 그 event를 연 때부터 세어진다.
- 끝난 thread의 event는 그 count를 유지하므로, macOS와 같이 read는 시작 뒤 끝난 thread의 시간을 가진다. 끝났거나 zombie인 process는 map에 없다.

`cpu_core` PMU의 hardware event도 performance core에서만 세지만, 시간이 아니라 cycle이나 instruction을 세고, 그 `time_running`은 kernel이 그것을 counter에서 multiplex로 뺀 시간을 빼므로 CPU time이 아니다. `sched_switch`의 eBPF program은 시간을 CPU별로 나누지만 `CAP_BPF`와 `CAP_PERFMON`을 요구한다. count를 가진 표의 field는 채택하지 않았다. 표는 상태가 없는 읽기이고, count는 그 소유자가 닫는 file descriptor를 가지기 때문이다.

행은 `{pid, ppid, pgid, state, name}`이고 `state`는 `running`, `exiting`, `zombie` 중 하나이며, 호출하는 쪽이 지정하면 `command`, `executable`, `residentKb`, `cpuSeconds`, `footprintBytes`, `peakFootprintBytes`, `runnableSeconds`를 가진다. macOS에서 `peakFootprintBytes`는 footprint ledger의 lifetime peak이고 macOS는 이것을 balance보다 늦게 갱신하므로, 한 번 읽은 값에서 `footprintBytes`보다 한 page 낮을 수 있다. macOS에서 다른 사용자 process의 CPU time이나 Linux에서 그런 process의 footprint처럼 system이 이 사용자에게 주지 않는 값은 그 행에 없고, zombie에는 kernel accounting의 세 memory·time 값(`footprintBytes`, `peakFootprintBytes`, `runnableSeconds`)이 없고, 표를 읽는 동안 끝난 process는 빠진다. koffi는 자기 release의 prebuilt binary를 설치하므로 workspace는 그 build script를 실행하지 않는다. pnpm은 어떤 설정도 정하지 않은 build script가 있는 install을 실패시키므로, `@soksak/window-check`를 설치하는 저장소는 pnpm workspace의 `allowBuilds`에 `koffi: false`를 선언한다.

Windows에서 각 값은 system이 주는 범위에서 macOS 값의 의미를 가진다:

- `pgid`는 이 process가 그 process의 group으로 만든 job object의 leader pid이고([process groups](#process-groups)), 그런 job에 속하지 않는 process에서는 null이다. Windows에는 process group이 없으므로 job이 group이다.
- `state`는 `running`이다. snapshot은 끝나지 않은 process만 나열하고, handle이 붙잡은 끝난 process는 `STILL_ACTIVE`가 아닌 exit code를 답하므로 빠진다.
- `name`은 실행 파일의 파일 이름(`szExeFile`), 예컨대 `node.exe`이고, `command`는 공백으로 이은 인자이므로 공백이 있는 경로의 실행 파일은 command line의 따옴표 없이 나온다. system이 이 사용자에게 command line을 주지 않는 process, protected process, System이나 Registry처럼 user address space가 없는 process는 macOS와 같이 괄호 안의 이름을 command로 가진다.
- `footprintBytes`는 `PrivateUsage`, 곧 process의 private commit이다. 그 process만 가진 memory로 resident이든 page file에 있든 센다. process가 한 번도 쓰지 않은 commit page도 세는데, macOS의 `phys_footprint`는 그것을 뺀다. working set은 실행 파일과 library의 공유 page를 세고 page out된 private memory를 빼므로 채택하지 않았다. `peakFootprintBytes`는 같은 private commit의 peak인 `PeakPagefileUsage`이다.
- `runnableSeconds`는 읽을 수 없다. Windows는 process의 thread가 CPU를 기다린 시간을 주지 않으므로, 그 읽기는 그것을 밝히는 error다.
- performance core의 CPU time count는 모든 CPU set이 한 efficiency class를 가진 processor(`GetSystemCpuSetInformation`)에서 `GetProcessTimes`가 주는 CPU time의 차이이고, 그렇지 않으면 count의 시작은 class들을 밝히는 error다. Windows는 process의 CPU time을 그것을 실행한 core 없이 주기 때문이다.
- 64-bit Windows의 32-bit process의 working directory는 그 32-bit environment block에 있고 module은 그것을 읽지 않으므로, 그 읽기는 그것을 밝히는 error다.

macOS는 root가 아닌 process에게 다른 사용자 process의 CPU time을 주지 않는다. `WindowServer`(사용자 `_windowserver`)나 `fseventsd`(root) 같은 process에 대한 `proc_pidinfo` `PROC_PIDTASKINFO`와 `proc_pid_rusage`는 `EPERM`을 돌려준다. `ps`가 그 time을 읽는 것은 `/bin/ps`가 setuid root(mode `rwsr-xr-x`, owner root)이기 때문이며, 어떤 source도 그것을 시작하지 않는다. 권한 없는 process가 호출할 수 있는 어떤 interface도 다른 사용자 process의 CPU time을 읽지 못하므로, 측정은 그런 값을 갖지 않는다. redraw 측정에는 window server의 CPU time이 없고, B3 run에는 fseventsd의 CPU 비율에 대한 시작 조건이 없다.

다른 두 형태는 채택하지 않았다. 표를 읽는 core의 Node addon이나 shared library는 process를 읽는 모든 package에 native build, staging, 배포를 더하는데, system library 호출에는 그것이 필요 없다. 표를 출력하는 helper executable은 표를 다시 읽는 subprocess이며, 이 규칙이 없애는 결함 그 자체다.

## Process groups

test runner(`scripts/test-runner.mjs`), command supervisor(`scripts/test-command.mjs`), bounded command(`packages/soksak/scripts/bounded.mjs`), `sok-test-app`의 command(`packages/window-check/test-app.mjs`)는 각 test file이나 command를 자기 group의 leader로 시작하므로, group의 끝은 test file이나 command가 시작한 모든 process를 끝낸다. 자기 group에서 시작한 process와 끝내라는 요청을 무시하는 process도 끝난다. 이들은 `packages/window-check/process-group.mjs`로 group을 시작하고 group에 넣고 signal을 보내고 group을 읽으며, 이 module은 platform의 `processGroupStartOptions()`, `joinProcessGroup(pid)`, `signalProcessGroup(pgid, signal)`, `processGroupKind()`를 `platform.mjs`에서 가져온다. signal은 `kill(-pgid, signal)`의 규칙을 따른다. signal 0은 실행 중인 member가 있는지 묻고, process가 없는 group은 모든 signal을 `ESRCH`로 거부한다.

- macOS와 Linux에서 group은 system의 process group이다(kind `process group`). 시작 option은 `detached: true`이며 이것으로 child가 새 process group의 leader가 되고, `joinProcessGroup`은 아무것도 하지 않으며, `signalProcessGroup`은 `kill(-pgid, signal)`로 signal을 보낸다.
- Windows에는 process group도 signal도 없으므로 group은 job object다(kind `job object`, `platform/windows/process-group.mjs`, koffi로 kernel32와 ntdll을 호출한다). child는 `detached` 없이 시작하므로 실행의 console을 공유한다. detached로 시작한 child에는 console이 없고, 그 child가 시작하는 각 console program은 자기 console을 받으며, system은 그 console의 console host(`conhost.exe`)를 job 안에서 시작하므로 group이 그것을 test의 process로 이름하게 된다. `joinProcessGroup(pid)`는 마지막 handle이 닫힐 때 자기 process를 끝내는 job(`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`)을 만들고 시작한 process를 그 job에 넣는다. job이 breakaway를 허용하지 않으므로 system은 member가 시작한 모든 process를, `detached: true`로 시작한 process도 job에 넣는다. 따라서 job은 tree 전체를 가지며, 끝난 실행은 자기 process를 남기지 않는다. Member가 자기 job에 넣은 process도, Node가 `detached` 없이 시작한 각 child와 test runner가 각 test를 그렇게 넣듯이, job 안에 남는다. 그때 group의 job은 그 job의 부모가 되며, child process는 자기 chain의 job에서 breakaway를 허용하지 않는 첫 job까지만 벗어나며, group의 job이 그런 job이다([nested jobs](https://learn.microsoft.com/en-us/windows/win32/procthread/nested-jobs)). Job의 member에는 nested job의 process도 들어가며, job의 끝은 그것들을 끝낸다. 따라서 Windows에서 group의 descendant는 group 밖에서 실행되지 않으며, test runner는 test의 descendant를 그 job의 member로 이름하고 끝낸다. Runner는 그곳에서 parent pid로 descendant를 찾지 않는다. Windows는 부모가 끝난 뒤에도 process의 parent pid를 그대로 두고 그 pid를 새 process에 주므로, parent로 찾으면 test의 descendant가 아닌 process를 멈추고 끝내게 된다. job은 leader의 pid로 이름하며, process table은 이 pid를 각 member의 `pgid`로 준다. signal 0은 member를 읽고(`QueryInformationJobObject`의 `JobObjectBasicProcessIdList`), `SIGSTOP`은 각 member를 suspend하며(`NtSuspendProcess`), `SIGTERM`과 `SIGKILL`은 모든 member를 끝낸다(`TerminateJobObject`). `detached: true`로 시작한 child는 console 없이 실행되고 그 process들은 window 없이 실행되므로, Go host가 sidecar group에 보내는 두 요청, 곧 window로 가는 `WM_CLOSE`와 console group으로 가는 `CTRL_BREAK_EVENT` 중 어느 것도 이들에게 전달되지 않으며, Go host도 그런 group을 같은 방법으로 끝낸다(docs/spec/sidecars.md#declaration-and-startup). member가 없는 job은 닫히고 그 group은 더 이상 없다. 이 process의 job을 이끌지 않는 pid는 그 자체가 group이다. Node는 process를 suspend하지 않고 시작하므로, 호출하는 쪽은 시작한 event loop turn 안에서 process를 group에 넣는다. child가 할당 전에 시작한 process는 job 밖에 남겠지만, test와 command의 program은 자기 언어의 runtime을 load하기 전에는 process를 시작하지 않으며, 이 load는 할당보다 오래 걸린다.

어떤 동작은 process group에만 있다. SIGTERM을 받아 처리하거나 무시하는 member, signal에 의한 끝, 자기 session으로 group을 떠나는 member, zombie, test가 주입하는 `kill(-pgid)`의 응답이 그것이다. 또 Windows의 Node는 `detached` 없이 시작한 각 child를 자기 job으로 자신이 끝날 때 끝내므로, 그곳에서는 그런 child가 부모보다 오래 남지 않는다. 그런 동작의 test와 macOS와 Linux에만 있는 process table의 test(zombie, Windows가 받는 것보다 긴 command line, runnable time)는 `packages/window-check/test/process-cases.mjs`의 case이고, system owner `test/platform/darwin/system/process-cases.test.mjs`와 `test/platform/linux/system/process-cases.test.mjs`가 그것을 import하므로 Windows의 실행은 그것을 선택하지 않는다. skip한 case는 실행되지 않은 case처럼 실행을 실패시키므로, 어떤 system에 없는 동작의 case는 그곳에서 skip하지 않는다. process group이 필요한 command supervisor, bounded command, test runner의 case는 test `scripts/test/platform/unix/test-command.test.mjs`, `scripts/test/platform/unix/bounded.test.mjs`, `scripts/test/platform/unix/test-runner.test.mjs`이고, 그 folder가 그것들을 macOS와 Linux의 것으로 정하며, language case `js-command-supervisor-groups-darwin`과 `js-command-supervisor-groups-linux`가 그 첫 번째를 각 system에서 실행한다.

## Node programs

Node 검사, script, test는 package manager의 program인 npm, npx, pnpm을 한 함수, `packages/window-check/platform/platform.mjs`의 `nodeProgramCommand(name, args)`로 시작한다. 이 함수는 execFile과 spawn이 shell 없이 시작하는 `{file, args}`를 준다. macOS와 Linux에서 각 program은 interpreter 줄이 있는 실행 script이므로 file은 이름이고, Node가 PATH에서 찾는다(`platform/darwin/node-programs.mjs`, `platform/linux/node-programs.mjs`). Windows에서 npm은 각 program을 그 package의 `node_modules` 폴더 옆에 command script `<name>.cmd`로 설치하고, Node는 shell 없이 command script를 시작하지 않으므로 이름으로 시작하면 `ENOENT`로 실패한다. 그래서 `platform/windows/node-programs.mjs`는 command interpreter가 찾는 대로 `PATH`의 폴더에서 `PATHEXT`의 확장자를 가진 첫 파일을 찾는다. 실행 파일은 그대로 시작하고, command script는 그 옆의 `node_modules/<package>/package.json`이 `bin`에 선언한 script를 실행 중인 Node로 시작한다. command script가 실행하는 것이 바로 그것이다. npm과 npx는 package npm에, pnpm은 package pnpm에 속한다. shell로 시작하는 방식은 고르지 않았다. shell은 인자를 다시 해석하고, Node는 `cmd.exe`용 인자 quoting을 주지 않는다.

rustup의 cargo처럼 system의 실행 파일인 program은 같은 module의 `executableName(name)`이 주는 파일 이름을 가진다. macOS와 Linux에서는 이름 그대로이고, Windows에서는 그곳 실행 파일의 접미사를 붙인 `<name>.exe`이다. `packages/window-check/cargo.mjs`의 `cargoCommand`는 rustup의 cargo 폴더와 `PATH`의 폴더에서 그 이름을 찾는다.

## Go test의 main thread

`TestMain`이 `packages/host/go/tests/platform`의 `InstallMainThread`를 부르는 Go test package는 자기 test file 하나에서 `func init() { runtime.LockOSThread() }`로 main goroutine을 main thread에 고정한다. `InstallMainThread`는 부르는 thread에서 native library의 main-thread protocol을 시작하며, 그 thread는 process의 main thread여야 한다. Go runtime은 모든 init 함수를 main thread에서 실행하고, main goroutine은 고정된 동안에만 그 thread에 남는다. 고정이 없으면 main goroutine은 임의로 다른 thread로 옮겨 가고, 시작은 test가 실행되기 전에 `the main-thread protocol of the native library starts on the main thread, and the calling thread is another thread` 또는 `sp_main_thread_worker_loop: the calling thread is the main thread`의 abort로 실패한다. `make check-main-thread-lock`은 추적되는 Go test file에서 그런 package를 각각 찾아 directory와 `InstallMainThread`를 부르는 file로 실패하며, 정적 검사의 CI job이 이것을 실행한다.

## Windows desktop lock

창, foreground window, keyboard focus, cursor와 system의 input은 Windows session의 input desktop 하나에 속하므로, 창을 보이거나 foreground나 focus를 옮기거나 input을 보내거나 창을 capture하는 Go 또는 Rust host의 Windows platform test나 Rust framework adapter의 Windows test는 다른 그런 test가 읽는 것을 바꾼다. 그런 test는 각각 desktop lock, 곧 session mutex `Local\soksak-windows-desktop-tests`를 잡으므로(`packages/host/go/src/platform/windows/window_test.go`의 `holdDesktop`, host library와 framework adapter의 test가 함께 쓰는 Rust host test support `packages/host/rust/tests/support/platform/windows/desktop.rs`의 `hold_desktop`), 한 process 안에서도 두 host의 test process 사이에서도 하나씩 돈다. mutex는 그것을 잡은 thread에 속하므로 잡기와 놓기는 한 thread에서 돈다.

thread는 lock을 잡은 동안 display와 system을 깨어 있게 둔다. lock을 잡을 때 `SetThreadExecutionState(ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED)`를, 놓을 때 `SetThreadExecutionState(ES_CONTINUOUS)`를 부르며, 실패한 호출은 test를 실패시킨다. 이 state는 그것을 설정한 thread, 곧 잡은 thread에 속한다. 어떤 thread가 display를 요구하는 동안 Windows는 screen saver도 idle session의 잠금도 시작하지 않으므로, 사람이 기계를 놀려 둔 시간이 어떤 test가 돌 수 있는지를 정하지 않는다. 이미 도는 screen saver와 잠긴 session은 자기 desktop, 곧 desktop `Screen-saver`와 desktop `Winlogon`에서 input을 받으며, 그동안 Windows는 system의 input을 session의 창에 전달하지 않는다. 이것은 Windows의 보안 경계이며 어떤 test도 넘지 않는다. system의 input이 필요한 test는 lock을 잡은 뒤 input desktop을 확인하고, input desktop이나 그 읽기가 준 error를 이름하는 message로 곧바로 실패한다. Windows는 사람의 input을 받은 process에만 foreground를 옮기게 하므로(`SetForegroundWindow`의 조건), background의 process에서 자기 창을 activate하는 test는 먼저 사람이 하듯 `SendInput`으로 자기 창의 가운데를 누르고, 그 누름이 일으키는 activation을 기다린다.

## User namespaces

Linux에는 모든 system에 있는 read-only volume이 없으므로, case `cli.setup.refuses-a-read-only-volume`([host contract](host-contract.ko.md))의 Linux test인 `packages/sok/go/tests/platform/linux/setup_test.go`와 `packages/sok/rust/tests/platform/linux/setup_test.rs`는 volume을 직접 만든다. 각 test는 test binary를 자기 user namespace와 mount namespace의 child로 다시 실행하고, child는 그 안에서 자기 user를 namespace의 root로 mapping하고 tmpfs를 mount한 뒤 read-only로 remount한다. test는 권한 없이 실행되므로, `CAP_SYS_ADMIN`이 없는 process가 user namespace를 만들고 그 안에서 mount하도록 허용하는 kernel이 필요하다(user_namespaces(7)). kernel의 세 setting이 이를 거부한다.

- `user.max_user_namespaces`(`/proc/sys/user/max_user_namespaces`)가 0이면 `CAP_SYS_ADMIN`이 있는 process에도 모든 user namespace를 거부한다.
- `kernel.apparmor_restrict_unprivileged_userns`(`/proc/sys/kernel/apparmor_restrict_unprivileged_userns`)가 1이면(Ubuntu 23.10부터의 기본값), AppArmor는 `CAP_SYS_ADMIN`이 없는 unconfined process가 만든 user namespace를 profile `unprivileged_userns`로 confine한다. 이 profile은 namespace 안의 capability를 거부하므로 tmpfs mount가 `EPERM`으로 실패한다. test binary는 어떤 AppArmor profile도 지정하지 않는 경로에 build되므로 unconfined로 실행된다.
- Debian kernel의 setting인 `kernel.unprivileged_userns_clone`(`/proc/sys/kernel/unprivileged_userns_clone`)이 0이면 `CAP_SYS_ADMIN`이 없는 process에 user namespace를 거부한다.

AppArmor가 없거나 Debian의 setting이 없는 kernel처럼 setting이 없는 kernel은 그 setting으로 거부되지 않는다. Linux test target의 display run([Linux 시스템 패키지](../operations/examples.ko.md#linux-시스템-패키지))은 display를 시작하기 전에 `/proc/sys`에서 세 setting을 읽고, 뒤의 두 setting 중 하나가 제한할 때는 자기 process의 effective capability를 `/proc/self/status`에서 읽는다. display run이 시작하는 test는 이 capability를 유지한다. display run은 test의 mount 오류 대신, user namespace를 거부하는 setting마다 한 줄로 실패한다. 예: `display-run: the setting kernel.apparmor_restrict_unprivileged_userns is 1, so AppArmor confines a user namespace that a process without CAP_SYS_ADMIN creates with the profile unprivileged_userns, which denies the mount that the Linux tests of a read-only volume need: set it to 0 (docs/spec/verification.md#user-namespaces)`. file이 10진수를 담지 않은 setting이나 16진수 `CapEff` 줄이 없는 status는 그 file과 찾은 내용으로 실행을 실패시킨다. 검사는 어떤 setting도 바꾸지 않는다. host가 user namespace를 허용할지는 test를 실행하는 사람이 정한다. 건너뛴 case는 case의 증거가 아니므로, test는 거부하는 host에서 건너뛰지 않는다.

단계가 path로 시작하는 program file, 곧 application의 executable이나 test의 stand-in program은 같은 module의 `programCommand(file, args)`로 시작한다. macOS와 Linux는 file 자체를 시작하고 그 interpreter line을 읽는다. Windows는 executable(`.exe`나 `.com`)을 시작하고 folder 없는 이름을 PATH에서 찾으며 interpreter line을 읽지 않으므로, 그곳에서는 첫 줄이 Node의 interpreter line인 file을 실행 중인 Node로 시작하고, 다른 file은 그 file과 첫 줄을 이름하는 error다. application의 sok는 단계가 아니다. `@soksak/client`의 `connectThroughSok`와 `@soksak/window-check/process-end.mjs`의 `untilProcessEnd`는 built sok를 시작하듯 그것을 path로 시작하므로, test의 stand-in sok는 test가 build하는 system의 program이다. B3 run test의 Go program(`scripts/test/fixtures/b3/sok/main.go`)이 그 예다.

## Release files

Node script와 test는 release package의 gzip tar file을 tar program이 아니라 `tar` library로 읽고 쓴다. 이름이 시작하는 program은 shell의 PATH에 따라 달라진다. Windows의 Git Bash에서는 GNU tar가 Windows의 tar보다 앞서고, GNU tar는 `D:/x.tgz`처럼 drive letter가 있는 path를 원격 host `D`의 file로 읽는다. library는 모든 system에서 한 동작을 주고 PATH가 필요 없다. `scripts/pack-release-packages.mjs`는 tar program이 따르던 규칙으로 release file을 쓴다. 각 folder를 그 내용보다 먼저, file system이 나열하는 순서로 두고, 각 entry에 file system의 permission bit와 초 단위 modification time을 둔다. 읽을 수 있는 folder는 library가 쓰는 대로, 읽을 수 있는 각 class의 search bit를 얻는다. Windows에는 permission bit가 없고 Node는 그 file과 folder를 0o666으로 보고하므로, 그곳에서 쓴 file은 각 file에 0o666을, 각 folder에 0o777을 담는다. release job은 macOS에서 release file을 쓰므로, 배포된 file은 macOS의 permission bit를 담는다. `scripts/test/pack-release-packages.test.mjs`는 쓴 file의 header field를 이 규칙으로 file system과 비교한다. test는 Windows에 zip program이 없으므로 fixture의 zip file을 `yazl` library로 쓰고, `scripts/candidate-acceptance.mjs`는 Git for Windows가 제공하는 unzip으로 zip file을 읽는다.

## 앱 인수 검증

창 검사는 frontmost application을 저장하거나 복원하거나 판정하지 않는다. 명세된 애플리케이션 동작은 자기 창을 활성화할 수 있고, 검사 중 사람이 앞으로 가져온 다른 애플리케이션은 검사가 일으킨 것이 아니며, 이전 애플리케이션을 활성화하면 그 사람에게서 활성화를 빼앗기 때문이다. 활성화 상태가 필요한 검사는 시험하는 동작의 선언된 status로 이를 확인한다.

요구된 검증 등급에서 관측하지 못한 완료 조건은 미해결로 남는다. 단위 검사 통과, 성공한 명령 응답, 동작 추정은 앱의 완료 검증을 입증하지 않는다.

안정화 기간에는 변경 영역 자체 검사에 더해 검사 빌드에서 터미널·셸·브라우저·모달 기본 동작을 매번 검사한다. 호출 성공뿐 아니라 선언된 입력, 결과 상태, 실제 출력, 격리, 정리를 확인한다. 창 검사는 일회용 실행 인스턴스에 연결하고 사용자가 실패를 보고한 창을 보존한다. 앱을 직접 기동하거나 잘못된 상태를 보정해서 통과시키지 않는다.

조합은 어느 창에서나, 비활성 애플리케이션의 가려진 창에서도 입력기의 단계를 text input client에 주는 `input.text`([메서드](exposure.ko.md#메서드))로 검증한다. 각 검사는 같은 창의 AppKit 텍스트 뷰에도 같은 단계를 주며, 그 대조군이 기대한 문서를 만들 때만 결과를 증거로 인정한다.

제스처 검사는 입력을 요청한 속도로 실행하며, 속도를 지키지 못한 드래그는 곧바로 실패한다(`a drag that is not paced fails at once with its took, asked, press waits, range and load`, `packages/window-check/test/drag-pace.test.mjs`). 녹화는 창의 frame마다 still 하나를 받고, refresh rate를 읽지 않으며, 녹화 하나가 담는 still 수를 넘지 않게 계획한다(`a recording asks for one still at each frame of its window and the most stills a recording holds`). 검사가 녹화를 멈추는 시각 전에 계획이 끝나는 녹화의 판정은 실패한다. 그런 녹화는 끝을 계획하지 않은 제스처를 대신할 수 없다(`the judgment of a recording whose plan ends before the time that it is stopped after fails`, `packages/window-check/test/recording.test.mjs`). 실패한 check의 녹화가 증거로 남는다. 검사는 cleanup과 application error audit를 포함한 session finalization이 성공한 뒤에만 녹화를 제거한다(`a capture is preserved when the final application error audit fails`). 같은 인스턴스의 생성·사용·종료·재생성을 반복한다. 전체 구현을 마친 뒤 후보의 필수 check([CI와 release 소유권](#ci와-release-소유권))를 한 번 실행하며 단언을 완화하거나 이전 빌드 결과를 대입하지 않는다.

IME 기능 acceptance는 승인된 전체 입력 gesture, 동일 window의 일치하는 AppKit reference document, 일관된 terminal 상태 및 native input client가 보고하고 sidecar가 받는 각 입력 단계의 조합과 확정을 요구한다(`e2e/activation/ime.test.mjs`: `the preedit reports the selected end of Korean preedit`, `eight Korean vowels and one Backspace retain an exact input trace`, `a Korean syllable typed right after an input-source switch reaches the sidecar once`; `packages/native/tests/platform/darwin/image_region_hangul_test.m`, `packages/native/tests/platform/darwin/image_region_ime_test.m`). Capture cadence는 별도 성능 측정으로 기록한다. 녹화의 `late`와 `missed` 수가 보고하듯 still은 늦게 요청되거나 실패할 수 있으므로 고정 still-gap 목표는 기능 acceptance 기준이 아니다. 필요한 단계 증거 누락 및 잘못된 입력은 계속 실패한다. 녹화는 실패한 check의 증거로 남고, 녹화의 계약(쓴 still, 시각, gap, 잃은 still)은 capture check가 판정한다.

기존 terminal-focus activation consumer는 click, 정확한 native input 및 AppKit document와 완전한 callback-to-frame 대응을 검증한다. Raw callback timing과 cadence 초과를 관측값으로 유지한다. 이 consumer는 glyph나 underline pixel을 측정하지 않으며 전체 IME visual-proof consumer를 대체하지 않는다.

## 에이전트 검증 규칙

- **완료 기준.** 항목은 소유 모듈의 단위 테스트가 결함이나 없는 동작에서 실패하고(Red), 변경으로 같은 테스트가 통과하며(Green), 명세, 체크리스트, 변경 기록, 에이전트 memory, 에이전트 지침이 그 결과를 적었을 때 완료된다. 어떤 단위 테스트도 호출하지 못하는 동작에는 단위 테스트가 호출할 수 있는 선언된 interface를 만든다. 명령 응답과 추정한 동작은 결과가 아니다. Red 실행은 수정되지 않은 구현에서 테스트를 실행하고 실패한 assertion을 기록한다. 진단, 임시 script, 또는 수정 뒤에 작성한 테스트는 Red 증거가 아니다. 보통 입력으로 결함을 결정적으로 재현할 수 없으면 테스트는 같은 계약을 실행하는 명시적 테스트 제어 고장 주입을 사용한다.
- **항목 중 검사.** 항목은 자기가 바꾼 것을 소유한 검사와 그 항목이 관련되는 구조 검사만 실행한다: `make check-boundaries`, `make check-exposure`, `make check-tests`, `make check-events`. 회귀 검사는 구체적인 의존 관계나 관측된 실패가 있을 때만 넓힌다. 문서만 고친 변경이나 fast-forward 병합 뒤에는 검사 대상 소스, 테스트, 관련 설정이 바뀌지 않았음을 확인한 뒤 통과한 검사를 다시 실행하지 않고, 이전 실행을 이전 증거로만 인용한다. 각 실행은 고유 로그 경로를 쓰고, 보고는 실제 명령과 출력만 담는다.
- **전체 모음.** `pnpm test`, `make test-native`, `make test-hosts`, `make test-all`, window 모음은 어떤 항목도 완료하지 않는다. 활성 체크리스트의 모든 항목이 완료되고 배포 전에 각각 한 번 실행한다. application의 Linux build처럼 여러 항목의 조합을 판단하는 integration test는 그 조합의 모든 항목이 완료되었을 때 한 번 실행하며, 항목 하나가 그것을 시작하지 않는다. 항목의 unit test 통과가 그 항목의 증거이고, 그 증거로 항목을 통합하고 push한다.
- **생성 출력.** 생성된 `dist/` 변경은 소스와 함께 커밋한다. 마지막 검사는 소스 출력과 커밋된 파일 사이에 차이가 없어야 한다.
- **시간과 진행.** 모든 시험은 자기 시간 상한을 가지며, 모음 전체의 상한은 없고 어떤 시험도 수십 분 동안 실행하지 않는다. 각 runner는 시작한 시험마다 `running`, `finished`, `passed`, `failed`와 경과 시간을 출력한다. 상한을 넘은 시험은 실패하며, 원인은 소유 모듈에서 고치고 항목은 시험이 통과할 때까지 연다. 긴 작업은 상세한 단계 기록으로 관측하고 오류와 결과로 판정한다. 타이머는 성공을 판정하지 않는다. 성능은 개발이 끝난 뒤 전용 benchmark로 잰다.
- **증거.** 각 결과는 검증한 구현과 플랫폼을 기록한다. 이전 결과로 이후 코드를 검증하지 않으며, 테스트 통과를 release라고 표현하지 않는다. 실패한 실행의 검사 출력과 host log는 모든 실패를 분류하고 기록할 때까지 보존한다.
- **간헐 실패.** 간헐 실패는 추적되는 반복 대상으로만 재현하고 수용한다([간헐 실패 반복](../operations/examples.ko.md#간헐-실패-반복)). 실패한 검사는 원인을 찾는 측정 상태를 보고한다. 셸 명령, 임시 스크립트, 임시 폴더는 재현이나 수용 증거가 아니며, 필요한 검사는 추적되는 테스트나 대상이 된다.
