---
title: C and C++
summary: C11 and C++17, CMake or meson, no warnings, sanitizers
load: on-demand
when: writing, changing or building C or C++ code
paths: "*.c, *.h, *.cpp, *.hpp, *.cc, *.cxx, CMakeLists.txt, meson.build"
commands: cmake, meson, ninja, gcc, g++, clang, clang++
order: 20
---
# C and C++

- C11 for small tools and libraries, C++17 for programs. CMake with Ninja or meson; a Makefile for one or two files.
- Build outside the source (`build/`), with `-Wall -Wextra` and no warnings in own code.
- `CFLAGS`, `LDFLAGS`, `PREFIX` and `DESTDIR` from outside are respected: packages need them.
- C++: ownership is in the types (`std::unique_ptr`, containers, RAII for handles). No `new` and `delete` by hand.
- C: check every return value and every size, and free on every way out.
- When tests are allowed, run what changed once with `-fsanitize=address,undefined`.
- A library gets a C header, version macros, a symbol map and a pkg-config file.
