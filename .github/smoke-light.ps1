# Сколько Saar занимает: своя память (как в «Диспетчере задач») и процессор всех его процессов. smoke=light — в покое, спрятанным, с
# карточкой и после мини-окна; smoke=lightgame — после снимка, в игре и пока играет музыка. Машина без видеокарты: рисует
# процессор, поэтому проценты у музыки и карточки выше, чем на обычном ПК, — сравнивать только версии между собой.
Remove-Item Env:SAAR_DEMO -ErrorAction SilentlyContinue
function Say($text) { "light: $text" | Out-File -Append -Encoding utf8 shots\info.txt }
Add-Type @"
using System; using System.Runtime.InteropServices;
public class Anim { [DllImport("user32.dll", SetLastError = true)] public static extern bool SystemParametersInfo(uint a, uint p, IntPtr v, uint f); }
"@
# Анимации Windows на сборочной машине выключены — у людей обычно включены.
"animations on: $([Anim]::SystemParametersInfo(0x1043, 0, [IntPtr]1, 3))" | Out-File -Append shots\info.txt

. "$PSScriptRoot\weigh.ps1"
function Away { [M]::SetCursorPos(200, 560) | Out-Null }
function CtrlShift($vk) {
  foreach ($k in 0x11, 0x10, $vk) { [M]::keybd_event($k, 0, 0, [UIntPtr]::Zero) }; Start-Sleep -Milliseconds 80
  foreach ($k in $vk, 0x10, 0x11) { [M]::keybd_event($k, 0, 2, [UIntPtr]::Zero) }; Start-Sleep 2
}
$game = @'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$f = New-Object System.Windows.Forms.Form
$f.FormBorderStyle = 'None'; $f.WindowState = 'Maximized'; $f.Text = 'Saar game test'; $f.BackColor = [System.Drawing.Color]::FromArgb(44, 70, 104)
[System.Windows.Forms.Application]::Run($f)
'@
$game | Out-File -Encoding utf8 "$env:TEMP\saar-light-game.ps1"
$ps5 = "$env:WINDIR\System32\WindowsPowerShell\v1.0\powershell.exe"

function StartOne($exe, $wait) {
  $env:SAAR_REST_TEST = "75"      # закрытое окно отдаёт память не через минуту, а через 25 секунд, и закрывается совсем не через полчаса, а через 75
  $env:SAAR_DOZE_TEST = "90"      # нетронутый островок отдаёт лишнюю память не через 5 минут, а через полторы (в игре — как всегда, через 25 с)
  LogMark
  $script:p = Start-Process $exe -PassThru
  WaitLog 'ui: map' 60 | Out-Null
  Away; Click; Start-Sleep $wait
}
function StopOne($name) {
  Say "$name alive=$(-not $script:p.HasExited)"
  Stop-Process -Id $script:p.Id -Force -ErrorAction SilentlyContinue; Start-Sleep 4
}
function Measure-Calm($name, $exe) {
  $script:ver = $name
  StartOne $exe 40
  Cost "покой" 30; Shot "300-$name-idle"
  WaitLog '^dozed game=false' 90 | Out-Null; Start-Sleep 5; Cost "задремал" 30; Shot "300b-$name-dozed"
  # Дремлет дальше: память понемногу набирается, и через минуту (в жизни через 10) Saar смотрит, сколько, и отдаёт её снова.
  LogMark; WaitLog '^idle game=false .* after=[6-9]\d s' 70 | Out-Null
  Say "dozing on: $((Get-Content shots\selftest.log -Encoding utf8 | Where-Object { $_ -match '^(idle|dozed) game=false' } | Select-Object -Last 4) -join ' | ')"
  CtrlShift 0x20; Start-Sleep 4; Cost "спрятан" 15; CtrlShift 0x20; Start-Sleep 2
  [M]::SetCursorPos($cx - 20, 26) | Out-Null; Start-Sleep 1; Click; Start-Sleep 3; Cost "карточка раскрыта" 15; Shot "301-$name-card"
  Wheel 120; Start-Sleep 1; Away; Start-Sleep 8; Cost "после карточки" 15
  Hotkey 0x20; Start-Sleep 14; Cost "Claude открыт" 10; Shot "302-$name-claude"
  LogMark; Hotkey 0x20; Start-Sleep 5; Cost "Claude закрыт" 10
  Say "let go: $(WaitLog '^rest let go' 30)"; Start-Sleep 2; Cost "Claude закрыт минуту" 10
  WaitLog 'rest closed shell' 80 | Out-Null; Start-Sleep 6; Cost "Claude закрыт давно" 15
  Hotkey 0x20; Start-Sleep 10; Shot "302b-$name-claude-back"; Hotkey 0x20; Start-Sleep 3
  StopOne $name
}
function Measure-Game($name, $exe) {
  $script:ver = $name
  StartOne $exe 25
  Hotkey 0x54; Start-Sleep 5; Keys "{ESC}" 2; Away; Start-Sleep 8; Cost "после снимка" 15
  $g = GameOn "$env:TEMP\saar-light-game.ps1"; WaitLog '^dozed game=true' 90 | Out-Null; Start-Sleep 5
  Cost "в игре" 30; Shot "303-$name-game"; Full "304-$name-game-full"
  Stop-Process -Id $g.Id -Force -ErrorAction SilentlyContinue; Start-Sleep 10
  Cost "после игры" 20
  StopOne $name
  # Музыка: пример данных — трек «играет», островок танцует (без звуковой карты — запасной ритм).
  $env:SAAR_DEMO = "1"
  StartOne $exe 20
  Cost "музыка играет" 20; Shot "305-$name-music"
  Remove-Item Env:SAAR_DEMO
  StopOne "$name music"
}
Say "cores=$([Environment]::ProcessorCount) screen=$($b.Width)x$($b.Height)"
if ($script:lightGame) { Measure-Game "new" "src-tauri\target\release\saar.exe" } else { Measure-Calm "new" "src-tauri\target\release\saar.exe" }
$script:rows | ConvertTo-Json | Out-File -Encoding utf8 shots\light.json
