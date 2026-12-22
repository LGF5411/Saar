#!/bin/bash
# Выпуск: publish.sh ПАПКА — в ней проверенный установщик и sha256.txt, посчитанный при сборке. VERSION — версия из tauri.conf.json;
# PUBLISH=draft — репетиция: черновик создаётся, проверяется и сразу удаляется.
set -euo pipefail
setup="Saar_${VERSION}_x64-setup.exe"
# Тот же установщик под именем без версии — для страницы Saar: releases/latest/download/Saar-setup.exe всегда ведёт на последний.
always="Saar-setup.exe"
( cd "$1" && sha256sum -c sha256.txt && ls -l "$setup" )
want=$(awk '{print $1; exit}' "$1/sha256.txt")
cp "$1/$setup" "$always"
{
  git log -1 --format=%B | awk '/^(Co-Authored-By|Claude-Session):/ { exit } { print }'
  echo
  echo "Установщик для Windows — $always ($setup — тот же файл, его берёт «Обновить») · The Windows installer is $always"
} > notes.md
# Тот же выпуск одним файлом: из него Saar узнаёт о новой версии, когда api.github.com больше не отвечает его адресу (update.rs).
jq -n --rawfile body notes.md --arg tag "v$VERSION" --arg name "$setup" --argjson size "$(stat -c %s "$1/$setup")" --arg digest "sha256:$want" \
  --arg url "https://github.com/$GITHUB_REPOSITORY/releases/download/v$VERSION/$setup" \
  '{tag_name: $tag, body: $body, assets: [{name: $name, size: $size, digest: $digest, browser_download_url: $url}]}' > latest.json
draft=(); [ "${PUBLISH:-yes}" = draft ] && draft=(--draft)
gh release create "v$VERSION" "$1/$setup" "$always" latest.json --repo "$GITHUB_REPOSITORY" --target "$GITHUB_SHA" --title "Saar v$VERSION" --notes-file notes.md "${draft[@]}"
# По этому SHA-256 установщик сверяет сам Saar, когда обновляется.
release=$(gh api "repos/$GITHUB_REPOSITORY/releases?per_page=10" --jq "[.[] | select(.tag_name == \"v$VERSION\")][0]")
got=$(jq -r '[.assets[] | select(.name | endswith("setup.exe")) | .digest] | unique | join(" ")' <<< "$release")
echo "GitHub: $got, черновик: $(jq -r .draft <<< "$release")"
if [ "${PUBLISH:-yes}" = draft ]; then gh api -X DELETE "repos/$GITHUB_REPOSITORY/releases/$(jq -r .id <<< "$release")" && echo "черновик убран"; fi
[ "$got" = "sha256:$want" ] || { echo "::error::в Releases не тот файл"; exit 1; }      # у обоих имён один и тот же
