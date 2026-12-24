# SigmaOS-svnpath

`svnpath`-compatible Subversion URL helper for SigmaOS — a faithful Rust
port of the devscripts `svnpath.pl` script.

## What it does

Run inside a Subversion working copy:

- `svnpath` — prints the repository URL for the working copy
  (`svn info . | grep -i ^URL: | cut -d' ' -f2`, falling back to
  `svk info . | grep -i '^Depot Path:' | cut -d' ' -f3`).
- `svnpath tags|branches|trunk` — prints the URL with the first
  `/trunk`, `/branches`, or `/tags` path component replaced by the
  requested name.
- `svnpath NAME DIR` — same, after `chdir`-ing into `DIR`.

When a name is given and `~/.svnpath` exists, the file is `require`d
as Perl code (via a `perl -e` wrapper) so user overrides mutate the URL
exactly as in the reference.

## Fidelity

Byte-identical observable behaviour vs the reference, verified by
differential testing: URL extraction through the real grep/cut pipeline
semantics (case-insensitive prefix match, single-space field splitting,
delimiter-less line passthrough), Perl backtick trailing-newline
retention, `$`-before-final-newline regex anchoring, first-match-only
substitution, chdir errno exit codes (ENOENT→2, ENOTDIR→20), the
`cannot get url at $0 line 77.` diagnostic (exit 255), `svk` fallback
with unsuppressed shell diagnostics, and `~/.svnpath` require semantics
including callsite line-number rewriting (85/86) for perl errors.

## Build & test

```sh
cargo build
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

## License

GPL-3.0-or-later. See `LICENSE`.
