<#
.SYNOPSIS
    Does with the pointer and the keys what a person at the machine would with the files example and Windows' dialogs
    over it, one step after another, and writes what each asking step reads.

.DESCRIPTION
    Run on the signed-in desktop under Windows PowerShell 5.1, which a clean Windows 11 has, since UI Automation's
    managed client is a .NET Framework assembly. Each line of the steps file is one step:

      front PROCESS   brings the first window of the process named PROCESS to the front; the steps after it read it
      press NAME      the left button pressed and released at the middle of the element of that window whose UI
                      Automation name is NAME
      rest MS NAME    the pointer moved to the middle of the element named NAME, left at rest there for MS, and the
                      left button pressed and released
      dialog          waits up to ten seconds for a dialog of the process to stand, brings it to the front and writes
                      its title, or that none stood
      cancel          the left button pressed and released at the middle of the dialog's Cancel, or writes that no
                      dialog stands
      foreground      writes the title of the window Windows holds in front
      gone            waits up to ten seconds for the process's dialog to close, and writes whether it did
      enabled         writes whether Windows lets the process's window take input
      text PREFIX     writes the name of the first element of the window whose name begins with PREFIX
      keys TEXT       keys as System.Windows.Forms.SendKeys writes them: ^a is Ctrl+A, {ENTER} is Enter
      wait MS         a pause
      focus           writes the name, kind and class of the control that holds the keyboard
      file PATH       writes whether a file is at PATH, and its size
      fill N PATH     writes a file of N bytes at PATH
      picture NAME    writes the screen as <take>-NAME.png beside the answers
      clip TEXT       puts TEXT on the clipboard as the whole of it
      clipboard       writes the formats the clipboard holds, in Windows' order, and its text

.PARAMETER Steps
    The file of steps, one to a line.

.PARAMETER Out
    The file the answers are written to, one line for each step that asks.
#>
[CmdletBinding()]
[OutputType([void])]
param(
    [Parameter(Mandatory)]
    [ValidateScript({ Test-Path -LiteralPath $_ -PathType Leaf })]
    [string] $Steps,

    [Parameter(Mandatory)]
    [ValidateNotNullOrEmpty()]
    [string] $Out
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Windows.Forms, System.Drawing
Add-Type -Namespace Pamba -Name Hand -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
[DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(System.IntPtr context);
[DllImport("user32.dll")] public static extern bool SetForegroundWindow(System.IntPtr window);
[DllImport("user32.dll")] public static extern bool IsWindowEnabled(System.IntPtr window);
[DllImport("user32.dll")] public static extern System.IntPtr GetForegroundWindow();
[DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, System.UIntPtr extra);
'@

function Invoke-Click {
    [CmdletBinding()]
    [OutputType([void])]
    param([Parameter(Mandatory)][int] $X, [Parameter(Mandatory)][int] $Y)
    process {
        # In the units of real input, 0 to 65535 across the screen, so that the program sees a pointer that travelled.
        $across = [uint32][Math]::Round($X * 65535 / ($screen.Width - 1))
        $down = [uint32][Math]::Round($Y * 65535 / ($screen.Height - 1))
        [Pamba.Hand]::mouse_event(0x8001, $across, $down, 0, [UIntPtr]::Zero)
        Start-Sleep -Milliseconds 60
        [Pamba.Hand]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
        Start-Sleep -Milliseconds 40
        [Pamba.Hand]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
        Start-Sleep -Milliseconds 40
    }
}

function Find-Element {
    [CmdletBinding()]
    [OutputType([Windows.Automation.AutomationElement])]
    param([Parameter(Mandatory)][ValidateNotNullOrEmpty()][string] $Prefix)
    process {
        if ($null -eq $script:front) { throw 'a step that reads the window needs a front step before it' }
        $all = $script:front.FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition)
        foreach ($element in $all) {
            if ($element.Current.Name.StartsWith($Prefix, [System.StringComparison]::Ordinal)) { return $element }
        }
        throw "nothing in the window has a name that begins with `"$Prefix`""
    }
}

function Find-Dialog {
    [CmdletBinding()]
    [OutputType([Windows.Automation.AutomationElement])]
    param()
    process {
        # Windows' common item dialogs are windows of class #32770, which UI Automation sets beneath the desktop or
        # beneath their owner.
        $condition = [Windows.Automation.AndCondition]::new(
            [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ProcessIdProperty, $script:process.Id),
            [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ClassNameProperty, '#32770'))
        $found = [Windows.Automation.AutomationElement]::RootElement.FindFirst([Windows.Automation.TreeScope]::Children, $condition)
        if ($null -eq $found) { $found = $script:front.FindFirst([Windows.Automation.TreeScope]::Children, $condition) }
        $found
    }
}

if (-not [Pamba.Hand]::SetProcessDpiAwarenessContext([IntPtr] -4)) { [void][Pamba.Hand]::SetProcessDPIAware() }
$screen = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$script:front = $null
$script:process = $null
$take = [System.IO.Path]::Combine([System.IO.Path]::GetDirectoryName($Out), [System.IO.Path]::GetFileNameWithoutExtension($Out))
$answers = [System.Collections.Generic.List[string]]::new()

foreach ($line in Get-Content -LiteralPath $Steps) {
    $step = $line.Trim()
    if ($step.Length -eq 0) { continue }
    $verb, $rest = $step -split '\s+', 2
    switch ($verb) {
        'front' {
            $script:process = Get-Process -Name $rest | Select-Object -First 1
            $window = $script:process.MainWindowHandle
            if ($window -eq [IntPtr]::Zero) { throw "process $rest has no window to bring to the front" }
            [void][Pamba.Hand]::SetForegroundWindow($window)
            $script:front = [Windows.Automation.AutomationElement]::FromHandle($window)
            Start-Sleep -Milliseconds 400
        }
        'press' {
            $bounds = (Find-Element -Prefix $rest).Current.BoundingRectangle
            Invoke-Click -X ([int]($bounds.Left + $bounds.Width / 2)) -Y ([int]($bounds.Top + $bounds.Height / 2))
        }
        'rest' {
            $for, $name = $rest -split '\s+', 2
            $bounds = (Find-Element -Prefix $name).Current.BoundingRectangle
            $x = [int]($bounds.Left + $bounds.Width / 2)
            $y = [int]($bounds.Top + $bounds.Height / 2)
            [Pamba.Hand]::mouse_event(0x8001, [uint32][Math]::Round($x * 65535 / ($screen.Width - 1)), [uint32][Math]::Round($y * 65535 / ($screen.Height - 1)), 0, [UIntPtr]::Zero)
            Start-Sleep -Milliseconds ([int] $for)
            Invoke-Click -X $x -Y $y
        }
        'dialog' {
            $dialog = $null
            foreach ($try in 1..50) {
                $dialog = Find-Dialog
                if ($null -ne $dialog) { break }
                Start-Sleep -Milliseconds 200
            }
            if ($null -eq $dialog) {
                $answers.Add('dialog: none')
            } else {
                [void][Pamba.Hand]::SetForegroundWindow([IntPtr] $dialog.Current.NativeWindowHandle)
                Start-Sleep -Milliseconds 600
                $answers.Add("dialog: `"$($dialog.Current.Name)`"")
            }
        }
        'gone' {
            $standing = $true
            foreach ($try in 1..50) {
                if ($null -eq (Find-Dialog)) { $standing = $false; break }
                Start-Sleep -Milliseconds 200
            }
            Start-Sleep -Milliseconds 600
            $answers.Add("gone: $(-not $standing)")
        }
        'cancel' {
            $dialog = Find-Dialog
            if ($null -eq $dialog) {
                $answers.Add('cancel: no dialog')
                continue
            }
            $named = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::NameProperty, 'Cancel')
            $button = $dialog.FindFirst([Windows.Automation.TreeScope]::Descendants, $named)
            if ($null -eq $button) { throw 'the dialog has no Cancel' }
            $bounds = $button.Current.BoundingRectangle
            Invoke-Click -X ([int]($bounds.Left + $bounds.Width / 2)) -Y ([int]($bounds.Top + $bounds.Height / 2))
        }
        'foreground' {
            $window = [Pamba.Hand]::GetForegroundWindow()
            $answers.Add($(if ($window -eq [IntPtr]::Zero) { 'foreground: none' } else {
                        "foreground: `"$([Windows.Automation.AutomationElement]::FromHandle($window).Current.Name)`"" }))
        }
        'enabled' { $answers.Add("enabled: $([Pamba.Hand]::IsWindowEnabled($script:process.MainWindowHandle))") }
        'text' { $answers.Add("text: `"$((Find-Element -Prefix $rest).Current.Name)`"") }
        'keys' {
            [System.Windows.Forms.SendKeys]::SendWait($rest)
            Start-Sleep -Milliseconds 150
        }
        'wait' { Start-Sleep -Milliseconds ([int] $rest) }
        'focus' {
            $held = [Windows.Automation.AutomationElement]::FocusedElement
            $answers.Add($(if ($null -eq $held) { 'focus: nothing' } else {
                        "focus: `"$($held.Current.Name)`" $($held.Current.ControlType.ProgrammaticName) $($held.Current.ClassName)" }))
        }
        'file' {
            $answers.Add($(if (Test-Path -LiteralPath $rest -PathType Leaf) { "file: $((Get-Item -LiteralPath $rest).Length) bytes" } else { 'file: none' }))
        }
        'fill' {
            $count, $path = $rest -split '\s+', 2
            [System.IO.File]::WriteAllBytes($path, [byte[]]::new([int] $count))
        }
        'picture' {
            $shot = [System.Drawing.Bitmap]::new($screen.Width, $screen.Height)
            try {
                $drawn = [System.Drawing.Graphics]::FromImage($shot)
                try { $drawn.CopyFromScreen($screen.Left, $screen.Top, 0, 0, $shot.Size) } finally { $drawn.Dispose() }
                $shot.Save("$take-$rest.png", [System.Drawing.Imaging.ImageFormat]::Png)
            } finally { $shot.Dispose() }
        }
        'clip' { [System.Windows.Forms.Clipboard]::SetText($rest) }
        'clipboard' {
            $held = [System.Windows.Forms.Clipboard]::GetDataObject()
            $formats = if ($null -eq $held) { @() } else { $held.GetFormats($false) }
            $answers.Add("clipboard: $($formats -join ', ') | `"$([System.Windows.Forms.Clipboard]::GetText())`"")
        }
        default { throw "a step this script does not know: $step" }
    }
}

Set-Content -LiteralPath $Out -Value $answers -Encoding utf8
