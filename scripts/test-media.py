"""Run after cargo build and yoink deps install. Uses only a loopback server."""
import json
import os
import subprocess
import sys
import tempfile
import threading
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

cli = Path(sys.argv[1] if len(sys.argv) > 1 else "target/debug/yoink").resolve()
for key in ("YOINK_PLUGIN_DIR", "YOINK_VIDEO_COOKIES", "YOINK_GALLERY_CONFIG"):
    os.environ.pop(key, None)
tools = subprocess.check_output([cli, "doctor"], text=True)
ffmpeg = next(s.split(": ", 1)[1] for s in tools.splitlines() if s.startswith("ffmpeg: "))


def run(*args):
    return json.loads(subprocess.check_output([cli, *args, "--json"], timeout=60))


with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    os.environ["YOINK_HOME"] = str(root / "home")
    for line in tools.splitlines():
        name, _, path = line.partition(": ")
        if name in ("yt-dlp", "gallery-dl", "ffmpeg"):
            os.environ["YOINK_" + name.upper().replace("-", "_")] = path
    out = root / "output"
    server = ThreadingHTTPServer(("127.0.0.1", 0), partial(SimpleHTTPRequestHandler, directory=tmp))
    threading.Thread(target=server.serve_forever, daemon=True).start()
    for plugin, ext in [("yt-dlp", "mp4"), ("gallery-dl", "png")]:
        source = root / f"sample.{ext}"
        subprocess.run([ffmpeg, "-v", "error", "-f", "lavfi", "-i",
                        "color=blue:s=160x90:d=1", "-frames:v", "1", str(source)], check=True)
        url = f"http://127.0.0.1:{server.server_port}/{source.name}"
        args = [url, "--plugin", plugin, "-o", str(out)]
        info = run(*args, "--info")
        assert info["plugin"] == plugin and info["result"]
        assert not list(out.rglob(f"*.{ext}"))
        result = run(*args)
        dest = Path(result["result"]["files"][0])
        assert dest.is_relative_to(out) and dest.read_bytes() == source.read_bytes(), result
        print(plugin, "OK")
    # Separate video and silent audio streams exercise yt-dlp's FFmpeg merger.
    subprocess.run([ffmpeg, "-v", "error", "-f", "lavfi", "-i", "color=blue:s=160x90:d=1",
                    "-f", "lavfi", "-i", "anullsrc=d=1", "-c:v", "libx264", "-c:a", "aac",
                    "-f", "dash", "streams.mpd"], cwd=root, check=True)
    url = f"http://127.0.0.1:{server.server_port}/streams.mpd"
    result = run(url, "--plugin", "yt-dlp", "-q", "1080p", "-o", str(out))
    merged = result["result"]["files"][0]
    subprocess.run([ffmpeg, "-v", "error", "-i", merged, "-map", "0:v", "-map", "0:a",
                    "-f", "null", "-"], check=True)
    print("DASH merge OK")
    server.shutdown()

    plugin = root / "plugins" / "echo"
    plugin.mkdir(parents=True)
    (plugin / "plugin.toml").write_text(
        f"id='echo'\ncommand='{sys.executable}'\nargs=['echo.py']\ndomains=['example.org']\n",
        encoding="utf-8",
    )
    (plugin / "echo.py").write_text(
        'import sys,json\nreq=json.load(sys.stdin)\n'
        'print(json.dumps(dict(jsonrpc="2.0",id=req["id"],result=req["method"])))\n'
    )
    os.environ["YOINK_PLUGIN_DIR"] = str(plugin.parent)
    assert run("https://example.org", "--info") == {"plugin": "echo", "result": "inspect"}
    invalid = subprocess.run([cli, "https://example.org", "--json"], capture_output=True, timeout=10)
    assert invalid.returncode and "no valid file paths" in json.loads(invalid.stdout)["error"]
    print("JSON-RPC OK")
