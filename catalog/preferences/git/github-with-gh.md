---
title: GitHub through gh
summary: No SSH keys and no password windows, everything uses the login of gh
order: 20
needs: gh
---
# GitHub

- Everything on GitHub goes through `gh`: cloning, repositories, releases, workflows, pull requests, issues.
- Push, fetch and pull use the login of `gh` over https and never ask for a password:
  `GIT_TERMINAL_PROMPT=0 git -c credential.helper= -c 'credential.helper=!gh auth git-credential' push origin main`
- Never an SSH key for GitHub, never a password or token in an address, a file or a command.
- My account is {{github_user}}.
