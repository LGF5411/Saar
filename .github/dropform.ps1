# Окно-мишень для проверок: принимает файлы («наружу») и само отдаёт файл («внутрь»); что приняло — в %TEMP%\saar-drop.txt.
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$log = "$env:TEMP\saar-drop.txt"
$f = New-Object System.Windows.Forms.Form
$f.FormBorderStyle = 'None'; $f.StartPosition = 'Manual'; $f.TopMost = $true; $f.ShowInTaskbar = $false
$f.Location = New-Object System.Drawing.Point(0, 300); $f.Size = New-Object System.Drawing.Size(120, 330)
$f.BackColor = [System.Drawing.Color]::FromArgb(40, 90, 160); $f.AllowDrop = $true
$p = New-Object System.Windows.Forms.Panel
$p.Location = New-Object System.Drawing.Point(0, 0); $p.Size = New-Object System.Drawing.Size(120, 110)
$p.BackColor = [System.Drawing.Color]::FromArgb(220, 130, 40)
$f.Controls.Add($p)
$f.Add_DragEnter({ param($s, $e) if ($e.Data.GetDataPresent([System.Windows.Forms.DataFormats]::FileDrop)) { $e.Effect = [System.Windows.Forms.DragDropEffects]::Copy } })
$f.Add_DragDrop({ param($s, $e) "dropped: " + ($e.Data.GetData([System.Windows.Forms.DataFormats]::FileDrop) -join ' | ') | Out-File -Append -Encoding utf8 $log })
$p.Add_MouseDown({
  $c = New-Object System.Collections.Specialized.StringCollection
  [void]$c.Add("$env:TEMP\saar-src\inbound.txt")
  $d = New-Object System.Windows.Forms.DataObject; $d.SetFileDropList($c)
  $r = $p.DoDragDrop($d, [System.Windows.Forms.DragDropEffects]::Copy)
  "source result: $r" | Out-File -Append -Encoding utf8 $log
})
$f.Add_Shown({ "form ready" | Out-File -Append -Encoding utf8 $log })
[System.Windows.Forms.Application]::Run($f)
