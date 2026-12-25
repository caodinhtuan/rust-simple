#!/usr/bin/env python3
"""Static test hosting with SPA fallback, preserving real asset 404 responses."""
import argparse
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import quote, unquote, urlsplit

parser = argparse.ArgumentParser()
parser.add_argument("directory", type=Path)
parser.add_argument("--port", type=int, required=True)
args = parser.parse_args()
root = args.directory.resolve()


class Handler(SimpleHTTPRequestHandler):
    def __init__(self, *positional, **kwargs):
        super().__init__(*positional, directory=str(root), **kwargs)

    def safe_relative_path(self, path):
        try:
            decoded_path = unquote(path, errors="strict")
            if "\x00" in decoded_path or "\\" in decoded_path:
                return None

            segments = decoded_path.split("/")
            if ".." in segments:
                return None

            target = root.joinpath(
                *(segment for segment in segments if segment not in {"", "."})
            ).resolve()
            return target.relative_to(root)
        except (OSError, RuntimeError, ValueError):
            return None

    def do_GET(self):
        path = urlsplit(self.path).path
        relative_path = self.safe_relative_path(path)
        if relative_path is None:
            self.send_error(404)
            return
        if path == "/api" or path.startswith("/api/"):
            self.send_error(404)
            return
        if not Path(path).suffix:
            self.path = "/index.html"
        else:
            self.path = "/" + quote(relative_path.as_posix(), safe="/")
        super().do_GET()


# Disposable BDD server bound to loopback only; it is never exposed to a network interface.
ThreadingHTTPServer(("127.0.0.1", args.port), Handler).serve_forever()  # NOSONAR
