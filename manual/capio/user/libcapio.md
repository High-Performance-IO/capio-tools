# Embedding CAPIO without interception (libcapio) {#capio_libcapio}

[TOC]

In addition to the `LD_PRELOAD` interception libraries (`libcapio_posix.so` and `libcapio_posix_fs.so`), CAPIO provides
`libcapio` and `libcapio_fs` for programs and language bindings (such as [PyCAPIO](../../pycapio/user/index.md)) that
want to call CAPIO directly without system-call interception.

Both libraries are compiled from the same `capio/posix` handler classes as the interception libraries, replacing
`libsyscall_intercept` with a libc-backed `Kernel` implementation. As a result, they work on **both Linux and macOS**
and can be linked cleanly into C++ applications, shared extensions, or sanitizer-instrumented binaries.

## Variants

Just like the interception libraries, `libcapio` is installed in two mutually exclusive variants:

| Library | CMake target | pkg-config | Streaming mode |
|---|---|---|---|
| `libcapio.so` / `libcapio.dylib` | `CAPIO::capio` | `libcapio` | Memory streaming (files live in server memory) |
| `libcapio_fs.so` / `libcapio_fs.dylib` | `CAPIO::capio_fs` | `libcapio_fs` | File-system streaming (files live on disk under `CAPIO_DIR`) |

All applications in the same workflow must use the same variant. `CapioClient::isMemoryVariant()` reports which variant
is linked at runtime.

## Linking against `libcapio`

A single public header, `<libcapio.hpp>`, exposes `CapioClient`, `CapioServer`, and `CapioUnsupportedError`.

### CMake

```cmake
find_package(CAPIO REQUIRED)

add_executable(my_app main.cpp)
# Link CAPIO::capio (memory streaming) or CAPIO::capio_fs (FS streaming)
target_link_libraries(my_app PRIVATE CAPIO::capio)
```

### pkg-config

```bash
g++ -std=c++17 main.cpp $(pkg-config --cflags --libs libcapio) -o my_app
# or for the file-system variant:
g++ -std=c++17 main.cpp $(pkg-config --cflags --libs libcapio_fs) -o my_app
```

## Connecting to `capio_server`

### Option 1: externally managed server (`CapioClient`)

When `capio_server` is already running (as described in [Running a workflow](running.md)), set `CAPIO_DIR`,
`CAPIO_APP_NAME`, and `CAPIO_WORKFLOW_NAME` in the environment and connect directly:

```cpp
#include <libcapio.hpp>

#include <fcntl.h>
#include <iostream>
#include <string>

int main() {
    CapioClient::connect();

    const std::string path = (CapioClient::capioDir() / "hello.txt").string();
    const long fd = CapioClient::open(path.c_str(), O_CREAT | O_WRONLY | O_TRUNC, 0644);
    if (fd >= 0) {
        const std::string msg = "hello from libcapio\n";
        CapioClient::write(static_cast<int>(fd), msg.data(), msg.size());
        CapioClient::close(static_cast<int>(fd));
    }

    CapioClient::disconnect();
    return 0;
}
```

`CapioClient::connect()` is idempotent and throws `std::runtime_error` if `CAPIO_DIR` is not set. While disconnected
(before `connect()` or after `disconnect()`), every POSIX call on `CapioClient` transparently falls back to the host OS
via libc.

### Option 2: automatic server startup and teardown (`CapioServer`)

Applications that do not launch `capio_server` from an external script can use `CapioServer::start()` and
`CapioServer::stop()`:

```cpp
#include <libcapio.hpp>

int main() {
    CapioServer::Options opts;
    opts.capio_dir       = "/tmp/my_capio_dir";
    opts.app_name        = "writer";
    opts.workflow_name   = "my_workflow";
    opts.config_path     = "conf.json"; // optional CAPIO-CL file
    opts.timeout_seconds = 10;

    CapioServer::start(opts); // spawns capio_server if not running, waits until ready, connects CapioClient

    // ... use CapioClient::open / read / write / close ...

    // Disconnects and stops the server once no libcapio process still uses the workflow
    CapioServer::stop(/*stop_server=*/true);
    return 0;
}
```

Key behaviors of `CapioServer`:

- **Environment precedence**: Existing `CAPIO_DIR`, `CAPIO_APP_NAME`, and `CAPIO_WORKFLOW_NAME` environment variables
  win over the fields in `CapioServer::Options`.
- **Concurrent startup**: A per-workflow shared-memory bootstrap lock serializes server startup across processes so at
  most one `capio_server` is spawned per workflow.
- **Multi-process teardown**: Each joined process holds a shared `flock` on a per-workflow coordination file. When the
  process that spawned the server calls `CapioServer::stop(true)`, it records the server PID and start time and stops
  the server only once the last process of the workflow disconnects.
- **Single workflow per process**: Because CAPIO caches `CAPIO_DIR` and `CAPIO_WORKFLOW_NAME` once per process, calling
  `CapioServer::start()` again with a different identity in the same process throws `std::runtime_error`.

## System-call conventions and non-interception rules

Every POSIX method on `CapioClient` (`open`, `openAt`, `creat`, `close`, `closeRange`, `dup`, `dup2`, `dup3`, `fcntl`,
`ioctl`, `read`, `pread`, `readv`, `preadv`, `write`, `pwrite`, `writev`, `pwritev`, `lseek`, `fsync`, `fdatasync`,
`syncFileRange`, `copyFileRange`, `sendfile`, `splice`, `stat`, `lstat`, `fstat`, `fstatAt`, `statx`, `fstatfs`,
`access`, `faccessAt`, `chmod`, `fchmod`, `fchmodAt`, `chown`, `fchown`, `fchownAt`, `getxattr`, `lgetxattr`,
`fgetxattr`, `flistxattr`, `mkdir`, `mkdirAt`, `rmdir`, `unlink`, `unlinkAt`, `rename`, `renameAt`, `renameAt2`,
`getdents`, `getdents64`, `chdir`, `fchdir`, `getcwd`, `umask`, `execve`) follows these rules:

- **Return value**: Returns the raw POSIX/kernel result (`>= 0`) on success, or a **negated `errno`** (for example
  `-ENOENT`, `-EACCES`, `-EBADF`) on failure.
- **Unsupported operations**: Operations that the active streaming variant does not support on CAPIO files (such as
  `pread` or `pwrite` in memory mode) throw `CapioUnsupportedError` instead of returning a wrong result.
- **Automatic non-interception safeguards**:
  - Relative paths and paths reached through symlinks to `CAPIO_DIR` are resolved before invoking CAPIO handlers.
  - Descriptors opened with `O_APPEND` are positioned at EOF automatically.
  - Cross-boundary `rename` between a CAPIO memory file and an external path returns `-EXDEV`.
  - Removing `CAPIO_DIR` itself is refused (`-EBUSY` for `rmdir`, `-EISDIR` for `unlink`).
  - **Exec snapshots**: CAPIO preserves the open files it tracks across `execve` according to their close-on-exec
    flags; the snapshot file is handled internally.
  - `fsync` and `fdatasync` on memory-variant CAPIO files flush the client write cache to the server.
- **Thread safety**: All threads of a process share one underlying CAPIO client connection serialized by an internal
  mutex.
- **Introspection helpers**: `CapioClient::capioPath(path, dirfd)`, `CapioClient::isCapioPath(path, dirfd)`,
  `CapioClient::isCapioFd(fd)`, `CapioClient::fdPath(fd)`, and `CapioClient::flush()` let callers query CAPIO ownership
  or flush pending writes explicitly.

## Forking processes

When a process connected via `CapioClient` forks, bracket `fork(2)` with the three fork hooks so descriptor tables,
write caches, server clone state, and `CapioServer` workflow locks stay consistent:

```cpp
CapioClient::forkPrepare();
const pid_t child = ::fork();
if (child == 0) {
    CapioClient::forkChild(); // resets process-local mutexes and defers child handshake
    // child may now call CapioClient::* and CapioServer::stop(false)
    ::_exit(0);
}
CapioClient::forkParent(child); // announces the child to capio_server
```

## Platform notes (macOS)

`libcapio` and `libcapio_fs` build and run on macOS without `libsyscall_intercept` (`CAPIO_BUILD_POSIX` defaults to
`OFF` while `CAPIO_BUILD_LIBCAPIO` defaults to `ON`). Linux-only system calls (`statx`, `sendfile`, `copy_file_range`,
`splice`, `sync_file_range`, `getdents64`) still serve CAPIO files where CAPIO handles them, and return `-ENOSYS` when
falling back to the host OS outside `CAPIO_DIR`.
