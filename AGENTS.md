# Prysm

Prysm turns screen colours into WLED LED colours. One Cargo workspace
(`crates/`: `engine/`, `adapters/`, `surfaces/`, `hosts/`, `tools/`), the npm
workspace in `frontend/`, packaging in `packaging/`. It builds two desktop hosts
(`prysm-headless`, `prysm-tui`) and two LG webOS TV packages (full, slim).

Work arrives as beads through Gas Town. `gt prime` and `bd prime` give your
role, your bead and how to finish it; follow them.

Follow the [contribution guidelines](docs/developers/guidelines.md): they are
the rules for code, commits and docs. Run `cargo xtask check` before `gt done`.
Use non-interactive flags (`cp -f`, `rm -f`, `ssh -o BatchMode=yes`); a prompt
hangs an agent.

The dev TV, WLED light and Pi bench are single devices in the owner's home. Use
one only when the bead records the owner's go-ahead; otherwise leave it alone and
finish with `gt done --status ESCALATED`. Addresses: `bd memories hardware`.

## Reference

- [Developer setup and checks](docs/developers/README.md)
- [Workspace map](docs/developers/workspace.md) and [architecture](docs/developers/architecture.md)
- [Technical decisions](docs/developers/decisions/README.md)
- [Error handling](docs/developers/error-handling.md)
- [HTTP/configuration contracts](docs/developers/control-api.md)
- [Frontend and generated API](docs/developers/frontend.md)
- [TV lifecycle and permissions](docs/developers/webos.md)
- [Packaging](docs/developers/packaging.md)
- [Debugging](docs/developers/debugging.md)
- [Set up Prysm](docs/users/README.md) (users), [research](research/README.md)
  (experiments). `work/` is local scratch: never a dependency, never committed.
  Code before 1.0 is in the tag `pre-1.0-consolidation`.
