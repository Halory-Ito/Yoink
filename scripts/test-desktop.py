"""Verify WebView2 login and queue release without showing a window."""
import os
import subprocess
import tempfile
from pathlib import Path

with tempfile.TemporaryDirectory() as home:
    env = dict(os.environ, YOINK_HOME=home)
    env.pop("YOINK_PLUGIN_DIR", None)
    env.pop("YOINK_TOKEN", None)
    desktop = Path("apps/desktop/target/debug/yoink-desktop").resolve()
    cli = Path("target/debug/yoink").resolve()
    run = subprocess.run([desktop, "--smoke-test"], env=env, capture_output=True,
                         check=True, timeout=35)
    assert b"yoink-ready" in run.stdout, run
    subprocess.run([cli, "tasks", "run"], env=env, timeout=10, check=True)
    print("Desktop ready and queue released")
