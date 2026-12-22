#!/bin/bash
# Выпуск: publish.sh ПАПКА — в ней проверенный установщик и sha256.txt, посчитанный при сборке. VERSION — версия из tauri.conf.json;
# PUBLISH=draft — репетиция: черновик создаётся, проверяется и сразу удаляется.
set -euo pipefail
setup="Saar_${VERSION}_x64-setup.exe"
( cd "$1" && sha256sum -c sha256.txt && ls -l "$setup" )
want=$(awk '{print $1; exit}' "$1/sha256.txt")
{
  git log -1 --format=%B | awk '/^(Co-Authored-By|Claude-Session):/ { exit } { print }'
  echo
  echo "Установщик для Windows — файл, который заканчивается на setup.exe."
} > notes.md
draft=(); [ "${PUBLISH:-yes}" = draft ] && draft=(--draft)
gh release create "v$VERSION" "$1/$setup" --repo "$GITHUB_REPOSITORY" --target "$GITHUB_SHA" --title "Saar v$VERSION" --notes-file notes.md "${draft[@]}"
# По этому SHA-256 установщик сверяет сам Saar, когда обновляется.
release=$(gh api "repos/$GITHUB_REPOSITORY/releases?per_page=10" --jq "[.[] | select(.tag_name == \"v$VERSION\")][0]")
got=$(jq -r '.assets[] | select(.name | endswith("setup.exe")) | .digest' <<< "$release")
echo "GitHub: $got, черновик: $(jq -r .draft <<< "$release")"
if [ "${PUBLISH:-yes}" = draft ]; then gh api -X DELETE "repos/$GITHUB_REPOSITORY/releases/$(jq -r .id <<< "$release")" && echo "черновик убран"; fi
[ "$got" = "sha256:$want" ] || { echo "::error::в Releases не тот файл"; exit 1; }
