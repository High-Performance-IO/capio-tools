# Streaming through the file system {#capio_fs_streaming}

[TOC]

While `libcapio_posix.so` keeps workflow files in the memory of `capio_server`, `libcapio_posix_fs.so` leaves the file
data on a real file system and uses `capio_server` solely to coordinate synchronization between producers and
consumers.

## When to use file system streaming

Choose `libcapio_posix_fs.so` when:

- Workflow datasets exceed available node memory, or must remain persisted on a parallel or shared file system (such as
  Lustre, GPFS, or NFS).
- You want streaming synchronization (consumers automatically waiting for files, bytes, or commits) without routing
  bulk I/O through CAPIO's server buffers or inter-node backend.

Choose `libcapio_posix.so` when you want in-memory buffering, write-burst absorption, and zero-disk intermediate files.

> [!IMPORTANT]
> Preload **either** `libcapio_posix.so` **or** `libcapio_posix_fs.so` for the entire workflow. The two libraries
> cannot be mixed in the same workflow: the server refuses any client that connects with the other variant.

## Requirements and setup

- `CAPIO_DIR` must already exist on disk and point to a directory on a file system shared by all nodes participating in
  the workflow.
- Keep static workflow inputs outside `CAPIO_DIR`: `CAPIO_DIR` is the streaming working directory whose files are
  coordinated by CAPIO.
- Set `capio.root` on every `capio_server` to the real path of `CAPIO_DIR` (on that node). If `capio.root` is left
  empty, the server adopts the `CAPIO_DIR` reported by its first `libcapio_posix_fs.so` application and logs a warning.
  Once the root is set, any FS client whose `CAPIO_DIR` resolves to a different directory is refused at handshake.
- If your CAPIO-CL configuration uses `on_close:N` rules across multiple nodes, ensure `capio.metadata_dir` (which
  defaults to `capio.root`) is on a shared file system visible to every server.

## Example

Start one server per node with `capio.root` pointing to the shared streaming directory:

```bash
mkdir -p /shared/workflow_data

capio_server \
  -o capiocl.config_path=conf.json \
  -o capio.root=/shared/workflow_data
```

Then start the workflow steps with `libcapio_posix_fs.so`:

```bash
CAPIO_DIR=/shared/workflow_data  \
CAPIO_WORKFLOW_NAME=my_workflow  \
CAPIO_APP_NAME=writer            \
LD_PRELOAD=libcapio_posix_fs.so  \
./writer_app &

CAPIO_DIR=/shared/workflow_data  \
CAPIO_WORKFLOW_NAME=my_workflow  \
CAPIO_APP_NAME=reader            \
LD_PRELOAD=libcapio_posix_fs.so  \
./reader_app &

wait
```

## How coordination works on disk

In file system streaming mode:

- **Reads and writes**: Applications open, read, and write the real files through the kernel. Before reading, a
  consumer asks the server (`CAPIO_REQUEST_READ_FS`) to wait until the requested byte range is available on disk or the
  file is committed according to CAPIO-CL's rules.
- **Metadata and directory listings**: Operations such as `stat`, `access`, and `getdents` request server consent
  before letting the kernel execute them, ensuring consumers wait for expected files or `on_n_files` directory commits.
- **Token files**: When `capio.root` is active, CAPIO-CL records commits and file home metadata as hidden token files
  (`.<name>.commit` and `.<name>.home_node`) next to the data files so servers that start later still observe prior
  commits. CAPIO automatically hides these token files from directory listings and never intercepts them as workflow
  data.
- **Renames across `CAPIO_DIR`**: Moving a file from outside `CAPIO_DIR` into `CAPIO_DIR` registers and commits it for
  waiting consumers; moving a file out of `CAPIO_DIR` removes it from CAPIO's tracking.
