#!/usr/bin/env python3
"""Pick sound effects out of folders of downloads, edit them in Audacity, save them as assets.

    scripts/sfx_picker.py [FOLDER...]

Opens a page listing every audio file under the folders (default ~/Downloads), to be heard and
sorted from the keyboard. `e` opens the selected clip in Audacity; Save has Audacity export the
project in its front window as Ogg Vorbis, to assets/sfx/<name>.ogg. The source files are only
read. Marks, and which source each saved sound came from, are kept in
~/.local/state/panoply-sfx-picker/state.json. Ctrl-C stops it.

    --port N       the page's port (default 8765)
    --no-browser   print the address without opening it

Needs ffmpeg, to decode every format for the page. Save needs Audacity's scripting module, once:
Audacity > Settings > Modules, set mod-script-pipe to Enabled, and restart Audacity.
"""

import argparse
import errno
import json
import os
import re
import select
import subprocess
import sys
import tempfile
import threading
import time
import webbrowser
from concurrent.futures import ThreadPoolExecutor
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import parse_qs, urlparse

REPO = Path(__file__).resolve().parent.parent
SFX = REPO / "assets" / "sfx"
PAGE = Path(__file__).resolve().with_suffix(".html")
STATE = Path.home() / ".local/state/panoply-sfx-picker/state.json"
AUDIO = {".wav", ".flac", ".mp3", ".ogg", ".aif", ".aiff", ".m4a", ".opus"}
LICENSE_FILE = re.compile(r"licen[sc]e|credit|readme|eula", re.I)
FREESOUND = re.compile(r"^(\d+)__(.+?)__(.+)$")
NAME = re.compile(r"^[a-z0-9]+(-[a-z0-9]+)*$")
MARKS = {"", "pick", "reject"}


class Failure(Exception):
    """Something to tell the user. `confirm` names a flag that would let the request through."""

    def __init__(self, message, confirm=None):
        super().__init__(message)
        self.confirm = confirm


# --- The clips -----------------------------------------------------------------------------------


def probe(path):
    """A file's length in seconds, channel count and sample rate, or None if it will not read."""
    result = subprocess.run(
        ["ffprobe", "-v", "error", "-select_streams", "a:0", "-of", "json", "-show_entries",
         "stream=codec_name,channels,sample_rate,duration:format=duration", str(path)],
        capture_output=True, text=True,
    )
    try:
        info = json.loads(result.stdout)
        stream = info["streams"][0]
        duration = info.get("format", {}).get("duration") or stream["duration"]
        return {
            "duration": float(duration),
            "channels": int(stream["channels"]),
            "rate": int(stream["sample_rate"]),
            "codec": stream["codec_name"],
        }
    except (ValueError, KeyError, IndexError):
        return None


def licenses(folder, root):
    """The licence files nearest a clip, looking up as far as, but not in, the folder scanned."""
    while folder != root and root in folder.parents:
        found = [p for p in sorted(folder.iterdir()) if p.is_file() and LICENSE_FILE.search(p.name)]
        if found:
            return [str(p) for p in found]
        folder = folder.parent
    return []


def origin(path):
    """Where a clip's name or folder says it came from: a link, or a warning about its licence."""
    text = str(path).lower()
    if "zapsplat" in text:
        return {"warning": "ZapSplat's licence forbids redistribution, so the repo can't carry it "
                           "(D81)."}
    if "mixkit" in text:
        return {"warning": "Check Mixkit's licence before saving: the repo must be allowed to "
                           "carry the file (D81)."}
    match = FREESOUND.match(path.stem)
    if match:
        return {"link": f"https://freesound.org/s/{match[1]}/", "by": match[2]}
    return {}


def scan(roots):
    clips = {}
    for root in roots:
        by_folder = {}
        for folder, subfolders, files in os.walk(root):
            subfolders[:] = sorted(
                d for d in subfolders if not d.startswith(".") and d != "node_modules"
            )
            for name in sorted(files, key=natural):
                path = Path(folder, name)
                if name.startswith(".") or path.suffix.lower() not in AUDIO:
                    continue
                if path.parent not in by_folder:
                    by_folder[path.parent] = licenses(path.parent, root)
                match = FREESOUND.match(path.stem)
                clips[str(path)] = {
                    "path": str(path),
                    "folder": str(path.parent.relative_to(root.parent)),
                    "file": name,
                    "suggested": slug(match[3] if match else path.stem),
                    "licenses": by_folder[path.parent],
                    **origin(path),
                }
    return clips


def natural(name):
    """Sorts numbered takes in order: 2 before 10."""
    return [(int(part), "") if part.isdecimal() else (0, part)
            for part in re.split(r"(\d+)", name.lower())]


def slug(text):
    return re.sub(r"[^a-z0-9]+", "-", text.lower()).strip("-")


# --- What is remembered --------------------------------------------------------------------------


class State:
    """Marks, clips heard and sounds saved, written through to STATE."""

    def __init__(self, path):
        self.path = path
        self.lock = threading.Lock()
        self.data = {"marks": {}, "heard": {}, "saved": {}}
        if path.exists():
            self.data.update(json.loads(path.read_text()))

    def put(self, section, key, value):
        with self.lock:
            if value:
                self.data[section][key] = value
            else:
                self.data[section].pop(key, None)
            self.path.parent.mkdir(parents=True, exist_ok=True)
            partial = self.path.with_suffix(".tmp")
            partial.write_text(json.dumps(self.data, indent=1))
            partial.replace(self.path)

    def about(self, path):
        with self.lock:
            return {
                "mark": self.data["marks"].get(path, ""),
                "heard": path in self.data["heard"],
                "saved": [n for n, s in self.data["saved"].items() if s == path],
            }


# --- Audacity ------------------------------------------------------------------------------------


class Audacity:
    """Audacity's scripting pipes. They stay open between commands, as its own example does."""

    SETUP = ("Audacity isn't listening. Start it, and if you haven't yet: Settings > Modules, set "
             "mod-script-pipe to Enabled, then restart Audacity. Or export by hand to assets/sfx.")

    def __init__(self, folder="/tmp"):
        uid = os.getuid()
        self.to_path = f"{folder}/audacity_script_pipe.to.{uid}"
        self.from_path = f"{folder}/audacity_script_pipe.from.{uid}"
        self.to_fd = self.from_fd = None
        self.lock = threading.Lock()

    def close(self):
        for fd in (self.to_fd, self.from_fd):
            if fd is not None:
                os.close(fd)
        self.to_fd = self.from_fd = None

    def open(self):
        try:
            # The reading end first: Audacity waits for it once it sees the writing end.
            self.from_fd = os.open(self.from_path, os.O_RDONLY | os.O_NONBLOCK)
            # Without a reader, which a closed Audacity leaves behind, this fails with ENXIO.
            self.to_fd = os.open(self.to_path, os.O_WRONLY | os.O_NONBLOCK)
        except OSError as error:
            self.close()
            if error.errno in (errno.ENOENT, errno.ENXIO):
                raise Failure(self.SETUP) from error
            raise

    def command(self, text, timeout=30):
        """Runs one scripting command and returns its reply, without the closing status line."""
        with self.lock:
            fresh = self.to_fd is None
            if fresh:
                self.open()
            try:
                os.write(self.to_fd, (text + "\n").encode())
            except BrokenPipeError:
                self.close()
                if fresh:
                    raise Failure(self.SETUP) from None
                self.open()
                os.write(self.to_fd, (text + "\n").encode())
            try:
                return self.reply(text, timeout)
            except Failure:
                # A late reply must not be read as the next command's.
                self.close()
                raise

    def reply(self, text, timeout):
        data = b""
        end = time.monotonic() + timeout
        while time.monotonic() < end:
            if not select.select([self.from_fd], [], [], 0.2)[0]:
                continue
            try:
                chunk = os.read(self.from_fd, 65536)
            except BlockingIOError:
                continue
            if not chunk:
                # No writer: Audacity has not opened its end yet, or has quit.
                time.sleep(0.05)
                continue
            data += chunk
            status = re.search(rb"BatchCommand finished: (.*)\n", data)
            if status:
                body = data[: status.start()].decode(errors="replace")
                if status[1].strip() != b"OK":
                    raise Failure(f"Audacity refused {text.split(':')[0]}: {body.strip()}")
                return body
        raise Failure("Audacity didn't answer. Is it playing, or showing a dialog?")

    def track_names(self):
        body = self.command("GetInfo: Type=Tracks Format=JSON")
        start, stop = body.find("["), body.rfind("]")
        try:
            return [track.get("name", "") for track in json.loads(body[start : stop + 1])]
        except ValueError:
            raise Failure(f"Audacity's list of tracks didn't read: {body[:200]}") from None


def save(audacity, state, clip, name, channels, allowed):
    """Exports Audacity's front project to assets/sfx, by way of a checked temporary file."""
    if not NAME.match(name):
        raise Failure("A name is lower-case words joined by hyphens, as door-close-heavy.")
    if channels not in (1, 2):
        raise Failure("Channels must be 1 or 2.")
    target = SFX / f"{name}.ogg"
    if target.exists() and "overwrite" not in allowed:
        raise Failure(f"{target.name} exists. Replace it?", confirm="overwrite")
    tracks = audacity.track_names()
    if not tracks:
        raise Failure("Audacity's front project is empty.")
    # Audacity names a track after the file it was imported from.
    stem = Path(clip["path"]).stem
    if stem not in tracks and "tracks" not in allowed:
        raise Failure(
            f"Audacity's front project holds {', '.join(tracks)}, not {stem}. Save it as "
            f"{target.name} anyway?",
            confirm="tracks",
        )
    with tempfile.TemporaryDirectory(prefix="sfx-picker-") as folder:
        made = Path(folder, f"{name}.ogg")
        audacity.command("SelectAll:")
        audacity.command(f'Export2: Filename="{made}" NumChannels={channels}', timeout=120)
        info = probe(made) if made.exists() else None
        if not info or info["codec"] != "vorbis" or info["duration"] <= 0:
            raise Failure("Audacity's export didn't make a readable Ogg Vorbis file.")
        # Written beside the target, then renamed, so the hot-reloading game never sees half a file.
        partial = SFX / f".{name}.partial"
        partial.write_bytes(made.read_bytes())
        partial.replace(target)
    state.put("saved", name, clip["path"])
    return {"message": f"Saved {target.name}: {info['duration']:.2f} s, "
                       f"{'mono' if info['channels'] == 1 else 'stereo'}, {info['rate']} Hz."}


# --- The page's server ---------------------------------------------------------------------------


class Handler(BaseHTTPRequestHandler):
    clips = state = audacity = hosts = None

    def log_message(self, *args):
        pass

    def send(self, status, body, kind="application/json"):
        if kind == "application/json":
            body = json.dumps(body).encode()
        self.send_response(status)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        try:
            self.wfile.write(body)
        except (BrokenPipeError, ConnectionResetError):
            pass  # The page moved on to another clip.

    def clip(self, path):
        """Only files the scan found are served or opened."""
        if path not in self.clips:
            raise Failure("No such clip.")
        return self.clips[path]

    def handle_request(self, answer):
        # The page alone may ask: another site could otherwise reach this port through the browser.
        if self.headers.get("Host") not in self.hosts:
            return self.send(403, {"error": "Wrong host."})
        try:
            answer(urlparse(self.path))
        except Failure as failure:
            self.send(400, {"error": str(failure), "confirm": failure.confirm})
        except Exception as error:  # Shown on the page, where the user is looking.
            self.send(500, {"error": f"{type(error).__name__}: {error}"})

    def do_GET(self):
        self.handle_request(self.get)

    def do_POST(self):
        self.handle_request(self.post)

    def get(self, url):
        if url.path == "/":
            self.send(200, PAGE.read_bytes(), "text/html; charset=utf-8")
        elif url.path == "/clips":
            self.send(200, [{**c, **self.state.about(p)} for p, c in list(self.clips.items())])
        elif url.path == "/audio":
            clip = self.clip(parse_qs(url.query).get("path", [""])[0])
            decoded = subprocess.run(
                ["ffmpeg", "-v", "error", "-nostdin", "-i", clip["path"], "-map", "a:0", "-ac", "2",
                 "-ar", "44100", "-c:a", "pcm_s16le", "-f", "wav", "-"],
                capture_output=True,
            )
            if decoded.returncode:
                raise Failure(f"ffmpeg: {decoded.stderr.decode(errors='replace').strip()[-300:]}")
            self.send(200, decoded.stdout, "audio/wav")
        else:
            self.send(404, {"error": "Not found."})

    def post(self, url):
        # A header another site can't send without permission this server never gives.
        if self.headers.get("X-Sfx-Picker") != "1":
            return self.send(403, {"error": "Not from the page."})
        body = json.loads(self.rfile.read(int(self.headers.get("Content-Length", 0))))
        clip = self.clip(body["path"])
        result = {}
        if url.path == "/mark":
            if body["mark"] not in MARKS:
                raise Failure("No such mark.")
            self.state.put("marks", clip["path"], body["mark"])
        elif url.path == "/heard":
            self.state.put("heard", clip["path"], True)
        elif url.path == "/open":
            subprocess.run(["open", "-a", "Audacity", clip["path"]], check=True)
        elif url.path == "/save":
            result = save(self.audacity, self.state, clip, body["name"], body["channels"],
                          set(body.get("allowed", [])))
        else:
            return self.send(404, {"error": "Not found."})
        self.send(200, {**result, **self.state.about(clip["path"])})


def main():
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("folders", nargs="*", type=Path, default=[Path.home() / "Downloads"])
    parser.add_argument("--port", type=int, default=8765)
    parser.add_argument("--no-browser", action="store_true")
    args = parser.parse_args()

    roots = [folder.expanduser().resolve() for folder in args.folders]
    for root in roots:
        if not root.is_dir():
            sys.exit(f"Not a folder: {root}")
    clips = scan(roots)
    if not clips:
        sys.exit("No audio files there.")
    with ThreadPoolExecutor(8) as pool:
        for clip, info in zip(clips.values(), pool.map(probe, clips)):
            clip.update(info or {})

    Handler.clips = clips
    Handler.state = State(STATE)
    Handler.audacity = Audacity()
    Handler.hosts = {f"127.0.0.1:{args.port}", f"localhost:{args.port}"}
    server = ThreadingHTTPServer(("127.0.0.1", args.port), Handler)
    server.daemon_threads = True
    address = f"http://127.0.0.1:{args.port}/"
    print(f"{len(clips)} clips at {address} (Ctrl-C stops)", flush=True)
    if not args.no_browser:
        webbrowser.open(address)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        print()


if __name__ == "__main__":
    main()
