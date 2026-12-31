# SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
# SPDX-License-Identifier: Apache-2.0

"""Write the license texts of every crate that ends up in the app.

Usage: python scripts/third-party-notices.py <target triple> <output file>
"""

import json
import subprocess
import sys
from pathlib import Path

LICENSE_NAMES = ("license", "licence", "copying", "notice", "unlicense")


def shipped_packages(target: str) -> list[dict]:
    command = ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", target]
    metadata = json.loads(subprocess.run(command, check=True, capture_output=True).stdout)
    packages = {package["id"]: package for package in metadata["packages"]}
    links = {node["id"]: node["deps"] for node in metadata["resolve"]["nodes"]}
    waiting = [package["id"] for package in packages.values() if package["name"] == "lingbao-app"]
    seen = set(waiting)
    while waiting:
        for link in links[waiting.pop()]:
            shipped = any(kind["kind"] is None for kind in link["dep_kinds"])
            if shipped and link["pkg"] not in seen:
                seen.add(link["pkg"])
                waiting.append(link["pkg"])
    found = [packages[identifier] for identifier in seen if packages[identifier]["source"]]
    return sorted(found, key=lambda package: (package["name"], package["version"]))


def license_texts(package: dict) -> list[str]:
    folder = Path(package["manifest_path"]).parent
    files = sorted(path for path in folder.iterdir() if path.is_file() and path.name.lower().startswith(LICENSE_NAMES))
    return [path.read_text(encoding="utf-8", errors="replace").strip() for path in files]


def main() -> None:
    target, output = sys.argv[1:]
    packages = shipped_packages(target)
    # Many crates carry the same text, so each text is printed once with the crates that use it.
    users: dict[str, list[str]] = {}
    summary = []
    for package in packages:
        name = f"{package['name']} {package['version']}"
        summary.append(f"{name}: {package['license'] or 'see the text below'}, {package['repository'] or 'crates.io'}")
        for text in license_texts(package):
            users.setdefault(text, []).append(name)
    rule = "\n\n" + "=" * 80 + "\n\n"
    sections = ["LingBao Control includes these open source packages.\n\n" + "\n".join(summary)]
    sections += [f"Used by {', '.join(names)}\n\n{text}" for text, names in users.items()]
    Path(output).write_text(rule.join(sections) + "\n", encoding="utf-8", newline="\n")
    print(f"{len(packages)} packages, {len(users)} license texts")


if __name__ == "__main__":
    main()
