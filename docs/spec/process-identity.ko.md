# Process display identity

선언된 sidecar를 나타내는 child process는 domain runtime을 초기화하기 전에 display name, 곧 시스템의 process 목록이 그 process를 보여 주는 이름을 설정한다. macOS에서는 LaunchServices display name이고 Linux에서는 process title이다([Linux](#linux)). Process 선언은 완전한 표시 identity URI를 제공한다. 표시 identity는 package name, dependency key, executable path, executable basename과 별개다. Process는 executable path와 bundle identity를 바꾸지 않는다.

Core는 macOS 구현을 공개 header가 `include/`에 있는 package `packages/process-identity`의 `src/platform/darwin/`에, Linux 구현을 `src/platform/linux/`에 둔다. 그 Makefile은 자신을 실행하는 시스템의 구현을 build한다. macOS build는 versioned private package `@soksak/native-process-identity-darwin`이고, 그 version은 `package.json`이 선언하는 version이다. 그 Makefile이 쓰는 pkg-config file도 같은 version을 선언하고, `scripts/check-versions.mjs`는 둘 다 core release와 같은지 검사한다. Sidecar repository는 이를 Git subdirectory dependency (`path:/packages/process-identity`)로 pin한다. `os` 선언은 `darwin`이므로 다른 시스템의 package manager는 이를 건너뛰고, 그 release file은 macOS build를 담는다. Core fixture sidecar는 각 시스템에서 이 folder 자체를 build한다([plugin processes](plugin-processes.ko.md#검증-경계)). Package `prepare` script가 static library, public C header, relocatable pkg-config metadata를 만든다. Sidecar build system은 이를 명시적 build dependency로 소비해 정적으로 link한다. 결과 executable은 이 package, static library, core checkout path에 runtime 의존성이 없다. pkg-config link flags에는 필요한 macOS system framework가 유지된다.

Sidecar의 host-supplied `display_name`은 선언된 `displayName` URI `soksak://sidecar/<id>`와 정확히 같아야 한다. Public function:

```c
int soksak_process_set_display_name(
    const char *display_name,
    char *error,
    size_t error_capacity);
```

`display_name`은 정확한 prefix `soksak://sidecar/`와 영문 소문자로 시작하고 영문 소문자, 숫자, 하이픈만 포함하는 하나의 lowercase identifier segment (`[a-z][a-z0-9-]*`)를 가진 NUL-terminated ASCII URI여야 한다. macOS에서 함수는 LaunchServices registration 성공, 현재 process ASN 확인, display name 설정 성공, 요청 값과 정확히 일치하는 readback 뒤에만 `0`을 반환한다. 잘못된 argument/identity 또는 그 시스템의 단계 오류에는 nonzero를 반환한다. 실패 시 `error`와 `error_capacity`가 허용하면 실패한 operation과 status를 명시한 NUL-terminated 진단을 쓴다. Caller는 nonzero를 startup failure로 처리하고 진단을 보고하며 generic process name으로 계속 실행하지 않는다.

Artifact의 pkg-config 파일은 설치된 자기 위치를 기준으로 include와 static library 경로를 해석한다. Package build는 절대 core checkout 경로의 파일을 읽거나 link하지 않는다. Packed-package consumer test는 release와 같이 `pnpm pack`으로 package를 pack하고, consumer의 package manager인 pnpm으로 tarball을 별도의 consumer project에 설치하며(pnpm은 package를 `node_modules/.pnpm/` 아래에 저장하고 `node_modules/@soksak/`에 link한다), consumer와 같이 `createRequire`로 package를 찾고, 그 위치에서 pkg-config 경로를 찾아 static consumer를 compile하고 실행하며 executable에 package 경로 runtime 의존성이 없음을 확인한다. Core 소유 native test는 각 시스템에서 invalid identity, 그 시스템의 단계에 주입한 오류, 불일치 readback과 정확한 display-name registration 성공을 public API에서 검증한다. Packed-package consumer test는 release file의 시스템인 macOS에서 실행된다. Sidecar repository는 자기 경계에서 startup 동작을 검사한다.

## Linux

Linux에는 display name registry가 없다. 시스템의 process 목록(`ps -f`, `top -c`, `htop`, system monitor)은 process title, 곧 kernel이 process의 argument string에서 읽는 `/proc/<pid>/cmdline`의 text를 보여 준다. 그래서 Linux 구현은 display name을 process title로 쓴다. 이는 libbsd의 `setproctitle(3)` 방법이며 PostgreSQL과 nginx도 이 방법을 쓴다.

1. `/proc/self/stat`의 field 48부터 51(`arg_start`, `arg_end`, `env_start`, `env_end`, proc(5))에서 argument string과 environment string의 주소를 읽는다.
2. Display name과 그 NUL이 argument string에 들어가지 않으면 title은 그 바로 뒤에 이어지는 environment string도 차지한다. 둘 모두에 들어가지 않는 name은 `ENOSPC`와 두 크기를 밝히는 error로 실패한다. 쓰기 전에 call은 자신이 쓰는 영역의 각 environment string을 heap에 복사하고 `environ`이 그 복사본을 가리키게 하며, C library의 `program_invocation_name`과 `program_invocation_short_name`이 그 영역에 있으면 이들도 복사한다. 그래서 environment와 program name은 값을 유지한다.
3. 영역을 지우고 `arg_start`에 display name과 그 NUL을 쓰며, title이 argument string의 마지막 byte 전에 끝나면 그 byte에 NUL이 아닌 byte를 쓴다. 그 byte가 NUL이 아니므로 kernel은 영역 전체가 아니라 `arg_start`부터 첫 NUL까지를 title로 읽는다.
4. `/proc/self/cmdline`을 다시 읽어, 그것이 정확히 display name과 그 NUL일 때만 `0`을 반환한다. 다른 값은 `EIO`와 발견한 title을 밝히는 error로 실패한다.

Call은 argument string을 바꾸므로 caller는 그 전에 자신의 argument를 읽는다. C library나 language runtime이 보관한 argument pointer는 그 뒤 title 안을 가리킨다. Executable path `/proc/<pid>/exe`는 바뀌지 않으며, 15 byte를 담아 display name을 담을 수 없는 process의 comm `/proc/<pid>/comm`도 바뀌지 않는다. 권한은 필요 없다. Title을 옮기는 다른 방법인 `PR_SET_MM_ARG_START`를 쓰는 `PR_SET_MM`은 `CAP_SYS_RESOURCE`가 필요하다.
