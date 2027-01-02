# Adding a system call {#capio_system_calls}

[TOC]

The system call handlers live in `capio/posix` and are compiled into both `libcapio_posix.so` (memory variant) and
`libcapio_posix_fs.so` (file system variant).

## 1. Handler class

Domain handlers live in `capio/posix/handlers/capio_<domain>.hpp` and `capio/posix/src/capio_<domain>.cpp` (for example
`CapioOpen`, `CapioRead`, `CapioStat`). Each intercepted syscall gets one public static member named after it in
camelCase (`open`, `openAt`, `creat`). Shared internal steps are `private` (or `protected` when unit-test fixtures
subclass the handler). For example, `CapioCopy::copyFileRange()` remains the syscall facade while private helpers
validate endpoint access modes and copy ranges separately; its public API and return codes are unchanged.
`CapioStat::statxAt()` likewise keeps path resolution in the syscall facade while the private `statxResolved()` helper
handles the final server query or FS-variant consent step; its public API and return codes are unchanged.
`CapioStat::faccessat()` follows the same pattern: path resolution stays in the facade while the private
`accessResolved()` helper handles the final accessibility query or FS-variant consent step; its public API and return
codes are unchanged.

Every handler returns a `CPResult_t` (`capio/posix/utils/types.hpp`):

- The syscall's normal return value on success,
- A negated `errno` (such as `-ENOENT`, `-EBADF`) on failure (`errno` itself is never set), or
- `CAPIO_TO_KERNEL` when CAPIO does not handle the call (path outside `CAPIO_DIR`, excluded path, non-CAPIO descriptor)
  and the kernel must execute it.

If a syscall targets a CAPIO file but is intentionally unsupported in the current variant, throw
`CapioUnimplementedException` instead of returning a wrong result.

### Variant-specific code and kernel calls

- Guard code that differs between `libcapio_posix.so` and `libcapio_posix_fs.so` with `MEMORY_MODE({ ... })` and
  `FS_MODE({ ... })` (`capio/common/syscall.hpp`). Wrap a function consisting solely of those two blocks in
  `// clang-format off` / `// clang-format on`.
- **Never call intercepted libc wrappers** (`open`, `read`, `close`, `stat`, ...) from `capio/posix`: add a typed
  static member to `Kernel` (`capio/posix/utils/kernel.hpp` and `capio/posix/src/kernel.cpp`), which invokes
  `syscall_no_intercept` directly. Keep `#ifdef SYS_*` selection inside `Kernel`, not at handler call sites.
- Operations that only apply to CAPIO files check `fd_table->isFile(fd)`. Descriptor-level operations (`close`, `dup`,
  `fcntl`) operate on any tracked `DescriptorObject` (`fd_table->contains(fd)`). Never nest `fd_table` calls or issue
  intercepted syscalls while holding its lock.

## 2. Adapter registration

`CapioSyscallAdapter` (`capio/posix/syscall/capio_syscall_adapter.hpp`) sits above the handler classes. For each
syscall it declares a member with the uniform signature:

```cpp
CPResult_t(long arg0, long arg1, long arg2, long arg3, long arg4, long arg5)
```

The adapter member only casts the register arguments and calls the handler class (all validation and variant logic live
in the handler class). Declare the adapter member unconditionally on all architectures so code stays portable across
x86_64 and aarch64.

Then register it in `CapioSyscallAdapter::buildSyscallTable()`, guarding architecture-specific syscall numbers (such as
`SYS_open` or `SYS_unlink`, which do not exist on aarch64) with `#if defined(SYS_...)` inside `buildSyscallTable()`.

## 3. Client-server request (if needed)

If the syscall needs a new server request:

1. Add a `CAPIO_REQUEST_*` constant in `capio/common/requests.hpp` and increment `CAPIO_NR_REQUESTS`.
2. Add a request helper in `ClientRequests` (`capio/posix/utils/client_requests.hpp` / `src/client_requests.cpp`).
   `ClientRequestSerializer` (`capio/posix/utils/client_request_serializer.hpp` /
   `capio/posix/src/client_request_serializer.cpp`) owns request framing and path chunking. Path-bearing
   requests call `send(code, arguments, path)`, which splits automatically; non-path requests use
   `sendFormatted()` and cannot be split. Put any path argument last in the fixed-size
   `CAPIO_REQ_MAX_SIZE` message so spaces are preserved; use `CAPIO_REQUEST_PATH_PART` chunks for paths
   that exceed a single slot.
3. Declare the server handler in `capio/server/include/handlers.hpp`, implement it in `capio/server/src/handlers/`, and
   register it in `ClientRequestManager` (`capio/server/src/client_request_manager.cpp`).

## 4. Testing and documentation

- Add unit tests in `capio/tests/unit/posix` (memory variant) and end-to-end tests in `capio/tests/unit/syscall`
  (checking both `libcapio_posix.so` and `libcapio_posix_fs.so`).
- Document the new methods with Doxygen (`@param`, `@return`, `@throws`) and verify with
  `manual/build.py check capio <capio-dir>`.
