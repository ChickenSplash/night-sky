# Server shell

`crates/server` is a placeholder for future multiplayer: ships and
server-authoritative physics will run here (see the
[flight-sim plan](../plans/flight-sim.md)). Today it serves nothing but its
health, holds no game state, and the client neither needs nor contacts it.
Galaxies, systems and bodies are generated inside the client from
`crates/simulation`.

## Serving and configuration

- The server binds to `127.0.0.1:4321` by default. `SPACE_BIND` overrides the
  address.
- Binding to a non-loopback address exposes the service to that network.
  Configure access controls and HTTPS separately for public deployment.
- `GET /health` reports service health. There are no other routes.
- `scripts/run.sh` starts it beside the client, waits for `/health`, and writes
  its output to `data/server.log`. The client runs alone with
  `cargo run --locked -p space-client`.
- Any future credentials belong only in the server, never the client, API
  models or logs.

The [developer API](../client/developer-api.md) is a different server,
inside the client, fixed to loopback and normally on port 4322.
Build/run prerequisites are in [development](../development.md).
