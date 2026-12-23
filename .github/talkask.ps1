# Вопрос с кнопками «Yes» и «No» для проверки диктовки. Буква Y или N нажимает кнопку и без Alt: печатать в такое окно нельзя.
Add-Type -AssemblyName System.Windows.Forms
Add-Type -Namespace Win -Name Con -MemberDefinition '[DllImport("kernel32.dll")] public static extern IntPtr GetConsoleWindow(); [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int how);'
[Win.Con]::ShowWindow([Win.Con]::GetConsoleWindow(), 0) | Out-Null      # чёрное окно консоли на снимках ни к чему
[System.Windows.Forms.MessageBox]::Show('Save changes?', 'Saar talk ask', 'YesNo', 'Question') | Out-Null
