#!/usr/bin/env python3
"""AWE Cut: give the interface's strings the fork's name.

Run from the repository root after every merge from upstream Concat:

    python3 scripts/awe/rebrand_locales.py           # rewrite the locales
    python3 scripts/awe/rebrand_locales.py --check   # exit 1 if any is left

Upstream keeps adding and rewording strings, so the rename is a script that
is run again rather than a one-off edit that a merge would undo. It works
line by line on the JSON as written, so a locale keeps its order, its
spacing and its escapes, and running it twice changes nothing.

Some strings are about the Concat project itself, not about this app, and
keep its name: where the models are mirrored, the Concat sounds library,
the Concat API, a folder the Android build still saves to.
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
LOCALES = ROOT / "src" / "crates" / "concat" / "locales"

NAME = "AWE Cut"
REPO = "NamDuongARC/awe-cut"
# Where the account and its credit are: AWE's cloud.
CLOUD = "studio.awe.vn"

# Keys whose words name Concat the project, in every language.
KEEP = {
    "settings.concatsMirror",
    "sounds.offline",
    "settings.servesConcatApiWhile",
    "phoneExport.savedToMovies",
}

# Keys rewritten whole. Languages without their own line take English.
# The launch screen's web card goes to the fork's repository; its
# documentation link goes to AWE Cut's own guides on studio.awe.vn.
OVERRIDES = {
    "start.documentation": {"*": "Guides", "vi": "Hướng dẫn"},
    "start.onTheWeb": {"*": NAME},
    "start.onTheWebNote": {
        "*": f"Source code, releases and bug reports. Open github.com/{REPO}",
        "vi": f"Mã nguồn, bản phát hành và báo lỗi. Mở github.com/{REPO}",
    },
    # The account is AWE's, at studio.awe.vn, the one AWE Creative Studio
    # signs in to: not a Hub of AWE Cut's own.
    "account.asking": {
        "*": f"Getting a code from {CLOUD}…",
        "vi": f"Đang lấy mã từ {CLOUD}…",
    },
    "account.denied": {
        "*": f"The sign-in was turned down on {CLOUD}.",
        "vi": f"Yêu cầu đăng nhập đã bị từ chối trên {CLOUD}.",
    },
    "account.failed": {
        "*": f"{CLOUD} could not be reached. Check your connection, or try again later.",
        "vi": f"Không kết nối được {CLOUD}. Hãy kiểm tra kết nối hoặc thử lại sau.",
    },
    "account.hubPage": {
        "*": f"My account on {CLOUD}",
        "vi": f"Tài khoản của tôi trên {CLOUD}",
    },
    "account.signInTitle": {
        "*": f"Sign in with your {CLOUD} account",
        "vi": f"Đăng nhập bằng tài khoản {CLOUD}",
    },
    "account.optional": {
        "*": "Signing in is optional. Everything on this computer works without it; "
        "signed in, the Vietnamese voices and Scribe captions are paid in credit.",
        "vi": "Không bắt buộc đăng nhập. Mọi tính năng chạy trên máy vẫn dùng được; "
        "đăng nhập thì có thêm giọng đọc tiếng Việt và phụ đề Scribe, trả bằng credit.",
    },
}

LINE = re.compile(r'^(\s*)"([^"]+)": "((?:[^"\\]|\\.)*)"(,?)\s*$')


def escape(text: str) -> str:
    return text.replace("\\", "\\\\").replace('"', '\\"')


def rename(key: str, value: str, lang: str) -> str:
    if key in OVERRIDES:
        lines = OVERRIDES[key]
        return escape(lines.get(lang, lines["*"]))
    if key in KEEP:
        return value
    value = value.replace("jub0t/Concat", REPO)
    return value.replace("Concat", NAME)


def run(check: bool) -> int:
    left = []
    for path in sorted(LOCALES.glob("*.json")):
        lang = path.stem
        lines = path.read_text(encoding="utf-8").split("\n")
        out = []
        for line in lines:
            match = LINE.match(line)
            if match:
                indent, key, value, comma = match.groups()
                new = rename(key, value, lang)
                if new != value:
                    left.append(f"{path.name}: {key}")
                    line = f'{indent}"{key}": "{new}"{comma}'
            out.append(line)
        if not check:
            path.write_text("\n".join(out), encoding="utf-8")
    if check and left:
        print("\n".join(left))
        print(f"{len(left)} strings still say Concat; run without --check")
        return 1
    if not check:
        print(f"{len(left)} strings renamed")
    return 0


if __name__ == "__main__":
    sys.exit(run("--check" in sys.argv[1:]))
