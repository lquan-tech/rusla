"""Build the same Rusla checksums and fallback manifest locally and in CI (Python 3.11+)."""

import argparse
import datetime
import hashlib
import json
import os
from pathlib import Path
import re
import tomllib


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path, help="Directory containing only release assets")
    directory = parser.parse_args().directory
    cargo = Path(__file__).resolve().parents[1] / "Cargo.toml"
    package = tomllib.loads(cargo.read_text(encoding="utf-8"))["package"]
    version = package["version"]
    tag = f"v{version}"
    repo = package["repository"]
    github_repo = os.getenv("GITHUB_REPOSITORY")
    if github_repo and repo != f"https://github.com/{github_repo}":
        parser.error("GitHub repository does not match Cargo.toml")
    if os.getenv("TAG_NAME", tag) != tag:
        parser.error("Release tag does not match Cargo.toml")

    versioned_package = re.compile(
        rf"(?:Rusla-|ctdozlite[-_]){re.escape(version)}[-_][\w.+-]+\.(?:exe|zip|dmg|deb|rpm|AppImage|tar\.gz)",
        re.ASCII,
    )
    assets = []
    for path in sorted(directory.iterdir()):
        if path.name in ("latest.json", "SHA256SUMS.txt"):
            continue
        if path.is_symlink() or not path.is_file():
            parser.error(f"Not a regular file: {path.name}")
        if path.name != "Rusla.exe" and not versioned_package.fullmatch(path.name):
            parser.error(f"Unexpected release file: {path.name}")
        with path.open("rb") as stream:
            sha256 = hashlib.file_digest(stream, "sha256").hexdigest()
        assets.append({
            "name": path.name,
            "sha256": sha256,
            "size": path.stat().st_size,
            "browser_download_url": f"{repo}/releases/download/{tag}/{path.name}",
        })
    if not any(asset["name"] == "Rusla.exe" for asset in assets):
        parser.error("Missing Windows portable binary Rusla.exe")

    manifest = {
        "schema_version": 1,
        "name": f"Rusla {tag}",
        "version": version,
        "tag_name": tag,
        "prerelease": "-" in version,
        "published_at": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "repository": repo,
        "release_url": f"{repo}/releases/tag/{tag}",
        "assets": assets,
    }
    sums = "".join(f"{item['sha256']}  {item['name']}\n" for item in assets)
    (directory / "SHA256SUMS.txt").write_text(sums, encoding="utf-8", newline="\n")
    (directory / "latest.json").write_text(
        json.dumps(manifest, indent=2) + "\n", encoding="utf-8", newline="\n"
    )


if __name__ == "__main__":
    main()
