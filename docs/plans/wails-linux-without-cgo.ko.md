# cgo 없는 Linux의 Wails

[English](wails-linux-without-cgo.md)

이 제안은 F1798-411을 결정한다. 즉 Linux amd64와 arm64에서 Wails v3.1.0의 purego GTK 3 backend가 cgo 없이 main thread에서 Go 코드를 실행하지 않는 방법이다. [Hosts](../spec/hosts.ko.md)는 Wails application, 그 framework adapter, Wails fork가 Linux에서 `CGO_ENABLED=0`으로 빌드되기를 요구하고, [main-thread 규칙](../spec/hosts.ko.md#wails-host의-main-thread)은 main thread에서 Go 코드가 실행되지 않기를 요구한다. 승인된 내용이 [hosts](../spec/hosts.ko.md)에 들어가고 F1798-411의 하위 항목이 checklist에 들어가면 이 제안을 지운다.

## 출처

각 출처는 고정된 version에서 읽었고, 아래의 모든 인용은 그 version의 `file:line`이다.

- Wails upstream: `github.com/wailsapp/wails`의 tag `v3.1.0`, `[W]`로 인용한다.
- Wails fork: `github.com/min-0-max/wails`의 tag `v3.1.0-soksak.3`. `min-0-max/fix/main-thread-worker/v3.1.0`을 merge한 `min-0-max/soksak/v3.1.0`의 head이며 `[F]`로 인용한다.
- mygo fork: module `github.com/min-0-max/mygo`의 `v0.7.4-244-g4abb83d-soksak.32`, directory `internal/darwin/mainthread`. [hosts](../spec/hosts.ko.md#결정)의 D3 구현이며 `[M]`으로 인용한다.
- purego `v0.11.1`. `v3/go.mod:15` [W]가 요구하는 version이며 `[P]`로 인용한다.
- Go runtime go1.26.0. `v3/go.mod:3` [W]의 version이며 `[G]`로 인용한다.
- 이 제안의 commit 시점의 이 repository. path로 인용한다.

## 사실

- S1. [W]의 purego GTK 3 backend는 cgo backend에서 생성된다. `v3/internal/puregogen/cgo.go:35-40` [W]는 `linux_cgo_gtk3.go`와 `application_linux_gtk3.go`(`v3/internal/puregogen/gtk3.json:7-10` [W])를 기계적으로 이식한다. 각 `C.f`는 `registerGTK3Functions`가 `bindGTK3Symbol`로 bind하는 변수 `_Cfunc_f`가 되고(`cgo.go:163-167` [W]), `//export`의 각 C function pointer는 `purego.NewCallback(f)`가 된다(`cgo.go:160-162` [W]). 생성 결과에는 183개의 binding과 14개의 callback이 있다(`v3/pkg/application/linux_purego_gtk3_bindings_generated.go:995-1010` [W]).
- S2. application package의 모든 GTK 3 symbol은 한 함수 `bindGTK3Symbol`(`v3/pkg/application/linux_purego_gtk3_shims.go:47-54` [W])에서 bind되며, `registerGTK3Functions`, shim 표(`shims.go:57-73` [W]), drag 함수(`v3/pkg/application/linux_purego_gtk3_drag.go:24-36` [W])가 이를 호출한다. asset server는 28개의 WebKit과 GLib symbol을 `mustRegisterWebviewFunc`(`v3/internal/assetserver/webview/mainthread_linux_purego.go:45-51` [W])에서 bind하고, `operatingsystem`은 세 WebKit version getter를 bind한다(`v3/internal/operatingsystem/webkit_linux_purego.go:42-50` [W]).
- S3. purego GTK 3 build의 callback은 한 번 만들어지는 고정된 집합이다. 생성된 14개, drag callback 6개(`linux_purego_gtk3_drag.go:50-131` [W]), shim callback 3개(`linux_purego_gtk3_shims.go:213,232,241` [W]), asset server의 main-thread invocation(`mainthread_linux_purego.go:107` [W]), request의 toggle notification(`v3/internal/assetserver/webview/request_lifetime_linux_purego.go:91` [W])으로 모두 25개다. `PUREGO_LINUX.md:32` [W]가 고정된 집합을 명시한다.
- S4. purego callback은 호출한 thread에서 Go에 들어간다. `callbackasm1`이 argument register를 저장하고 `crosscall2`를 호출하며(`sys_amd64.s:137-188` [P], `sys_unix_arm64.s:11-60` [P]), `internal/fakecgo/asm_amd64.s:13` [P]의 `crosscall2`가 `runtime.cgocallback`을 호출하고, `cgocallback`은 `m.curg`의 stack으로 전환한다(`runtime/asm_amd64.s:1043-1130` [G]). `g_application_run` 아래의 main thread에서 그것은 main goroutine이며, `v3/pkg/application/init_desktop.go:10` [W]가 이를 main thread에 고정한다. purego는 한 process에서 최대 2000개의 callback을 만든다(`syscall_unix.go:44` [P]).
- S5. purego call은 호출한 thread의 system stack에서 실행된다. `syscallX`는 argument register, 26개의 stack word, AL = 0을 넣고 함수를 호출한다(`sys_amd64.s:41-117` [P]). arm64에서는 memory에 놓이는 결과의 주소인 X8도 넣는다(`sys_arm64.s:62` [P]). cgo 없이 `internal/fakecgo`가 `_cgo_init`을 제공하므로 main thread의 system stack은 그 thread 자신의 stack이다. `runtime/asm_amd64.s:223-250` [G]는 `_cgo_init`이 있으면 `settls`를 건너뛰고, `internal/fakecgo/go_linux.go:72-75` [P]는 그 stack의 경계를 pthread attribute에서 정한다. 따라서 glibc가 정한 thread pointer(amd64의 `%fs:0`, arm64의 `TPIDR_EL0`)는 thread마다 고유하게 남고 Go는 이를 바꾸지 않는다.
- S6. F1798-328-2는 worker를 C로 만들었다. fork에는 `v3/internal/mainthread/mainthread_linux.{h,c}` [F]가 있다. 하나의 lock, 두 queue, 두 condition을 쓰는 `wailsRunOnWorker`(`mainthread_linux.c:115-132` [F])와 `wailsRunOnMain`(`mainthread_linux.c:158-190` [F]), 22개의 C wrapper(`v3/pkg/application/callbacks_linux.c:16-35` [F]와 `v3/internal/assetserver/webview/callbacks_linux.c` [F]), `v3/internal/mainthreadgen` [F]이 7개의 `*_forward.h` header에 만든 234개 함수의 생성된 `wailsMain_*` forward 249개와 main-thread free로 나열된 11개 함수(`mainthreadgen/forward.go:33-47` [F]), loop를 실행한 뒤 끝을 worker에 넘기는 `run_application`(`v3/pkg/application/linux_cgo_gtk3.go:98-106,615-649` [F]), purego GTK 3 build를 거부하는 guard(`v3/internal/buildguard/guard_purego_gtk3.go` [F])다. fork는 `puregogen/cgo.go`, `gtk3.json`, 생성된 purego GTK 3 파일을 지웠다. 이것들은 cgo를 필요로 한다.
- S7. D3은 [M]에서 assembly로 구현되어 있다. 생성된 2048개 entry의 표가 있고 각 entry는 자기 index를 넣고 `trampolineCommon`으로 분기한다(`gen_trampolines.go:16-26` [M]). `trampolineCommon`은 argument register, AL, xmm0부터 xmm7, 16개의 stack word를 main thread stack의 record에 저장해 worker에 넘기고, 다른 thread에서는 target으로 jump한다(`worker_darwin_amd64.s:239-362` [M]). `exchange`는 방향마다 slot 하나로 record를 넘기고 기다리는 동안 상대편의 record를 실행한다(`worker_darwin_amd64.s:16-203` [M]). `callRecord`는 record가 기술하는 call을 한다(`record_darwin_amd64.s:6-87` [M]). `runApp`은 main thread에서 Go 코드 없이 event loop와 그 앞뒤의 step을 실행한다(`worker_darwin_amd64.s:402-433` [M]). worker는 자기 thread에 고정된 goroutine으로 `purego.SyscallN(exchangeAddress(), 0)` 안에서 기다리므로(`worker_darwin.go:310-331` [M]), worker가 실행하는 callback은 worker에서 `crosscall2`를 통해 Go에 들어간다. arm64 record는 X8을 보관하고(`record_darwin_arm64.go:20-24` [M], `worker_darwin_arm64.s:246` [M]) thread pointer를 Darwin의 register인 `TPIDRRO_EL0`에서 읽는다(`worker_darwin_arm64.s:6-9` [M]). Linux는 이를 `TPIDR_EL0`에 둔다.
- S8. core의 native library는 설치된 두 함수 `hostRunOnWorker(task, context)`와 `hostRunOnMain(task, context)`를 받고(`packages/native/src/platform/linux/main_thread_linux.h:16-17`), Go Linux module은 그 주소와 worker query를 `InstallMainThread`로 받는다(`packages/host/go/src/platform/linux/native.go:75-88`). Wails adapter는 이를 cgo로 설치하고(`packages/host/wailsv3/src/platform/linux/main_thread.go:1-36`) cgo 없는 build를 거부하며(`packages/host/wailsv3/src/platform/linux/main_thread_refused.go`), `Makefile:411-423,443-444,939-943`은 Wails를 `CGO_ENABLED=1 -tags gtk3`으로 빌드한다.
- S9. CI와 release의 Linux job은 `ubuntu-26.04-arm`에서 실행된다(`.github/workflows/ci.yml:363,429`, `.github/workflows/release.yml:219`).

## 선택지

### (a) D3을 따른 Wails fork의 assembly trampoline

fork의 package `v3/internal/mainthread`는 amd64와 arm64의 `linux && purego && gtk3`용으로 빌드되며 Go와 assembly만 담는다.

- GTK signal handler는 callback trampoline을 통해 worker에 들어간다. `mainthread.Callback(name, purego.NewCallback(f))`는 생성된 표의 빈 entry를 잡아 purego callback을 target으로, 이름과 함께 저장하고 entry의 주소를 돌려준다. GTK가 main thread에서 entry를 호출하면 entry는 argument register와 stack word를 main thread stack의 record에 저장하고 `exchange`로 worker에 넘긴다. `exchange`는 `futex` system call로 futex word에서 기다리며 그동안 worker가 forward하는 call을 실행한다. worker는 purego callback을 함수로 하여 `callRecord`를 실행하고, 이는 worker에서 `crosscall2`로 Go에 들어가며, 결과 register를 저장하고 record를 돌려준다. entry는 결과 register를 GTK에 돌려주므로 `delete-event`, `key-press-event`, `permission-request`는 동기적으로 답하고, emission이 기다리므로 script message의 `JSCValue`는 유효하게 남는다.
- worker에서 Go가 하는 toolkit call은 forward trampoline을 통해 main thread에서 실행된다. `bindGTK3Symbol`, `mustRegisterWebviewFunc`, `operatingsystem` binder는 `mainthread.Forward(name, symbol)`로 등록하며, 이는 symbol을 target으로 하는 forward entry의 주소를 돌려준다. purego는 이전처럼 Go argument를 register에 넣고 entry를 호출한다. worker에서 entry는 register를 record에 저장해 main thread에 넘기고, main thread는 `callRecord`를 실행한 뒤 결과 register(amd64의 rax, rdx, xmm0, xmm1, arm64의 x0, x1, v0부터 v3, memory 결과를 위한 X8 보관)를 돌려준다. main thread에서 entry는 symbol로 jump한다. 어느 쪽도 아닌 thread에서 entry는 record를 main thread의 list에 더하고 그 futex word를 깨운 뒤, list를 실행하는 assembly 함수로 `g_main_context_invoke`를 호출하고 record의 futex word에서 기다린다. main thread는 `exchange`에서 기다리는 동안에도 list를 실행한다. main thread가 필요 없는 함수는 `mainthreadgen/forward.go:33-47` [F]처럼 이유와 함께 나열되어 직접 bind된다: `g_malloc`, `free`, `g_free`, `g_idle_add`, `g_main_context_invoke`, `g_timeout_add_full`, 세 WebKit version getter.
- loop: cgo source의 `appRun`은 [F]처럼 나뉘어 loop가 C 함수 `run_application`이 되고, generator는 이를 `mainthread.RunLoop(symbol, application, ended)`를 호출하는 shim으로 이식한다. `RunLoop`은 main thread에서 `g_application_run`을 호출한 뒤 step `ended(status)`를 worker에 넘기는 assembly의 C 함수이며, `ended`는 `linux_purego_gtk3_generated.go:113-121` [W]의 `appRun`이 loop 뒤에 실행하는 일을 실행하고 [F]의 `goApplicationEnded`처럼 `os.Exit`로 process를 끝낸다. loop가 시작된 뒤 main thread는 Go 코드를 실행하지 않는다. loop 전 `App.Run`의 Go 코드는 [F]처럼 process에 web view가 없는 동안 main thread에서 실행된다.
- core를 위해 package는 `pkg/application`의 export된 함수로 C에서 호출 가능한 세 주소를 준다. `task(context)`를 step으로 실행하는 `hostRunOnWorker`라는 이름의 worker entry, worker에서 main thread로 `task(context)`를 실행하는 main entry, worker query다. adapter는 이를 cgo 없이 `InstallMainThread`로 설치한다.
- F1798-328-2에서 유지: protocol(callback마다 step, 동기 답, main thread가 기다리는 동안의 forward call, worker에서의 process 종료, foreign thread의 callback과 main thread가 기다리지 않을 때의 forward에 대한 entry 이름을 담은 process 종료), worker에서 true인 `isOnMainThread`, asset server dispatch, 새 package로 옮긴 protocol test. 교체: `mainthread_linux.{c,h}`는 assembly로, 22개의 C wrapper는 callback trampoline으로, 249개의 C forward는 forward trampoline으로, `mainthreadgen`의 구조 test는 purego binding의 test로. 제거: C 파일, forward header, `mainthreadgen`, `appRun` 분할 외의 `linux_cgo_gtk3.go` cgo 변경, purego GTK 3 build를 거부하는 guard. `puregogen/cgo.go`, `gtk3.json`, 생성된 purego GTK 3 파일은 돌아온다.
- 위험. purego 한도: 2000개 중 25개의 callback이 entry 하나씩을 쓰므로 표는 callback entry 64개와 binding이 필요한 만큼의 forward entry를 두고, 표를 넘는 binding은 `worker_darwin.go:691` [M]처럼 그 이름과 함께 panic한다. signal: main thread는 자기 stack의 assembly에서 기다리므로 WebKit suspend handler는 thread stack 안에서 stack pointer를 찾고 thread를 suspend한다. `futex`는 signal 뒤 `EINTR`을 돌려주고 loop는 word를 다시 확인한다. 재진입: forward call이 내보내는 callback(`gtk_widget_destroy`의 `destroy`, `gtk_dialog_run`이나 menu의 nested loop)은 worker가 자기 forward에서 기다리는 동안 worker에 도착하고, worker는 [M]의 `exchange`처럼 이를 nested step으로 실행한다. 종료: worker가 process를 끝낸다. loop 뒤 goroutine의 forward는 main context를 소유한 thread가 없을 때 [F]처럼 호출한 thread에서 실행된다. arm64: Linux는 thread pointer를 `TPIDRRO_EL0`가 아니라 `TPIDR_EL0`에 두고, record는 X8과 v0부터 v3을 보관하며, Go는 R18을 예약하고 entry는 R16을 쓴다. assembly는 두 architecture의 새 코드이며 그 test로만 확인된다(S9).

### (b) purego로 load하는 shared object의 C trampoline

- handler와 forward는 (a)처럼 동작하되 C로 쓴다. callback마다 C 함수가 argument를 worker에 넘기고 C runner가 forward call을 실행한다.
- C 함수는 [F]의 생성된 249개 forward처럼 signature마다 C 함수 하나를 두거나 libffi 같은 call library를 쓰지 않고는 임의 signature의 call을 forward할 수 없다.
- object는 C compiler와 architecture별 build를 필요로 하고, application은 이를 함께 배포하고 실행 시 찾아야 한다. `PUREGO_LINUX.md:19-21` [W]는 purego backend에 C toolchain이 관여하지 않는다고 명시한다. 이는 fork가 purego backend처럼 `CGO_ENABLED=0`으로 빌드되어야 한다는 [hosts](../spec/hosts.ko.md)의 요구와 충돌한다.
- core native library는 이미 purego로 load되고 queue와 두 hook을 가지지만(S8), hook은 framework가 설치한 함수를 실행한다. library에는 worker가 없고, F1798-328의 결정은 worker를 framework에 둔다. worker를 library로 옮기면 fork가 core의 library를 호출하게 되며, 이는 repository 경계가 금지한다(library의 어떤 파일도 Wails를 명명하지 않고, fork는 core에 의존하지 않는다). interface를 통해 library 함수를 fork에 설치하면 fork는 core 없이 자기 backend와 test를 실행할 수 없다.
- 유지, 교체, 제거: F1798-328-2의 C는 유지되지만 shared object로 옮겨지고, cgo 설치는 `dlopen`으로 교체된다.
- 위험: 재진입과 종료는 (a)와 같고, 여기에 Go 코드와 object 사이의 version 일치와 load path가 더해진다.

### (c) GLib closure, GLib marshaller, libffi

- GLib는 signal handler를 emit하는 thread에서 실행한다. `g_closure_invoke`가 marshaller를 호출하고 marshaller가 C 함수를 호출한다(libffi를 통한 `g_cclosure_marshal_generic`). GLib나 GTK의 어떤 함수도 emission을 다른 thread에 넘기고, 그 thread의 call을 실행하면서 답을 기다리지 않는다. `g_main_context_invoke`와 `g_idle_add`는 비동기이고 context의 소유자에서 실행되며, `g_task_run_in_thread_sync`는 main thread를 `g_cond_wait`에 묶으므로 task thread의 toolkit call은 자신을 기다리는 main thread를 기다리게 된다. 기다림으로 nested main loop를 쓰면 handler 중에 context의 모든 source가 실행되어 event 순서가 바뀐다.
- libffi는 일반 call(`ffi_call`)과 closure(`ffi_prep_closure_loc`)를 주지만, closure의 함수는 호출한 thread에서 실행되는 C 함수이므로 다시 purego를 통한 Go이거나 (a) 또는 (b)의 함수가 된다. libffi는 (a)에서 register marshalling만 없애며, 그 대가로 soname이 배포판마다 다른 의존성이 생긴다.
- purego의 call과 callback 경로의 hook은 process의 모든 purego call을 바꾸며, 여기에는 forward 없이 worker에서 실행되어야 하는 core의 native library call도 포함된다. 또한 interface(`NewCallback`, 임의 주소의 `RegisterFunc`)가 이미 (a)를 허용하는데도 purego fork를 필요로 한다.
- 유지, 교체, 제거: 이 중 어느 것도 완전한 mechanism이 아니므로 (c)는 (a)나 (b)에 더해질 뿐 아무것도 교체하지 않는다.

## 결정

선택지 (a). 이유:

1. purego backend가 요구하는 대로 `CGO_ENABLED=0`으로 빌드되고 C toolchain이 필요 없다(S5, `PUREGO_LINUX.md:19-21` [W]).
2. purego를 바꿀 필요가 없다. callback은 purego callback이고 forward는 purego call이며 주소만 다르다(S1, S2).
3. hook은 세 binding 함수와 S3의 callback 위치다. [W]의 generator는 purego backend를 cgo source의 이식으로 유지한다.
4. protocol은 test가 다루는 F1798-328-2의 것이고, mechanism은 [M]이 구현하고 mygo host가 macOS에서 실행하는 D3의 것이다.
5. fork는 core의 어떤 것에도 의존하지 않고, core는 fork의 Go interface로 함수를 설치한다(S8).

(a)의 비용은 [M]처럼 architecture당 약 600줄인 amd64와 arm64의 assembly(S7)와, toolkit call마다의 forward, 즉 두 번의 futex wake로 된 한 번의 교환이며, 이는 D3이 mygo에 대해 측정하는 비용이다.

## 변경

F1798-411의 하위 항목이며 순서대로다. 각각은 fork나 core의 기능 단위 하나다.

1. fork, patch branch `min-0-max/fix/main-thread-worker/v3.1.0`: amd64와 arm64의 `linux && purego && gtk3`용 package `v3/internal/mainthread`. `exchange`, callback 표와 forward 표, `callRecord`, `RunLoop`, futex 대기, main thread의 list, 세 host entry와 그 Go 쪽, 그리고 protocol test를 담는다. test: main thread의 callback은 worker에서 실행되고, worker의 forward는 main thread에서 실행되며, forward 중의 callback은 nested step으로 실행되고, goroutine의 forward는 main thread에서 실행되며, 정수, float, stack word, memory 결과의 argument와 결과가 그대로 전달되고, foreign thread의 callback과 main thread가 기다리지 않을 때의 forward는 그 이름과 함께 process를 끝낸다.
2. fork: `puregogen/cgo.go`, `gtk3.json`, 생성된 purego GTK 3 파일이 [W]에서 돌아오고, generator는 callback마다 `mainthread.Callback`을 내보내며, `bindGTK3Symbol`, `mustRegisterWebviewFunc`, `operatingsystem` binder는 나열된 main-thread free 함수를 제외하고 `mainthread.Forward`로 bind하고, S3의 손으로 쓴 callback은 `mainthread.Callback`을 거치며, 분할된 `appRun`의 C 함수 `run_application`은 `RunLoop`을 호출하는 나열된 shim이고, `isOnMainThread`는 worker에서 true다. test는 `mainthread.Callback` 밖의 `purego.NewCallback`과, list가 명명하지 않은 `Forward` 밖의 binding에서 실패한다. `puregogen -check`가 통과한다.
3. fork: F1798-328-2의 C worker를 제거하고(`mainthread_linux.{c,h}`, 두 `callbacks_linux.c`, forward header, `mainthreadgen`, purego GTK 3 build의 guard), cgo GTK 3 파일은 generator가 이식하는 `appRun` 분할을 제외하고 [W]로 돌아가며, `PUREGO_LINUX.md`와 `TESTING.md`는 purego GTK 3 build가 규칙을 지키고 cgo build는 지키지 않는다고 명시한다.
4. fork: `pkg/application`이 `linux && purego && gtk3`에서 세 host entry의 주소를 export한다. merge branch `min-0-max/soksak/v3.1.0`이 patch branch를 merge하고, 그 head는 fork 소유자만 만드는 release tag `v3.1.0-soksak.4`를 받는다.
5. core: pin을 `v3.1.0-soksak.4`로 옮긴다. adapter는 cgo 없이 entry를 설치한다. `linux && cgo` 파일과, `purego`와 `gtk3` 없는 Linux build용 파일은 이유와 함께 build를 실패시킨다. `main_thread_refused.go`와 cgo 설치를 제거한다. `check-linux-build`, bundle build, CI, release, `scripts/test-hosts.mjs`는 `CGO_ENABLED=0 -tags "purego gtk3"`를 쓴다. [hosts](../spec/hosts.ko.md#wails-host의-main-thread)는 assembly worker를 명시한다.
6. core: F1798-328-4의 main thread case가 Linux의 purego build에서 실행되고, F1798-410의 시작 check가 그 build를 시작한다.

## 답한 반론

- O1. main thread가 loop 전에 Go 코드를 실행한다. `App.Run`은 main goroutine에서 setup을 실행하고 `g_application_run`은 Go로 돌아온다. 답: `RunLoop`은 loop를 실행하고 끝을 worker에 넘기는 하나의 C 함수이므로 loop가 시작된 뒤 main thread에서 Go 코드는 실행되지 않는다. loop 전에는 process에 web view가 없다. Wails는 `Run` 전에 만든 각 window와 tray를 loop 시작까지 미루고(`runOrDeferToAppRun`, `v3/pkg/application/application.go:1058`과 `window_manager.go:71` [W]), web view가 생기기 전에는 JavaScriptCore 값을 만들지 않는다. 이는 [F]의 상태이며 F1798-328-4의 main-thread sampler가 확인한다. [M]의 `runApp`처럼 setup을 step으로 옮기면 모든 platform의 `App.Run`이 바뀌며 규칙에 필요하지 않다.
- O2. asset server goroutine의 forward는 step에서 worker를 기다리는 main thread를 기다리고, step은 그 goroutine을 기다린다. 답: main thread는 `exchange`에서 기다리는 동안 [M]의 `drainQueue`(`worker_darwin_amd64.s:79-83,205-232` [M])처럼 다른 thread의 list를 실행하므로 forward는 step의 끝을 기다리지 않는다. 이는 `wailsServe`가 worker의 queue만 실행하는 [F]의 C worker에 있는 deadlock을 없앤다.
- O3. trampoline은 thread pointer로 main thread를 판별하는데, signal handler나 이후의 `arch_prctl`이 이를 바꿀 수 있다. 답: glibc는 thread를 만들 때 thread pointer를 정하고 이후 아무것도 바꾸지 않는다. `_cgo_init`이 있는 Go는 이를 정하지 않으며(S5), 주소는 loop 전에 main thread에서 기록된다.
- O4. arm64에서 memory 결과나 homogeneous float aggregate를 돌려주는 함수는 결과를 잃는다. 답: record는 `record_darwin_arm64.go:20-24` [M]처럼 X8을 보관하고 결과 register는 v0부터 v3을 포함한다. 항목 1의 protocol test가 두 architecture에서 memory 결과와 float 결과를 확인하고, CI는 arm64에서 실행된다(S9).
- O5. 정수 argument 6개와 stack argument 16개를 넘는 binding은 꼬리를 잃는다. `syscallX`는 26개의 stack word를 넘기고 record는 16개를 복사하기 때문이다. 답: 항목 2의 test가 forward되는 각 binding의 signature를 읽고 16 stack word를 넘으면 실패한다. GTK 3 build에서 가장 큰 것은 argument 8개의 `gtk_file_chooser_dialog_new`다(`linux_purego_gtk3_shims.go:30` [W]).
- O6. variadic call이 AL을 잃는다. 답: entry는 `worker_darwin_amd64.s:247,267` [M]처럼 AL을 보관하고, purego는 AL을 0으로 둔다(`sys_amd64.s:114` [P]).
- O7. Go preemption이나 collection이 step 중의 worker를 멈춘다. 답: step 중 worker goroutine은 보통의 Go를 실행하며, runtime은 worker thread의 alternate signal stack에서 SIGURG로 이를 preempt한다. main thread는 purego가 시작한 call 안에 머물며 멈추지 않는다. 이는 [F]와 [M]의 상태다.
- O8. purego GTK 3 backend는 upstream에서 legacy이자 experimental로 표시된다(`PUREGO_LINUX.md:12,16` [W]). 답: 그 표시는 backend가 opt-in이라는 뜻이다. [hosts](../spec/hosts.ko.md)는 cgo 없는 build를 요구하고, backend의 GTK 3 binding은 유지되는 cgo backend를 그 generator로 이식한 것이므로(S1) 다음 생성이 cgo source의 수정을 그 안에 옮긴다.
- O9. C worker를 제거하면 cgo GTK 3 build는 main thread에서 Go 코드가 실행되는 upstream 상태로 돌아간다. 답: core는 Linux에서 purego GTK 3 build만 빌드하고 다른 Linux build를 실패시킨다(항목 5). fork는 core가 쓰는 backend마다 worker 하나를 두며, [F]의 cgo GTK 4 build는 이미 같은 상태다.
- O10. patch branch에서 C worker를 제거하면 tag `v3.1.0-soksak.3`이 pin하는 merge의 branch를 다시 쓴다. 답: 항목 1부터 3은 목적이 계속 main-thread worker인 `min-0-max/fix/main-thread-worker/v3.1.0`의 새 commit이다. 어떤 commit도 다시 쓰지 않으며 이전 tag는 그 내용을 유지한다.
- O11. generator가 돌아오면 clang, `pkg-config`, GTK 3 header가 필요한 build 단계가 돌아온다. 답: 생성에만 필요하다(`v3/internal/puregogen/main.go:1-3` [W]). application build는 check-in된 결과를 쓰고, `puregogen -check`는 core의 native library도 필요로 하는 GTK 3 development header가 있는 Linux system에서 실행된다.
