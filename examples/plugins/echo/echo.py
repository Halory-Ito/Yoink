"""Example Yoink JSON-RPC 2.0 external plugin."""
import json
import sys
from pathlib import Path


def handle(req: dict) -> dict:
    method = req.get("method")
    params = req.get("params") or {}
    url = params.get("url", "")
    if method == "inspect":
        return {"title": f"Echo preview for {url}", "items": ["echo.txt"]}
    if method == "download":
        directory = Path(params["directory"])
        directory.mkdir(parents=True, exist_ok=True)
        dest = directory / "echo.txt"
        dest.write_text(f"Yoink echo plugin received: {url}\n", encoding="utf-8")
        return {"files": [str(dest)]}
    raise ValueError(f"unsupported method: {method}")


def main() -> None:
    req = json.load(sys.stdin)
    try:
        result = handle(req)
        reply = {"jsonrpc": "2.0", "id": req.get("id"), "result": result}
    except Exception as exc:  # noqa: BLE001
        reply = {"jsonrpc": "2.0", "id": req.get("id"), "error": {"code": -32000, "message": str(exc)}}
    print(json.dumps(reply))


if __name__ == "__main__":
    main()
