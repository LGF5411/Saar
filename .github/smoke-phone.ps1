# Часть 22 проверки (0.33): телефон и ПК. Телефон изображает эта же машина: ходит к Saar по адресу своей сети, как
# настоящий, и называет себя iPhone. Настоящую соседнюю машину (для брандмауэра) изображает контейнер Windows.
# Запускается из smoke.ps1: внутри полной проверки или одна (ручной запуск с smoke=phone); Shot, Tap, Full, [M] — оттуда.
"--- phone ---" | Out-File -Append -Encoding utf8 shots\selftest.log
Remove-Item Env:SAAR_DEMO -ErrorAction SilentlyContinue
$script:shotH = 720
$inbox = Join-Path $env:USERPROFILE 'Downloads\Saar'
$box = Join-Path $env:TEMP 'saar-phone'; New-Item -ItemType Directory -Force $box | Out-Null
$ua = 'Mozilla/5.0 (iPhone; CPU iPhone OS 19_2 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/19.2 Mobile/15E148 Safari/604.1'
$ruleName = 'Saar: телефон по Wi-Fi'
function Say($text) { "phone: $text" | Out-File -Append -Encoding utf8 shots\info.txt }
function Tel { & curl.exe -s --noproxy '*' --max-time 60 -A $ua @args }
function Link { ((Get-Content shots\selftest.log -Encoding utf8 | Where-Object { $_ -match 'phone link=' } | Select-Object -Last 1) -replace '.*phone link=', '').Trim() }
function Sha($path) { if ($path -and (Test-Path -LiteralPath $path)) { (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash } else { 'no file' } }
function Same($a, $b) { $x = Sha $a; ($x -eq (Sha $b)) -and ($x -ne 'no file') }
function Enc($text) { [uri]::EscapeDataString($text) }
$ps5 = "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe"      # файлы в буфер кладёт только прежний PowerShell
function LastMap { Get-Content shots\selftest.log -Encoding utf8 | Where-Object { $_ -like 'ui: map *' } | Select-Object -Last 1 }
# Страница «Телефон», как бы ни стоял островок: без курсора карточка сворачивается сама через несколько секунд.
function TelPage($want = '"(tel-close|tel-link|tel-grant)"') {
  for ($i = 0; $i -lt 4; $i++) {
    if ((LastMap) -notmatch '"page:clip"') { Tap "open" 2 }
    if ((LastMap) -notmatch '"page:phone"') { Tap "page:clip" 2 }
    Tap "page:phone" 2
    if ((LastMap) -match $want) { return }
    Start-Sleep 3      # страница сама перечитывает разрешение раз в 5 с
  }
}
function Photo($path, $color) {
  $bmp = New-Object System.Drawing.Bitmap 1600, 1200
  $g = [System.Drawing.Graphics]::FromImage($bmp); $g.Clear([System.Drawing.Color]::FromName($color))
  $g.FillEllipse([System.Drawing.Brushes]::White, 1000, 160, 300, 300); $g.FillRectangle([System.Drawing.Brushes]::SeaGreen, 0, 800, 1600, 400)
  $bmp.Save($path, [System.Drawing.Imaging.ImageFormat]::Jpeg); $g.Dispose(); $bmp.Dispose()
}
function Noise($path, $mb) { $bytes = New-Object byte[] ($mb * 1MB); (New-Object Random).NextBytes($bytes); [IO.File]::WriteAllBytes($path, $bytes) }

# Брандмауэр включён, как у людей: иначе разрешать нечего. Правила Saar ещё нет.
Get-NetFirewallProfile | ForEach-Object { Say "firewall $($_.Name) enabled=$($_.Enabled) inbound=$($_.DefaultInboundAction)" }
Set-NetFirewallProfile -All -Enabled True
Get-NetFirewallRule -DisplayName $ruleName -ErrorAction SilentlyContinue | Remove-NetFirewallRule
Say "net $((Get-NetIPConfiguration | ForEach-Object { "$($_.InterfaceDescription) $($_.IPv4Address.IPAddress) gw=$($_.IPv4DefaultGateway.NextHop)" }) -join ' | ')"

[M]::SetCursorPos(200, 600) | Out-Null
if (-not (Test-Path shots\selftest.log)) { New-Item shots\selftest.log -ItemType File | Out-Null }
LogMark; $telMark = $script:mark
$p = Start-Process "src-tauri\target\release\saar.exe" -PassThru
Start-Sleep 13

# --- Разрешение ---
TelPage
WaitLog 'phone state=' 15 | Out-Null; Start-Sleep 2; Shot "180-phone-wall"
Say "ports before the permission: $(@(Get-NetTCPConnection -State Listen -ErrorAction SilentlyContinue | Where-Object { $_.LocalPort -ge 8722 -and $_.LocalPort -le 8726 }).Count)"
Tap "tel-grant" 1
WaitLog 'phone grant' 60 | Out-Null
WaitLog 'phone link=' 20 | Out-Null; Start-Sleep 2; Shot "181-phone-code"
$rule = Get-NetFirewallRule -DisplayName $ruleName -ErrorAction SilentlyContinue
if ($rule) {
  $port = $rule | Get-NetFirewallPortFilter; $app = $rule | Get-NetFirewallApplicationFilter; $from = $rule | Get-NetFirewallAddressFilter
  Say "rule n=$(@($rule).Count) $($rule.Direction) $($rule.Action) enabled=$($rule.Enabled) profile=$($rule.Profile) $($port.Protocol) $($port.LocalPort) from=$($from.RemoteAddress) app=$($app.Program)"
} else { Say "NO RULE" }
$link = Link
Say "link ok=$($link -match '^http://\d+\.\d+\.\d+\.\d+:87\d\d/[A-Za-z0-9_-]{20}$')"
$root = $link -replace '/[^/]+$', ''

# --- Чужих не пускает, своего впускает ---
Say "no code: $(Tel -o NUL -w '%{http_code}' "$root/")"
Say "wrong code: $(Tel -o NUL -w '%{http_code}' "$root/AAAAAAAAAAAAAAAAAAAA")"
Say "foreign host: $(Tel -o NUL -w '%{http_code}' -H 'Host: example.com' $link)"
Say "foreign site: $(Tel -o NUL -w '%{http_code}' -H 'Origin: http://example.com' "$link/list")"
Say "page: $(Tel -o "$box\page.html" -w '%{http_code} %{size_download}' $link)"
WaitLog 'phone joined' 8 | Out-Null; Start-Sleep 2; Shot "182-phone-near"

# --- С компьютера на телефон ---
Photo "$box\С полки на телефон.jpg" 'SteelBlue'
& $ps5 -NoProfile -STA -Command "Set-Clipboard -Path '$box\С полки на телефон.jpg'"
Tap "page:shelf" 3; Tap "shelf-paste" 4
$list = Tel "$link/list" | ConvertFrom-Json
Say "list: $(($list.items | ForEach-Object { "$($_.kind) $($_.name) $($_.size)" }) -join ' | ')"
$item = $list.items | Where-Object { $_.name -like 'С полки*' } | Select-Object -First 1
if ($item) {
  Tel -o "$box\taken.jpg" "$link/get/$($item.id)?dl=1"
  Say "downloaded the same file: $(Same "$box\taken.jpg" "$box\С полки на телефон.jpg")"
  Tel -o "$box\part.bin" -H 'Range: bytes=100-199' "$link/get/$($item.id)"
  Say "part: $((Get-Item "$box\part.bin" -ErrorAction SilentlyContinue).Length) bytes, thumb: $(Tel -o "$box\thumb.png" -w '%{http_code} %{content_type}' "$link/thumb/$($item.id)")"
}
WaitLog 'ui: map' 3 | Out-Null
Tap "page:phone" 3; Shot "183-phone-give"
Tap "collapse" 1; [M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 3

# --- Фото с телефона: три подряд ---
$n = 0
foreach ($c in 'Coral', 'Goldenrod', 'MediumPurple') {
  $n++; Photo "$box\IMG_480$n.JPG" $c
  $t = [DateTimeOffset]::new([DateTime]::new(2026, 12, 20 + $n, 12, 30, 0)).ToUnixTimeMilliseconds()
  Say "photo $n`: $(Tel -X POST --data-binary "@$box\IMG_480$n.JPG" -H 'Content-Type: application/octet-stream' "$link/file?name=$(Enc "Фото с моря $n.jpg")&n=$n&of=3&t=$t")"
}
WaitLog 'phone done' 8 | Out-Null; Start-Sleep 1
$script:shotH = 140; Hover "drop:copy"; Shot "184-phone-photos"; $script:shotH = 720
[M]::SetCursorPos(200, 600) | Out-Null
for ($i = 1; $i -le 3; $i++) { $f = "$inbox\Фото с моря $i.jpg"; Say "saved $i same=$(Same $f "$box\IMG_480$i.JPG") date=$((Get-Item -LiteralPath $f -ErrorAction SilentlyContinue).LastWriteTime)" }
WaitLog 'drop gone' 20 | Out-Null; Start-Sleep 1
Tap "open" 4; Shot "185-phone-photos-card"
Tap "collapse" 1; [M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 2

# --- Большой файл медленно: ход в капсуле ---
Noise "$box\video.bin" 30
LogMark
$job = Start-Process curl.exe -PassThru -WindowStyle Hidden -ArgumentList '-s', '--noproxy', '*', '--max-time', '90', '--limit-rate', '3M', '-A', 'iPhone', '-X', 'POST', '--data-binary', "@$box\video.bin", "$link/file?name=$(Enc 'Видео с телефона.mov')&n=1&of=1"
WaitLog 'phone in 1/1' 10 | Out-Null; Start-Sleep 4
$script:shotH = 140; Shot "186-phone-progress"; $script:shotH = 720
WaitLog 'phone done' 40 | Out-Null; Start-Sleep 1
Say "big file same=$(Same "$inbox\Видео с телефона.mov" "$box\video.bin")"
$script:shotH = 140; Shot "187-phone-video"; $script:shotH = 720
# Оборвал на полпути: недокачанного в папке не остаётся.
$job = Start-Process curl.exe -PassThru -WindowStyle Hidden -ArgumentList '-s', '--noproxy', '*', '--limit-rate', '2M', '-A', 'iPhone', '-X', 'POST', '--data-binary', "@$box\video.bin", "$link/file?name=broken.mov&n=1&of=1"
Start-Sleep 3; Stop-Process -Id $job.Id -Force -ErrorAction SilentlyContinue; WaitLog 'phone failed' 30 | Out-Null; Start-Sleep 1
Say "folder: $((Get-ChildItem -LiteralPath $inbox -Force -ErrorAction SilentlyContinue | ForEach-Object { "$($_.Name) $($_.Length)" }) -join ' | ')"

# --- Текст и ссылка с телефона: в буфер ---
$words = 'Привет с телефона: не забудь купить билеты на поезд'
[IO.File]::WriteAllText("$box\text.txt", $words)
LogMark; Say "text: $(Tel -X POST --data-binary "@$box\text.txt" "$link/text")"
WaitLog 'phone text' 6 | Out-Null; Start-Sleep 2
Say "clipboard is the text: $((Get-Clipboard -Raw) -eq $words)"
$script:shotH = 140; Shot "188-phone-text"; WaitLog 'drop gone' 20 | Out-Null
[IO.File]::WriteAllText("$box\link.txt", 'https://github.com/LGF5411/Saar')
LogMark; Tel -X POST --data-binary "@$box\link.txt" "$link/text" | Out-Null
WaitLog 'phone text' 6 | Out-Null; Start-Sleep 1; Hover "drop:open"; Shot "189-phone-link"; $script:shotH = 720
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 3

# --- Так страница выглядит на самом телефоне (Edge в окне размером с телефон) ---
New-Item -Path HKLM:\SOFTWARE\Policies\Microsoft\Edge -Force | Out-Null
New-ItemProperty -Path HKLM:\SOFTWARE\Policies\Microsoft\Edge -Name HideFirstRunExperience -Value 1 -PropertyType DWord -Force | Out-Null
$edge = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"
Start-Process $edge -ArgumentList "--app=$link", '--window-size=430,740', '--window-position=20,20', '--no-first-run', "--user-data-dir=$env:TEMP\saar-edge-tel"
Start-Sleep 9
TelPage; Full "190-phone-both"
Stop-Process -Name msedge -Force -ErrorAction SilentlyContinue; Start-Sleep 1

# --- Брандмауэр по-настоящему: соседняя машина — контейнер Windows ---
# С правилом Saar отвечает (без кода — 404), правило выключили — тишина (000).
$tag = if ([Environment]::OSVersion.Version.Build -ge 26100) { 'ltsc2025' } else { 'ltsc2022' }
$image = "mcr.microsoft.com/windows/nanoserver:$tag"
if (Get-Command docker -ErrorAction SilentlyContinue) {
  $pull = Start-Process docker -ArgumentList 'pull', '-q', $image -PassThru -WindowStyle Hidden
  if ($pull.WaitForExit(150000)) {
    $ask = { (& docker run --rm $image curl.exe -s -o NUL -w '%{http_code}' --max-time 8 "$root/" 2>&1 | Select-Object -Last 1) }
    Say "neighbour with the rule: $(& $ask)"
    Disable-NetFirewallRule -DisplayName $ruleName; Start-Sleep 1
    Say "neighbour without the rule: $(& $ask)"
    Enable-NetFirewallRule -DisplayName $ruleName; Start-Sleep 1
    Say "neighbour with the rule again: $(& $ask)"
  } else { Say "container image: not in time"; Stop-Process -Id $pull.Id -Force -ErrorAction SilentlyContinue }
} else { Say "no docker here" }

# --- Отключить: порт закрыт, код больше не действует; строка Alt+Пробел открывает новый ---
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 1
TelPage '"tel-close"'
Tap "tel-close" 3; Shot "191-phone-off"
Say "after disconnect: $(Tel -o NUL -w '%{http_code}' --max-time 4 $link)"
if ((LastMap) -match '"collapse"') { Tap "collapse" 2 }
[M]::SetCursorPos(200, 600) | Out-Null; Start-Sleep 1; Click; Start-Sleep 1
LogMark; AltSpace; Start-Sleep 3; Keys "phone"; Shot "192-phone-quick"
Keys "{ENTER}" 1; WaitLog 'phone link=' 15 | Out-Null; Start-Sleep 2; Shot "193-phone-new-code"
Say "a new code: $((Link) -ne $link), the old one: $(Tel -o NUL -w '%{http_code}' $link)"
Keys "{ESC}" 2
$log = @(Get-Content shots\selftest.log -Encoding utf8 | Select-Object -Skip $telMark)
Say "a download was announced for its own files: $(@($log | Where-Object { $_ -match 'dl (shown|done)' }).Count)"
Say "log: $(($log | Where-Object { $_ -match '^phone |ui: (phone|drop tel|shelf add)' } | ForEach-Object { $_ -replace '(phone link=http://[^/]+/).*', '$1…' } | Select-Object -Last 70) -join ' | ')"
Say "alive22=$(-not $p.HasExited)"
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
Get-NetFirewallRule -DisplayName $ruleName -ErrorAction SilentlyContinue | Remove-NetFirewallRule
