# Contributing

Contributions of code, sanitized Codex fixtures, compatibility reports, and performance benchmarks are welcome.

## Before You Start

1. Read [README.md](./README.md), [docs/ARCHITECTURE.md](./docs/ARCHITECTURE.md), [docs/CODE_STANDARDS.md](./docs/CODE_STANDARDS.md), [docs/DEVELOPMENT.md](./docs/DEVELOPMENT.md), and [docs/COMPATIBILITY.md](./docs/COMPATIBILITY.md).
2. Follow [AGENTS.md](./AGENTS.md), [docs/SECURITY.md](./docs/SECURITY.md), and [docs/TESTING.md](./docs/TESTING.md):
   - Write a failing test before implementing new behavior (TDD).
   - Keep Codex source files strictly read-only.
   - Never commit real Codex sessions, account IDs, tokens, keys, or local absolute paths.
3. Run `npm run check` and `git diff --check` before submitting a PR.

## Pull Request Checklist

- Clear summary of what changed and why.
- Sanitized fixture + regression test for any parser or compatibility change.
- Exact verification commands run and their observed output.
- No unverified Codex version compatibility claims.
