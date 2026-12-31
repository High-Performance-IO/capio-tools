# Upgrading and known limitations {#capio_limitations}

[TOC]

## Upgrading from CAPIO 1.0

CAPIO 2.0 is not a drop-in replacement for 1.0. Check your launch scripts:

- The server is configured with a YAML file and `-o KEY=VALUE` (see [Server options](options.md)),
  in place of the command line options of 1.0 such as `-c conf.json`.
- `CAPIO_DIR` is only read by the applications. Give `capio.root` to the server if it must keep files on disk.
- MPI is no longer required, and servers do not need to be started with `mpiexec` unless they use the `mpi` or
  `mpisync` backend.
- Configuration files are handled by [CAPIO-CL](https://github.com/High-Performance-IO/CAPIO-CL).
- Logging is provided by CALF: use `CALF_LOG_DIR` and `CALF_LOG_PREFIX`.
- In development builds after 2.0.0, `capio.storage.file_initial_size` and `CAPIO_FILE_INIT_SIZE` were removed in favor
  of per-file `storage.initial_size` in CAPIO-CL 2.0.

## Known limitations

- With several nodes, `rename` keeps a file on its home, even if the new name has a manual home node elsewhere.
- `libcapio_posix.so` and `libcapio_posix_fs.so` cannot be used in the same workflow
  ([#337](https://github.com/High-Performance-IO/capio/issues/337)).
- `libcapio_posix.so` does not update the access time of CAPIO files, which stays the time of their creation, and
  does not support setting times (`utime`, `touch` on an existing file).
- `libcapio_posix.so` keeps the permissions and owner of CAPIO files, but does not enforce them. With several nodes,
  a server that already holds a copy of a file may report the ones from before a change made through another server.
- With `libcapio_posix.so`, a file renamed out of `CAPIO_DIR` is not written to the file system
  ([#343](https://github.com/High-Performance-IO/capio/issues/343)).
- On macOS (experimental), `capio_server`, `libcapio`, and `libcapio_fs` are built (no `LD_PRELOAD` POSIX interception
  libraries), and MTCL does not report when a peer server leaves, so clients waiting on a lost peer stay blocked.
- With the `mpi` and `mpisync` backends, peer disconnections cannot be detected and blocked remote waits cannot be
  interrupted.

See the [open issues](https://github.com/High-Performance-IO/capio/issues) for the full list.
