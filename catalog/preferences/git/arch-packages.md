---
title: Arch packages and the AUR
summary: Packages in aur/, fresh checksums, first upload only when you ask
load: on-demand
when: creating or changing a PKGBUILD or an AUR package
paths: PKGBUILD, .SRCINFO, aur/**
commands: makepkg, updpkgsums, namcap
needs: arch
order: 90
---
# Arch packages

- They lie in `aur/<package>/` of their project, usually as a pair: `<name>-bin` from the release files and `<name>-git`
  from the source.
- After every change: `updpkgsums`, then `makepkg --printsrcinfo > .SRCINFO`. A test build is fine; delete its output.
- A `-bin` package is raised only after the release exists.
- The first upload to the AUR happens only when I ask for that package by its name. Before it: the name is free, licence and
  dependencies are right, and it follows the submission guidelines of the AUR and the package guidelines of the ArchWiki.
- Commits there have my git author and do not mention Claude.
- My account on the AUR is {{aur_user}}.
- Uploads use this key: `GIT_SSH_COMMAND='ssh -o BatchMode=yes -o IdentitiesOnly=yes -i {{aur_key}}'`.
- Later updates go only through the workflows of `{{aur_repo}}`. No other repository gets the key.
