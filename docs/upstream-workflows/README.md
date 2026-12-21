# Martini GitHub Actions and archived workflows

The YAML files **in this directory** are historical upstream reference files. GitHub Actions uses files in [`.github/workflows/`](../../.github/workflows/) instead.

| Workflow | Purpose |
| --- | --- |
| [v0.6.0 development validation](../../.github/workflows/martini-v060-validation.yml) | Branch-specific launcher/runtime checks and optional portable package. |
| [Performance intelligence](../../.github/workflows/martini-performance-intelligence.yml) | Review-branch checks; available jobs depend on the exact revision and branch. |
| [Audit checks](../../.github/workflows/martini-audit-checks.yml) and [performance dev](../../.github/workflows/martini-performance-dev.yml) | Separate development and diagnostics checks; not a public release. |

For a binary, check the [run](https://github.com/heaterzero/Martini/actions), exact commit, Windows job results, and artifact expiry. A successful validation run may intentionally produce no ZIP. Historical publish workflows are retained; use the [published releases page](https://github.com/heaterzero/Martini/releases) for public releases, not a job's existence or a green check.

See [how to build and verify a package](../GETTING-STARTED.md#build-from-source-on-windows). Do not treat a CI pass as a gameplay or rendering result.
