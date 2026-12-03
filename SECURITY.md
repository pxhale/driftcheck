# Security policy

## Reporting a vulnerability

Please report vulnerabilities privately using GitHub's
[private vulnerability reporting](https://github.com/pxhale/driftcheck/security/advisories/new)
rather than a public issue. Include steps to reproduce and the affected
version. You can expect an initial response within a few days.

## Scope notes

driftcheck runs configured commands (`[[command]]` checks, `fix` commands) and
queries dependency managers that may execute project code. Only run it with
configs and projects you trust. Issues where a *check* runs a fix, or a fix
runs without confirmation or `--yes`, are treated as security bugs.

## Supported versions

Only the latest released version receives fixes.
