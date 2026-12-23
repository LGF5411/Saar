#!/bin/bash
# План запуска (build.yml, задание plan): какая это сборка, лежит ли она уже готовой, что проверять и на каких Windows.
# Ответы — в GITHUB_OUTPUT: id, run (запуск, где лежит готовая; пусто — собирать), publish, parts (список машин).
set -euo pipefail

# Отпечаток того, из чего собирается программа. Проверки и .md в него не входят: поправил их — собирать заново незачем.
id=$(git ls-tree -r HEAD -- src src-tauri package.json .github/workflows/make.yml | sha256sum | cut -c1-16)
stored() { gh api "repos/$GITHUB_REPOSITORY/actions/artifacts?name=$1&per_page=20" --jq '[.artifacts[] | select(.expired | not) | .workflow_run.id][0] // empty'; }
run=$(stored "saar-$id")
version=$(jq -r .version src-tauri/tauri.conf.json)
publish=no

# Полная проверка — 20 машин: больше GitHub одновременно не даёт. windows-2022 — база Windows 10, там идёт всё; windows-latest —
# Windows 11, там то, что зависит от самой системы: снимки экрана, звук, окна, уведомления, установщик. Части через «+» идут
# на одной машине подряд; сложены так, чтобы все машины заканчивали примерно вместе (сколько шла каждая — в times.txt).
full='
windows-2022 scenes
windows-2022 live
windows-2022 coach+update
windows-2022 talk
windows-2022 base+quick
windows-2022 phone+shelf+game
windows-2022 screen+line+seats
windows-2022 tools+rec+calls
windows-2022 free+find+lang
windows-2022 mark+drop+modes
windows-2022 tr+signs
windows-2022 day+ny
windows-latest scenes+update
windows-latest live+modes
windows-latest shelf+coach
windows-latest talk
windows-latest base+quick+lang
windows-latest mark+game+calls
windows-latest tr+signs
windows-latest find+rec+seats'

case "${OS:-both}" in both | '') systems='["windows-latest","windows-2022"]' ;; *) systems="[\"$OS\"]" ;; esac
if [ "$GITHUB_REF" = refs/heads/main ]; then
  # Выпуск: публикуется тот самый установщик, который прошёл проверку на dev. Непроверенный код не выходит.
  if gh api "repos/$GITHUB_REPOSITORY/releases/tags/v$version" --silent 2> /dev/null; then
    echo "v$version уже выпущена — выпускать нечего"; parts='[]'
  else
    if [ -z "$(stored "checked-$id")" ]; then echo "::error::эта сборка ($id) не проверена: сначала запустить build.yml на dev"; exit 1; fi
    publish=yes; parts='[{"os":"windows-latest","part":"update"}]'
  fi
elif [ "${SMOKE:-}" = rehearsal ]; then
  # Репетиция выпуска: черновик, которого никто, кроме хозяина, не видит, — проверить и сразу убрать (publish.sh).
  publish=draft; parts='[]'
else
  case "${SMOKE:-full}" in
    full) parts=$(jq -cRn '[inputs | select(length > 0) | split(" ") | {os: .[0], part: .[1]}]' <<< "$full") ;;
    \[*) parts=$(jq -c --argjson os "$systems" '[.[] as $p | $os[] as $o | {os: $o, part: $p}]' <<< "$SMOKE") ;;
    *) parts=$(jq -cn --arg p "$SMOKE" --argjson os "$systems" '[$os[] as $o | {os: $o, part: $p}]') ;;
  esac
fi
[ -n "$run" ] && echo "сборка $id уже готова: запуск $run" || echo "сборки $id ещё нет — собираем"
echo "версия $version, выпускать: $publish, машин для проверки: $(jq length <<< "$parts")"
{ echo "id=$id"; echo "run=$run"; echo "version=$version"; echo "publish=$publish"; echo "parts=$parts"; } | tee -a "$GITHUB_OUTPUT"
