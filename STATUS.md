# STATUS — SigmaOS-svnpath

## Current state

- **Working:** yes — faithful port of devscripts `svnpath.pl` (100-line
  Perl script).
- **Verified:** differential suite green vs reference (stubbed
  `svn`/`svk`): plain URL, tags/branches/trunk substitution,
  mid-path first-match rule, `trunkx` non-match, double-slash paths,
  chdir into second arg, extra args ignored, empty wanted, ENOENT/ENOTDIR
  exit codes, missing-tools path (svk shell diagnostic + exit 255),
  svk-only fallback, multi-URL-line output, lowercase/malformed `URL:`
  lines, and `~/.svnpath` override (success, false-return, syntax
  error, directory, internal die, stdout side-effects, skipped without
  wanted arg).
- **Tests:** 7 AAA integration tests green (`cargo test`).
- **Gates:** `cargo build`, `cargo test`, `cargo clippy -D warnings`,
  `cargo fmt --check` all clean.

## Contract

- `provides`: `svnpath`, `sigmaos-svnpath`
- `depends_on`: `svn`/`svk` at runtime (same delegation model as the
  reference); `perl` only when `~/.svnpath` exists

## Known limitations

- `~/.svnpath` require-failure diagnostics are rewritten from the
  `perl -e` wrapper's `at -e line 1.` to the reference's `at $0 line
  85/86.` form; exotic perl error shapes not observed may keep `-e`
  attribution.
- `File::HomeDir->my_home` modelled as `$HOME`-when-defined else
  `getpwuid($<)` — matches the module's Unix behaviour.
- Non-UTF-8 argv is supported via `args_os`; non-UTF-8 tool output
  passes through as raw bytes.

## Next steps

- None planned; component is complete for its scope.

<!-- sigmaos-whats-next:begin -->

## What's next

- **Declared maturity:** `Implemented`
- **Next milestone:** none
- **Test evidence:** cargo test
- Declared next milestone: none
- Harden edge cases, extend differential tests against the reference behavior, and wire the component into the ISO image / dependent suites.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

<!-- sigmaos-whats-next:end -->
