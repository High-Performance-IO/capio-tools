# Source code reference {#capio_reference}

[TOC]

The API reference is extracted directly by Doxygen from the comments in `capio/common`, `capio/posix`, and
`capio/server` (tests are excluded).

- [All classes](annotated.html)
- [Class hierarchy](hierarchy.html)
- [All files](files.html)

## Navigating the codebase

Use this map to jump straight to the main classes and headers for each subsystem. See [Architecture](architecture.md)
for how these subsystems interact at runtime.

### Shared IPC and protocol (`capio/common`)

| File / symbol | Responsibility |
|---|---|
| `requests.hpp` | Client-to-server (`CAPIO_REQUEST_*`) and server-to-server (`CAPIO_SERVER_REQUEST_*`) request codes, FS flags, and reply sentinels |
| `control.hpp` | Control-service protocol version, request codes (`CAPIO_CONTROL_REQUEST_*`), and frame limits |
| `constants.hpp` | Buffer capacities, shared-memory prefixes, default ports/timeouts, and server option help strings |
| `Queue`, `CircularBuffer`, `SPSCQueue` (`queue.hpp`) | POSIX shared-memory ring buffers synchronizing client-server requests and data streams |
| `NamedSemaphore`, `Semaphore`, `NoLock` (`semaphore.hpp`) | Cross-process and intra-process semaphore wrappers |
| `path.hpp`, `env.hpp`, `shm.hpp`, `syscall.hpp`, `platform.hpp` | Virtual path helpers, cached env readers, shared-memory mapping helpers, variant macros (`MEMORY_MODE` / `FS_MODE`), and macOS compatibility |

### POSIX interception library (`capio/posix`)

| Subsystem | Key classes |
|---|---|
| Interception & dispatch | `Interceptor`, `CapioSyscallAdapter` |
| Syscall handlers | `CapioOpen`, `CapioClose`, `CapioRead`, `CapioWrite`, `CapioSeek`, `CapioStat`, `CapioDirectory`, `CapioMetadata`, `CapioDescriptor`, `CapioCopy`, `CapioProcess`, `CapioUring` |
| Process & thread state | `ProcessState`, `ThreadContext`, `Cache`, `WriteCache`, `ReadCache`, `ConsentCache`, `ReadCacheFS`, `ClientRequests`, `ClientRequestSerializer`, `PathResolver` |
| Descriptors & raw syscalls | `FileDescriptorTable`, `FileDescriptorSnapshot`, `DescriptorObject`, `FileObject`, `CapioRing`, `Kernel` |

### Server (`capio/server`)

| Subsystem | Key classes / headers |
|---|---|
| Client management & dispatch | `ClientManager`, `ClientChannels`, `ClientHistory`, `CloneGate`, `ClientRequestManager`, `handlers.hpp` |
| In-memory storage | `StorageManager`, `FdTable`, `CapioFile`, `CapioFileGuard`, `CapioRemoteFile`, `SectorMap`, `FileMetadata`, `CommitTracker`, `DirectoryEntryFormatter`, `DTO::FileInfo`, `DTO::FileBytes` |
| File buffers | `FileBuffer`, `HeapBuffer`, `MappedBuffer`, `HeapStorageInterface`, `MappedStorageInterface` |
| File system streaming storage | `FsStorageManager`, `FsFdTable`, `FsRoot` |
| Asynchronous waiters | `ThreadManager` |
| Remote backends & discovery | `Backend`, `NoneBackend`, `MTCLBackend`, `MPIBackend`, `TailnetBackend`, `TailnetNode`, `TailnetIdentity`, `DiscoveryService`, `MulticastDiscoveryService`, `FsDiscoveryService`, `HeadscaleDiscoveryService` |
| Remote routing & replies | `HomeNodeService`, `RemoteListener`, `RemoteRequest`, `RemoteReplies`, `remote/handlers.hpp` |
| Control service | `ControlService`, `ControlDispatcher`, `ControlQueries`, `ControlCommands`, `ControlSerializer`, `ControlRelay` |
| Configuration & utilities | `RuntimeConfiguration`, `RuntimeConfigurationSchema`, `RuntimeConfigurationLoader`, `RuntimeConfigurationValidator`, `RuntimeConfigurationRenderer`, `CapioCLEngine`, `CapioShmCanary` |
