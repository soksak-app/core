# cgo 없는 Linux의 Wails

[English](wails-linux-without-cgo.md)

이 제안은 F1798-411을 F1798-328-5의 경로와 함께 결정한다. 즉 Linux amd64와 arm64에서 Wails v3.1.0의 purego GTK 3 backend가 cgo 없이 JavaScriptCore가 suspend하는 thread에서 Go 코드를 실행하지 않는 방법이다. [Hosts](../spec/hosts.ko.md)는 Wails application, 그 framework adapter, Wails fork가 Linux에서 `CGO_ENABLED=0`으로 빌드되기를, native 기능이 공유 native library `packages/native`에 있고 Go host가 이를 purego로만 호출하기를 요구하며(F1798-420), [main-thread 규칙](../spec/hosts.ko.md#wails-host의-main-thread)은 main thread에서 Go 코드가 실행되지 않기를 요구한다. 선택지 (a)를 고른 이 제안의 첫 version에 대한 두 adversarial review에 여기서 답한다. review A는 Go runtime에 대한 설계의 건전성을, review B는 완결성과 비용을 다룬다. spike가 review B가 제안한 선택지 (d)를 Linux amd64에서 두 형태로 측정했다. protocol을 purego fork의 assembly에 둔 형태와, purego fork의 최소 hook 뒤에서 native library의 C에 둔 형태다. 이 제안은 두 번째 형태를 결정한다. 승인된 내용이 [hosts](../spec/hosts.ko.md)에 들어가고 F1798-411의 하위 항목이 checklist에 들어가면 이 제안을 지운다.

## 출처

각 출처는 고정된 version에서 읽었고, 아래의 모든 인용은 그 version의 `file:line`이거나 그 파일의 함수 이름이다.

- Wails upstream: `github.com/wailsapp/wails`의 tag `v3.1.0`, `[W]`로 인용한다. path는 repository 기준이므로 purego backend의 안내서는 `v3/pkg/application/PUREGO_LINUX.md`다.
- Wails fork: `github.com/min-0-max/wails`의 tag `v3.1.0-soksak.3`. `min-0-max/fix/main-thread-worker/v3.1.0`을 merge한 `min-0-max/soksak/v3.1.0`의 head이며 `[F]`로 인용한다.
- mygo fork: module `github.com/min-0-max/mygo`의 `v0.7.4-244-g4abb83d-soksak.32`, directory `internal/darwin/mainthread`. [hosts](../spec/hosts.ko.md#결정)의 D3 구현이며 `[M]`으로 인용한다.
- purego `v0.11.1`. `v3/go.mod:15` [W], `go.mod:6` [M], `packages/host/go/go.mod:6`이 요구하는 version이며 `[P]`로 인용한다.
- Go runtime go1.26.0. `v3/go.mod:3` [W]의 version이며 `[G]`로 인용한다.
- WebKitGTK 2.52.6. `github.com/WebKit/WebKit`의 tag `webkitgtk-2.52.6`이며 Linux test system의 version이다. `[K]`로 인용한다.
- GLib, `glib/gmain.c`의 `g_main_context_invoke_full`. `[L]`로 인용한다.
- 이 제안의 commit 시점의 이 repository. path로 인용한다.

## 사실

- S1. [W]의 purego GTK 3 backend는 cgo backend에서 생성된다. `v3/internal/puregogen/cgo.go:35-40` [W]는 `linux_cgo_gtk3.go`와 `application_linux_gtk3.go`(`v3/internal/puregogen/gtk3.json:7-10` [W])를 기계적으로 이식한다. 각 `C.f`는 `registerGTK3Functions`가 `bindGTK3Symbol`로 bind하는 변수 `_Cfunc_f`가 되고(`cgo.go:163-167` [W]), `//export`의 각 C function pointer는 `purego.NewCallback(f)`가 된다(`cgo.go:160-162` [W]). 생성 결과에는 183개의 binding과 14개의 callback이 있다(`v3/pkg/application/linux_purego_gtk3_bindings_generated.go:995-1010` [W]).
- S2. purego GTK 3 build는 네 위치에서 함수를 bind한다. `bindGTK3Symbol`(`v3/pkg/application/linux_purego_gtk3_shims.go:47-54` [W])은 application package의 모든 GTK 3 symbol을 bind하며, `registerGTK3Functions`, shim 표(`shims.go:57-73` [W]), drag 함수(`v3/pkg/application/linux_purego_gtk3_drag.go:24-36` [W])가 이를 호출한다. `mustRegisterWebviewFunc`(`v3/internal/assetserver/webview/mainthread_linux_purego.go:45-51` [W])는 asset server의 WebKit과 GLib symbol 28개를 bind한다. `operatingsystem`은 세 WebKit version getter를 bind한다(`v3/internal/operatingsystem/webkit_linux_purego.go:42-50` [W]). X11 global shortcut은 자기 goroutine이 쓰는 자기 display connection을 위해 libX11을 bind한다(`v3/pkg/application/global_shortcut_linux_x11_purego.go:5-7,124` [W]).
- S3. purego GTK 3 build의 callback은 한 번 만들어지는 고정된 집합이다. 생성된 14개, drag callback 6개(`linux_purego_gtk3_drag.go:50-131` [W]), shim callback 3개(`linux_purego_gtk3_shims.go:213,232,241` [W]), asset server의 main-thread invocation(`mainthread_linux_purego.go:107` [W]), request의 toggle notification(`v3/internal/assetserver/webview/request_lifetime_linux_purego.go:91` [W]), global shortcut의 X error handler(`global_shortcut_linux_x11_purego.go:97` [W])로 모두 26개다. `v3/pkg/application/PUREGO_LINUX.md:32` [W]가 고정된 집합을 명시한다. `XSetErrorHandler`는 process에 handler 하나를 정하므로(`global_shortcut_linux_x11_purego.go:91,275` [W]) grab이 실행되는 동안 GTK display connection의 X error는 main thread에서 그 handler를 호출한다.
- S4. purego callback은 호출한 thread에서 Go에 들어간다. `callbackasm1`은 argument register를 호출한 thread의 stack에 있는 argument vector와 `callbackArgs` frame에 저장하고 `crosscall2(callbackWrap, frame, 0, 0)`을 호출한다(`sys_amd64.s:137-188` [P], `sys_unix_arm64.s:11-60` [P]). `internal/fakecgo/asm_amd64.s:13` [P]의 `crosscall2`는 `runtime.cgocallback`을 호출하고, 이는 `m.curg`의 stack으로 전환한다(`runtime/asm_amd64.s:1043-1130` [G]). `g_application_run` 아래의 main thread에서 그것은 main goroutine이며, `v3/pkg/application/init_desktop.go:10` [W]가 이를 main thread에 고정한다. `callbackWrap`이 필요로 하는 모든 것이 frame에 있으므로, purego call 안에서 기다리는 다른 thread에서 같은 두 pointer로 `crosscall2`를 호출하면 같은 callback이 그 thread에서 실행된다.
- S5. purego call은 한 함수를 거친다. `syscall_SyscallN`은 함수, 정수 word 32개, float word 8개, arm64 X8 word로 `syscallArgs` block을 채우고 `runtime_cgocall(syscallXABI0, block)`을 호출한다(`syscall.go:34-52` [P]). `RegisterFunc`와 `SyscallN`이 모두 이를 호출한다(`func.go:375` [P], `syscall.go:92` [P]). `syscallX`는 block 하나를 argument로 받는 C 함수다. register, stack word 26개, AL = 0을 넣고 함수를 호출한 뒤 결과 register를 block에 다시 쓴다(`sys_amd64.s:41-135` [P]). arm64에서는 block에서 X8도 넣는다(`sys_arm64.s:62` [P]). block이 call 전체이므로 다른 thread에서 `syscallX(block)`을 호출하면 같은 call이 그 thread에서 이루어진다. cgo 없이 `internal/fakecgo`가 `_cgo_init`을 제공하므로 main thread의 system stack은 그 thread 자신의 stack이다. `runtime/asm_amd64.s:223-250` [G]는 `_cgo_init`이 있으면 `settls`를 건너뛰고, `internal/fakecgo/go_linux.go:72-75` [P]는 그 stack의 경계를 pthread attribute에서 정한다. 따라서 glibc가 정한 thread pointer(amd64의 `%fs:0`, arm64의 `TPIDR_EL0`)는 thread마다 고유하게 남고 Go는 이를 바꾸지 않는다.
- S6. F1798-328-2는 worker를 C로 만들었다. fork에는 `v3/internal/mainthread/mainthread_linux.{h,c}` [F]가 있다. 하나의 lock, 두 queue, 두 condition을 쓰는 `wailsRunOnWorker`(`mainthread_linux.c:115-132` [F])와 `wailsRunOnMain`(`mainthread_linux.c:158-190` [F]), 22개의 C wrapper(`v3/pkg/application/callbacks_linux.c:16-35` [F]와 `v3/internal/assetserver/webview/callbacks_linux.c` [F]), `v3/internal/mainthreadgen` [F]이 7개의 `*_forward.h` header에 만든 234개 함수의 생성된 `wailsMain_*` forward 249개와 main-thread free로 나열된 11개 함수(`mainthreadgen/forward.go:33-47` [F]), loop를 실행한 뒤 끝을 worker에 넘기는 `run_application`(`v3/pkg/application/linux_cgo_gtk3.go:98-106,615-649` [F])과 그 뒤 asset server가 main-thread 작업을 inline으로 실행하게 하는 `webview.DisableMainThreadDispatch`(`linux_cgo_gtk3.go:639-641` [F]), purego GTK 3 build를 거부하는 guard(`v3/internal/buildguard/guard_purego_gtk3.go` [F])다. fork는 `puregogen/cgo.go`, `gtk3.json`, 생성된 purego GTK 3 파일을 지웠다. 이것들은 cgo를 필요로 한다.
- S7. D3은 [M]에서 assembly로 구현되어 있다. directory에는 손으로 쓴 assembly 1,208줄, Go 2,886줄, test 5,481줄, 생성된 trampoline 표 10,256줄(`trampolines_darwin_{amd64,arm64}.s` [M])이 있으며 모두 Darwin용이다. 2048개 entry의 표가 있고 각 entry는 자기 index를 넣고 `trampolineCommon`으로 분기한다(`gen_trampolines.go:16-26` [M]). `trampolineCommon`은 argument register, AL, xmm0부터 xmm7, 16개의 stack word를 main thread stack의 record에 저장해 worker에 넘기고, 다른 thread에서는 target으로 jump한다(`worker_darwin_amd64.s:239-362` [M]). `exchange`는 방향마다 slot 하나로 record를 넘기고 기다리는 동안 상대편의 record를 실행한다(`worker_darwin_amd64.s:16-203` [M]). `callRecord`는 record가 기술하는 call을 한다(`record_darwin_amd64.s:6-87` [M]). arm64 record는 X8을 보관하고(`record_darwin_arm64.go:20-24` [M]) thread pointer를 Darwin의 register인 `TPIDRRO_EL0`에서 읽는다(`worker_darwin_arm64.s:6-9` [M]).
- S8. core의 native library는 설치된 두 함수 `hostRunOnWorker(task, context)`와 `hostRunOnMain(task, context)`를 받고(`packages/native/src/platform/linux/main_thread_linux.h:16-17`), Go Linux module은 그 주소와 worker query를 `InstallMainThread`로 받는다(`packages/host/go/src/platform/linux/native.go:75-88`). Wails adapter는 이를 cgo로 설치하고(`packages/host/wailsv3/src/platform/linux/main_thread.go:1-36`) cgo 없는 build를 거부하며(`packages/host/wailsv3/src/platform/linux/main_thread_refused.go`), `Makefile:411-423,443-444,939-943`은 Wails를 `CGO_ENABLED=1 -tags gtk3`으로 빌드한다.
- S9. CI와 release의 Linux job은 `ubuntu-26.04-arm`에서만 실행되고(`.github/workflows/ci.yml:363,429`, `.github/workflows/release.yml:219,278,331`), release에는 `linux-arm64` package만 있다(`release.yml:264,316`). Linux amd64를 빌드하거나 test하는 job은 없다.
- S10. JavaScriptCore의 suspend signal [K]: `Source/WTF/wtf/posix/ThreadingPOSIX.cpp`의 `Thread::initializePlatformThreading`은 SIGUSR1이나 `JSC_SIGNAL_FOR_GC`의 번호를 쓰고, `signalHandlerSuspendResume`을 `SA_RESTART | SA_SIGINFO`로, `SA_ONSTACK` 없이 설치한다. handler는 중단된 stack pointer가 WTF가 그 thread에 대해 기록한 stack 밖에 있으면 suspend하지 않고 돌아오며, `Thread::suspend`는 handler가 thread를 suspend할 때까지 loop에서 signal을 다시 보낸다. virtual machine은 자기 lock을 잡는 각 thread를 collector가 scan하고 suspend하는 thread에 더한다. WebKit bug 187297은 handler를 alternate signal stack에서 실행하지 않기로 결정했다. 그 stack 위의 handler에서 suspend하면 collector가 thread stack 밖의 stack pointer를 받기 때문이다. Wails upstream은 issue 5527의 수정에서 SIGUSR1에 `SA_ONSTACK`을 강제하던 것을 지웠다. 그것이 collection 중에 WebKitGTK를 멈추게 했기 때문이다.
- S11. `g_main_context_invoke_full` [L]은 호출한 thread가 context를 소유할 때, 또는 context가 호출한 thread의 thread-default context이고 그 thread에서 `g_main_context_acquire`가 성공할 때 함수를 호출한 thread에서 호출한다. 그 밖의 경우에만 소유자가 실행하는 idle source를 더한다. thread-default context가 없는 thread에서는 default context가 그 thread-default context로 간주된다. 따라서 goroutine thread의 call은 loop 전과 후처럼 main thread가 default context를 소유하지 않을 때마다 그 thread에서 실행된다.
- S12. arm64에서 Go assembler는 펼치는 명령에서 R27(REGTMP)을 쓸 수 있고, C는 R19부터 R28이 보존되기를 요구한다. purego의 `callbackasm1`은 그 이유로 R27을 저장한다(`sys_unix_arm64.s:32-44` [P]).
- S13. [Hosts](../spec/hosts.ko.md)는 native 기능을 C와 Objective-C로 된 `packages/native`에 두고, Go host는 이를 purego로 load한다. 어떤 host source도 Go에서 운영체제 interface를 bind하지 않으며, host가 필요로 하는 운영체제 call은 library의 함수가 된다(F1798-420). library는 이미 Linux용 `hostRunOnWorker`와 `hostRunOnMain`을 선언하고 framework가 설치한 함수를 호출하며(`packages/native/src/platform/linux/main_thread.c`, `main_thread_linux.h:16-23`), GLib와 GTK를 link하고, `packages/native/tests/platform/linux`에 C test(`main_thread_test.c`)를 둔다.
- S14. `crosscall2`는 C 코드가 Go에 들어갈 때 호출하는 함수다. cmd/cgo가 이를 호출하는 C를 생성하고, `internal/fakecgo/asm_amd64.s:8-13` [P]의 사본이 그 계약을 명시하며 C의 callee-saved register를 저장한다. 따라서 C 함수는 cgo program의 C처럼, purego call 안에서 기다리는 thread에서 `crosscall2(fn, frame, 0, ctxt)`를 호출할 수 있다. `syscallX`는 argument 하나의 C 함수이며(S5) 어떤 C caller든 호출할 수 있다. amd64의 System V ABI는 call 시점에 16 byte로 정렬된 stack pointer를 요구하고 C compiler의 코드는 이에 의존한다. `callbackasm1`은 assembly 함수인 `crosscall2`를 그 정렬 없이 호출한다(`sys_amd64.s:176-188` [P]).
- S15. purego fork의 tag `v0.11.1-soksak.1`은 release v0.11.1이 아닌 upstream 기본 branch의 commit을 가리키고, Wails fork의 tag `v3.1.0-soksak.4`와 `v3.1.0-soksak.5`는 `v3.1.0-soksak.3`과 같은 commit을 가리킨다. 이 tag들은 모두 이 계획의 변경을 담지 않는다. Go checksum database는 module version의 내용을 처음 download할 때 기록하고 go command는 그 version의 다른 내용을 거부하므로, 공개된 tag는 옮기지 않으며 patch를 담은 release는 `v0.11.1-soksak.2`와 `v3.1.0-soksak.6`를 쓴다.

## 선택지 (d)의 spike

spike는 Linux amd64(processor 4개, 실행 동안 다른 build로 load average 5에서 10)에서 Go 1.27과 `CGO_ENABLED=0`으로 GTK 3.24.41과 WebKitGTK 2.52.6에 대해, 모든 repository 밖의 scratch folder에서 빌드되었고 `scripts/platform/linux/display-run.mjs` 아래에서 실행되었다. 구성은 다음과 같다.

- 33줄을 바꾸고 31줄의 새 파일 하나를 더한 purego v0.11.1의 local copy. `callbackasm1`은 `crosscall2` 대신 설치된 callback hook을 같은 argument로, stack pointer를 16 byte로 정렬해 호출한다. `syscall_SyscallN`은 새 `RegisterFuncHandoff`로 등록된 함수에 대해 `syscallX` 대신 설치된 call hook에 `syscallArgs` block을 넘긴다. `SetHandoff(call, callback)`이 둘을 설치한다. `SyscallXAddress`와 `Crosscall2Address`는 `syscallX`와 `crosscall2`의 주소를 돌려준다.
- 형태 A, assembly의 protocol: Go 76줄과 amd64 assembly 265줄의 package, 그리고 비교를 위한 선택지 (a)의 forward entry 110줄.
- 형태 C, C의 protocol: `purego.Dlopen`으로 load하는 C 196줄의 shared object이며, purego는 그 함수를 hook으로 받는다. `sp_main_start`는 main thread와 `syscallX`, `crosscall2`의 주소를 기록하고 default context를 acquire한다. 자기 thread에 고정된 goroutine이 purego로 호출하는 `sp_worker_loop`는 futex word에서 기다리며 main thread가 자기 slot에 넣는 각 record를 실행한다. main thread의 `sp_callback_handoff`는 `(fn, frame, ctxt)`를 worker의 slot에 넣고 main thread의 futex word에서 기다리며, 그동안 worker가 main thread의 slot에 넣는 각 block을 `syscallX`로 실행한다. 다른 thread에서는 `crosscall2`를 호출한다. `sp_call_handoff`는 main thread에서 call을 하고, step 안의 worker에서는 block을 main thread의 slot에 넣으며, 그 밖에는 runner로 `g_main_context_invoke`를 호출한다. `hostRunOnWorker`, `hostRunOnMain`, worker query는 C task에 대해 같은 규칙을 따른다. `sp_run_loop`는 loop를 실행하고, hook이 worker에 넘기는 `ended` callback을 호출한 뒤 default context를 돈다. protocol 오류는 message를 `write`로 쓰고 `abort`를 호출한다. 모든 record는 자기 완료 word를 가진다.
- 두 형태에 같은 program. GTK, WebKitGTK, JavaScriptCore를 `RegisterFuncHandoff`로 bind하고(`g_timeout_add`, `g_main_context_acquire`, `g_free`, `g_main_context_invoke` 제외) main goroutine에서 loop를 실행한다. web view는 4 ms마다 객체 300개의 script message를 보낸다. `script-message-received`의 handler는 forward된 `webkit_javascript_result_get_js_value`와 `jsc_value_to_json`으로 `JSCValue`를 읽으므로 UI process의 JavaScriptCore heap이 main thread에서 할당한다. 20 ms timeout은 forward된 `gtk_button_clicked`를 호출하고, main thread는 그 `clicked` handler를 nested step으로 worker에 다시 넘긴다. 한 goroutine은 20 ms마다 Go collection을 강제하고, 다른 goroutine은 1 ms마다 forward call을 한다. 각 Go callback 진입은 `gettid`를 기록하며, main thread의 signal은 30초부터 20 s 동안 추적한다.

형태 C의 첫 실행은 loop 시작에서 SIGSEGV로 끝났다. `callbackasm1`이 16 byte로 정렬되지 않은 stack pointer로 C hook을 호출했고, C 코드가 정렬된 접근에서 fault를 냈다(S14). purego patch의 hook 위치는 call 전에 stack pointer를 정렬하고 뒤에 되돌린다. 형태 A는 자기 assembly 안에서 정렬했었다. 그 뒤 두 형태는 같은 load 아래 연이어 75 s 실행되었고 exit status 0으로 끝났다.

| 측정 | 형태 A, assembly | 형태 C, C library |
| --- | --- | --- |
| 실행 시간 | 76.0 s | 75.0 s |
| Go callback 진입 | 54,530 | 56,120 |
| main thread에서의 진입 | 0 | 0 |
| main thread에서 넘긴 callback / 다른 thread에서 들어온 callback | 34,530 / 20,000 | 36,120 / 20,000 |
| slot을 통한 call / `g_main_context_invoke`를 통한 call | 340,720 / 22,442 | 142,041 / 30,011 |
| main thread에서 읽은 script message JSON | 140.6 MB | 146.1 MB |
| 20 s 동안 main thread가 받은 SIGUSR1 | 172 | 68 |
| crash | 없음 | 없음 |

각 suspend signal은 한 번씩 전달되었다. main thread에서 Go 코드를 실행한 이전 test는 0.8 s에 2987개를 받았다. 형태 C의 `ended` callback은 worker에서 실행되었고, 그 뒤 main thread는 goroutine이 process를 끝낼 때까지 default context를 돌았다. 형태 A는 (a) entry와의 비교를 위해 slot call을 200,000개 더 실행했다.

forward 비용, nanosecond, median / p99(각 100,000 call, `clicked`는 20,000), 같은 두 실행:

| call | 형태 A | 형태 C |
| --- | --- | --- |
| step 안의 worker에서 forward한 `gtk_widget_get_visible` | 1,663 / 23,550 | 1,683 / 23,130 |
| 같은 함수, worker에서의 직접 purego call | 243 / 381 | 247 / 389 |
| (a) entry와 번갈아 형태 A로 forward | 1,688 / 15,860 | |
| 형태 A와 번갈아 (a) entry로 forward | 1,686 / 15,977 | |
| handler를 worker에 다시 넘기는 forward된 `gtk_button_clicked` | 3,502 / 43,570 | 3,506 / 50,402 |
| handler에 직접 들어가는 worker의 `gtk_button_clicked` | 684 / 2,949 | 661 / 1,680 |
| `g_main_context_invoke`를 통한 다른 goroutine의 forward call | 65,947 / 14,384,214 | 53,666 / 9,107,113 |

형태 A의 이전 실행은 forward에 1,670에서 1,756 ns, 다시 넘기는 callback에 3,474에서 3,747 ns를 주었고, (a) entry는 형태 A의 1,687과 1,756 ns에 대해 1,697과 1,760 ns를 주었다. 모든 형태에서 forward는 직접 call보다 약 1.4 µs, 넘겨진 callback은 직접 callback보다 약 2.8 µs 더 든다. futex wake 두 번과 thread 전환 두 번이며, C와 assembly가 똑같이 한다. [Hosts](../spec/hosts.ko.md#결정)는 D3에 대한 수치를 주지 않으므로 spike의 (a) entry가 비교 대상이다. 다른 goroutine의 call은 main loop의 turn을 기다리며, 이는 모든 선택지에서 Wails의 `InvokeSync`와 같다. message당 객체 2000개의 load에서 형태 A의 이전 실행은 script message의 deserialization이 main loop를 몇 초 동안 차지할 수 있음을 보였다.

## 선택지

### (a) D3을 따른 Wails fork의 assembly trampoline

fork의 package `v3/internal/mainthread`는 amd64와 arm64의 `linux && purego && gtk3`용으로 빌드되며, [M]이 Darwin에서 하듯 Go와 assembly만 담는다(S7).

- GTK signal handler는 callback trampoline을 통해 worker에 들어간다. `mainthread.Callback(name, purego.NewCallback(f))`는 생성된 표의 빈 entry를 잡아 purego callback을 target으로 저장하고 entry의 주소를 돌려준다. GTK가 main thread에서 entry를 호출하면 entry는 argument register와 stack word를 main thread stack의 record에 저장해 worker에 넘기고, worker는 purego callback을 함수로 하여 `callRecord`를 실행하고 결과 register를 돌려준다.
- worker에서 Go가 하는 toolkit call은 forward trampoline을 통해 main thread에서 실행된다. S2의 binding 위치는 `mainthread.Forward(name, symbol)`로 등록하며, 이는 symbol을 target으로 하는 forward entry의 주소를 돌려준다. worker에서 entry는 register를 record에 저장하고 main thread가 이를 `callRecord`로 호출한다. 어느 쪽도 아닌 thread는 `g_main_context_invoke`로 record를 queue에 넣는다.
- loop, core를 위한 host entry, protocol은 아래 선택지 (d)의 것이다.
- 비용: architecture마다 callback entry 표와 forward entry 표, 그 generator, 정수 register 6개, AL, float register 8개, stack word 16개를 복사하는 record, 16 stack word를 넘는 binding에서 실패하는 test, 표 밖의 callback이나 binding에서 실패하는 test, `mainthread.Callback`을 내보내는 S1의 generator 변경. [M]은 Darwin에서 이 mechanism에 손으로 쓴 assembly 1,208줄, Go 2,886줄, 생성된 10,256줄을 둔다(S7). 이 제안의 첫 version은 architecture당 600줄로 추정했는데, 이는 `worker_darwin_amd64.s`만 센 것이다. 표 밖의 모든 callback은 S3의 X error handler처럼 main thread에서 Go에 들어간다.

### (b) purego로 load하는 shared object의 C trampoline

- handler와 forward는 (a)처럼 동작하되 C로 쓴다. callback마다 C 함수가 argument를 worker에 넘기고 C runner가 forward call을 실행한다.
- C 함수는 [F]의 생성된 249개 forward처럼 signature마다 C 함수 하나를 두거나 libffi 같은 call library를 쓰지 않고는 임의 signature의 call을 forward할 수 없다.
- object는 C compiler와 architecture별 build를 필요로 하고, application은 이를 함께 배포하고 실행 시 찾아야 한다. `v3/pkg/application/PUREGO_LINUX.md:19-21` [W]는 purego backend에 C toolchain이 관여하지 않는다고 명시한다. 이는 fork가 purego backend처럼 `CGO_ENABLED=0`으로 빌드되어야 한다는 [hosts](../spec/hosts.ko.md)의 요구와 충돌한다.
- callback마다, signature마다 C 함수 하나를 두는 것이 (d)와의 차이다. (d)의 C는 purego가 이미 만드는 frame과 block으로 모든 callback을 `crosscall2`로, 모든 call을 `syscallX`로 실행하므로(S4, S5) (d)의 C는 signature를 모른다.

### (c) GLib closure, GLib marshaller, libffi

- GLib는 signal handler를 emit하는 thread에서 실행한다. `g_closure_invoke`가 marshaller를 호출하고 marshaller가 C 함수를 호출한다(libffi를 통한 `g_cclosure_marshal_generic`). GLib나 GTK의 어떤 함수도 emission을 다른 thread에 넘기고, 그 thread의 call을 실행하면서 답을 기다리지 않는다. `g_main_context_invoke`와 `g_idle_add`는 비동기이고 context의 소유자에서 실행되며(S11), `g_task_run_in_thread_sync`는 main thread를 `g_cond_wait`에 묶으므로 task thread의 toolkit call은 자신을 기다리는 main thread를 기다리게 된다. 기다림으로 nested main loop를 쓰면 handler 중에 context의 모든 source가 실행되어 event 순서가 바뀐다. review A가 이를 확인했다.
- libffi는 일반 call(`ffi_call`)과 closure(`ffi_prep_closure_loc`)를 주지만, closure의 함수는 호출한 thread에서 실행되는 C 함수이므로 다시 purego를 통한 Go이거나 (a), (b), (d)의 함수가 된다. libffi는 register marshalling만 없애는데 purego가 이미 그것을 하며(S4, S5), 그 대가로 soname이 배포판마다 다른 의존성이 생긴다.
- 이 중 어느 것도 완전한 mechanism이 아니므로 (c)는 다른 선택지에 더해질 뿐 아무것도 교체하지 않는다. 이 제안의 첫 version은 purego의 hook을 (c)에 넣고 process의 모든 purego call을 바꾼다는 이유로 기각했다. 그 hook이 선택지 (d)이며, call handoff는 `RegisterFuncHandoff`로 등록된 함수에만 적용되므로 core의 native library call은 worker에서의 직접 purego call로 남는다.

### (d) purego의 두 진입점의 handoff

purego의 patch가 모든 call과 모든 callback이 지나는 위치에 두 hook을 더하고(S4, S5) 그 밖의 아무것도 이름 짓지 않는다. protocol은 Go host가 purego로 load하는 `packages/native`의 C이며(S13), framework adapter가 그 함수를 hook으로 설치한다.

- purego fork. `callbackasm1`은 stack pointer를 16 byte로 정렬한 뒤 설치된 callback hook을 `crosscall2`의 argument로 호출하고 그 뒤 되돌린다(S14). `syscall_SyscallN`은 `RegisterFuncHandoff`로 등록된 함수의 block을 `syscallX` 대신 설치된 call hook에 넘긴다. `SetHandoff(call, callback)`이 hook을 설치하고, `SyscallXAddress`와 `Crosscall2Address`는 C가 call이나 callback을 끝내는 데 필요한 것을 준다. hook이 그 주소를 첫 argument로 받으므로 `callbackWrap`은 export가 필요 없다. hook이 설치되지 않으면 purego는 upstream처럼 동작한다. patch의 assembly는 hook 위치다. `sys_amd64.s`에 약 8줄, `sys_unix_arm64.s`에 약 4줄이며, arm64의 `callbackasm1`은 이미 R27을 저장하고 stack pointer를 정렬된 상태로 둔다(S12). `syscallX`가 block에서 X8과 AL을 넣으므로 둘에는 아무것도 필요 없다(S5).
- Callback. main thread에서 C callback hook은 `(fn, frame, ctxt)`를 worker의 slot에 넣고 futex로 깨운 뒤 main thread의 futex word에서 기다린다. worker는 worker에서 Go에 들어가는 `crosscall2(fn, frame, 0, ctxt)`를 실행하고(S14) record를 완료로 표시한다. 결과 register는 frame에 있으므로 `callbackasm1`은 이를 GTK에 돌려준다. `delete-event`, `key-press-event`, `permission-request`는 동기적으로 답한다. 다른 thread에서 hook은 그 thread에서 `crosscall2`를 호출하므로 다른 thread가 들어온 callback은 그 thread에서 실행된다(S2의 X11 connection, `GTask` thread). 모든 purego callback이 hook을 지나므로 callback 목록은 없다. S3의 26개, Go host의 callback, 이후의 모든 callback이 넘겨진다.
- Call. `RegisterFuncHandoff`로 bind된 함수는 자기 block을 C call hook에 넘긴다. main thread에서 hook은 `syscallX`를 호출한다. step 안의 worker에서는 main thread가 그 step에서 기다리므로, hook은 block을 main thread의 slot에 넣고 기다린다. main thread는 `syscallX(block)`을 실행하고 완료로 표시하며, 그동안 worker는 call이 내보내는 각 callback을 nested step으로 실행한다. worker에는 step 밖의 call이 없다. worker는 worker loop에 들어갈 때 worker가 되고, 그 뒤로 그 thread에서 Go code는 step의 `crosscall2`를 통해서만 실행된다. goroutine이 thread에 고정되어 그 purego call 안에서 기다리기 때문이다. 그 밖의 모든 thread에서 hook은 default context의 turn에서 `syscallX(block)`을 실행하는 C runner로 `g_main_context_invoke`를 호출하고, 그 thread는 자기 record의 완료 word에서 기다린다. main thread가 필요 없는 함수는 이유와 함께 나열되어 `RegisterFunc`로 bind된다.
- 다른 thread의 record. main thread는 step에서 기다리는 동안 worker의 record만 실행한다. 다른 thread의 record는 step이 실행되지 않는 동안 main loop가 dispatch하는 GLib idle source에서만 실행된다(review A, 반론 1). worker가 forward한 call의 nested main loop(`gtk_dialog_run`, menu 등)는 worker가 그 call을 기다리는 동안 idle source를 dispatch한다. 그런 record가 내보내는 callback은 기다리는 worker의 nested step으로 실행되며, 각 record의 완료 word가 끝을 구분한다. [F]의 C worker와 같다.
- host entry. library의 `hostRunOnWorker(task, context)`는 main thread에서 C task를 worker에 넘기고, worker에서는 inline으로 실행하며, 다른 thread에서는 자기 이름과 함께 process를 끝낸다. `hostRunOnMain(task, context)`는 call의 규칙으로 C task를 main thread에서 실행한다. worker query는 호출한 thread를 worker와 비교한다. Go를 호출하는 task는 purego callback으로 worker에서 Go에 들어가며, hook은 이를 그 thread에서 실행한다. library가 worker protocol 자체를 가지므로 framework 함수의 설치(`hostInstallMainThread`)는 제거된다.
- loop. adapter가 run 전에 main goroutine에서 호출하는 library 함수는 main thread와 S14의 주소를 기록하고 default context를 acquire하며, main thread는 process가 끝날 때까지 이를 유지한다. 따라서 goroutine의 `g_main_context_invoke`는 결코 goroutine thread에서 call을 실행하지 않는다(S11). library의 run loop는 framework의 loop 함수를 호출한 뒤 `ended(status)` callback을 호출하고, hook은 이를 worker에 step으로 넘긴다. 그 step은 `os.Exit`로 끝나는 goroutine에서 종료를 시작하고 곧바로 돌아온다. 그 뒤 run loop는 process가 끝날 때까지 `g_main_context_iteration`으로 default context를 돈다. main goroutine은 purego call로 여기에 들어가 돌아오지 않으므로 loop가 시작된 뒤 main thread에서 Go 코드는 실행되지 않는다. [F]의 `DisableMainThreadDispatch`와 inline 경로는 제거된다(review A, 반론 2).
- Wails fork. purego fork에만 의존한다. `bindGTK3Symbol`과 `mustRegisterWebviewFunc`는 [F]의 main-thread free 목록(`g_malloc`, `free`, `g_free`, `g_idle_add`, `g_main_context_invoke`, `g_timeout_add_full`)을 제외한 모든 symbol에 `RegisterFuncHandoff`를 호출한다. `operatingsystem`의 WebKit version getter와 global shortcut의 libX11 binder는 이유와 함께 `RegisterFunc`로 남는다(S2). application의 Linux option은 application이 설치하는 C 함수 주소 둘을 받는다. `appRun`이 `g_application_run` 대신 호출하고 돌아오지 않는 `int run(loop, application, argc, argv, ended)` 형태의 run loop와, `isOnMainThread`가 읽어 worker를 Wails의 main thread로 세게 하는 worker query다. 둘이 없으면 Wails는 upstream처럼 실행된다. fork는 core의 파일도 library 함수도 이름 짓지 않는다.
- core adapter. `application.Run` 전에 main goroutine에서 Wails adapter는 library main thread를 시작하고, 자기 thread에 고정된 worker goroutine을 purego로 library worker loop에서 시작하고, `SetHandoff`로 library의 두 hook을 설치하고, library의 run loop와 worker query를 Linux option으로 넘긴다. Go Linux module은 library의 host entry를 받으므로 `InstallMainThread`와 cgo 설치는 제거된다.
- protocol 오류(한쪽이 record를 넣을 때 slot에 아직 record가 있는 경우, 다른 thread의 `hostRunOnWorker`)는 C에서 message를 `write`로 standard error에 쓰고 `abort`를 호출한다(review A, 반론 5).
- 비용: hook 위치를 포함한 약 40줄의 purego patch, 그리고 C test와 함께 library의 약 200줄 C. 표, generator 변경, stack word 한도가 없고, forward 비용은 (a)와 형태 A와 같으며, hook 위치 밖의 assembly는 없다.
- 위험. patch는 upstream이 바꿀 수 있는 purego 내부를 바꾼다. fork는 fork들이 받는 각 purego release 위로 rebase되고, C protocol test와 hook test가 각 rebase에서 실행된다. purego의 `replace`는 main module에서만 적용되므로 application이나 fork의 test를 빌드하는 모든 module이 이를 선언한다. 선언하지 않은 module은 `RegisterFuncHandoff`에서 compile에 실패한다. fork는 module path `github.com/ebitengine/purego`를 유지한다. 한 process에 purego 사본이 둘이면 `fakecgo` runtime 둘이 설치되기 때문이다. hook은 library의 load, main thread의 시작, worker의 시작 뒤에 오는 `SetHandoff` 뒤에만 실행되므로, Go와 library가 준비되기 전에 hook이 library에 들어가는 일은 없다. 그 전의 callback은 web view가 없는 동안 upstream처럼 자기 thread에서 실행된다. arm64는 spike에 포함되지 않았으며 C test와 hook test가 CI arm64에서 실행된다(S9).

## 기각된 대안

다음은 각각 Go 코드를 main thread에 남기거나 worker를 피하는 방법으로 제안되었다. review B가 각각을 기각했고 출처가 이를 확인한다.

- `JSC_SIGNAL_FOR_GC`로 다른 suspend signal을 쓰는 것: signal 번호만 바뀐다. flag와 handler는 S10의 것으로 남는다.
- WebKit이나 application이 suspend signal에 `SA_ONSTACK`을 주는 것: WebKit의 main branch에도 `SA_ONSTACK`이 없고, bug 187297은 이 handler에 alternate stack을 쓰지 않기로 결정했다(S10). 이를 강제한 application은 WebKitGTK를 멈추게 했고 Wails upstream은 이를 되돌렸다(S10).
- `JSC_useConcurrentGC=0`: concurrent marking 없는 collection도 자기 thread가 아닌 모든 등록된 thread의 stack을 scan하고 각각을 suspend하므로(`Heap.cpp:1369,2186`, `MachineStackMarker.cpp:163-165` [K], review B의 인용), signal은 여전히 main thread를 중단한다.
- main thread가 아닌 thread의 GTK: purego callback은 호출한 thread에서 Go를 실행하므로(S4), GTK와 WebKit을 실행하는 thread가 Go 코드가 실행되는 등록된 thread가 되고 위험은 GTK와 함께 옮겨간다.
- UI process에 JavaScriptCore를 두지 않는 것: UI process는 script message의 값을 위해 virtual machine을 가지며, core(`packages/native/src/platform/linux/surface_layout.c:890`)와 Wails(`v3/pkg/application/linux_cgo_gtk3.go:1570,2281` [F]) 모두 script message handler를 등록하고 그 값을 읽는다.
- signal-mask gate: main thread가 Go 코드를 실행하는 동안 suspend signal을 block하고 각 C call 주위에서 unblock한다. block된 signal은 C call이 unblock할 때까지 pending으로 남으므로 원리상 건전하다. 채택하지 않는다. 그러면 모든 collection은 main thread의 Go 코드가 다음 C call을 할 때까지 기다리므로 Go scheduler와 Go collector가 JavaScriptCore의 정지를 정하게 된다. 각 call과 callback 주위의 unblock은 (d)와 같은 purego patch를 필요로 한다. 그리고 [main-thread 규칙](../spec/hosts.ko.md#wails-host의-main-thread)은 main thread에서 Go 코드가 실행되지 않는다고 명시한다.

## 결정

purego fork의 최소 hook 뒤에서 protocol을 `packages/native`의 C에 둔 선택지 (d)(spike의 형태 C). 이유:

1. loop가 시작된 뒤 main thread에서 Go 코드를 실행하지 않는다. 형태 C에서 56,120개의 callback 진입이 worker에서 실행되었고 main thread에서는 하나도 없었으며, 그동안 main thread는 자기 JavaScriptCore heap에서 할당하고 각 suspend signal을 한 번씩 받았고, main thread가 default context를 유지하는 동안 loop의 끝은 worker에서 실행되었다.
2. forward와 넘겨진 callback의 비용이 형태 A와 (a) entry와 같다(median 1,683 대 1,663 ns, 3,506 대 3,502 ns). 따라서 C protocol은 assembly보다 더 들지 않는다.
3. [hosts](../spec/hosts.ko.md)의 native library 규칙을 지킨다(S13). futex wait, GLib call, main-thread protocol은 library의 C이고, Go 코드는 이를 purego로 호출하며, assembly는 purego patch의 hook 위치뿐이다.
4. 표, 한도, generator 변경, callback 목록이 필요 없다. 모든 purego callback이 hook 하나를 지나고, call은 S2와 mygo의 binding 위치에서 고른다.
5. `CGO_ENABLED=0`으로 빌드되고 Go module에 C toolchain이 필요 없다(S5, `v3/pkg/application/PUREGO_LINUX.md:19-21` [W]). library는 지금처럼 자기 make target으로 빌드된다.
6. purego fork는 Wails, mygo, core의 어떤 것도 이름 짓지 않고, Wails fork는 purego fork에만 의존한다. core는 시작할 때 library 함수를 둘에 설치한다. purego fork 하나가 같은 purego version을 요구하는 Wails, core, mygo를 모두 섬긴다(출처).

구조는 건전하다. C는 cgo의 C처럼 worker에서 `crosscall2`를 호출하고(S14), main thread는 `syscallX`를 C 함수로 호출하며(S5), hook은 Go가 설치한 뒤에만 실행된다. 이 구조가 더하는 요구 하나, stack을 정렬하는 hook 위치는 첫 실행에서 발견되었고 patch에 포함된다. 비용은 영구적인 purego fork, 그리고 forward된 call과 넘겨진 callback마다 futex wake 두 번의 교환 한 번이다.

## hosts에 제안하는 규칙 문장

[Wails host의 main thread](../spec/hosts.ko.md#wails-host의-main-thread) 절은 Linux에 대해 다음 문단을 얻는다. darwin 문장과 D3은 main thread에서 Go 코드가 실행되지 않는다는 규칙을 유지한다.

> On Linux the rule follows from the threads that JavaScriptCore scans: no Go code runs on a thread that a JavaScriptCore virtual machine of the process registered, and the worker never takes the lock of a virtual machine. A virtual machine registers each thread that takes its lock, and each collection suspends every registered thread other than its own with a signal whose handler WTF installs without `SA_ONSTACK`; on a goroutine stack the handler does not suspend the thread and the collector sends the signal again. WebKitGTK and every `jsc_*` function run on the main thread, so the main thread is the registered thread of the UI process. The Wails host therefore makes every GTK, GDK, GLib object, WebKitGTK and JavaScriptCore call on the main thread and runs no Go code there from the start of the loop until the process ends. The protocol is C of the shared native library (`main_thread.c` of `src/platform/linux`), which the purego fork calls through two hooks: the callback hook hands each callback that the main thread enters to the worker as a step, and the call hook runs each call bound with `RegisterFuncHandoff` on the main thread, from the worker in a step while the main thread waits in that step, and from another goroutine in a turn of the default main context, which the main thread owns from before the loop until the process ends. The main thread waits in a step on a futex word and runs only the calls of the worker; a call of another thread runs from a GLib idle source. A step returns the result that the worker wrote, so every callback answers synchronously; a script message is read in its step through forwarded calls, and its text is then handed to the goroutine of its webview. A callback that another thread enters runs on that thread. Before the loop the main goroutine runs the setup of `App.Run` on the main thread while no virtual machine exists; the run loop of the library runs the loop of Wails, hands its end to the worker and iterates the default context while a goroutine ends the process.

hosts.ko.md에는 같은 내용의 한국어 문단이 들어간다. 답이 필요 없는 callback은 record를 쓴 뒤 돌아온다는 이 절의 문장은 darwin에 대해 남고 "On Linux every callback is a step"을 얻는다(review A, 반론 8). `hostInstallMainThread`를 기술하는 [Linux 상태](../spec/hosts.ko.md#linux-상태)의 문단은 대신 library가 worker protocol과 host entry를 가진다고 명시한다.

## manifest 문장

`apps/wailsv3/go.mod`와 `packages/host/wailsv3/go.mod`, 그리고 F1798-328-6 뒤에는 `apps/mygo/go.mod`와 `packages/workbench-mygo/go.mod`의 purego `replace`:

> The replacement adds two hooks to purego: a callback that C enters calls an installed function in place of crosscall2, and a call of a function registered with RegisterFuncHandoff calls an installed function in place of syscallX. The host installs the main-thread protocol of the native library as the hooks, so that on Linux no Go code runs on a thread that JavaScriptCore suspends for a collection. Upstream purego offers no hook at these entries, so the replacement is permanent; it is revisited when purego offers such hooks or WebKitGTK installs its suspend handler with SA_ONSTACK.

Wails `replace`의 Linux 문장은 다음이 된다. "In the purego GTK 3 backend on Linux it binds the toolkit calls with RegisterFuncHandoff of the purego replacement, runs its loop through the run loop that the application installs, counts the worker that the application names as its main thread and removes the C worker of the cgo backend." Wails release가 replacement를 없앤다고 명시하는 마지막 문장은 다음이 된다. "The replacement stays while Wails runs Go code in GTK handlers on the main thread and holds the macOS and Windows changes above; it is revisited at each Wails release, and each patch branch is removed when that release carries its change."(review B, 반론 E)

## 변경

F1798-411과 F1798-328-5 경로의 하위 항목이며 순서대로다. 각각은 fork나 core의 기능 단위 하나다.

1. purego fork: fork 소유자가 upstream에서 repository `min-0-max/purego`를 만든다. tag `v0.11.1`에 기반한 patch branch `min-0-max/fix/main-thread-handoff/v0.11.1`: `callbackasm1`(amd64와 arm64, 정렬된 stack pointer)과 `syscall_SyscallN`의 hook 위치, `SetHandoff`, `RegisterFuncHandoff`, `SyscallXAddress`, `Crosscall2Address`. test는 Go와 assembly로만 한다. hook을 설치하지 않으면 upstream의 모든 purego test가 그대로 통과한다. callback hook은 정렬된 stack에서 `crosscall2`의 argument를 받고 다른 thread에서 `crosscall2`로 callback을 끝낸다. call hook은 block을 받고 `syscallX`로 call을 끝내며, 정수, float, stack, memory 결과가 그대로 전달된다. merge branch `min-0-max/soksak/v0.11.1`이 patch branch를 merge하고, 그 head는 fork 소유자가 만드는 tag `v0.11.1-soksak.2`을 받는다.
2. core library: `packages/native/src/platform/linux/main_thread.c`가 선택지 (d)의 protocol을 담는다. futex wait를 쓰는 방향마다 slot 하나, callback hook, idle runner를 가진 call hook, default context를 acquire하는 main-thread 시작, worker loop, run loop, worker와 main thread를 위한 task entry, worker query, protocol 오류 보고다. `hostRunOnWorker`와 `hostRunOnMain`은 item 6까지 `hostInstallMainThread`가 설치한 함수를 계속 호출한다. cgo Wails adapter가 이를 통해 [F]의 C worker를 설치하고, Go Linux module이 시작 때 이를 요구하며, Linux C test와 Linux module의 Go test가 test 함수를 설치하기 때문이다. 이것이 없으면 Linux host는 item 6까지 worker를 갖지 못한다. `packages/native/tests/platform/linux/main_thread_test.c`의 C test는 `crosscall2`와 `syscallX` 대신 test 함수로 protocol을 실행한다. main thread의 callback은 worker에서 실행된다. 다른 thread의 callback은 그곳에서 실행된다. step 안의 worker의 call은 slot을 통해 main thread에서 실행되고, 그것이 내보내는 callback은 nested step으로 실행된다. 다른 thread의 call은 idle source에서 실행되며 main thread가 step에서 기다리는 동안에는 실행되지 않는다. worker의 call이 도는 nested main loop는 다른 thread의 call을 실행하고, 그 call의 callback은 nested step으로 실행된다(N4). 찬 slot, 시작 전의 hook, 다른 thread가 worker에 넘기는 task는 message와 함께 process를 끝낸다. run loop는 끝을 worker에 넘기고 계속 돈다.
3. Wails fork, `min-0-max/fix/main-thread-worker/v3.1.0`의 새 commit: `v3/go.mod`가 purego를 `v0.11.1-soksak.2`로 replace한다. `puregogen/cgo.go`, `gtk3.json`, 생성된 purego GTK 3 파일이 [W]에서 그대로 돌아온다. `bindGTK3Symbol`과 `mustRegisterWebviewFunc`는 나열된 main-thread free 함수를 제외하고 `RegisterFuncHandoff`로 bind한다. Linux option은 run loop와 worker query를 받고 `appRun`과 `isOnMainThread`가 이를 쓴다. `DisableMainThreadDispatch`와 inline 경로가 제거된다. test는 purego GTK 3 build의 source를 읽고, S2의 선언된 위치 밖의 `purego.RegisterFunc`와 이유 없는 main-thread free 항목에서 실패한다. 다른 test는 test의 run loop와 worker query를 넘기고 `appRun`과 `isOnMainThread`가 이를 쓰는지 확인한다.
4. Wails fork: F1798-328-2의 C worker를 제거하고(`mainthread_linux.{c,h}`, 두 `callbacks_linux.c`, forward header, `mainthreadgen`, purego GTK 3 build의 guard), cgo GTK 3 파일은 [W]로 돌아가며, `v3/pkg/application/PUREGO_LINUX.md`와 `TESTING.md`는 application이 run loop와 worker query를 설치할 때 purego GTK 3 build가 규칙을 지키고 cgo build는 지키지 않는다고 명시한다.
5. Wails fork: merge branch `min-0-max/soksak/v3.1.0`이 patch branch를 merge하고, 그 head는 fork 소유자가 만드는 tag `v3.1.0-soksak.6`를 받는다.
6. core adapter: `apps/wailsv3/go.mod`와 `packages/host/wailsv3/go.mod`가 위 manifest 문장과 함께 `v3.1.0-soksak.6`를 pin하고 purego를 `v0.11.1-soksak.2`로 replace한다. adapter는 library main thread와 worker를 시작하고, hook을 설치하고, run loop와 worker query를 넘긴다. Go Linux module은 library의 host entry를 받는다. `hostRunOnWorker`와 `hostRunOnMain`은 protocol의 task entry를 실행하고, `hostInstallMainThread`, Linux의 host 함수 `installMainThread`와 `mainThreadInstalled`, 그리고 Linux C test와 Go test가 이를 통해 설치하는 test 함수는 제거된다. `linux && cgo` 파일과, `purego`와 `gtk3` 없는 Linux build용 파일은 이유와 함께 build를 실패시킨다. Linux의 `main_thread.go`와 `main_thread_refused.go`, `InstallMainThread`, cgo 설치를 제거한다. `check-linux-build`, bundle build, CI, release, `scripts/test-hosts.mjs`는 `CGO_ENABLED=0 -tags "purego gtk3"`를 쓴다. [hosts](../spec/hosts.ko.md#wails-host의-main-thread)는 위 규칙 문장을 받는다.
7. core CI: `ubuntu-26.04`의 Linux amd64 job이 `check-linux-build`, library의 C test, Linux module과 Wails adapter의 Go test를 실행한다. amd64를 확인하는 다른 job이 없기 때문이다(S9). release는 계속 `linux-arm64`만 빌드한다.
8. core: F1798-328-4의 main thread case가 Linux의 purego build에서 실행되고, F1798-410의 시작 check가 그 build를 시작한다.
9. mygo, F1798-328-5: Linux의 mygo 경로는 같다. mygo는 GTK와 WebKitGTK를 한 함수에서 bind하며(`internal/linux/ffi.go:95-100` [M]) 이 함수가 `RegisterFuncHandoff`를 받는다. 160개의 purego callback은 목록 없이 hook을 지나고, `gtk_main`(`internal/linux/ffi.go:681` [M])은 mygo adapter가 설치하는 library의 run loop를 통해 실행된다. F1798-328-5의 spike는 render signal 동안 main thread에서 context가 current인 `GtkGLArea`의 OpenGL call(`internal/gpu/gl/load_linux.go` [M])을 측정한다. 하나씩 약 1.4 µs에 forward하는 것과, main thread가 그 step에서 기다리는 동안 frame에 대해 worker에서 current로 만드는 것 중에서 frame 시간으로 결정한다.
10. mygo, F1798-328-6: mygo fork가 Linux GTK와 WebKitGTK call을 `RegisterFuncHandoff`로 bind하고, run loop와 worker query를 option으로 받고, purego를 `v0.11.1-soksak.2`로 replace한다. `apps/mygo/go.mod`와 `packages/workbench-mygo/go.mod`가 같은 replacement를 선언한다. mygo adapter는 Wails adapter처럼 library 함수를 설치한다. Linux에서의 mygo host 거부를 제거한다.

## 답한 반론

첫 version의 반론 중 여전히 적용되는 것:

- O1. main thread가 loop 전에 Go 코드를 실행한다. `App.Run`은 main goroutine에서 setup을 실행한다. 답: loop 전에는 process에 web view가 없다. Wails는 `Run` 전에 만든 각 window와 tray를 loop 시작까지 미루고(`runOrDeferToAppRun`, `v3/pkg/application/application.go:1058`과 `window_manager.go:71` [W]), web view가 생기기 전에는 JavaScriptCore 값을 만들지 않는다. main goroutine은 loop 시작부터 `runtime.cgocall`을 통해 library의 run loop에 머물러 `_Gsyscall`에 남고 SIGURG를 받지 않는다. runtime은 실행 중인 goroutine만 preempt하기 때문이다(`preempt.go`의 `suspendG`, `proc.go`의 `preemptone` [G]). run 전의 `BlockAsyncSignals`는 Go signal handler를 main thread에서 떼어 둔다(review A가 이를 확인했다). setup을 step으로 옮기면 모든 platform의 `App.Run`이 바뀌며 규칙에 필요하지 않다.
- O3. hook은 thread로 main thread를 판별한다. 답: library는 `pthread_self`를 그 시작이 loop 전에 main thread에서 기록한 값과 비교한다. glibc는 thread를 만들 때 `pthread_self`가 돌려주는 thread pointer를 정하고 이후 아무것도 바꾸지 않으며, `_cgo_init`이 있는 Go는 이를 정하지 않는다(S5).
- O7. Go preemption이나 collection이 step 중의 worker를 멈춘다. 답: step 중 worker goroutine은 보통의 Go를 실행하며, runtime은 worker thread의 signal stack에서 SIGURG로 이를 preempt한다. main thread는 자기 stack의 C에 머문다.
- O8. purego GTK 3 backend는 upstream에서 legacy이자 experimental로 표시된다(`v3/pkg/application/PUREGO_LINUX.md:12,16` [W]). 답: 그 표시는 backend가 opt-in이라는 뜻이다. [hosts](../spec/hosts.ko.md)는 cgo 없는 build를 요구하고, backend의 GTK 3 binding은 유지되는 cgo backend를 그 generator로 이식한 것이다(S1).
- O9. C worker를 제거하면 cgo GTK 3 build는 upstream 상태로 돌아간다. 답: core는 Linux에서 purego GTK 3 build만 빌드하고 다른 Linux build를 실패시킨다(항목 6). [F]의 cgo GTK 4 build는 이미 같은 상태다.
- O10. patch branch에서 C worker를 제거하면 tag `v3.1.0-soksak.3`이 pin하는 merge의 branch를 다시 쓴다. 답: 항목 3과 4는 목적이 계속 main-thread worker인 `min-0-max/fix/main-thread-worker/v3.1.0`의 새 commit이다. 어떤 commit도 다시 쓰지 않으며 이전 tag는 그 내용을 유지한다.
- O11. generator가 돌아오면 clang, `pkg-config`, GTK 3 header가 필요한 build 단계가 돌아온다. 답: 생성에만 필요하다(`v3/internal/puregogen/main.go:1-3` [W]). application build는 check-in된 결과를 쓴다.

선택지 (d)가 없애는 첫 version의 반론: O4(arm64의 X8. `syscallX`가 block에서 넣는다), O5(16을 넘는 stack word. `syscallX`가 block의 26개를 넘긴다), O6(AL. purego는 variadic float를 넘기지 않으므로 `syscallX`가 0으로 둔다). O2는 review A의 반론 1로 대체된다.

native library의 C protocol에 대한 반론:

- N1. C 코드가 Go runtime을 호출한다. 답: library는 worker에서 cgo의 C가 Go에 들어갈 때 호출하는 진입점인 `crosscall2`(S14)만 호출하며, worker의 goroutine은 cgo의 goroutine이 C call 안에서 기다리듯 purego call 안에서 기다린다. 그리고 goroutine을 쓰지 않는 argument 하나의 C 함수 `syscallX`(S5)를 호출한다. spike는 이 방식으로 fault 없이 Go에 56,120번 들어갔다.
- N2. Go나 library가 준비되기 전에 hook이 실행된다. 답: hook은 adapter가 `SetHandoff`를 호출할 때까지 0이며, 그 호출은 library가 load되고 main thread가 기록되고 worker가 loop에서 기다린 뒤에 온다. 그때까지 purego는 web view가 없는 동안 upstream처럼 동작한다.
- N3. hook 위치가 purego의 assembly에서 C를 호출한다. 답: 형태 C의 첫 실행은 stack이 16 byte로 정렬되지 않아 fault를 냈다(S14). hook 위치가 이를 정렬하고 되돌리며, patch test가 C-ABI hook으로 이를 확인한다. arm64에서는 `callbackasm1`의 frame이 stack을 정렬된 상태로 두고 R27은 hook 위치 전에 저장된다(S12).
- N4. forward된 call의 nested main loop가 idle source를 dispatch하므로 worker가 step에서 기다리는 동안 다른 thread의 record가 실행된다. 답: main thread는 그 record를 step 사이가 아니라 worker의 call 안에서 실행한다. 그것이 내보내는 callback은 기다리는 worker의 nested step이며, 각 record의 완료 word가 각 기다림을 자기 record에서 끝낸다. [F]의 C worker와, 어떤 worker를 쓰든 GTK가 같게 동작하며, library의 C test가 이를 다룬다.
- N5. Wails fork는 core 없이 자기 backend를 test할 수 없다. 답: hook과 run loop가 설치되지 않으면 fork는 upstream처럼 실행되고, 그 test는 test의 run loop와 worker query를 넘긴다. hook 자체는 purego fork에서, protocol은 library에서 test한다.
- N6. library가 Linux에서 Wails application의 의존성이 된다. 답: host는 이미 Linux의 모든 native 기능을 위해 이를 load한다(S8, S13). protocol은 library도 load도 더하지 않는다.

Review A. 각 답은 library의 C 코드에 적용된다.

1. main thread가 step에서 기다리는 동안 다른 thread의 list를 비우면 slot 하나의 교환이 깨진다. handler가 `hostRunOnWorker`를 호출하는 signal을 내보내는 goroutine의 call(`packages/native/src/platform/linux/host_api_document.c:50,210-216`, `host_api_appearance.c:11`, `foreign_top.c:309`, `v3/internal/assetserver/webview/request_lifetime_linux_purego.go:52,91` [W]의 toggle notification)은 첫 step이 열려 있는 동안 worker에 두 번째 step을 넘긴다. 답: 채택한다. main thread는 step에서 기다리는 동안 worker의 call만 실행한다. 다른 thread의 call은 C worker처럼(`mainthread_linux.c:115-132` [F]) default context의 idle source에서만 실행된다. 모든 record는 자기 완료 word를 가진다. [M]의 같은 결함은 아래 후속 항목이다.
2. 종료. 답: 선택지 (d)의 library run loop로 채택한다. main thread는 loop 뒤에도 default context를 유지하고 돌며, `ended`는 곧바로 돌아오고 `os.Exit`로 끝나는 goroutine에서 종료를 시작하며, `DisableMainThreadDispatch`와 inline 경로는 제거된다.
3. default context. 답: 채택한다. library의 시작이 loop 전에 main thread에서 이를 acquire한다(S11). spike가 이를 하며, 이것이 없으면 main thread가 context를 소유하지 않을 때마다 다른 goroutine의 call이 그 goroutine의 thread에서 실행된다.
4. 다른 thread에서 들어온 callback과 26번째 callback인 X error handler. 답: callback hook은 main thread 밖에서 `crosscall2`를 호출하며(spike에서 이런 진입 20,000개), hook은 목록 없이 모든 callback을 다룬다(S3).
5. main thread에서 Go 코드 없이 protocol 오류를 보고한다. 답: 채택한다. library가 message를 `write`로 쓰고 `abort`를 호출한다.
6. CI와 release는 arm64에서만 실행된다. 답: 항목 7의 Linux amd64 CI job으로 채택한다. Linux 개발 system이 amd64이고 spike가 그곳에서 실행되었으므로 amd64를 유지하며, release 범위는 `linux-arm64`로 남는다.
7. arm64 R27. 답: 채택한다. `callbackasm1`은 hook 위치 전에 R27을 저장하고(S12), C compiler는 library의 함수에서 R19부터 R28을 보존하며, C가 호출하는 다른 assembly는 없다.
8. [Hosts](../spec/hosts.ko.md#wails-host의-main-thread)는 script message가 record를 쓴 뒤 돌아온다고 명시하는데 설계는 동기적으로 답한다. 답: Linux에서는 모든 callback이 step이다. script message의 `JSCValue`는 emission 동안만 유효하고 main thread에서 읽히기 때문이다. 위 규칙 문장이 이를 명시하고 darwin 문장은 남는다.

Review B:

- O-A. 규칙을 JavaScriptCore의 등록된 thread로 명시한다. 답: 위 규칙 문장에 채택한다. darwin은 D3의 규칙을 유지한다.
- O-B. signal-mask gate. 답: 기각된 대안의 이유로 채택하지 않는다.
- O-C. (a)의 비용이 약 열 배 낮았다. 답: S7의 줄 수로 확인했다. (a)의 비용을 다시 쓰고, (d)의 비용은 spike로 측정했다.
- O-D. 선택지 (d). 답: spike가 forward 비용이 (a)와 같고 collection 중에 main thread에서의 Go callback 진입이 없음을 보인 뒤 채택한다. 그 protocol은 native library의 C이며(S13), assembly 형태와 같게 측정되었다.
- O-E. Wails의 manifest 문장은 release가 replacement를 없앤다고 명시한다. 답: 위 manifest 문장에 채택한다.
- O-F. purego 안내서의 path. 답: `v3/pkg/application/PUREGO_LINUX.md`로 고쳤다.

## 후속: mygo D3의 exchange는 step 중에 queue의 record를 실행한다

이는 F1798-411과 별개인 Darwin의 [M] 결함이며, F1798-328-5의 후속으로 checklist에 더한다.

- 입력: mygo host에서 main thread가 step S1을 위해 `exchange`에서 기다리는 동안 goroutine이 main thread로 call을 forward하고, 그 call이 trampoline에 동기적으로 들어가는 delegate method나 notification을 보낸다.
- 동작: main thread의 `exchange`는 기다림의 각 round에서 queue의 record를 실행한다(`worker_darwin_amd64.s:79-83` [M]의 `drainQueue`). queue의 call이 trampoline에 들어가고, 그 nested `exchange`는 worker가 아직 S1을 실행하는 동안 두 번째 step S2를 worker의 slot에 넘긴다. S1이 forward call 없이 끝나면 worker는 S1을 main thread의 slot에 돌려준다(`worker_darwin_amd64.s:171-185` [M]). nested `exchange`는 S2를 기다리다 S1을 받고 위반으로 process를 끝내거나(`worker_darwin_amd64.s:116-129` [M]), worker가 S2를 돌려줄 때 main thread의 slot이 차 있음을 발견한다(`worker_darwin_amd64.s:196-203` [M]).
- 기대: 선택지 (d)처럼 main thread는 step에서 기다리는 동안 worker의 forward call만 실행하고, queue의 record는 step에서 기다리지 않을 때 run loop source에서만 실행한다. test는 step 중에 goroutine에서 trampoline에 들어가는 call을 forward하고, step과 nested step이 모두 끝난다.
