"""Helpers for the tests of scripts/gallery_fonts.py (S073). Not a conftest: the fixture tests
have one, and both folders run in one pytest session."""

from __future__ import annotations

import hashlib
import io
import json
import os
import subprocess
import sys
import tarfile
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent.parent / "gallery_fonts.py"
MANIFEST = SCRIPT.with_suffix(".json")
ARCHIVE = "IosevkaTerm.tar.xz"
REGULAR = "IosevkaTermNerdFontMono-Regular.ttf"
BOLD = "IosevkaTermNerdFontMono-Bold.ttf"

sys.path.insert(0, str(SCRIPT.parent))


def make_archive(path: Path) -> dict[str, bytes]:
    """Writes a small archive laid out as the Nerd Fonts one (every file at the top level, the
    two fonts among others) and gives the content of each file."""
    files = {
        REGULAR: b"regular font bytes\n" * 50,
        BOLD: b"bold font bytes\n" * 50,
        "LICENSE.md": b"the licence\n",
        "OtherIosevkaTermNerdFont-Italic.ttf": b"an italic font nobody needs\n" * 50,
        "README.md": b"a readme nobody needs\n",
    }
    with tarfile.open(path, "w:xz") as tar:
        for name, data in files.items():
            info = tarfile.TarInfo(name)
            info.size = len(data)
            tar.addfile(info, io.BytesIO(data))
    return files


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


class Setup:
    """A throwaway HOME, cache, archive and manifest for one run of the script."""

    def __init__(self, root: Path):
        self.root = root
        self.home = root / "home"
        self.xdg = root / "xdg"
        self.home.mkdir()
        self.xdg.mkdir()
        self.archive = root / "serve" / ARCHIVE
        self.archive.parent.mkdir()
        self.files = make_archive(self.archive)
        self.manifest = root / "manifest.json"
        self.write_manifest(sha256(self.archive))

    def write_manifest(self, digest: str, url: str | None = None) -> None:
        url = url or self.archive.as_uri()
        self.manifest.write_text(json.dumps({"url": url, "sha256": digest}))

    @property
    def env(self) -> dict[str, str]:
        env = {k: v for k, v in os.environ.items() if not k.startswith(("XDG_", "MEND_E2E"))}
        env.update(
            HOME=str(self.home),
            XDG_CACHE_HOME=str(self.xdg),
            MEND_E2E_FONTS_MANIFEST=str(self.manifest),
        )
        return env

    @property
    def cache(self) -> Path:
        """Where the script must keep the fonts on this machine."""
        if sys.platform == "darwin":
            return self.home / "Library" / "Caches" / "mend-e2e" / "fonts"
        return self.xdg / "mend-e2e" / "fonts"

    def ensure(self) -> subprocess.CompletedProcess:
        """Runs `gallery_fonts.py ensure` with the standard library only (`-I -S`: no
        environment variable of Python's, no site packages)."""
        return subprocess.run(
            [sys.executable, "-I", "-S", str(SCRIPT), "ensure"],
            capture_output=True,
            text=True,
            env=self.env,
        )

    def start_ensure(self) -> subprocess.Popen:
        """Starts `gallery_fonts.py ensure` as `ensure` does, without waiting for it."""
        return subprocess.Popen(
            [sys.executable, "-I", "-S", str(SCRIPT), "ensure"],
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            env=self.env,
        )

    def everything_cached(self) -> list[Path]:
        """Every file under the whole cache root, relative to it."""
        root = self.home if sys.platform == "darwin" else self.xdg
        return sorted(p.relative_to(root) for p in root.rglob("*") if p.is_file())


class Server:
    """A local HTTP server of the standard library serving one file, counting its downloads and
    sending it in small pieces, so that runs started together overlap while they download."""

    def __init__(self, path: Path, pieces: int = 20, pause: float = 0.02):
        import http.server
        import threading

        data = path.read_bytes()
        self.downloads = 0
        lock = threading.Lock()
        server = self

        class Handler(http.server.BaseHTTPRequestHandler):
            def do_GET(self):  # noqa: N802 (the standard library's name)
                with lock:
                    server.downloads += 1
                self.send_response(200)
                self.send_header("Content-Length", str(len(data)))
                self.end_headers()
                size = max(1, len(data) // pieces)
                for at in range(0, len(data), size):
                    self.wfile.write(data[at : at + size])
                    self.wfile.flush()
                    threading.Event().wait(pause)

            def log_message(self, *args):
                pass

        self.httpd = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        self.url = f"http://127.0.0.1:{self.httpd.server_address[1]}/{path.name}"
        self.thread = threading.Thread(target=self.httpd.serve_forever, daemon=True)
        self.thread.start()

    def close(self) -> None:
        self.httpd.shutdown()
        self.httpd.server_close()


class Stalled:
    """A local server that accepts connections and never answers."""

    def __init__(self):
        import socket

        self.sock = socket.socket()
        self.sock.bind(("127.0.0.1", 0))
        self.sock.listen(8)
        self.url = f"http://127.0.0.1:{self.sock.getsockname()[1]}/{ARCHIVE}"

    def close(self) -> None:
        self.sock.close()
