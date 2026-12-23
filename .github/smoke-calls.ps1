# Часть 27 (0.42): Claude зовёт сам. Программа Claude здесь — похожее окно с тем же именем для уведомлений (claude.cs), а окно Claude
# в островке открывает страницу с такой же разметкой (claude-page.html): настоящий чат без входа не показать.
# Запускается из smoke.ps1: внутри полной проверки или одна (smoke=calls); Shot, Tap, WaitLog, [M] — оттуда.
"--- calls ---" | Out-File -Append -Encoding utf8 shots\selftest.log
Remove-Item Env:SAAR_DEMO -ErrorAction SilentlyContinue
$env:SAAR_CALLS_TEST = "http://127.0.0.1:8127/claude-page.html"
$script:shotH = 700
function Say($text) { "calls: $text" | Out-File -Append -Encoding utf8 shots\info.txt }
function Must($what, $ok) { if (-not $ok) { Say "${what}: not in order" } }      # такие строки попадают в check.txt
Add-Type @"
using System; using System.Diagnostics; using System.Runtime.InteropServices;
public class Ahead {
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowW(IntPtr kind, string title);
  [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] static extern void mouse_event(uint f, uint x, uint y, int d, UIntPtr e);
  // Открыть программу самому, без Saar: Windows пускает окно вперёд после ввода — хватает и пустого движения мыши.
  public static void Bring(string title) { mouse_event(1, 0, 0, 0, UIntPtr.Zero); SetForegroundWindow(FindWindowW(IntPtr.Zero, title)); }
  public static string Name() { uint pid; GetWindowThreadProcessId(GetForegroundWindow(), out pid); try { return Process.GetProcessById((int)pid).ProcessName; } catch { return "none"; } }
}
"@
$id = "com.squirrel.AnthropicClaude.claude"
function Toast($title, $text, $from) {
  $more = if ($from) { @('-Aumid', $from) } else { @() }
  & $ps5 -NoProfile -ExecutionPolicy Bypass -File .github\toast.ps1 -Title $title -Text $text @more 2>&1 | Out-File -Append shots\info.txt
}
# В Windows 10 уведомление такой программы пропадает, едва погаснет окошко, а в 11 лежит в «Центре уведомлений», пока не уберут.
$stay = [Environment]::OSVersion.Version.Build -ge 22000
function Notepad { [M]::SetCursorPos(700, 640) | Out-Null; Start-Sleep -Milliseconds 300; Click; Start-Sleep 1 }      # «Блокнот» впереди, как обычная работа

AllowToasts
$app = "$env:TEMP\claudeapp"; New-Item -ItemType Directory -Force $app | Out-Null
& $ps5 -NoProfile -Command "Add-Type -Path .github\claude.cs -ReferencedAssemblies System.Windows.Forms, System.Drawing -OutputAssembly $app\claude.exe -OutputType WindowsApplication" 2>&1 | Out-File -Append shots\info.txt
$claude = Start-Process "$app\claude.exe" -PassThru
for ($i = 0; $i -lt 40 -and -not [M]::Shown('Claude'); $i++) { Start-Sleep -Milliseconds 500 }
Say "stand-in window: $([M]::Shown('Claude'))"
$web = Start-Process python -PassThru -WindowStyle Hidden -ArgumentList '-m', 'http.server', '8127', '--bind', '127.0.0.1', '--directory', "`"$PSScriptRoot`""
Notepad
StartSaar

# --- Включить: Windows отдаёт уведомления, из них берётся только Claude ---
Tap "open" 3; Tap "page:settings" 3; Shot "300-calls-off"
LogMark; Tap "calls-on" 2; WaitLog 'msg enable on=false claude=true access=allowed' 10 | Out-Null
Shot "301-calls-on"
Tap "collapse" 2; Notepad
LogMark; Toast 'Somebody else' 'This one is not from Claude'
$heard = WaitLog '^toast new|claude call' 7 -quiet; Shot "302-other-app"
Must "another app stays out" (-not $heard)

# --- Программа Claude ответила: жучок машет, рядом первые слова и «Открыть» ---
LogMark; $first = Get-Date; Toast 'Островок Saar' 'Готово: проверил на двух Windows. Выпускать?' $id
WaitLog 'claude call from=app n=1' 12 | Out-Null
WaitLog 'drop claude acts=open' 3 | Out-Null
Start-Sleep 1; Shot "303-claude-app"; Say "ahead before: $([Ahead]::Name())"
Hover "drop:open"; LogMark; Tap "drop:open" 3
$name = [Ahead]::Name(); Say "ahead after «Открыть»: $name"; Must "«Открыть» brings Claude forward" ($name -eq 'claude')
Must "the call is read" ("$(LastLog 'claude seen left')" -match 'left=0')
Shot "304-claude-opened"
# --- Claude и так впереди — звать незачем ---
LogMark; Toast 'Островок Saar' 'Ты и так смотришь на Claude' $id
WaitLog 'claude is in front' 12 | Out-Null
Must "no call while Claude is in front" (-not (WaitLog 'claude call' 2 -quiet))
# --- Два зова, открыл программу сам — прочитаны оба ---
Notepad; LogMark
Toast 'Островок Saar' 'Первый ответ' $id; WaitLog 'claude call from=app n=1' 12 | Out-Null
Toast 'Сайт' 'Второй ответ: страница открывается за секунду' $id; WaitLog 'claude call from=app n=2' 12 | Out-Null
Start-Sleep 14; Shot "305-two-calls"
Tap "open" 3; Shot "306-calls-card"; Tap "collapse" 2
Must "both calls are still there" ("$(LastLog 'claude (call|seen)')" -match 'call from=app n=2')
LogMark; [Ahead]::Bring('Claude'); WaitLog 'claude seen left=0' 8 | Out-Null
Start-Sleep 1; Shot "307-seen"

# --- Программа закрыта крестиком и сидит у часов: «Открыть» возвращает её окно ---
$claude.Refresh(); $claude.CloseMainWindow() | Out-Null; Start-Sleep 1; Say "stand-in hidden: $(-not [M]::Shown('Claude'))"
Notepad; LogMark; Toast 'Сайт' 'Третий ответ' $id; WaitLog 'claude call from=app n=1' 12 | Out-Null
Hover "drop:open"; Tap "drop:open" 4
$name = [Ahead]::Name(); Say "ahead after «Открыть» from the tray: $name"; Must "«Открыть» brings back a hidden Claude" ($name -eq 'claude')
Shot "307b-from-tray"

# --- Окно Claude в островке: закрыл, пока пишет, — позовёт, когда допишет ---
Notepad; LogMark
Tap "claude" 1; Say "own window: $(WaitLog 'mini open=Some\("claude"\)' 8)"
Start-Sleep 9; Shot "308-own-window"
LogMark; Tap "claude" 1; WaitLog 'claude writing on=true' 10 | Out-Null
Shot "309-own-closed"
WaitLog 'claude done on=true' 45 | Out-Null; WaitLog 'claude call from=mini' 5 | Out-Null
Start-Sleep 1; Shot "310-own-answered"
Hover "drop:open"; LogMark; Tap "drop:open" 1; WaitLog 'mini open=Some\("claude"\)' 8 | Out-Null
Start-Sleep 3; Shot "311-own-opened"
# Открыл — страница снова видна и живёт; закрыл тихую — наблюдение кончилось само.
LogMark; Tap "claude" 1; Start-Sleep 18
Must "nothing to wait for in a quiet chat" (-not (WaitLog 'claude (writing|done)' 1 -quiet))
# --- Убрал уведомление в «Центре уведомлений» — зов прочитан, хоть Claude и не открывал ---
if ($stay) {
  # Что уведомления этой программы лежат в «Центре», Saar понимает, когда хоть одно пролежало две минуты (ToastShelf).
  while (((Get-Date) - $first).TotalSeconds -lt 128) { Start-Sleep 1 }
  Notepad; LogMark; Toast 'Сайт' 'Четвёртый ответ' $id; WaitLog 'claude call from=app n=1' 12 | Out-Null
  & $ps5 -NoProfile -ExecutionPolicy Bypass -File .github\toast.ps1 -Aumid $id -Clear 2>&1 | Out-File -Append shots\info.txt
  WaitLog 'claude seen left=0' 8 | Out-Null
}

$log = Get-Content shots\selftest.log -Encoding utf8
$from = [array]::LastIndexOf($log, '--- calls ---')
Say "log: $(($log | Select-Object -Skip $from | Where-Object { $_ -match '^toasts? |claude |mini open' } | Select-Object -Last 60) -join ' | ')"
"alive27=$(-not $p.HasExited)" | Out-File -Append shots\info.txt
Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
$web, $claude | ForEach-Object { Stop-Process -Id $_.Id -Force -ErrorAction SilentlyContinue }
Remove-Item "$([Environment]::GetFolderPath('Programs'))\Claude.lnk" -ErrorAction SilentlyContinue
Remove-Item Env:SAAR_CALLS_TEST -ErrorAction SilentlyContinue
