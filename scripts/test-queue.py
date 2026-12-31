"""Exercise the queue across processes using isolated storage and local HTTP."""
import json
import os
import sqlite3
import subprocess
import sys
import tempfile
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

cli = Path(sys.argv[1] if len(sys.argv) > 1 else "target/debug/yoink").resolve()
started = threading.Event()
release = threading.Event()
pair = threading.Barrier(2, timeout=10)


class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path.startswith("/pair"):
            pair.wait()
        elif self.path.startswith("/hold"):
            started.set()
            if not release.wait(15):
                return
        body = self.path.encode()
        self.send_response(200)
        self.send_header("Content-Disposition", "attachment; filename=test.txt")
        self.send_header("Content-Length", str(len(body)))
        try:
            self.end_headers()
            self.wfile.write(body)
        except ConnectionError:
            pass


def run(*args, ok=True):
    result = subprocess.run([cli, *args], capture_output=True, encoding="utf-8", timeout=20)
    assert (result.returncode == 0) == ok, result
    return result.stdout


def states(*args):
    return {r["id"]: r["state"] for r in map(json.loads, run(*args, "--json").splitlines())}


with tempfile.TemporaryDirectory() as tmp:
    os.chdir(tmp)
    os.environ["YOINK_HOME"] = str(Path(tmp) / "home")
    os.environ.pop("YOINK_PLUGIN_DIR", None)
    server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    base = f"http://127.0.0.1:{server.server_port}"
    run("config", "--init")
    run("config", "--init", ok=False)
    Path("home/config.toml").write_text('directory="out"\nconcurrency=2\n')
    for n in range(2):
        run(f"{base}/pair{n}", "--enqueue")
    run("tasks", "run")
    assert {p.read_text() for p in Path("out").glob("*.txt")} == {"/pair0", "/pair1"}
    for i, action in enumerate(["pause", "cancel", "kill"], 3):
        started.clear()
        with subprocess.Popen([cli, f"{base}/hold{i}"]) as worker:
            assert started.wait(10)
            run("tasks", "run", ok=False)
            if action == "kill":
                worker.kill()
            else:
                run("tasks", action, str(i))
            assert worker.wait(10) != 0
    release.set()
    run("tasks", "run")
    assert states("tasks", "list") == {3: "paused"}
    run("tasks", "resume", "3")
    run("tasks", "resume", "4", ok=False)
    run(f"{base}/inspect", "--info")
    assert states("history") == {1: "completed", 2: "completed", 3: "completed",
                                 4: "cancelled", 5: "completed"}
    run(f"{base}/retry", "--sha256", "0"*64, ok=False)
    assert states("history")[6] == "failed"
    run("tasks", "cancel", "6")
    assert states("history")[6] == "cancelled"
    run("invalid", "--enqueue", ok=False)
    Path("batch.txt").write_text(f"invalid\n{base}/valid\nhttps://me:pw@example.org\n")
    records = [json.loads(line) for line in run("-i", "batch.txt", "--enqueue",
                                               "--json", ok=False).splitlines()]
    assert sorted(r["index"] for r in records if "error" in r) == [0, 2]
    assert states("tasks", "list") == {7: "queued"}
    os.environ["YOINK_PLUGIN_DIR"] = "not-absolute"
    run("tasks", "pause", "7")
    assert states("tasks", "list") == {7: "paused"}
    run("tasks", "cancel", "7")
    os.environ.pop("YOINK_PLUGIN_DIR")
    run(f"{base}/bad", "--enqueue")
    run(f"{base}/good", "--enqueue")
    db = sqlite3.connect("home/tasks.sqlite3")
    db.execute("UPDATE tasks SET job='invalid' WHERE id=8")
    db.commit()
    db.close()
    run("tasks", "run", ok=False)
    assert states("history")[8] == "failed" and states("history")[9] == "completed"
    server.shutdown()
    os.chdir(cli.parent)
    print("Queue checks passed")
