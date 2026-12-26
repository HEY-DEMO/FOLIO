# GitHub OAuth App Device Flow with Optional Fine-Grained PAT

We decided to use a GitHub OAuth App (Device Flow, `repo` scope) as the primary login path, paired with an optional Fine-Grained Personal Access Token (PAT) fallback.

OAuth Apps allow one-step login and automatic private repository creation without forcing users through a GitHub App installation flow on GitHub.com, while the PAT fallback lets privacy-conscious users restrict access to a single repository if they prefer not to grant `repo`-wide OAuth scope.
