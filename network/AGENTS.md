# network

A shared world over gRPC, HTTP and WebSocket. Guide: [docs/network.md](../docs/network.md).

| Path in `src/` | Role |
|---|---|
| `protocol/`, `../proto/dimension.proto` | The messages |
| `transport/` | gRPC, HTTP, WebSocket, each behind a feature of that name |
| `server/`, `client/` | Lobby, state, broadcast; connection and sync |
| `serialize/`, `utils/` | Bytes, compression, order, reconnecting |

This crate uses outside libraries (tonic, axum), because it speaks to other programs. Nothing else depends on it.

```bash
just test-network
just run-network-server
just run-network-client
```
