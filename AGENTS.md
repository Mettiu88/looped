# Instructions for AI agents

The rules are in [CONTRIBUTING.md](CONTRIBUTING.md): read it before changing anything. They are the same for people and agents. The documents are listed in [docs/README.md](docs/README.md).

In short:

- Agree on a feature before writing its code: its sheet in `docs/features/` comes first.
- Tests and documents go in the same commit as the code. Every acceptance criterion has an end-to-end test that names it.
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` must pass. Never delete, ignore or weaken a test for this, and never use `--no-verify`.
- The audio thread never allocates, locks, reads files or logs.
- The user's music files and other programs' libraries are never modified.
- Everything in the repository is in English.
- Say plainly what you did not verify, above all what needs ears or a real console.
