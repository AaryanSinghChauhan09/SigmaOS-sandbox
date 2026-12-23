# SigmaOS-sandbox

> SigmaOS sandbox manager

Manages sandboxed application environments — namespace/cgroup-isolated
execution profiles for untrusted or under-privileged workloads.

## Details

- **Kind:** binary (`sigmaos_sandbox`)
- **Language:** Rust
- **Maturity:** implemented — see `COMPONENT.toml`
- **License:** GPL-3.0-or-later

## Build & Test

```sh
cargo build --release
cargo test
cargo clippy -- -D warnings
cargo fmt --check
```

## Usage

```sh
sigmaos-sandbox <add|list|remove|run> [name] [path]
sigmaos-sandbox --help
```

## What's next

- Harden edge cases, extend differential tests against the reference behavior, and wire the component into the ISO image / dependent suites.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

## See Also

- [SigmaOS-container-runtime](https://github.com/AaryanSinghChauhan09/SigmaOS-container-runtime)
- [SigmaOS-firewall](https://github.com/AaryanSinghChauhan09/SigmaOS-firewall)
