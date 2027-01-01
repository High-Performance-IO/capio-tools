# Environment variables {#capio_environment}

[TOC]

For `capio_server`, environment variables override built-in defaults, while settings in a YAML configuration file or
`-o KEY=VALUE` flags override environment variables. See [Server options](options.md).

## References inside YAML files

A scalar value in the server's YAML configuration file can reference any environment variable as `${ENV_VAR}`. CAPIO
expands the reference when loading the file, before converting the value to the option's type:

```yaml
capio:
  backend:
    config:
    - tailnet:
        control_url: "https://${HEADSCALE_HOST}:443"
        auth_key: "${TAILNET_AUTH_KEY}"
  control:
    token: "${CAPIO_MONITOR_TOKEN}"
```

The expansion is single-pass: a value inserted from one variable is not expanded again. Use `$${ENV_VAR}` to write a
literal `${ENV_VAR}` without looking it up. An unset variable, an unclosed reference, or an invalid variable name stops
the server with a configuration error. An empty variable expands to an empty string.

The dedicated `CAPIO_*` variables listed below are read directly and are not expanded, and `-o KEY=VALUE` overrides are
not expanded either.

## Server and application

These variables must match between the `capio_server` on a node and all preloaded applications connecting to it:

| Variable | Server config key | Default | Purpose |
|---|---|---|---|
| `CAPIO_WORKFLOW_NAME` | `capiocl.workflow_name` | `CAPIO` | Namespaces shared-memory IPC channels and must match the workflow `"name"` in CAPIO-CL. |
| `CAPIO_CACHE_LINES` | `capio.cache.lines` | `10` | Number of cache-line slots in each thread's shared-memory data queue. |
| `CAPIO_CACHE_LINE_SIZE` | `capio.cache.line_size` | `262144` (256 KiB) | Byte size of each shared-memory data cache line. |
| `CALF_LOG_DIR` | — | `./capio_logs` | Output directory for CALF trace/log files (requires `-DCAPIO_LOG=TRUE` in Debug builds). |
| `CALF_LOG_PREFIX` | — | — | Filename prefix for CALF log files (requires `-DCAPIO_LOG=TRUE` in Debug builds). |

The per-thread `Cache` facade delegates these queues and the FS-variant consent/readability state to separate
`WriteCache`, `ReadCache`, `ConsentCache`, and `ReadCacheFS` classes. This layout does not change the settings above.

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
