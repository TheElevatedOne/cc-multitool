---
title: C#
summary: The project decides the versions, nothing allocates in every frame
load: on-demand
when: writing, changing or building C# code
paths: "*.cs, *.csproj, *.props, *.sln"
commands: dotnet, ilspycmd
order: 30
---
# C#

- The project file decides target framework, language version and nullable. Do not raise them for a newer feature.
- `dotnet build -c Release` without warnings. Package versions are exact.
- Libraries of a game or program are referenced with `Private="false"`, by a path that the Makefile or a local file sets.
  They are never committed.
- Look up what a library really does with `ilspycmd`. Never guess a name or a signature.
- Code that runs in every frame allocates nothing: no LINQ, closures, boxing or new strings there.
- `using` for what has to be closed. No `async void` outside event handlers.
