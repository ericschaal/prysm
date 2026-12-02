# Charter

What the product owner may add to the backlog on its own. Sound, simple, fast.
Each idea follows the [contribution guidelines](../docs/developers/guidelines.md)
and is proven by `cargo xtask check`, without the dev TV, WLED light or Pi bench.

1. Code quality: fix clear defects in structure or error handling.
2. Readability: clearer names, comments and functions, with no change in behaviour.
3. Prune: delete dead code and simplify, as far as readability and quality allow. Deleting something needs evidence that nothing uses it.
4. Dev UX: `cargo xtask` commands, error messages and developer docs a contributor uses.

Out of scope: new features, new settings, routes or wire messages, packaging and
release, and changes to agent instructions (`AGENTS.md`, `.factory/`) unless a bead
is about them.
