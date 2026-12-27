---
name: github-gh
description: How to commit, tag, push, pull, clone, fork, create, rename and edit repositories, run workflows and make releases and pull requests on GitHub, always through the `gh` program and its login, never with SSH keys or password windows. Use whenever a task touches a GitHub remote or the user says commit, push, tag, release, publish, "add this repo", "run the workflow", rename a repository, change its description or topics, or open a pull request.
title: GitHub through gh
summary: Commits, pushes, releases, workflows and pull requests without a password window
---

# GitHub through gh

## The rule

1. `gh` does what it can do: clone, fork, create, edit and rename repositories, releases, workflows, runs, pull requests,
   issues, reading and changing single files on GitHub.
2. `git` does the local work (`status`, `diff`, `add`, `commit`, `tag`, `log`, `remote set-url`) and moves commits. For
   push, fetch and pull it uses the login of `gh` and asks nothing:

   ```sh
   GIT_TERMINAL_PROMPT=0 GCM_INTERACTIVE=never git -c credential.helper= -c 'credential.helper=!gh auth git-credential' push origin main
   GIT_TERMINAL_PROMPT=0 GCM_INTERACTIVE=never git -c credential.helper= -c 'credential.helper=!gh auth git-credential' fetch origin
   GIT_TERMINAL_PROMPT=0 GCM_INTERACTIVE=never git -c credential.helper= -c 'credential.helper=!gh auth git-credential' pull --rebase origin main
   ```

   The empty `credential.helper=` switches off every other helper, the second one adds the one of `gh`.
3. Remotes are `https://github.com/OWNER/REPO.git`. An SSH remote is changed with `git remote set-url origin https://...`.

The user's account is {{github_user}}.

## Commit and push

- Whether a finished change is pushed without asking is said in the user's preferences. If they say nothing, commit and
  push only when asked.
- `git status` first, then add files by name. Never sweep in build output, downloads or screenshots.
- Commit and push are two separate commands, so that a refused push does not hide a commit.
- Message: one short line, an imperative or `Area: what changes`. A release commit is `Name x.y.z`. End with the
  attribution lines of the session if it has any. Use a heredoc for more than one line.
- Tags are the bare version (`0.1.0`). Push the branch and its tag together, so that a workflow started by the tag sees the
  commit.
- Never force-push, rewrite published history or delete remote branches and tags unless the user asks for exactly that.
  Before it, keep the old state in a backup branch.
- Never store a password or token anywhere, also not one the user pastes.

## Repositories

```sh
gh repo clone OWNER/NAME [DIR]
gh repo fork OWNER/NAME --clone --remote          # the original becomes `upstream`
gh repo create NAME --public --source . --remote origin --description "..."
gh repo view OWNER/NAME --json name,description,visibility,isEmpty,defaultBranchRef,repositoryTopics
gh repo edit OWNER/NAME --description "..." --homepage URL --add-topic a,b,c
gh repo rename NEW -R OWNER/OLD --yes             # then change the address of `origin`
```

- Look whether a name is free before you create or rename (`gh repo view` fails).
- Making a repository public, deleting or transferring it is the user's decision. Ask, even when it seems to be meant.
- In a fork run `gh repo set-default OWNER/FORK` once, or `gh pr create` and `gh release` go to the original project.
- A file without a clone: `gh api repos/O/R/contents/PATH --jq .content | base64 -d`.

## Workflows and releases

```sh
gh workflow list -R O/R
gh workflow run build.yml -R O/R --ref main
gh run list -R O/R -L 5
gh run watch ID -R O/R --exit-status --interval 20    # takes a while: run it in the background
gh run view ID -R O/R --log-failed | tail -60
gh release view TAG -R O/R --json url,assets --jq '{url, assets: [.assets[].name]}'
gh release download TAG -R O/R -p '*.tar.gz' -D DIR
```

- `gh run watch ... | tail` hides the exit code. Ask for the result afterwards: `gh run view ID --json conclusion`.
- A fork does not always start workflows on a push: use `gh workflow run`.
- Releases come from the workflow that the tag starts. By hand (`gh release create TAG FILES --notes-file notes.md`) only
  when there is no workflow or the user asks for it.
- When a release cannot be made (a red workflow, versions that disagree), raise nothing, push nothing and say why.

## Pull requests and issues

`gh pr create --title "..." --body-file body.md`, `gh pr view --comments`, `gh pr checks`, `gh issue list|view|create`.
Write `@name` only for a real person who should get a message.

## When it fails

- `gh auth status`. The login has expired: ask the user to run `gh auth login`. Do not fall back to SSH, another helper or a
  pasted password.
- `could not read Username`: the helper was not used, or the remote is not https.
- `refusing to allow an OAuth App to create or update workflow`: the user has to run `gh auth refresh -s workflow`.
