# Environment variables {#capio_environment}

[TOC]

For `capio_server`, environment variables override built-in defaults, while settings in a YAML configuration file or
`-o KEY=VALUE` flags override environment variables. See [Server options](options.md).

## Server and application

These variables must match between the `capio_server` on a node and all preloaded applications connecting to it:

| Variable | Server config key | Default | Purpose |
|---|---|---|---|
| `CAPIO_WORKFLOW_NAME` | `capiocl.workflow_name` | `CAPIO` | Namespaces shared-memory IPC channels and must match the workflow `"name"` in CAPIO-CL. |
| `CAPIO_CACHE_LINES` | `capio.cache.lines` | `10` | Number of cache-line slots in each thread's shared-memory data queue. |
| `CAPIO_CACHE_LINE_SIZE` | `capio.cache.line_size` | `262144` (256 KiB) | Byte size of each shared-memory data cache line. |
| `CALF_LOG_DIR` | — | `./capio_logs` | Output directory for CALF trace/log files (requires `-DCAPIO_LOG=TRUE` in Debug builds). |
| `CALF_LOG_PREFIX` | — | — | Filename prefix for CALF log files (requires `-DCAPIO_LOG=TRUE` in Debug builds). |

## Server only

| Variable | Server config key | Default | Purpose |
|---|---|---|---|
| `CAPIO_METADATA_DIR` | `capio.metadata_dir` | Value of `capio.root` | Shared directory storing CAPIO-CL `on_close:N` counters across nodes. |
| `CAPIO_PREFETCH_DATA_SIZE` | `capio.storage.prefetch_data_size` | `0` (disabled) | Minimum transfer size in bytes when fetching data from peer servers. |
| `CAPIO_TAILNET_AUTHKEY` | `capio.backend.config.tailnet.auth_key` | Empty | Pre-auth key used by the `tailnet` backend to enroll with Headscale. See [Tailnet](tailnet.md). |
| `CAPIO_CONTROL_TOKEN` | `capio.control.token` | Empty | Authentication token required when `capio.control.enabled=true`. See [Control service](control.md). |
| `CAPIO_MTCL_ADVERTISE_HOST` | — (env only) | Node hostname | IP address or hostname advertised by this server in the `mtcl` backend. See [Multiple nodes](backends.md). |

> [!NOTE]
> `CAPIO_FILE_INIT_SIZE` was removed after CAPIO 2.0.0. Initial in-memory buffer sizes are now configured per file or
> glob pattern in CAPIO-CL (`storage.initial_size`, defaulting to 4 GiB).

## Application only

| Variable | Default | Purpose |
|---|---|---|
| `CAPIO_DIR` | Unset (CAPIO inactive) | Directory intercepted by `libcapio_posix.so` / `libcapio_posix_fs.so`, mapped to `/` on the server. |
| `CAPIO_APP_NAME` | `default_app` | Step name sent in the handshake; must match the step `"name"` in the CAPIO-CL `IO_Graph`. |
