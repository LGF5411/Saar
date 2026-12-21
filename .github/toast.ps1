# Уведомление «от другой программы» для проверки: Windows PowerShell 5.1 показывает тост от своего имени.
param([string]$Title = 'Saar test', [string]$Text = 'Hello from the island check')
[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] | Out-Null
[Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime] | Out-Null
$xml = New-Object Windows.Data.Xml.Dom.XmlDocument
$xml.LoadXml("<toast><visual><binding template=`"ToastGeneric`"><text>$Title</text><text>$Text</text></binding></visual></toast>")
$toast = New-Object Windows.UI.Notifications.ToastNotification $xml
$aumid = '{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe'
[Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier($aumid).Show($toast)
Start-Sleep 1
# Есть ли тост в «Центре уведомлений» (если Windows их не показывает, читать Saar нечего).
$n = try { @([Windows.UI.Notifications.ToastNotificationManager]::History.GetHistory($aumid)).Count } catch { "error $($_.Exception.HResult)" }
"toast sent: $Title; in history: $n"
