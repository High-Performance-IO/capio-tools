# Build and tests {#capio_testing}

[TOC]

## Test suites

CAPIO's test suite (`capio/tests/`) has six parts:

| Suite | Binary / location | What it tests |
|---|---|---|
| POSIX unit tests | `capio_posix_unit_tests` (`capio/tests/unit/posix`) | Client library classes directly (memory variant) |
| Server unit tests | `capio_server_unit_tests` (`capio/tests/unit/server`) | Server components directly (storage, config, control, backends, lifecycle) |
| Syscall tests | `capio_syscall_unit_tests` (`capio/tests/unit/syscall`) | Real system calls preloaded under both `libcapio_posix.so` and `libcapio_posix_fs.so` |
| FS-streaming tests | `capio_fs_streaming_tests` (`capio/tests/fs_streaming`) | End-to-end file system streaming workflows |
| Multinode tests | `capio/tests/integration` | Multi-node workflows with MTCL in Docker Compose |
| Allocator benchmark | `capio_memory_allocator_benchmark` (`capio/tests/benchmark`) | Standalone memory allocator benchmark (forces `CAPIO_MEMORY_CHECKS_NONE`) |

## Build and run locally

Configure with `-DCAPIO_BUILD_TESTS=ON` and install so the preloaded libraries are found on the system library path:

```bash
cmake -B build -DCMAKE_BUILD_TYPE=Debug -DCAPIO_BUILD_TESTS=ON -DCAPIO_LOG=ON
cmake --build build -j$(nproc)
sudo cmake --install build
sudo ldconfig
```

Note that `capio/server` and several test directories collect source files with plain CMake `GLOB`: re-run `cmake`
configure after adding new source or test files.

### Unit and FS-streaming tests

```bash
CAPIO_DIR=/tmp capio_posix_unit_tests
CAPIO_DIR=/tmp capio_server_unit_tests
capio_fs_streaming_tests
```

To also run the `tailnet` and `headscale` unit tests without Go or `libtailscale`, configure with
`-DCAPIO_ENABLE_TAILNET=ON -DCAPIO_TAILNET_LIBTAILSCALE=OFF` (uses a fake transport) and run:

```bash
capio_server_unit_tests --gtest_filter='Tailnet*:Headscale*'
```

### Syscall tests (memory and FS variants)

Syscall tests require a running `capio_server` with an exclusion list that includes `/aNonExistingFile` (opening any
other missing file inside `CAPIO_DIR` blocks waiting for a producer):

```bash
mkdir -p /tmp/capio && cd /tmp/capio
echo '{"name": "CAPIO", "IO_Graph": [], "exclude": ["/aNonExistingFile", "/"]}' > test_config.json

# Memory variant
capio_server -o capiocl.config_path=test_config.json &
SERVER=$!
sleep 5
CAPIO_DIR=/tmp/capio LD_PRELOAD=libcapio_posix.so capio_syscall_unit_tests
kill $SERVER && wait $SERVER || true
rm -f /dev/shm/CAPIO* /dev/shm/sem.CAPIO*

# File system variant (skips memory-only tests)
capio_server -o capiocl.config_path=test_config.json &
SERVER=$!
sleep 5
CAPIO_DIR=/tmp/capio LD_PRELOAD=libcapio_posix_fs.so capio_syscall_unit_tests \
  --gtest_filter='-*tat*OnDirectory*:*FcntlLease*:*FcntlSeals*:*FromAPosixFileIntoACapioFile:*FromACapioFileIntoAPosixFile:*SpliceFromACapioFile*:*SpliceIntoACapioFile*:*SendfileFromACapioFile*'
kill $SERVER && wait $SERVER || true
rm -f /dev/shm/CAPIO* /dev/shm/sem.CAPIO*
```

### Sanitizers (ASan / UBSan)

Configure with `-DCAPIO_SANITIZERS=address,undefined` to instrument `capio_server`, `capio_posix_unit_tests`, and
`capio_server_unit_tests` (preloaded client libraries are not instrumented directly, though their requests exercise the
sanitized server):

```bash
ASAN_OPTIONS=detect_leaks=0 \
UBSAN_OPTIONS=print_stacktrace=1 \
OMPI_MCA_memory=^patcher \
capio_server_unit_tests
```

`detect_leaks=0` suppresses expected per-thread client cache allocations that live until process exit, and
`OMPI_MCA_memory=^patcher` avoids Open MPI memory-hook conflicts with AddressSanitizer.

### Multinode integration tests

See [`capio/tests/integration`](https://github.com/High-Performance-IO/capio/tree/master/capio/tests/integration):

```bash
docker build --build-arg CAPIO_BUILD_TESTS=ON --build-arg CMAKE_BUILD_TYPE=Debug \
  --build-arg ENABLE_COVERAGE=ON --target coverage --tag alphaunito/capio:multinode .
cd capio/tests/integration
docker compose up --abort-on-container-failure
docker compose down -v
```

## Code style and Doxygen checks

C++ sources are formatted with `clang-format` 23.1.5 using the repository's `.clang-format`, and spelling is checked
with [codespell](https://github.com/codespell-project/codespell). Run them locally via `scripts/conformance.sh` or the
corresponding CMake targets (`format`, `format-check`, `codespell-check`, `codespell-fix`, `pre-push`):

```bash
scripts/conformance.sh format
scripts/conformance.sh pre-push
```

Check that all Doxygen comments parse without warnings using `capio-tools`:

```bash
python3 /path/to/capio-tools/manual/build.py check capio /path/to/capio
```

## Documentation

A change of behaviour, of an option or of the configuration is documented in this manual, by a pull request to
`capio-tools` that the pull request of CAPIO links. See
[Manual](https://github.com/High-Performance-IO/capio-tools/blob/master/docs/manual.md#changing-the-documentation).
