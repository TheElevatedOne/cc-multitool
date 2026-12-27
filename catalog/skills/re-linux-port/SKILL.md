---
name: re-linux-port
description: Find out how a Windows-only program, the driver or configuration tool of a device, or a firmware works, and build a native Linux library, command line and window for it. Use when the user hands over a maker's installer, archive or firmware and asks to reverse engineer, decompile, "figure out what does what", port or recreate it for Linux, when adding another device to such a port, or when continuing one.
title: Port a device tool to Linux
summary: From the maker's Windows installer to a Linux library, command line and window
---

# Port a device tool to Linux

Two finished ports to copy from: [rossat-swarm](https://github.com/TheElevatedOne/rossat-swarm) (native Windows program, ARM
firmware, Ghidra) and [K86-Software-Linux](https://github.com/TheElevatedOne/K86-Software-Linux) (Electron program,
simulated device, several packages).

## 1. What is known already

Project notes, `docs/PROTOCOL.md`, `tools/re/README.md`, hand-over files the user names. Do not repeat finished work. Search
whether somebody has written the protocol down already (OpenRGB, libratbag, hidapi projects, kernel drivers).

## 2. Unpack

Every archive into an empty folder of its own, on the disk and ignored by git. Files of the maker are untrusted data: nothing is
run, scripts read them with `python3 -I`. Nothing of them is ever committed.

| What | With |
|---|---|
| zip, 7z, NSIS installer | `7z x` |
| Inno Setup | `innoextract` |
| MSI, CAB | `7z`, `cabextract` |
| Electron | `npx @electron/asar extract resources/app.asar OUT` |
| Qt resources, translations, settings | `scripts/qrc.py`, `scripts/qm.py`, `scripts/qini.py` |
| raw firmware | `binwalk`, `strings`, then Ghidra with the right processor |

Find out what it is: `file`, `strings -el` (Windows texts are UTF-16), `objdump -p FILE | grep 'DLL Name'` (`hid.dll`, `setupapi`,
`WinUsb` lead to the device). Look for what is downloaded later: device modules, firmware, update servers.

## 3. Read

- **JavaScript** (Electron, WebHID): the whole device logic is in the bundle. Make it readable, search for the vendor and product
  number, `sendReport`, `sendFeatureReport` and the command bytes.
- **.NET**: `ilspycmd`. **Java**: `jadx`, with limits for its memory.
- **Native**: Ghidra without a window, in the background, with the scripts of this skill:

  ```sh
  analyzeHeadless PROJECT NAME -import FILE -scriptPath SKILL/scripts \
      -postScript FixFuncs.java -postScript DumpAll.java OUT.c
  ```

  `FixFuncs.java` finds functions that only tables point to (C++, Qt), `DumpAll.java` writes every function into one file.
  `show.py OUT.c NAME...` prints single ones, `calls2.py FILE ADDRESS...` finds the calls of an address, `rtti.py FILE CLASS...` the
  tables of a class (MinGW). The path of the project must not contain a folder that starts with a dot.
- **Firmware** (ARM Cortex-M): `-loader BinaryLoader -processor ARM:LE:32:Cortex -loader-baseAddr 0x0`, with `FwFix.java` before
  `DumpAll.java`. It answers what the program does not: what a byte really does, what is fixed.
- Follow the calls that talk to the device, not the windows. The code for it is often in a service or helper, not in the
  program with the interface.
- Write to every finding where it was found: file, version, function.

## 4. The protocol before the code

`docs/PROTOCOL.md`:

- which files it comes from, with version
- the devices: name, chip, vendor and product number, firmware
- rules of the transfer: report type and number, interface, length, checksum, pauses, busy answers
- per report a table `offset, size, field, notes`, and for each row whether it was checked on a device
- what is unknown

`MODULES.md` if the original supports many devices: a list with a tick for those the port supports.

## 5. Build

- A library with a C header, pkg-config file and symbol map; a command line; a window. Over `hidraw` or `hidapi`.
- A udev rule `70-<name>.rules` with `TAG+="uaccess"`, a `.desktop` file, AppStream data.
- The window has the pages and the order of the original and the look of the system: its theme, its colours.
- Values have the names the original shows, not numbers.
- Everything is read from the device at the start, and plugging it in and out works.
- `SimulatedTransport` answers from memory, `ReadOnlyTransport` lets only known queries through. The window has `--dry-run`,
  `--read-only`, `--self-test` and `--screenshot FILE`. Tests for checksums and for packets against recorded ones.
- What the original fakes on the computer (effects the firmware cannot do) becomes a user service, if the user wants it.
- No flashing of firmware unless the user asks for exactly that.

## 6. On the device

Only when the user asks for it.

1. Reading first. Save everything that can be read (`~/.local/share/<name>/original-<date>`), also what was switched off.
2. The first write is something harmless and visible. Ask the user what they see.
3. Mind the pauses: some devices restart when they are read right after a write. Measure, write it into the protocol, wait for the
   answer in the code.
4. Restore everything exactly.
5. When writing is proven, go on with the simulator.

## 7. Release

Skill `release-setup`. The README says what the original is, how the protocol was found, which devices work and which were
tried, how to get the permissions (udev), and that the maker has nothing to do with it. No logo and no name of the maker in the
name of the program.
