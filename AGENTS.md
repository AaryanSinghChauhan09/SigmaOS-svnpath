# AGENTS.md — SigmaOS-svnpath

## Build & Test

```sh
cargo build
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

## Rules

- Single `main` branch; tests follow AAA pattern.
- `unsafe` confined to the getpwuid_r FFI block (fleet precedent).
- No hardcoded secrets — env vars or secret manager only.
- GPL-3.0-or-later. SigmaOS identity only; no upstream project references.
- Docs live in the GitHub Wiki; keep `docs/` minimal staging content.
- Fidelity contract: byte-identical output/exit codes vs the reference
  devscripts implementation, including stderr diagnostics and quirks.
- Component manifest: `COMPONENT.toml`. Interconnect: `tools-sigmaos.sh`.

## Component notes

- `svnpath`-compatible Subversion URL helper: `svn info`/`svk info`
  URL extraction replicating the grep|cut pipeline (Perl backticks keep
  trailing newlines), first-match `/(trunk|branches|tags)($|/)`
  substitution with `$`-before-final-newline semantics, chdir errno
  propagation, and `~/.svnpath` Perl-override `require` via a
  `perl -e` wrapper with callsite line-number rewriting.

## Repository Skill

- Read `.agents/skills/sigmaos-svnpath-maintenance/SKILL.md` before changing code, tests, manifests, or documentation.
- Also load `~/.agents/skills/sigmaos-universal-component-maintenance/SKILL.md` (universal rules for all SigmaOS repos).
- Also load `~/.agents/skills/sigmaos-engineering-principles-extended/SKILL.md` (domain-specific rules).
- Also load `.agents/skills/sigmaos-debian-mint-parity/SKILL.md`, `.agents/skills/sigmaos-testing-and-verification/SKILL.md`, and `.agents/skills/sigmaos-docs-wiki-and-security/SKILL.md`.
