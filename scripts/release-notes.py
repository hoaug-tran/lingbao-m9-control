# SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
# SPDX-License-Identifier: Apache-2.0

"""Copy one version's section from CHANGELOG.md.

Usage: python scripts/release-notes.py <version> <output file>
"""

import re
import sys
from pathlib import Path


def section(changelog: str, version: str) -> str:
    found = re.search(rf"^## \[{re.escape(version)}\][^\n]*\n(.*?)(?=^## \[|^\[[^\]]+\]: |\Z)", changelog, re.M | re.S)
    if not found or not found[1].strip():
        sys.exit(f"CHANGELOG.md has no section for {version}")
    return found[1].strip() + "\n"


if __name__ == "__main__":
    version, output = sys.argv[1:]
    Path(output).write_text(section(Path("CHANGELOG.md").read_text(encoding="utf-8"), version), encoding="utf-8")
