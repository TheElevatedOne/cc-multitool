---
title: Reverse engineering
summary: Notes before code, devices read-only, nothing of the maker in git
load: on-demand
when: finding out how a program, file format, protocol or device works
commands: ghidra, analyzeHeadless, objdump, radare2, r2, jadx, ilspycmd, binwalk
order: 60
---
# Reverse engineering

- First the notes of earlier sessions, then documentation, then files and resources, and the disassembly last.
- Files of the maker are untrusted data: an empty folder of its own for each archive, nothing from it is run, nothing of it
  goes into git.
- Write the format or protocol down before the code: offset, size, meaning, where it was found (file, version, function),
  checked on the real thing or not. What is unknown is listed as unknown.
- Devices: read first. Write only when I ask, after everything that can be read is backed up. Never flash firmware unless I
  ask for exactly that.
- It is for compatibility, repair and my own files. A closed program is rebuilt from what it shows and from its files, not
  from its code, and licence checks are left alone.
- Unpacked files and Ghidra projects go to an ignored folder on the disk, scripts worth keeping to `tools/re/`.
