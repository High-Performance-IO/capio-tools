# File locations {#capio_file_locations}

[TOC]

Every CAPIO file in memory mode has a single **home node**: the server that owns its data buffer and authoritative
metadata. `HomeNodeService` (`capio/server/include/remote/home_node_service.hpp`) maintains a table of known virtual
paths and their home nodes on every server, communicating over the active `Backend` (similar to ARP):

| Request | Sent | Meaning |
|---|---|---|
| `LOCATION_ANNOUNCE <path>` | Broadcast to all peers when a server creates a file | Sender is the home node of `<path>` |
| `LOCATION_FORGET <path>` | Broadcast to all peers when the home removes a file | `<path>` is no longer held by sender |
| `LOCATION_QUERY <id> <path>` | Broadcast by a server that does not know `<path>` | Ask every peer who holds `<path>` |
| `LOCATION_ANSWER <id> <0 or 1> <path>` | Unicast reply to the querying server | Whether sender is the home of `<path>` |

Every peer answers a `LOCATION_QUERY`, so a lookup for a non-existent file finishes as soon as all connected peers
respond (or after `capio.location.query_timeout_ms`).

> [!IMPORTANT]
> Blocking home-node lookups must **never** run on the `RemoteListener` thread: the listener thread must stay free to
> receive `LOCATION_ANSWER` and `LOCATION_ANNOUNCE` messages that unblock waiting threads.

## Home selection and remote operations

A file's home is chosen according to its CAPIO-CL policy: the server of its first producer (`create`), or an explicitly
configured node (`home_node`). If two servers simultaneously announce the same file, the configured home wins; under
the `create` policy, the server whose node name sorts lexicographically first wins.

Servers that do not hold the file interact with it through `CapioRemoteFile` (`capio/server/include/storage/file/remote.hpp`),
forwarding operations to the home node over `Backend`:

- Producers forward creations (`CREATE`), writes (`WRITE <offset> <size> <path>` + payload), attribute updates
  (`SETATTR`), truncations (`TRUNCATE`), closes (`CLOSE`), and commits.
- Consumers fetch byte ranges (`READ`) and metadata (`STAT`) from the home node, or invoke remote `COPY_FILE_RANGE`.
- Only the home node unlinks or renames a file: peers send `UNLINK` or `RENAME` with a request `<id>`, and the home's
  reply (`UNLINK_REPLY`, `RENAME_REPLY`) answers the waiting client.
- Directory entry additions and removals are replicated across peers via `DIRECTORY_ENTRY_ADD` and
  `DIRECTORY_ENTRY_REMOVE`.

## Reply tracking and peer loss

While a client is blocked on a remote server, its request carries a numeric `<id>` that the peer echoes in its reply.
`RemoteReplies` (`capio/server/include/remote/remote_replies.hpp`) pairs each `<id>` with the waiting client: the
sender calls `expect()` before transmitting the request and `arrived()` when the reply comes back.

If the target peer is disconnected—or if `MTCLBackend` (on Linux) or `TailnetBackend` detects a lost connection and
calls `RemoteReplies::serverLost()`—waiting clients receive `CAPIO_REPLY_SERVER_LOST` and their syscall fails with
`EIO`. The lost server remains recorded as the home of its files until it reconnects.

## Races, renames, and server exit

A server waiting for a file to be created wakes on `LOCATION_ANNOUNCE`, and re-queries every
`capio.location.requery_interval_ms` (default 500 ms) in case an announcement was sent before peers finished
connecting. A rename or migration is handled as a removal followed by a creation; `LOCATION_FORGET` only removes a path
if the sender still matches the recorded home, so a late forget cannot overwrite a newer announcement.

Only currently running servers are queried: a file whose producer and server exited before consumers started is assumed
to have been persisted to disk under `capio.root`. A new backend needs nothing beyond `get_nodes()` and
`send_request()` to participate in file location.
