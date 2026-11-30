# SigmaOS-xorg-server

Xorg server LTS build & config

- **Category:** Drivers & Hardware
- **Engine:** graphics
- **Language:** Rust

## Build & Test

```sh
cargo build
cargo test
```

Part of the SigmaOS multi-repository component ecosystem.

## Commands

`sigmaos-xorg` — X display output configuration manager.

- `add/remove/list/get/mode/pos/primary/enable/disable/bounds`
- `path` — print state file location

State persists as JSON under `$XDG_STATE_HOME/sigmaos/`.
