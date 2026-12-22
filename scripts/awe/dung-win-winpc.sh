#!/usr/bin/env bash
# Dựng bản cài AWE Cut cho Windows x64 trên máy WINPC qua ssh, rồi kéo bộ cài về dist/ của máy Mac này.
#
#   scripts/awe/dung-win-winpc.sh [-CaiCongCu] [-BoVulkan]
#
# Mã nguồn đi bằng git bundle (WINPC không cần quyền vào GitHub). Dựng ở C:\Users\AWE\projects\awe-cut
# (clone mới nếu chưa có, chuyển sang nhánh hiện tại nếu có), bằng scripts/awe/dung-win.ps1; các tham số
# chuyển thẳng cho script đó. Log ở C:\Users\AWE\projects\dung-awecut.log.
# Ra dist/awecut-<ver>-windows-x86_64-setup.exe và .msi. Target của cargo mặc định ở D:\awecut-target.
# Cần PowerShell 7 (`pwsh` trên PATH) trên WINPC.
set -euo pipefail
HOST="${WINPC_HOST:-WINPC}"
REMOTE=/c/Users/AWE/projects
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"
NHANH="$(git rev-parse --abbrev-ref HEAD)"
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' src/Cargo.toml | head -1)
NAME="awecut-$VERSION-windows-x86_64"
ARGS="$*"
TMP="$(mktemp -d)"; trap 'rm -rf "$TMP"' EXIT

if [ -n "$(git status --porcelain --untracked-files=no)" ]; then
  echo "! có thay đổi chưa commit: WINPC chỉ nhận những gì đã commit trên $NHANH" >&2
fi
echo "▸ gói mã nguồn ($NHANH @ $(git rev-parse --short HEAD))"
git bundle create "$TMP/awecut.bundle" "$NHANH" >/dev/null 2>&1
scp -q "$TMP/awecut.bundle" "$HOST:C:/Users/AWE/projects/awecut.bundle"

cat > "$TMP/dung.sh" <<SH
set -euo pipefail
cd $REMOTE
# LF như trong repo: các script bash (scripts/ci/*.sh) chạy bằng Git Bash, CRLF làm hỏng chúng.
if [ -d awe-cut/.git ]; then
  git -C awe-cut config core.autocrlf false
  git -C awe-cut fetch -q $REMOTE/awecut.bundle "$NHANH:refs/remotes/bundle/$NHANH"
  git -C awe-cut checkout -q -f -B "$NHANH" "refs/remotes/bundle/$NHANH"
else
  git clone -q -c core.autocrlf=false -b "$NHANH" $REMOTE/awecut.bundle awe-cut
fi
cd awe-cut
git log --oneline -1
pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/awe/dung-win.ps1 $ARGS
SH
scp -q "$TMP/dung.sh" "$HOST:C:/Users/AWE/projects/dung-awecut.sh"

echo "▸ dựng trên $HOST (log: C:\\Users\\AWE\\projects\\dung-awecut.log; lần đầu cỡ một giờ)"
ssh -o ServerAliveInterval=30 "$HOST" \
  '"C:\Program Files\Git\bin\bash.exe" -lc "bash /c/Users/AWE/projects/dung-awecut.sh > /c/Users/AWE/projects/dung-awecut.log 2>&1"' \
  || { echo "✗ dựng hỏng, đuôi log:"; ssh "$HOST" 'powershell -NoProfile -Command "Get-Content C:\Users\AWE\projects\dung-awecut.log -Tail 40"'; exit 1; }

echo "▸ kéo bộ cài về dist/"
mkdir -p dist
for f in "$NAME-setup.exe" "$NAME.msi"; do
  scp -q "$HOST:C:/Users/AWE/projects/awe-cut/stage/$f" dist/
done
ls -lh "dist/$NAME-setup.exe" "dist/$NAME.msi"
