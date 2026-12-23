# Окно с одним полем для проверки диктовки: всё, что в нём напечатано, сразу лежит и в файле $Out.
param([string]$Out)
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -Namespace Win -Name Con -MemberDefinition '[DllImport("kernel32.dll")] public static extern IntPtr GetConsoleWindow(); [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int how);'
[Win.Con]::ShowWindow([Win.Con]::GetConsoleWindow(), 0) | Out-Null      # чёрное окно консоли на снимках ни к чему
$form = New-Object System.Windows.Forms.Form
$form.Text = 'Saar talk test'; $form.StartPosition = 'Manual'
$form.Location = New-Object System.Drawing.Point 80, 400; $form.Size = New-Object System.Drawing.Size 864, 320
$field = New-Object System.Windows.Forms.TextBox
$field.Multiline = $true; $field.Dock = 'Fill'; $field.Font = New-Object System.Drawing.Font 'Segoe UI', 13
$field.Add_TextChanged({ [IO.File]::WriteAllText($Out, $field.Text) })
$form.Controls.Add($field)
# Первый вызов обработчика медленный — пусть будет сейчас. После него поле, получив фокус, выделило бы весь текст: Select это отменяет.
$form.Add_Shown({ $field.Text = ' '; $field.Text = ''; $field.Select(0, 0); $form.Activate(); $field.Focus() })
[System.Windows.Forms.Application]::Run($form)
