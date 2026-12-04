# Process display identity

A child process that represents a declared sidecar sets its display name, the name under which the process lists of the system show it, before initializing its domain runtime: on macOS its LaunchServices display name, on Linux its process title ([Linux](#linux)). A process declaration supplies the complete display identity URI; the display identity is separate from the package name, dependency key, executable path, and executable basename. The process keeps its executable path and bundle identity unchanged.

Core provides the macOS implementation in `src/platform/darwin/` and the Linux implementation in `src/platform/linux/` of the package `packages/process-identity`, whose public header is in `include/`; its Makefile builds the implementation of the system that runs it. The macOS build is the versioned private package `@soksak/native-process-identity-darwin` (version `0.0.20`). The package declares `os: ["darwin"]`, so package managers of other systems skip it and its release file holds the macOS build; the core fixture sidecars build the folder itself on each system ([plugin processes](plugin-processes.md#verification-boundaries)). It contains a static library, public C header, and relocatable pkg-config metadata. Sidecar build systems pin the Git subdirectory as an explicit build dependency and statically link it; the resulting executable has no runtime dependency on the package, its static library, or a core checkout path. macOS system frameworks remain link dependencies.

For a sidecar, the host-supplied `display_name` is the exact declared `displayName` URI `soksak://sidecar/<id>`. The public function is:

```c
int soksak_process_set_display_name(
    const char *display_name,
    char *error,
    size_t error_capacity);
```

`display_name` must be a NUL-terminated ASCII URI with the exact prefix `soksak://sidecar/` and one lowercase identifier segment matching `[a-z][a-z0-9-]*`. On macOS the function returns `0` only after LaunchServices registration succeeds, the current process ASN is available, setting the display name succeeds, and a readback exactly matches the requested value. It returns nonzero for invalid arguments, invalid identity, or any failure of a step of its system. On failure, when `error` and `error_capacity` permit, it writes a NUL-terminated diagnostic naming the failed operation and status. Callers treat every nonzero result as startup failure and report the diagnostic; they do not continue with a generic process name.

The artifact's pkg-config file resolves include and static-library paths relative to its own installed location. Its package build does not read or link files through an absolute core checkout path. A packed-package consumer test packs the package with `pnpm pack`, as the release does, installs the tarball into a separate consumer project with pnpm, the package manager of its consumers, which stores the package under `node_modules/.pnpm/` and links it into `node_modules/@soksak/`, resolves the package with `createRequire` as a consumer does, resolves pkg-config from that location, compiles and runs a static consumer, and verifies that the executable has no runtime dependency on the package path. The core owning native tests exercise the public API on each system with invalid identities, injected failures of the steps of the system, and mismatched readback, as well as a successful exact display-name registration; the packed-package consumer test runs on macOS, the system of the release file. Sidecar repositories test startup behavior at their own boundary.

## Linux

Linux has no registry of display names. The process lists of the system (`ps -f`, `top -c`, `htop`, the system monitors) show the process title, the text of `/proc/<pid>/cmdline`, which the kernel reads from the argument strings of the process. The Linux implementation therefore writes the display name as the process title; this is the method of `setproctitle(3)` of libbsd, which PostgreSQL and nginx also use.

1. It reads the addresses of the argument and the environment strings from fields 48 to 51 of `/proc/self/stat` (`arg_start`, `arg_end`, `env_start`, `env_end`, proc(5)).
2. When the display name and its NUL do not fit the argument strings, the title also takes the environment strings, which follow them directly; a name that does not fit both fails with `ENOSPC` and an error that states both sizes. Before it writes, the call copies each environment string of the area it writes to the heap and points `environ` at the copy, and copies `program_invocation_name` and `program_invocation_short_name` of the C library when they lie in the area, so the environment and the program name keep their values.
3. It clears the area, writes the display name with its NUL at `arg_start`, and writes a byte other than NUL into the last byte of the argument strings when the title ends before it. Since that byte is not NUL, the kernel reads the title from `arg_start` up to its first NUL and not the whole area.
4. It reads `/proc/self/cmdline` back and returns `0` only when it holds exactly the display name and its NUL; another value fails with `EIO` and an error that names the found title.

The call replaces the argument strings, so a caller reads its arguments before it; argument pointers kept by the C library or by a language runtime then point into the title. The executable path, `/proc/<pid>/exe`, is unchanged, and so is the comm of the process, `/proc/<pid>/comm`, which holds 15 bytes and cannot hold a display name. No privilege is needed; `PR_SET_MM` with `PR_SET_MM_ARG_START`, the other way to move the title, needs `CAP_SYS_RESOURCE`.
