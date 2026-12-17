# Explicit Cloudflare Workers Build Trigger

This file is the sole path watched by Cloudflare Workers Builds for this repository.

Only edit this file when an intentional Cloudflare Workers build is required.

- Trigger purpose: explicitly request the configured TeamWork POC build.
- Trigger changes must be reviewed like any other deployment-affecting change.
- Editing source files under poc/topcoat-worker does not trigger Cloudflare Builds by itself.
- This marker does not authorize remote deployment beyond the repository's configured build/deploy workflow.
