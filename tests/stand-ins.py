#!/usr/bin/env python3
"""Stand-ins for what tests/roundtrip.sh must not touch: Claude Code and GitHub.

stand-ins.py claude ARGUMENTS      what `claude --version` and `claude plugin` do to the files of Claude Code
stand-ins.py releases DIRECTORY [ARCHIVES]
                                   a server with releases of CC Manager and cc-hw, and with the files in ARCHIVES as
                                   those of cc-multitool. It writes its address to DIRECTORY/address and offers the
                                   version that DIRECTORY/version names.
"""

import gzip
import hashlib
import io
import json
import os
import re
import sys
import tarfile
from http.server import BaseHTTPRequestHandler
from socketserver import TCPServer

HOME = os.environ.get("USERPROFILE" if os.name == "nt" else "HOME", "")


def load(path, default):
    try:
        with open(path, encoding="utf-8") as file:
            return json.load(file)
    except FileNotFoundError:
        return default


def save(path, value):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8") as file:
        json.dump(value, file, indent=2)


def claude(args):
    if args == ["--version"]:
        print(os.environ.get("PLAYED_VERSION", "2.1.358"), "(Claude Code)")
        return
    config = os.path.join(HOME, ".claude")
    known_file = os.path.join(config, "plugins/known_marketplaces.json")
    settings_file = os.path.join(config, "settings.json")
    copies_file = os.path.join(config, "plugins/installed_plugins.json")
    known = load(known_file, {})
    copies = load(copies_file, {"version": 2, "plugins": {}})
    settings = load(settings_file, {})
    plugins = settings.setdefault("enabledPlugins", {})
    match args:
        case ["plugin", "marketplace", "list", "--json"]:
            print(json.dumps([{"name": name, "path": path} for name, path in known.items()]))
        case ["plugin", "marketplace", "add", path]:
            name = load(os.path.join(path, ".claude-plugin/marketplace.json"), None)["name"]
            save(known_file, {**known, name: path})
        case ["plugin", "marketplace", "remove", name]:
            del known[name]
            save(known_file, known)
            if not known:
                # The real one leaves the empty files behind; here they would hide what the installer leaves.
                assert not copies["plugins"]
                os.remove(known_file)
                os.remove(copies_file)
                os.rmdir(os.path.dirname(known_file))
        case ["plugin", "list", "--json"]:
            print(json.dumps([{"id": plugin, "enabled": on} for plugin, on in plugins.items()]))
        case ["plugin", "install" | "enable" | "update" as what, plugin]:
            name, marketplace = plugin.split("@")
            source = load(os.path.join(known[marketplace], "plugins", name, ".claude-plugin/plugin.json"), None)
            assert source["name"] == name
            assert what != "update" or plugin in copies["plugins"]
            copies["plugins"][plugin] = [{"scope": "user", "version": source["version"]}]
            save(copies_file, copies)
            if what != "update":
                plugins[plugin] = True
                save(settings_file, settings)
        case ["plugin", "uninstall", plugin]:
            del plugins[plugin]
            del copies["plugins"][plugin]
            save(settings_file, settings)
            save(copies_file, copies)
        case _:
            sys.exit(f"claude {' '.join(args)}: nobody taught me that")


def program(name, tag):
    """A script that says its version and writes down how it was called."""
    return f"""#!/bin/sh
[ "$1" = --version ] && echo "{name} {tag}" && exit
echo "{name} $*" >> "$HOME/calls"
"""


def tarball(folder, files):
    out = io.BytesIO()
    with gzip.GzipFile(fileobj=out, mode="wb", mtime=0) as packed, tarfile.open(fileobj=packed, mode="w") as archive:
        for path, content in files.items():
            info = tarfile.TarInfo(f"{folder}/{path}")
            info.size = len(content)
            info.mode = 0o755 if path.startswith("bin/") else 0o644
            archive.addfile(info, io.BytesIO(content.encode()))
    return out.getvalue()


def asset(name, tag, file):
    files = {
        f"bin/{name}": program(name, tag),
        f"share/doc/{name}/README.md": f"{name} {tag}\n",
        "README.md": "not for the disk\n",
    }
    # A file that the next version does not have any more.
    if tag == "1.0.0":
        files[f"share/doc/{name}/OLD.md"] = "old\n"
    # The program of cc-hw that everybody gets does not start here, the one for older systems does.
    if name == "cc-hw" and "glibc" not in file:
        files["bin/cc-hw"] = "#!/bin/sh\nexit 1\n"
    return tarball(file.split("-linux")[0], files)


class Releases(BaseHTTPRequestHandler):
    directory = ""
    archives = None

    def do_GET(self):
        with open(os.path.join(self.directory, "version"), encoding="utf-8") as file:
            tag = file.read().strip()
        latest = re.fullmatch(r"/TheElevatedOne/([\w-]+)/releases/latest", self.path)
        download = re.fullmatch(r"/TheElevatedOne/([\w-]+)/releases/download/([\w.]+)/([\w.-]+)", self.path)
        if latest:
            self.send_response(302)
            self.send_header("Location", f"/TheElevatedOne/{latest[1]}/releases/tag/{tag}")
            self.end_headers()
            return
        if download and download[1] == "cc-multitool" and self.archives:
            file = os.path.join(self.archives, download[3])
            if f"-{download[2]}-" not in file or not os.path.isfile(file):
                self.send_error(404)
                return
            with open(file, "rb") as content:
                self.answer(content.read())
            return
        name = {"claude-hw-sharing": "cc-hw", "cc-manager": "cc-manager"}.get(download[1]) if download else None
        if not name or not re.fullmatch(name + r"-[\d.]+-(linux|macos)-\w+(-glibc2\.28)?\.tar\.gz(\.sha256)?", download[3]):
            self.send_error(404)
            return
        file = download[3].removesuffix(".sha256")
        content = asset(name, download[2], file)
        if download[3].endswith(".sha256"):
            # 9.9.9 was tampered with.
            digest = "0" * 64 if tag == "9.9.9" else hashlib.sha256(content).hexdigest()
            content = f"{digest}  {file}\n".encode()
        self.answer(content)

    def answer(self, content):
        self.send_response(200)
        self.send_header("Content-Length", str(len(content)))
        self.end_headers()
        self.wfile.write(content)

    def log_message(self, *_):
        pass


def releases(directory, archives=None):
    Releases.directory = directory
    Releases.archives = archives
    # Not HTTPServer: that one asks the name server for the name of 127.0.0.1, which can take many seconds on a Mac.
    server = TCPServer(("127.0.0.1", 0), Releases)
    part = os.path.join(directory, "address.part")
    with open(part, "w", encoding="utf-8") as file:
        file.write(f"http://127.0.0.1:{server.server_address[1]}")
    os.rename(part, os.path.join(directory, "address"))
    server.serve_forever()


if sys.argv[1] == "claude":
    claude(sys.argv[2:])
else:
    releases(*sys.argv[2:])
