# Explicit Cloudflare Workers Build Trigger

This file is the sole path watched by Cloudflare Workers Builds for this repository when Builds are enabled. Cloudflare Dashboard currently has Disable builds enabled, so no Cloudflare Build runs even when this file changes.

Only edit this file when an intentional Cloudflare Workers build is required.

- Trigger purpose: reserved path marker for a future intentional build after Builds are explicitly re-enabled, or for a separate manual deployment process.
- Trigger changes must be reviewed like any other deployment-affecting change.
- Cloudflare Builds are currently disabled; editing this marker does not trigger a build while Disable builds remains enabled.
- Editing source files under poc/topcoat-worker does not trigger Cloudflare Builds.
- This marker does not authorize remote deployment beyond the repository's configured build/deploy workflow.
