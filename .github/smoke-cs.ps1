# Часть 33 (0.46): матчи CS2. Самой игры здесь нет: папка Steam придуманная, окно — cs2.cs, а сообщения такие же, какие шлёт CS2, — по адресу
# и с кодом из файла, который Saar кладёт в папку игры. Запускается из smoke.ps1: внутри полной проверки или одна (smoke=cs).
"--- cs ---" | Out-File -Append -Encoding utf8 shots\selftest.log
Remove-Item Env:SAAR_DEMO -ErrorAction SilentlyContinue
$script:shotH = 700
function Say($text) { "cs: $text" | Out-File -Append -Encoding utf8 shots\info.txt }
function Must($what, $ok) { if (-not $ok) { Say "${what}: not in order" } }      # такие строки попадают в check.txt
Add-Type @"
using System; using System.Diagnostics; using System.Runtime.InteropServices;
public class Fore {
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int how);
  public static string Name() { uint pid; GetWindowThreadProcessId(GetForegroundWindow(), out pid); try { return Process.GetProcessById((int)pid).ProcessName; } catch { return "none"; } }
}
"@
$steam = "$env:TEMP\steam"; $lib = "$env:TEMP\games\SteamLibrary"
$cfg = "$lib\steamapps\common\Counter-Strike Global Offensive\game\csgo\cfg"; $file = "$cfg\gamestate_integration_saar.cfg"
$stand = "$env:TEMP\cs-stand"; New-Item -ItemType Directory -Force $stand, "$steam\steamapps" | Out-Null
foreach ($name in 'cs2', 'vlc') {
  & $ps5 -NoProfile -Command "Add-Type -Path .github\cs2.cs -ReferencedAssemblies System.Windows.Forms, System.Drawing -OutputAssembly $stand\$name.exe -OutputType WindowsApplication" 2>&1 | Out-File -Append shots\info.txt
}
New-Item HKCU:\Software\Valve\Steam -Force | Out-Null
Set-ItemProperty HKCU:\Software\Valve\Steam -Name SteamPath -Value ($steam -replace '\\', '/').ToLower()
# Игра стоит не там же, где Steam, а во второй библиотеке, как у многих.
$two = '"libraryfolders"', '{', "`t`"0`"", "`t{", "`t`t`"path`"`t`t`"$($steam -replace '\\', '\\')`"", "`t}", "`t`"1`"", "`t{", "`t`t`"path`"`t`t`"$($lib -replace '\\', '\\')`"", "`t`t`"apps`"", "`t`t{", "`t`t`t`"730`"`t`t`"36000000000`"", "`t`t}", "`t}", '}'
[IO.File]::WriteAllLines("$steam\steamapps\libraryfolders.vdf", $two)

# Сообщение игры: стадия матча, чем занят раунд, счёт свой и чужой, свои убийства и смерти. Без $stage — главное меню.
# После двенадцати раундов стороны меняются, а с ними и места счёта в сообщении — как в настоящем матче.
function Gsi($stage, $step, $own, $foe, $kills = 0, $deaths = 0, $token = $script:code) {
  $me = @{ steamid = '76561190000000001'; name = 'me'; activity = 'menu' }
  $body = @{ provider = @{ name = 'Counter-Strike: Global Offensive'; appid = 730; version = 14100; steamid = $me.steamid; timestamp = 1 }; auth = @{ token = $token }; player = $me }
  if ($stage) {
    $first = ($own + $foe -lt 12) -or ($own + $foe -eq 12 -and $step -eq 'over')
    $body.map = @{ mode = 'competitive'; name = 'de_mirage'; phase = $stage; round = $own + $foe; team_ct = @{ score = $(if ($first) { $own } else { $foe }) }; team_t = @{ score = $(if ($first) { $foe } else { $own }) } }
    if ($step) { $body.round = @{ phase = $step } }
    $me.activity = 'playing'; $me.team = $(if ($first) { 'CT' } else { 'T' }); $me.match_stats = @{ kills = $kills; assists = 3; deaths = $deaths; mvps = 2; score = 20 }
  }
  try { (Invoke-WebRequest -Uri $script:url -Method Post -ContentType 'application/json' -Body ($body | ConvertTo-Json -Depth 6 -Compress) -UseBasicParsing -TimeoutSec 5).StatusCode } catch { "refused: $($_.Exception.Message)" }
}
# Раунд кончился с таким счётом, и начинается закупка перед следующим.
function NextRound($own, $foe, $kills = 0, $deaths = 0) { Gsi 'live' 'over' $own $foe $kills $deaths | Out-Null; Start-Sleep -Milliseconds 700; Gsi 'live' 'freezetime' $own $foe $kills $deaths | Out-Null }
function Address { $text = [IO.File]::ReadAllText($file); $script:url = [regex]::Match($text, '"uri"\s+"([^"]+)"').Groups[1].Value; $script:code = [regex]::Match($text, '"token"\s+"([^"]+)"').Groups[1].Value }
# Открыть окно «игры» или «кино» и дождаться, пока Saar его заметит: Windows не всегда пускает новое окно вперёд.
function Launch($name, $log) {
  LogMark; $it = Start-Process "$stand\$name.exe" -PassThru
  for ($i = 0; $i -lt 40 -and $it.MainWindowHandle -eq 0; $i++) { Start-Sleep -Milliseconds 250; $it.Refresh() }
  if (-not (WaitLog $log 3 -quiet)) { [M]::Front($it.MainWindowHandle); Start-Sleep 1; Press; WaitLog $log 10 | Out-Null }
  return $it
}
function Press { [M]::SetCursorPos(500, 620) | Out-Null; Start-Sleep -Milliseconds 300; Click; Start-Sleep -Milliseconds 700 }      # мимо островка
function Window($how) { $game.Refresh(); [Fore]::ShowWindow($game.MainWindowHandle, $how) | Out-Null; Start-Sleep -Milliseconds 700; Press }      # 6 — свернуть, 9 — вернуть
function Row { (LastLog '^ui: map') -match '"page:cs"' }

# --- Игры нет — о ней ни слова. Поставили — строка появляется сама ---
StartSaar
Tap "open" 3; Tap "page:pc" 2; Tap "page:game" 3; Must 'без игры строки нет' (-not (Row)); Tap "page:home" 1
New-Item -ItemType Directory -Force $cfg | Out-Null
[IO.File]::WriteAllLines("$lib\steamapps\appmanifest_730.acf", @('"AppState"', '{', "`t`"appid`"`t`t`"730`"", "`t`"installdir`"`t`t`"Counter-Strike Global Offensive`"", '}'))
Tap "page:pc" 2; Tap "page:game" 3; Must 'поставили игру — строка есть' (Row); Shot "380-cs-row"
Tap "page:cs" 3; Shot "381-cs-join"; Must 'сам файл не кладёт' (-not (Test-Path $file))

# --- Подключить ---
LogMark; Tap "cs-on" 3; WaitLog '^cs2 file written' 8 | Out-Null; Shot "382-cs-wait"
if (Test-Path $file) { Address; Say "file $((Get-Item $file).Length) bytes, address $script:url, code $($script:code.Length) chars" } else { Must 'файл в папке игры' $false }
LogMark; Say "wrong code: $(Gsi 'live' 'live' 1 0 0 0 'not-our-code-at-all')"; Must 'чужой код не слушает' (-not (WaitLog '^cs2 ' 2 -quiet))
Tap "collapse" 1

# --- Игра перед глазами: счёт идёт, островок молчит ---
$game = Launch 'cs2' '^fullscreen exe=cs2.exe game=true'
LogMark; Must 'меню — не матч' ((Gsi) -eq 200 -and -not (WaitLog '^cs2 ' 2 -quiet))
Gsi 'warmup' 'live' 0 0 | Out-Null; WaitLog '^cs2 Map de_mirage 0:0 front=true' 5 | Out-Null
Gsi 'live' 'freezetime' 0 0 | Out-Null; WaitLog '^cs2 Round de_mirage 0:0 front=true' 5 | Out-Null; Start-Sleep 5; Gsi 'live' 'live' 0 0 | Out-Null; WaitLog '^cs2 Go ' 5 | Out-Null
NextRound 1 0 2 0; Start-Sleep 5; Gsi 'live' 'live' 1 0 2 0 | Out-Null
Must 'в игре не зовёт' (-not (WaitLog '^ui: cs call' 2 -quiet)); ShotTop "383-cs-in-game"

# --- Свернул: счёт в капсуле, к началу раунда — зов ---
LogMark; Window 6; WaitLog '^cs2 front=false' 6 | Out-Null; Start-Sleep 2; Say "ahead when minimized: $([Fore]::Name())"; Shot "384-cs-away"
LogMark; NextRound 1 1 2 1; WaitLog '^ui: cs call round mode=compact' 6 | Out-Null; WaitLog '^ui: drop cs' 3 | Out-Null; Start-Sleep 2; Shot "385-cs-call"
Gsi 'live' 'live' 1 1 2 1 | Out-Null; Start-Sleep 1; Shot "386-cs-go"; Start-Sleep 6; Must 'договорил' ((LastLog '^ui: map') -notmatch 'drop:cs'); Shot "387-cs-after"
NextRound 2 1 3 1; Start-Sleep 2; LogMark; Tap "drop:cs" 2; WaitLog '^cs2 open true' 4 | Out-Null; WaitLog '^fullscreen exe=cs2.exe' 6 | Out-Null
Must '«Открыть» возвращает в игру' ([Fore]::Name() -eq 'cs2'); ShotTop "388-cs-back"
Gsi 'live' 'live' 2 1 3 1 | Out-Null

# --- Островок спрятан: показался, позвал и спрятался снова ---
Window 6; Start-Sleep 1; LogMark; CtrlShift 0x20 0; WaitLog '^ui: mode=hidden' 4 | Out-Null
LogMark; NextRound 3 1 4 1; WaitLog '^ui: cs call round mode=hidden' 6 | Out-Null; WaitLog '^ui: mode=compact' 3 | Out-Null; Start-Sleep 2; Shot "389-cs-hidden-call"
Gsi 'live' 'live' 3 1 4 1 | Out-Null; WaitLog '^ui: mode=hidden' 12 | Out-Null; Start-Sleep 1; Shot "390-cs-hidden-again"
CtrlShift 0x20 0; Start-Sleep 1

# --- Кино на весь экран: зов виден поверх него ---
$film = Launch 'vlc' '^ui: unseen=true'; Start-Sleep 1; Full "391-cs-film"
LogMark; NextRound 4 1 5 1; WaitLog '^peek on=true' 6 | Out-Null; Start-Sleep 2; Full "392-cs-film-call"
Gsi 'live' 'live' 4 1 5 1 | Out-Null; WaitLog '^peek on=false' 12 | Out-Null; Start-Sleep 1; Full "393-cs-film-after"
Must 'кино осталось впереди' ([Fore]::Name() -eq 'vlc')
LogMark; Stop-Process -Id $film.Id -Force; WaitLog '^ui: unseen=false' 6 | Out-Null; Start-Sleep 1

# --- Доиграть: матч в истории. После двенадцатого раунда — перерыв, и стороны меняются ---
Window 9
$own = 4; $foe = 1; $k = 5
foreach ($who in '-+--+++-+-++-++'.ToCharArray()) {
  if ($who -eq '+') { $own++; $k += 2 } else { $foe++ }
  Gsi 'live' 'over' $own $foe $k $foe | Out-Null
  if ($own + $foe -eq 12) { Gsi 'intermission' 'over' $own $foe $k $foe | Out-Null }
  if ($own -lt 13) { foreach ($step in 'freezetime', 'live') { Gsi 'live' $step $own $foe $k $foe | Out-Null } }
}
Window 6; WaitLog '^cs2 front=false' 4 | Out-Null
LogMark; Gsi 'gameover' 'over' $own $foe $k $foe | Out-Null; WaitLog '^cs2 Done de_mirage 13:7 front=false' 5 | Out-Null; WaitLog '^cs2 saved n=1' 5 | Out-Null
WaitLog '^ui: cs call done mode=compact' 3 | Out-Null; Start-Sleep 1; Shot "394-cs-done"; Start-Sleep 9
$kept = "$env:APPDATA\ee.lgf.saar\cs2.json"; $text = if (Test-Path $kept) { [IO.File]::ReadAllText($kept) } else { '' }
Say "kept: $text"; Must 'раунды по порядку' $text.Contains('"rounds":"+-+++-+--+++-+-++-++"')
Tap "open" 3; Tap "page:pc" 2; Tap "page:game" 3; Tap "page:cs" 3; Shot "395-cs-past"; Tap "page:home" 1; Tap "mode:game" 2; Shot "396-cs-tile"; Tap "collapse" 1

# --- Saar перезапустили посреди игры: слушает там же, история на месте ---
Stop-Process -Id $p.Id -Force; Start-Sleep 2; $was = $script:url; StartSaar; WaitLog '^cs2 listen port=' 5 | Out-Null; Address; Must 'адрес тот же' ($script:url -eq $was)
LogMark; Gsi 'live' 'freezetime' 0 0 | Out-Null; WaitLog '^cs2 Map de_mirage 0:0 front=false' 5 | Out-Null; WaitLog '^ui: cs call round' 3 | Out-Null
LogMark; Stop-Process -Id $game.Id -Force; WaitLog '^cs2 game closed' 9 | Out-Null; Start-Sleep 1; Shot "397-cs-closed"

# --- Отключить: файла в папке игры больше нет, никто не слушает ---
Tap "open" 3; Tap "page:pc" 2; Tap "page:game" 3; Tap "page:cs" 3; Shot "398-cs-again"; Wheel -1200; Start-Sleep 1; Tap "cs-off" 1; Must 'с первого раза не отключает' (Test-Path $file); Tap "cs-off" 2
Must 'файл убран' (-not (Test-Path $file)); Must 'адрес закрыт' ("$(Gsi)" -like 'refused*'); Shot "399-cs-off"; Tap "collapse" 1
Say "alive=$(-not $p.HasExited)"
Get-Content shots\selftest.log -Encoding utf8 | Where-Object { $_ -match '^(cs2|peek|fullscreen|game |ui: (cs|drop cs|mode=|unseen))' } | Out-File -Encoding utf8 shots\cs.txt
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
Remove-Item HKCU:\Software\Valve -Recurse -Force -ErrorAction SilentlyContinue
