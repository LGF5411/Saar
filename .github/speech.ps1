# Живая речь для проверок диктовки (smoke-talk.ps1), вопроса голосом (smoke-ask.ps1) и перевода на слух (smoke-hear.ps1). Записи — ветка speech, играют в виртуальную
# звуковую карту (sound-card.ps1). Подключается из части; Say и Must — оттуда.
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class Snd {
  [DllImport("winmm.dll", CharSet = CharSet.Unicode)] static extern bool PlaySoundW(string file, IntPtr module, uint flags);
  public static bool Play(string file) { return PlaySoundW(file, IntPtr.Zero, 0x20000); }              // до конца записи
  public static bool Start(string file) { return PlaySoundW(file, IntPtr.Zero, 0x20001); }             // и сразу вернуться
  [ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")] class Devices { }
  [Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  interface IDevices { int Skip(); int GetDefault(int flow, int role, out IDevice device); }
  [Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  interface IDevice { int Activate(ref Guid id, int context, IntPtr options, [MarshalAs(UnmanagedType.IUnknown)] out object it); }
  [Guid("5CDF2C82-841E-4546-9722-0CF74078229A"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  interface IVolume { int a(); int b(); int c(); int d(); int e(); int f(); int g(); int h(); int i(); int j(); int k();
    int SetMute([MarshalAs(UnmanagedType.Bool)] bool on, IntPtr context); int GetMute([MarshalAs(UnmanagedType.Bool)] out bool on); }
  static IVolume Mic() {
    IDevice device; ((IDevices)new Devices()).GetDefault(1, 0, out device);
    Guid id = typeof(IVolume).GUID; object it; device.Activate(ref id, 23, IntPtr.Zero, out it); return (IVolume)it;
  }
  [StructLayout(LayoutKind.Sequential, Pack = 2)] struct Wave { public ushort Tag, Channels; public uint Rate, Bytes; public ushort Align, Bits, More; }
  [Guid("1CB9AD4C-DBFA-4C32-B178-C2F568A703B2"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  interface IClient { [PreserveSig] int Initialize(int mode, uint flags, long buffer, long period, ref Wave format, IntPtr session); }
  // Даёт ли Windows слушать микрофон: 0 — да, 80070005 — закрыт для программ.
  public static string Open() {
    IDevice device; ((IDevices)new Devices()).GetDefault(1, 0, out device);
    Guid id = typeof(IClient).GUID; object it; device.Activate(ref id, 23, IntPtr.Zero, out it);
    var w = new Wave { Tag = 3, Channels = 1, Rate = 16000, Bytes = 64000, Align = 4, Bits = 32 };
    return ((IClient)it).Initialize(0, 0x88000000, 10000000, 0, ref w, IntPtr.Zero).ToString("X8");
  }
  public static void Mute(bool on) { Mic().SetMute(on, IntPtr.Zero); }
  public static bool Muted() { bool on; Mic().GetMute(out on); return on; }
}
"@
$speech = "$env:TEMP\saar-speech"; New-Item -ItemType Directory -Force $speech | Out-Null
$said = @{}
# Скачать записи: Speech 'ru-1', 'en-5'. Что в них сказано — $said['ru-1'], сам звук — "$speech\ru-1.wav".
# GitHub порой отвечает «503, слишком много вопросов»: спросить ещё раз, а не проверять диктовку на тишине.
function Speech {
  $again = @{ MaximumRetryCount = 6; RetryIntervalSec = 5 }
  $from = 'https://raw.githubusercontent.com/LGF5411/Saar/speech'
  foreach ($l in $args | ForEach-Object { ($_ -split '-')[0] } | Sort-Object -Unique) {
    foreach ($x in (Invoke-WebRequest "$from/$l/phrases.json" @again).Content | ConvertFrom-Json) { $script:said["$l-$($x.file -replace '.wav')"] = $x.said }
  }
  foreach ($f in $args) { Invoke-WebRequest "$from/$($f -replace '-', '/').wav" @again -OutFile "$speech\$f.wav" }
}
# Сыграть запись до конца. Звуковая карта сборочной машины изредка не отвечает, и записи не слышно (25.12): тогда ещё раз, а не проверять
# диктовку на тишине.
function Play-Wav($name) {
  $secs = ((Get-Item "$speech\$name.wav").Length - 44) / 32000
  for ($i = 0; $i -lt 3; $i++) {
    $clock = [Diagnostics.Stopwatch]::StartNew(); $ok = [Snd]::Play("$speech\$name.wav"); $took = $clock.Elapsed.TotalSeconds
    if ($ok -and $took -gt $secs - 1) { return }
    Say "$name играла $([Math]::Round($took, 1)) с вместо $([Math]::Round($secs, 1)), ещё раз"
  }
}
# Запись 16 кГц, моно, 16 бит — такие же, как в ветке speech.
function Write-Wav($name, [byte[]]$data) {
  $w = New-Object IO.BinaryWriter ([IO.File]::Create("$speech\$name.wav"))
  $w.Write([Text.Encoding]::ASCII.GetBytes('RIFF')); $w.Write([int](36 + $data.Length)); $w.Write([Text.Encoding]::ASCII.GetBytes('WAVEfmt ')); $w.Write([int]16); $w.Write([int16]1); $w.Write([int16]1)
  $w.Write([int]16000); $w.Write([int]32000); $w.Write([int16]2); $w.Write([int16]16); $w.Write([Text.Encoding]::ASCII.GetBytes('data')); $w.Write([int]$data.Length); $w.Write($data); $w.Close()
}
# Говорят без передышки: несколько записей подряд в одной.
function Join-Wav($name, $files) {
  $all = New-Object IO.MemoryStream
  foreach ($f in $files) { $b = [IO.File]::ReadAllBytes("$speech\$f.wav"); $all.Write($b, 44, $b.Length - 44) }
  Write-Wav $name $all.ToArray()
}
# Ровный шум комнаты: слов в нём нет.
function Noise($secs) {
  $rnd = New-Object Random 7; $data = New-Object byte[] (32000 * $secs)
  for ($i = 0; $i -lt $data.Length; $i += 2) { [BitConverter]::GetBytes([int16]$rnd.Next(-300, 300)).CopyTo($data, $i) }
  Write-Wav 'noise' $data
}
# Доля слов, услышанных верно: без знаков, больших букв и «ё».
function Words($t) { @(($t.ToLower() -replace 'ё', 'е' -replace "[^\p{L}\p{N}' ]", ' ') -split '\s+' | Where-Object { $_ }) }
function Right($said, $got) {
  $a = Words $said; $b = Words $got; if (-not $a.Count) { return 0 }
  $row = @(0..$b.Count)
  for ($i = 1; $i -le $a.Count; $i++) {
    $prev = $row[0]; $row[0] = $i
    for ($j = 1; $j -le $b.Count; $j++) { $was = $row[$j]; $row[$j] = [Math]::Min([Math]::Min($row[$j] + 1, $row[$j - 1] + 1), $prev + [int]($a[$i - 1] -ne $b[$j - 1])); $prev = $was }
  }
  return [int](100 * (1 - $row[$b.Count] / $a.Count))
}
# Микрофон для программ — «Параметры → Конфиденциальность → Микрофон». На сборочной Windows он закрыт, и записи в реестре пользователя
# не помогают: открывает только правило для всего ПК (так же делают проверки cubeb в Firefox).
$consent = 'SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone'
$rules = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\AppPrivacy'
function MicState { "open=$([Snd]::Open()) $(("HKLM:\$consent", "HKCU:\$consent", "HKCU:\$consent\NonPackaged" | ForEach-Object { "$($_.Substring(0, 4))=$((Get-ItemProperty $_ -ErrorAction SilentlyContinue).Value)" }) -join ' ') policy=$((Get-ItemProperty $rules -ErrorAction SilentlyContinue).LetAppsAccessMicrophone)" }
# 1 — открыть, 2 — закрыть. Ответ — что понадобилось, чтобы Windows заметила правило.
function MicRule($value) {
  if (-not (Test-Path $rules)) { New-Item $rules -Force | Out-Null }
  Set-ItemProperty $rules -Name LetAppsAccessMicrophone -Type DWord -Value $value
  foreach ($how in 'сразу', 'camsvc', 'Audiosrv') {
    if ($how -ne 'сразу') { Restart-Service $how -Force -ErrorAction SilentlyContinue }
    for ($i = 0; $i -lt 10; $i++) { if (([Snd]::Open() -eq '00000000') -eq ($value -eq 1)) { return $how }; Start-Sleep -Milliseconds 500 }
  }
  return 'не вышло'
}
