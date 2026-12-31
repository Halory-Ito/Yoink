"""Build a deterministic, store-ready Chromium MV3 zip from apps/extension."""
from __future__ import annotations

import argparse
import hashlib
import json
import sys
import tempfile
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
EXT_DIR = ROOT / "apps" / "extension"
EXCLUDED_FILES = {"api.d.ts", "README.md"}
FIXED_ZIP_TIME = (2025, 1, 1, 0, 0, 0)


def collect_required_files(manifest: dict) -> set[str]:
    required = {"manifest.json"}
    action = manifest.get("action") or {}
    if popup := action.get("default_popup"):
        required.add(popup)
    if bg := (manifest.get("background") or {}).get("service_worker"):
        required.add(bg)
    for icon_map in (manifest.get("icons"), action.get("default_icon")):
        if isinstance(icon_map, dict):
            required.update(icon_map.values())
    return required


def collect_package_files(ext_dir: Path) -> tuple[str, list[Path]]:
    manifest_path = ext_dir / "manifest.json"
    if not manifest_path.is_file():
        raise FileNotFoundError(f"missing {manifest_path}")
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    version = manifest.get("version")
    if not isinstance(version, str) or not version.strip():
        raise ValueError("manifest.json must declare a non-empty version string")

    files: list[Path] = []
    for path in sorted(ext_dir.rglob("*")):
        if not path.is_file():
            continue
        rel = path.relative_to(ext_dir).as_posix()
        if any(part.startswith(".") for part in path.relative_to(ext_dir).parts):
            continue
        if rel in EXCLUDED_FILES:
            continue
        files.append(path)

    packaged = {p.relative_to(ext_dir).as_posix() for p in files}
    missing = sorted(collect_required_files(manifest) - packaged)
    if missing:
        raise FileNotFoundError(f"manifest references missing files: {', '.join(missing)}")
    return version, files


def build_archive(ext_dir: Path, output: Path) -> tuple[int, str]:
    _, files = collect_package_files(ext_dir)
    output.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(output, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=9) as zf:
        for path in files:
            rel = path.relative_to(ext_dir).as_posix()
            info = zipfile.ZipInfo(filename=rel, date_time=FIXED_ZIP_TIME)
            info.compress_type = zipfile.ZIP_DEFLATED
            info.external_attr = 0o644 << 16
            zf.writestr(info, path.read_bytes())

    with zipfile.ZipFile(output, "r") as zf:
        bad = zf.testzip()
        if bad is not None:
            raise RuntimeError(f"corrupt archive entry: {bad}")

    digest = hashlib.sha256(output.read_bytes()).hexdigest()
    return len(files), digest


def main() -> int:
    parser = argparse.ArgumentParser(description="Package the Yoink Chromium MV3 extension.")
    parser.add_argument("--out", type=Path, help="Destination .zip path")
    parser.add_argument(
        "--check",
        action="store_true",
        help="Validate packaging into a temporary directory without writing dist/",
    )
    args = parser.parse_args()

    version, _ = collect_package_files(EXT_DIR)
    if args.check:
        with tempfile.TemporaryDirectory() as tmp:
            target = Path(tmp) / f"yoink-extension-v{version}.zip"
            count, digest = build_archive(EXT_DIR, target)
            print(f"Extension package check passed ({count} files, sha256={digest})")
        return 0

    output = args.out or (ROOT / "dist" / f"yoink-extension-v{version}.zip")
    count, digest = build_archive(EXT_DIR, output)
    size = output.stat().st_size
    print(f"Packaged {output} ({count} files, {size} bytes, sha256={digest})")
    return 0


if __name__ == "__main__":
    sys.exit(main())
