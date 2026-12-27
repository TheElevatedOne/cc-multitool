---
title: JavaScript and TypeScript
summary: Plain modules for small things, few packages, strict types
load: on-demand
when: writing, changing or running JavaScript or TypeScript code
paths: "*.{js,mjs,cjs,jsx,ts,tsx}, package.json"
commands: npm, npx, node, pnpm, yarn, bun
order: 60
---
# JavaScript and TypeScript

- ES modules. Small sites and scripts stay plain JavaScript, without a framework and without a build step.
- First what the browser and Node have already: `fetch`, `URL`, `Intl`, `node:test`. The lock file is committed, install
  with `npm ci`.
- TypeScript is `strict`, and no `any` to silence an error.
- Text from users, files or other sites never goes into `innerHTML` or into a command.
- Every promise is awaited or has its error handled. A failed request names the address and the status.
