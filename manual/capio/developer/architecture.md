# Architecture {#capio_architecture}

[TOC]

## Source tree

| Directory | Contents |
|---|---|
| `capio/common` | Shared protocol constants (`requests.hpp`, `control.hpp`, `constants.hpp`), shared-memory ring buffers (`Queue`, `CircularBuffer`, `SPSCQueue`), named semaphores, path helpers, `linux_dirent64`, and macOS compatibility (`platform.hpp`) |
| `capio/posix` | Preloaded POSIX interception library (`libcapio_posix.so` and `libcapio_posix_fs.so`) |
| `capio/libcapio` | Non-interception client libraries (`libcapio` and `libcapio_fs`) behind `CapioClient` and `CapioServer` (`libcapio.hpp`) |
| `capio/server` | `capio_server` daemon managing storage, clients, CAPIO-CL coordination, remote backends, and the control service |
| `capio/tests` | Unit (`posix`, `libcapio`, `server`, `syscall`), FS-streaming, multinode Docker integration, and allocator benchmark tests |

## End-to-end request flow

```
Application syscall
  -> libsyscall_intercept
  -> Interceptor (libcapio_posix.cpp)
  -> CapioSyscallAdapter (cast syscall registers)
  -> Capio* handler (e.g. CapioOpen, CapioRead, CapioWrite)
       |-- outside CAPIO_DIR / excluded --> CAPIO_TO_KERNEL (kernel runs it)
       |-- inside CAPIO_DIR --------------> ClientRequests + Cache
                                                |  (POSIX shared memory:
                                                |   request_buffer, response_buffer_<tid>,
                                                |   SPSC write/read data queues)
                                                v
                                         capio_server
                                           -> ClientRequestManager (serialized dispatch)
                                           -> src/handlers/*.cpp
                                                |-- immediate reply -> ClientManager::replyToClient()
                                                |-- blocking wait   -> ThreadManager + CapioFileGuard
                                                |-- remote file     -> CapioRemoteFile -> Backend -> peer server
```

All file paths exchanged between clients and servers are **virtual paths** where `/` corresponds to each application's
`CAPIO_DIR`. Only `capio/posix` (`PathResolver`) knows `CAPIO_DIR`; the sole exception is the FS-variant handshake
(`CAPIO_REQUEST_HANDSHAKE_NAMED`), which sends `CAPIO_DIR` so the server can validate or initialize its `FsRoot`.

## Interception library (`capio/posix`)

`capio/posix` is compiled twice from the same sources:

- `libcapio_posix.so` (`MEMORY_MODE`): CAPIO backs open descriptors with `/dev/null` and streams reads, writes,
  metadata, and directory entries through the server.
- `libcapio_posix_fs.so` (`FS_MODE`): The kernel performs I/O on the real files under `CAPIO_DIR` while CAPIO
  coordinates opens, reads, renames, listings, and commits with the server via `*_fs` requests and `CAPIO_FS_*` flags.

### Layered structure

1. **Hook & dispatch (`syscall/`)**:
   - `Interceptor` (`interceptor.hpp`, `libcapio_posix.cpp`) registers the `libsyscall_intercept` hook, bypasses
     internal calls when `syscall_no_intercept_flag` is set, handles `fork`/`clone`/`vfork`/`execve`, and converts
     `CapioUnimplementedException` into process termination.
   - `CapioSyscallAdapter` (`capio_syscall_adapter.hpp`) builds the architecture-independent syscall table and casts
     raw register arguments before invoking the domain handler classes.
2. **Syscall handlers (`handlers/` and `src/capio_*.cpp`)**:
   - Each domain has a class prefixed with `Capio` (`CapioOpen`, `CapioClose`, `CapioRead`, `CapioWrite`, `CapioSeek`,
     `CapioStat`, `CapioDirectory`, `CapioMetadata`, `CapioDescriptor`, `CapioCopy`, `CapioProcess`, `CapioUring`).
   - Every handler returns a `CPResult_t`: the syscall return value, a negated `errno`, or `CAPIO_TO_KERNEL`.
3. **State, IPC, and kernel calls (`utils/` and `src/`)**:
   - `ProcessState` (`process_state`) holds process-wide state (`CAPIO_APP_NAME`, working directory, `umask`).
   - `PathResolver` resolves relative paths and symlinks against `CAPIO_DIR` and maps them to virtual paths.
   - `FileDescriptorTable` (`fd_table`) maps open descriptors to `DescriptorObject` instances (`FileObject` for files
     and directories, `CapioRing` for `io_uring` instances). Its lock is non-recursive and protected across `fork()`.
     `FileDescriptorSnapshot` owns the snapshot file format and `/dev/shm` serialization/I/O; the table's
     `FileDescriptorTable(long)` and `createSnapshot()` methods remain the exec-facing facade.
   - `ThreadContext` (`thread_context`) owns each thread's `Cache` (`cache`) and `ClientRequests`
     (`client_requests`). `ClientRequests` keeps the RPC methods and reply handling, while
     `ClientRequestSerializer` owns fixed-size request formatting, queue writes, and long-path
     `CAPIO_REQUEST_PATH_PART` chunking. Its `send(code, arguments, path)` method splits path-bearing
     requests automatically; `sendFormatted()` handles non-path requests, which cannot be split. The
     serializer borrows the request queue after `ClientRequests` constructs it. The `Cache` facade
     delegates to `WriteCache`, `ReadCache`, `ConsentCache`, and
     `ReadCacheFS`, each in its own `utils/*_cache.hpp` and `src/*_cache.cpp` pair. Forked children defer
     initialization until `ThreadContext::settle()` to avoid allocating under glibc's fork malloc lock.
   - `Kernel` (`utils/kernel.hpp`, `src/kernel.cpp`) wraps every raw kernel syscall CAPIO makes itself via
     `syscall_no_intercept`, preventing re-entrant interception and allowing non-intercepted hosts (`capio/libcapio`,
     PyCAPIO) to substitute a libc-backed implementation (`capio/libcapio/src/kernel_libc.cpp`).

## Non-interception client libraries (`capio/libcapio`)

`capio/libcapio` compiles the same `capio/posix/src/*.cpp` handler classes in both `MEMORY_MODE` (`libcapio`) and
`FS_MODE` (`libcapio_fs`), substituting `capio/libcapio/src/kernel_libc.cpp` for `capio/posix/src/kernel.cpp` so there
is no dependency on `libsyscall_intercept` and both libraries build on Linux and macOS:

- `CapioClient` (`capio/libcapio/include/libcapio.hpp`, `src/capio_client.cpp`) maintains a process-shared
  `ThreadContext` serialized by an internal mutex, runs CAPIO handlers directly, falls back to libc when disconnected or
  on `CAPIO_TO_KERNEL`, translates `CapioUnimplementedException` to `CapioUnsupportedError`, and applies the
  non-interception rules (path resolution, `O_APPEND` EOF seek, cross-boundary `-EXDEV`, root-removal checks, memory
  `fsync`, and fork hooks).
- `CapioServer` (`src/capio_server.cpp`) optionally serializes `capio_server` startup across processes via an exclusive
  shared-memory bootstrap lock, tracks active workflow processes with a shared `flock` file, and stops the spawned
  server once the last workflow process disconnects.

## Server (`capio/server`)

`capio_server` (`capio_server.cpp`) initializes its subsystems through static `make()` factories whose pointers live in
`utils/server_state.hpp`, runs `ClientRequestManager::start()` on the main loop, and drives peer traffic on
`RemoteListener`.

### Configuration and startup

- `RuntimeConfigurationSchema` (`utils/runtime_configuration/schema.hpp`) is the single source of truth for all
  `capio.*` and `capiocl.*` options, types, ranges, defaults, and help text (from `common/constants.hpp`).
- `RuntimeConfigurationLoader` loads values in precedence order: built-in defaults -> environment variables -> YAML
  file -> `-o KEY=VALUE` CLI overrides.
- `RuntimeConfigurationValidator` checks key names, types, ranges, root directory rules, and secret masking policy.
- `RuntimeConfigurationRenderer` prints `--genconf` YAML templates and `--print-config` resolved values.
- `RuntimeConfiguration` exposes typed getters, initializes `CapioCLEngine` (`capio_cl_engine`), and parses CLI flags.
- `CapioShmCanary` ensures only one server per workflow name runs on a node, and `FsRoot` maps virtual paths to real
  paths under `capio.root`.

### Client management and request dispatch

- `ClientManager` (`client-manager/manager.hpp`) tracks live client threads, their `app_name`, variant (`M`/`F`), and
  produced files (for `on_termination` commits and producer-bypass checks).
- `ClientChannels` (`client-manager/channel.hpp`) owns the shared `request_buffer` `CircularBuffer` and each client's
  `response_buffer_<tid>` and SPSC read/write data queues.
- `ClientHistory` (`client-manager/history.hpp`) retains a bounded ring of up to 4096 past client connections when
  `capio.control.enabled` is true (zero overhead when disabled).
- `CloneGate` (`client-manager/clone.hpp`) synchronizes cloned children until their shared-memory channels are ready.
- `ClientRequestManager` (`client-manager/request.hpp`) reads requests one at a time and dispatches them to the handler
  functions in `handlers.hpp` / `src/handlers/*.cpp`. Long paths are reassembled from `CAPIO_REQUEST_PATH_PART` chunks.

### Storage subsystem

- **Memory mode (`StorageManager`)**: Owns the virtual path registry (`_storage`) and delegates per-thread descriptor
  mappings and shared offsets to `FdTable` (`storage/fd/table.hpp`). Compound operations always acquire the descriptor
  lock before `_mutex_storage`.
  - `CapioFile` (`storage/file/file.hpp`) coordinates a file's buffer, path, waiter condition variables, and delegates:
    - `SectorMap` (`storage/file/sector_map.hpp`): sparse `[start, end)` byte intervals, merge/seek algorithms, and
      callback-based shared/exclusive locking.
    - `FileMetadata` (`storage/file/metadata.hpp`): synchronized `struct stat` attributes.
    - `CommitTracker` (`storage/file/commit_tracker.hpp`): atomic open/close/dirent counters and commit predicates.
    - `FileBuffer` (`storage/buffer/`): `std::variant<HeapBuffer, MappedBuffer>` polymorphic storage
      (`HeapStorageInterface`, `MappedStorageInterface`), sized with node memory checks (`computeAllocableMemQuota()`).
  - `CapioRemoteFile` (`storage/file/remote.hpp`) subclasses `CapioFile` as a local proxy that forwards operations to a
    file's remote home node.
  - `DirectoryEntryFormatter` (`storage/directory_entry_formatter.hpp`) packs and slices `linux_dirent64` records.
  - `DTO::FileInfo` and `DTO::FileBytes` (`storage/dto.hpp`) provide immutable snapshots for inspection.
- **File system mode (`FsStorageManager`)**: Tracks FS-mode file commits, producer sets, directory listings, and
  delegates per-process descriptor paths to `FsFdTable` (`storage/fd/fs_table.hpp`).

### Asynchronous waits and lifetime safety

- `ThreadManager` (`utils/thread_manager.hpp`) tracks background worker/waiter threads with a synchronized lifecycle:
  `Active -> Completed | Released | Cancelled`. A terminal transition wins at most once so a client never receives two
  replies when a wait finishes concurrently with a control `RELEASE`.
- `CapioFileGuard` (`storage/file/guard.hpp`) pins a `CapioFile` and its condition variables alive across asynchronous
  waits. Every async wait acquires a guard via `StorageManager::createFileGuard(path)` (under shared `_mutex_storage`)
  before starting its thread, resets the guard immediately after waiting, and re-resolves the path before any further
  access.

### Multi-node networking and discovery

- `Backend` (`remote/backend.hpp`) abstracts inter-server transport (`NoneBackend`, `MTCLBackend`, `MPIBackend`,
  `TailnetBackend`). See [Adding a backend](new_backend.md).
- `DiscoveryService` (`remote/discovery.hpp`) discovers peers (`MulticastDiscoveryService`, `FsDiscoveryService`,
  `HeadscaleDiscoveryService`) and hands them to the backend.
- `HomeNodeService` (`remote/home_node_service.hpp`) tracks which server is the home of each virtual path. See
  [File locations](file_locations.md).
- `RemoteListener` (`remote/listener.hpp`) receives incoming `RemoteRequest` messages and dispatches them to
  `remote/handlers/*.hpp`. Blocking lookups never run on the listener thread.
- `RemoteReplies` (`remote/remote_replies.hpp`) pairs asynchronous remote replies with blocked clients and wakes them
  with `CAPIO_REPLY_SERVER_LOST` (`EIO`) if a peer disconnects.

### Control service

When `capio.control.enabled` is true, `ControlService` accepts authenticated monitor connections over MTCL or Tailnet
and delegates to `ControlDispatcher`, `ControlQueries`, `ControlCommands`, `ControlSerializer`, and `ControlRelay`. See
[Control protocol](control_protocol.md).

## Platform compatibility

CAPIO is written against Linux system calls and names. On macOS, `capio/common/platform.hpp` translates missing or
differing primitives (`shm_open`, `sem_wait`, `mremap`, `eventfd`, `gettid`, `off64_t`, ...) so `capio_server` builds
without `#ifdef __APPLE__` scattered across server code. On Linux, `platform.hpp` adds nothing.
