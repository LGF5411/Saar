# Виртуальная звуковая карта для проверки звука: у машин GitHub своей нет, без неё громкость программ не проверить.
# VB-CABLE — только с официального сайта автора (vb-audio.com), SHA-256 закреплён; ставится на одноразовую машину проверки,
# в Saar и к Андрию не попадает. Задание, которое её ставит, не имеет права писать в репозиторий и ничего не собирает для выпуска.
param([string]$Pack = '43', [string]$Sha256 = '66fd0a4d9f4896ff41632b7e3d53892c085c4561f53e8ae8d0f0bc10eedd1cdd')
$ErrorActionPreference = 'Stop'
$dir = Join-Path $env:TEMP "vbcable$Pack"; New-Item -ItemType Directory -Force $dir | Out-Null
$zip = "$dir.zip"
Invoke-WebRequest "https://download.vb-audio.com/Download_CABLE/VBCABLE_Driver_Pack$Pack.zip" -OutFile $zip -MaximumRetryCount 6 -RetryIntervalSec 5
$hash = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
"VB-CABLE Pack$Pack $((Get-Item $zip).Length) байт sha256:$hash"
if ($hash -ne $Sha256) { throw "SHA-256 не совпал с закреплённым: $hash" }
Expand-Archive $zip $dir -Force
$setup = Join-Path $dir 'VBCABLE_Setup_x64.exe'
$sig = Get-AuthenticodeSignature $setup
"подпись установщика: $($sig.Status) $($sig.SignerCertificate.Subject)"
if ($sig.Status -ne 'Valid' -or $sig.SignerCertificate.Subject -notmatch 'Vincent Burel|VB-Audio') { throw 'нет действительной подписи автора' }
# Издателю драйвера доверяем заранее — иначе Windows спросит в окне, а нажать некому.
$store = New-Object System.Security.Cryptography.X509Certificates.X509Store 'TrustedPublisher', 'LocalMachine'
$store.Open('ReadWrite')
Get-ChildItem $dir -Recurse -Include *.cat, *.sys | ForEach-Object { $s = Get-AuthenticodeSignature $_.FullName; "$($_.Name): $($s.Status) $($s.SignerCertificate.Subject)"; if ($s.SignerCertificate) { $store.Add($s.SignerCertificate) } }
$store.Close()
$p = Start-Process $setup -ArgumentList '-i', '-h' -PassThru -WorkingDirectory $dir
if (-not $p.WaitForExit(90000)) { $p.Kill(); 'установщик не закончил за 90 с' } else { "установщик: $($p.ExitCode)" }
Set-Service audiosrv -StartupType Automatic
Start-Service AudioEndpointBuilder, audiosrv
Start-Sleep 4
Get-Service AudioEndpointBuilder, audiosrv | ForEach-Object { "$($_.Name) $($_.Status)" }
Get-PnpDevice -Class MEDIA, AudioEndpoint -ErrorAction SilentlyContinue | ForEach-Object { "$($_.Class) $($_.Status) $($_.FriendlyName)" }
