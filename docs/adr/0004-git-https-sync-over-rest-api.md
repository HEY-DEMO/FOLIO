# Git over HTTPS Sync Instead of GitHub REST File APIs

We decided to use the GitHub REST API only once at setup (to locate or create the user's private repository) and perform all ongoing note synchronization via Git over HTTPS, authenticated with a token obtained via OAuth Device Flow.

Using Git over HTTPS avoids GitHub's REST API rate limits during normal editing, batches any number of modified notes into a single compressed packfile transfer, and provides standard commit history and 3-way merging instead of reimplementing per-file SHA tracking and merge logic over the Contents or Git Trees APIs.
