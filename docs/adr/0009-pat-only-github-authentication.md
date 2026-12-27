# PAT-Only GitHub Authentication (Superseding ADR 0006)

`Status: accepted` (supersedes [ADR 0006](0006-oauth-app-device-flow-with-pat-fallback.md))

We decided to remove GitHub OAuth Device Flow and authenticate exclusively with a GitHub Personal Access Token (PAT) across both Desktop and Android, defaulting the sync repository name to `folio-notes` (`DEFAULT_SYNC_REPO_NAME`) for new setups.

OAuth Device Flow requires distributing and maintaining a public OAuth App Client ID in builds and only supports `repo`-wide scope, whereas PAT-only authentication eliminates OAuth app setup friction, lets the app inspect existing owned private repositories (`GET /user/repos` and `GET /repos/{owner}/{repo}`) before attempting creation, and gives users direct control over token scope (either a Classic PAT with `repo` scope or a Fine-Grained PAT scoped to an existing private repo or with Account `Administration: Read & write`).
