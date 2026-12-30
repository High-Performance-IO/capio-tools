# Concepts {#capio_concepts}

[TOC]

## Components of a deployment

A CAPIO deployment has three parts:

- **`capio_server`**, one process per node. It maintains the workflow's file metadata and in-memory buffers (or file
  system commit state), evaluates streaming rules through CAPIO-CL, and exchanges metadata and file data with peer
  servers on other nodes.
- **An interception library**, preloaded into each application with `LD_PRELOAD`. It intercepts POSIX system calls
  targeting paths under `CAPIO_DIR` and forwards them to the local `capio_server` over POSIX shared memory. Calls on
  files outside `CAPIO_DIR` (or excluded by CAPIO-CL) pass straight through to the kernel with no server interaction.
- **A [CAPIO-CL](https://github.com/High-Performance-IO/CAPIO-CL) configuration file**, which declares which workflow
  step produces and consumes each file or directory, when each file is considered complete (*commit rule*), and whether
  consumers may read data before commit (*streaming mode*).

There are two interception libraries, built from the same sources for two streaming modes:

| Aspect | Memory streaming (`libcapio_posix.so`) | File system streaming (`libcapio_posix_fs.so`) |
|---|---|---|
| Where file data lives | Server RAM (with optional disk persistence when `capio.root` is set) | Real files on a shared file system under `CAPIO_DIR` |
| Data path | Client <-> local server over shared memory; server <-> server over the backend | Kernel reads and writes the real files directly |
| Role of `capio_server` | Stores data, tracks sparse sectors, serves reads/writes and remote transfers | Coordinates creation, visibility, read waits, and commit rules |
| Does `CAPIO_DIR` need to exist? | No (virtual mount point) | Yes, on a file system shared by all nodes |
| Best suited for | High-speed producer-consumer pipelines and write-burst buffering | Large datasets that do not fit in memory or must stay on a shared file system |

A workflow must use **one** of the two libraries across all its applications; the server refuses clients that preload
the other variant. See [Streaming through the file system](fs_streaming.md) for details on `libcapio_posix_fs.so`.

## How a workflow executes

When an application starts with a CAPIO library preloaded and `CAPIO_DIR` set:

1. **Handshake**: Each thread connects to the local `capio_server` through shared memory queues namespaced by
   `CAPIO_WORKFLOW_NAME`, sending its `CAPIO_APP_NAME`, library variant, and (in FS mode) its `CAPIO_DIR`.
2. **Producers write**: When a producer creates or writes a file inside `CAPIO_DIR`, the server records the written
   byte ranges (in memory mode) or tracks the producer's open descriptors (in FS mode) and announces the file to peer
   servers.
3. **Consumers synchronize automatically**: When a consumer opens, stats, or reads a file inside `CAPIO_DIR`, the
   server checks CAPIO-CL's rules. If the file does not exist yet or the requested bytes are not yet readable, the
   consumer's system call blocks transparently inside CAPIO until the producer creates, writes, or commits the file.
4. **Commit and completion**: When the commit condition fires (for example on `close`, after `N` closes, or when the
   producer process exits), blocked consumers wake up, observe end-of-file where appropriate, and continue without any
   application code changes.

## Commit of a file

The data of a file is available to its consumers according to two rules of the CAPIO-CL file. The *commit rule* states
when the file is complete (for example `on_close`, `on_close:N`, or `on_termination`), and the *mode* (`update` or
`no_update`) states whether consumers can read bytes as they are written or must wait until commit. See the
[CAPIO-CL documentation](../../capiocl/user/semantics.md) for the full semantics.

> [!NOTE]
> Opening a file that does not exist yet without `O_CREAT` blocks until another step creates it. If the opening step is
> the file's producer (the file is in its `output_stream`), the open fails with `ENOENT` instead, since no other step
> would create the file.

## Reading, writing, sparse files, and truncation

With `libcapio_posix.so`:

- **Access modes**: `read`, `pread`, `readv`, `write`, `pwrite`, and `writev` enforce the descriptor's open mode. A
  read on a write-only descriptor or a write on a read-only descriptor fails with `EBADF` (including zero-length calls).
  Descriptors opened with `O_PATH` are neither readable nor writable.
- **Sparse files**: A read crossing a hole in a sparse file returns zero bytes for the hole followed by the stored data
  after it, ending at the logical end of the file rather than stopping at the first hole. `lseek` with `SEEK_DATA` and
  `SEEK_HOLE` navigates written sectors and holes.
- **Truncation**: Opening an existing file with `O_TRUNC` or `creat`, or calling `truncate` / `ftruncate`, resizes the
  file accordingly. Truncating to zero empties the file so subsequent reads and `fstat` report size zero until new data
  is written.
- **Initial buffer size**: By default each in-memory file preallocates up to 4 GiB of virtual address space (capped by
  node memory checks; see [Installation](installation.md)). In CAPIO-CL 2.0, individual files or glob patterns can
  override this with `storage.initial_size`.

## Commit of a directory

A directory (`dirname`) with the rule `on_n_files` is complete when it has `n_files` entries, whatever the rule of its
files. With `libcapio_posix.so`, one with `on_close` or `on_termination` is complete when its producer terminates, and
has `n_files` entries if that is given. Until then, a client that lists a `no_update` directory gets the entries as
they appear, and waits for the next one.

## Virtual file system

The server never reads `CAPIO_DIR`. It operates on a virtual file system whose `/` corresponds to each application's
`CAPIO_DIR`: the file `CAPIO_DIR/d/f` is always `/d/f` on the server, even if different nodes mount or set `CAPIO_DIR`
to different paths. Paths inside the CAPIO-CL file are virtual paths as well: `d/f` and `/d/f` both refer to
`CAPIO_DIR/d/f`. Paths that reach `CAPIO_DIR` through a symbolic link are resolved and recognized as CAPIO paths.

Paths under `/proc/` and `/sys/`, as well as CAPIO-CL's internal `.commit` and `.home_node` token files, are always
ignored by CAPIO and passed directly to the kernel.

`CAPIO_DIR` behaves as an empty mount point: pre-existing files already on disk in `CAPIO_DIR` are ignored in memory
mode, and with `libcapio_posix.so` the directory does not even have to exist. A server accesses real files on disk
(for files that CAPIO-CL does not keep in memory, and for all files in file system streaming) only when it knows the
backing directory behind `/`: either explicitly via `capio.root`, or automatically from the `CAPIO_DIR` of its first
`libcapio_posix_fs.so` application. Without it, every file stays in memory.

## Home node of a file

With several nodes, every file in memory mode is owned by one server, its **home node**. By default (`create` policy),
the home node is the server of the file's first producer. A CAPIO-CL 2.0 file can pin a specific home node instead:

```yaml
version: "2.0"
name: my_workflow
graph:
  - result.dat:
      type: file
      producers: [writer]
      storage:
        home_node: node01   # the host name of a node running a CAPIO server
```

Producers on other nodes forward their writes, attribute updates, truncations, and closes to the home node, and
consumers on other nodes fetch data and metadata from it. If the named node is not connected after
`capio.location.query_timeout_ms`, the file falls back to staying on the producer's node and the server prints a
warning.
