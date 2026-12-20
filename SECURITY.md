# Security Policy

## Supported Versions

Security fixes are provided for the latest release on the `main` branch.
The current supported release line is `0.1.x`.

## Reporting a Vulnerability

Please do not open a public issue for security vulnerabilities.

Report vulnerabilities privately through GitHub's
[private vulnerability reporting](https://github.com/JannesBrands/bevy_ui_kit/security/advisories/new)
(Security → Report a vulnerability). Include:

- the affected crate and version/commit,
- a minimal reproduction or proof of concept,
- the potential impact, and
- any suggested fix or mitigation.

You should receive an initial response within a few days. Once a fix is
ready, a GitHub Security Advisory will be published together with the
release containing the fix, and reporters will be credited unless they
prefer to remain anonymous.

Dependency advisories that are already covered by the workspace's
`cargo audit` / `cargo deny` configuration (see `.cargo/audit.toml`,
`deny.toml`, and `CONTRIBUTING.md`) can still be reported privately if
they affect a shipped configuration; the existing ignores apply only to
unmaintained or otherwise unfixable transitive dependencies.
