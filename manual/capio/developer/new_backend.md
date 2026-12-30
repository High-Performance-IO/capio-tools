# Adding a backend {#capio_new_backend}

[TOC]

Inter-server communication backends live in `capio/server/include/remote/backend/` (headers) and `capio/server/src/`
(sources). Include the new backend header in `capio/server/include/remote/backend/include.hpp`.

## Class requirements

Subclass `Backend` (`capio/server/include/remote/backend.hpp`) and implement its virtual interface:

- **Request/payload framing**: Remote requests are textual, NUL-terminated, and path-last. `send_file()` and
  `recv_file()` must keep request headers and binary payloads non-interleavable and associated with the current request,
  respecting `max_file_transfer_size()`.
- **Peer liveness and interruption**: Implement `isConnected()` and `interrupt()` so `RemoteListener::stop()` can wake
  blocked receive loops cleanly during shutdown. Whenever a peer connection is lost, call `RemoteReplies::serverLost()`
  so clients waiting on that peer fail promptly with `EIO` (`CAPIO_REPLY_SERVER_LOST`) instead of hanging.
- **`SIGPIPE` safety**: `capio_server` ignores `SIGPIPE`; write errors on closed peer sockets return `EPIPE` and must
  be handled cleanly without terminating the server.
- **Control service (optional)**: If monitors should connect over your backend, distinguish monitor connections from
  peer servers and hand them to `ControlService::connect()`.

## Factory and registration

1. Add a static `void make()` member to the backend class. `make()` reads the backend's settings from
   `RuntimeConfiguration`, constructs the backend, and assigns the global `backend` pointer (`utils/server_state.hpp`).
   Keep direct constructors public so unit tests can inject fake transports or explicit settings.
2. Add a branch in `select_backend()` (`capio/server/src/backend.cpp`, declared in
   `capio/server/include/remote/listener.hpp`) matching your backend name and calling `YourBackend::make()`.

## Configuration and documentation

1. Add backend-specific options to `RuntimeConfigurationSchema::options()` in
   `capio/server/src/runtime_configuration_schema.cpp` under `capio.backend.config.<name>.*`, with matching help
   strings in `capio/common/constants.hpp`. They are then validated automatically and rendered in
   `capio_server --genconf` and the generated [Server options](../user/options.md) manual page.
2. Update `CAPIO_SERVER_CONFIG_BACKEND_TYPE_HELP` in `capio/common/constants.hpp` to list the new backend name.
3. Update [Multiple nodes](../user/backends.md) in `capio-tools` to document how users configure and run it.
