<#
.SYNOPSIS
    Does with a pointer, a finger, a pen, keys and UI Automation what the presses example takes facts of, one step
    after another, and writes each act into the example's own log with Windows' tick count, so that the two read as
    one timeline.

.DESCRIPTION
    Run on the signed-in desktop under Windows PowerShell 5.1, which a clean Windows 11 has, since UI Automation's
    managed client is a .NET Framework assembly. It is aware of each screen's own scale, so places are in the screen's
    pixels at the scale it shows now. A control is found by UI Automation once and its middle remembered: a step on
    it while the window's thread is stopped clicks the remembered place and asks the window nothing. Keys are sent as
    Windows' keyboard input, which returns at once whatever the window is doing. Each line of the steps file is one
    step:

      front PROCESS      brings the first window of a process, by its name, to the front
      find NAME          remembers the middle of the first element of the front window whose name begins with NAME
      click NAME         the left button pressed and released at NAME's remembered middle
      twice NAME MS      two such clicks, MS milliseconds from the first's release to the second's press
      edge NAME          the left button pressed and released three pixels inside NAME's left edge
      drag NAME          the left button pressed at NAME's middle, moved forty pixels past its right edge and
                         released there
      key KEY            a key pressed and let go: Enter, Space, Tab, Shift, Control, V, Escape, Left, Right, Home,
                         F10 or Seven
      type DIGITS MS     each digit's key pressed and let go, MS milliseconds from one digit to the next by a
                         stopwatch, as a scanner types; one act is written once all are sent, with each
                         digit's tick count
      ahead NAME|KEYS|MS the left button pressed and released at NAME's middle, and from the instant of the release
                         KEYS sent MS milliseconds apart by a stopwatch, each key pressed and let go: digits, letters
                         and spaces, with <Enter> and <Tab> for those keys; one act is written once all are sent, with
                         each key's tick count
      held-in NAME|KEYS|MS
                         the left button pressed at NAME's middle, KEYS sent as ahead sends them while it is held, and
                         the button released
      value NAME         writes what the element whose name begins with NAME holds, by UI Automation's value
      toggled NAME       writes whether that element is on or off by UI Automation's toggle pattern, or that it is no
                         toggle
      selection NAME     writes what UI Automation's text pattern says is selected in that element: each range's text,
                         empty where the range is a caret alone
      shot NAME          a picture of the front window, beside the answers file, named as it is with -NAME.png
      down-and-back      the front window minimised and restored, as a person puts it down and takes it up again
      focus-on NAME      UI Automation stands the keyboard on NAME, pressing nothing
      key-twice KEY MS   KEY pressed and let go twice, MS milliseconds from the first's going down to the second's
                         by a stopwatch; one act is written with both tick counts
      chord KEY1 KEY2    KEY2 pressed and let go while KEY1 is held
      hold KEY MS        a key held MS milliseconds; Windows repeats no injected key, so the hand sends the repeats
                         at Windows' keyboard delay and speed
      tap NAME           a finger down and up at NAME's middle
      pen NAME           a pen down and up at NAME's middle
      invoke NAME        UI Automation's Invoke on NAME
      invoke-apart NAME  UI Automation's Invoke on NAME from a runspace of its own, without waiting for it to return;
                         the runspace writes its return into the log
      settle             waits for every invoke-apart to return, and writes any that failed
      focus              writes the name, kind and class of the control that holds the keyboard
      click-time MS      sets the double-click time as the person's own setting is set, and writes it read back
      double-time        writes the double-click time as the person's setting holds it
      load SECONDS       starts Use-Processor.ps1 beside this script for that long, and writes how many workers it
                         started once they have
      loaded             writes how many of the load's workers are counting now
      unload             waits for the load to end, and writes whether it ended and how many workers are left
      paste TEXT         puts TEXT on the clipboard, for a chord of Control and V to paste
      cover              shows a window of the hand's own over the whole screen, in front of every other
      uncover            closes that window
      count PROCESS      writes how many processes of that name stand, so that a take shows that no other program
                         of the example's name was the window its steps worked
      mark TEXT          writes TEXT
      taken              writes each step the program wrote since the last mark, with the numbers of its drawings
                         left out, so that two runs read alike
      wait MS            a pause

.PARAMETER Steps
    The file of steps, one to a line.

.PARAMETER Log
    The example's log, to which each act is appended.

.PARAMETER Out
    The file the answers are written to: each focus, each mark, and each act that failed.
#>
[CmdletBinding()]
[OutputType([void])]
param(
    [Parameter(Mandatory)]
    [ValidateScript({ Test-Path -LiteralPath $_ -PathType Leaf })]
    [string] $Steps,

    [Parameter(Mandatory)]
    [ValidateNotNullOrEmpty()]
    [string] $Log,

    [Parameter(Mandatory)]
    [ValidateNotNullOrEmpty()]
    [string] $Out
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Windows.Forms, System.Drawing
Add-Type -Namespace Pamba -Name Facts -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(System.IntPtr context);
[DllImport("user32.dll")] public static extern bool SetForegroundWindow(System.IntPtr window);
[DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, System.UIntPtr extra);
[DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, System.UIntPtr extra);
[DllImport("user32.dll")] public static extern uint MapVirtualKey(uint code, uint kind);
[DllImport("user32.dll")] public static extern uint GetDoubleClickTime();
[DllImport("user32.dll", SetLastError = true)] public static extern bool SystemParametersInfo(uint action, uint value, System.IntPtr data, uint flags);
[DllImport("kernel32.dll")] public static extern ulong GetTickCount64();
[DllImport("user32.dll")] public static extern bool ShowWindow(System.IntPtr window, int how);

[StructLayout(LayoutKind.Sequential)] public struct Point { public int X; public int Y; }
[StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left; public int Top; public int Right; public int Bottom; }
[StructLayout(LayoutKind.Sequential)] public struct PointerInfo {
    public uint Kind; public uint Id; public uint Frame; public uint Flags;
    public System.IntPtr Device; public System.IntPtr Target;
    public Point Pixel; public Point Himetric; public Point PixelRaw; public Point HimetricRaw;
    public uint Time; public uint History; public int Input; public uint Keys; public ulong Performance; public int Button;
}
[StructLayout(LayoutKind.Sequential)] public struct TouchInfo {
    public PointerInfo Pointer; public uint TouchFlags; public uint TouchMask;
    public Rect Contact; public Rect ContactRaw; public uint Orientation; public uint Pressure;
}
[StructLayout(LayoutKind.Sequential)] public struct PenInfo {
    public PointerInfo Pointer; public uint PenFlags; public uint PenMask;
    public uint Pressure; public uint Rotation; public int TiltX; public int TiltY;
}
// POINTER_TYPE_INFO: the kind, then the larger of a touch's and a pen's information.
[StructLayout(LayoutKind.Sequential, Size = 152)] public struct PenTypeInfo { public uint Kind; public PenInfo Pen; }
[DllImport("user32.dll", SetLastError = true)] public static extern bool InitializeTouchInjection(uint most, uint mode);
[DllImport("user32.dll", SetLastError = true)] public static extern bool InjectTouchInput(uint count, [In] TouchInfo[] contacts);
[DllImport("user32.dll", SetLastError = true)] public static extern System.IntPtr CreateSyntheticPointerDevice(uint kind, uint most, uint feedback);
[DllImport("user32.dll", SetLastError = true)] public static extern bool InjectSyntheticPointerInput(System.IntPtr device, [In] PenTypeInfo[] input, uint count);

public static bool Finger(int x, int y, uint flags) {
    TouchInfo[] contact = new TouchInfo[1];
    contact[0].Pointer.Kind = 2;
    contact[0].Pointer.Flags = flags;
    contact[0].Pointer.Pixel.X = x;
    contact[0].Pointer.Pixel.Y = y;
    contact[0].TouchMask = 0x7;
    contact[0].Orientation = 90;
    contact[0].Pressure = 32000;
    contact[0].Contact.Left = x - 2; contact[0].Contact.Right = x + 2;
    contact[0].Contact.Top = y - 2; contact[0].Contact.Bottom = y + 2;
    return InjectTouchInput(1, contact);
}

public static bool Pen(System.IntPtr device, int x, int y, uint flags) {
    PenTypeInfo[] input = new PenTypeInfo[1];
    input[0].Kind = 3;
    input[0].Pen.Pointer.Kind = 3;
    input[0].Pen.Pointer.Flags = flags;
    input[0].Pen.Pointer.Pixel.X = x;
    input[0].Pen.Pointer.Pixel.Y = y;
    input[0].Pen.PenMask = 0x1;
    input[0].Pen.Pressure = 512;
    return InjectSyntheticPointerInput(device, input, 1);
}
'@

# Aware of each screen's own scale (-4 is that awareness, version 2), so that UI Automation's places, the screen's
# size and the pointer's moves are in one set of pixels.
[void][Pamba.Facts]::SetProcessDpiAwarenessContext([IntPtr] -4)
$screen = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$keyNames = @{ Enter = 0x0D; Space = 0x20; Tab = 0x09; Shift = 0x10; Control = 0x11; V = 0x56; Escape = 0x1B; Left = 0x25; Right = 0x27; Home = 0x24; F10 = 0x79; Seven = 0x37 }
$script:log = $Log
$answers = [System.Collections.Generic.List[string]]::new()
$places = @{}
$script:front = $null
$script:fingers = $false
$script:pen = [IntPtr]::Zero
# Each invoke-apart not yet settled: its shell, its handle and the name it invoked.
$script:apart = [System.Collections.Generic.List[object]]::new()
$script:load = $null
$script:loadIds = @()
# How many lines the log held at the last mark.
$script:marked = 0

function Write-Act {
    [CmdletBinding()]
    [OutputType([void])]
    param([Parameter(Mandatory)][string] $Text)
    process {
        # Opened for appending alone, so that Windows puts each write at the end the program's own writes have
        # reached: Add-Content writes at the end it saw on opening and can overwrite a line the program wrote since.
        $bytes = [System.Text.UTF8Encoding]::new($false).GetBytes(
            "hand tick=$([Pamba.Facts]::GetTickCount64()) $Text`n")
        $stream = [System.IO.FileStream]::new($script:log, [System.IO.FileMode]::Append,
            [System.Security.AccessControl.FileSystemRights]::AppendData, [System.IO.FileShare]::ReadWrite, 4096,
            [System.IO.FileOptions]::None)
        try {
            $stream.Write($bytes, 0, $bytes.Length)
        } finally {
            $stream.Dispose()
        }
    }
}

function Get-CountingWorker {
    [CmdletBinding()]
    [OutputType([int])]
    param()
    process {
        # A worker that has ended is no longer a process: its absence is the answer, not a fault.
        @($script:loadIds | Where-Object { Get-Process -Id $_ -ErrorAction Ignore }).Count
    }
}

function Move-Pointer {
    [CmdletBinding()]
    [OutputType([void])]
    param([Parameter(Mandatory)][int] $X, [Parameter(Mandatory)][int] $Y)
    process {
        $across = [uint32][Math]::Round($X * 65535 / ($screen.Width - 1))
        $down = [uint32][Math]::Round($Y * 65535 / ($screen.Height - 1))
        [Pamba.Facts]::mouse_event(0x8001, $across, $down, 0, [UIntPtr]::Zero)
        Start-Sleep -Milliseconds 30
    }
}

function Send-Click {
    [CmdletBinding()]
    [OutputType([void])]
    param([Parameter(Mandatory)][string] $Name, [switch] $Edge)
    process {
        $at = Get-Place -Name $Name
        $x = if ($Edge) { $at.Left + 3 } else { $at.X }
        Move-Pointer -X $x -Y $at.Y
        Write-Act -Text "left button down on $Name$(if ($Edge) { ' at its edge' })"
        [Pamba.Facts]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
        Start-Sleep -Milliseconds 40
        [Pamba.Facts]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
        Write-Act -Text "left button up on $Name"
    }
}

function Send-Drag {
    [CmdletBinding()]
    [OutputType([void])]
    param([Parameter(Mandatory)][string] $Name)
    process {
        $at = Get-Place -Name $Name
        Move-Pointer -X $at.X -Y $at.Y
        Write-Act -Text "left button down on $Name"
        [Pamba.Facts]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
        # In steps, as a hand moves, so that the control hears the pointer leave it while held.
        foreach ($step in 1..4) {
            Move-Pointer -X ([int]($at.X + ($at.Right + 40 - $at.X) * $step / 4)) -Y $at.Y
        }
        [Pamba.Facts]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
        Write-Act -Text "left button up past $Name"
    }
}

function Find-Place {
    [CmdletBinding()]
    [OutputType([void])]
    param([Parameter(Mandatory)][string] $Name)
    process {
        if ($null -eq $script:front) { throw "a front step must come before the step that finds $Name" }
        $all = $script:front.FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition)
        foreach ($element in $all) {
            if ($element.Current.Name.StartsWith($Name, [System.StringComparison]::Ordinal)) {
                $bounds = $element.Current.BoundingRectangle
                $places[$Name] = [pscustomobject]@{
                    X       = [int]($bounds.Left + $bounds.Width / 2)
                    Y       = [int]($bounds.Top + $bounds.Height / 2)
                    Left    = [int] $bounds.Left
                    Right   = [int] $bounds.Right
                    Element = $element
                }
                return
            }
        }
        throw "nothing in the front window has a name that begins with `"$Name`""
    }
}

function Get-Place {
    [CmdletBinding()]
    [OutputType([pscustomobject])]
    param([Parameter(Mandatory)][string] $Name)
    process {
        if (-not $places.ContainsKey($Name)) { Find-Place -Name $Name }
        $places[$Name]
    }
}

function Send-Key {
    [CmdletBinding()]
    [OutputType([void])]
    param([Parameter(Mandatory)][string] $Key, [Parameter(Mandatory)][bool] $Down)
    process {
        if (-not $keyNames.ContainsKey($Key)) { throw "a key this script does not know: $Key" }
        $code = [byte] $keyNames[$Key]
        $scan = [byte] [Pamba.Facts]::MapVirtualKey($code, 0)
        $flags = if ($Down) { 0 } else { 2 }
        [Pamba.Facts]::keybd_event($code, $scan, $flags, [UIntPtr]::Zero)
        Write-Act -Text "$Key $(if ($Down) { 'down' } else { 'up' })"
    }
}

function Send-KeySequence {
    [CmdletBinding()]
    [OutputType([string])]
    param([Parameter(Mandatory)][string] $Keys, [Parameter(Mandatory)][int] $Gap)
    process {
        $codes = [regex]::Matches($Keys, '<(Enter|Tab)>|[0-9A-Za-z ]') | ForEach-Object {
            switch ($_.Value) {
                '<Enter>' { 0x0D }
                '<Tab>' { 0x09 }
                default { [int][char] $_.ToUpperInvariant() }
            }
        }
        # Spaced by a stopwatch from one start: Start-Sleep keeps to Windows' timer.
        $clock = [System.Diagnostics.Stopwatch]::StartNew()
        $ticks = [System.Collections.Generic.List[string]]::new()
        $at = 0
        foreach ($code in $codes) {
            while ($clock.Elapsed.TotalMilliseconds -lt $at) { }
            $scan = [byte] [Pamba.Facts]::MapVirtualKey([uint32] $code, 0)
            [Pamba.Facts]::keybd_event([byte] $code, $scan, 0, [UIntPtr]::Zero)
            [Pamba.Facts]::keybd_event([byte] $code, $scan, 2, [UIntPtr]::Zero)
            $ticks.Add("0x$('{0:X2}' -f $code)@$([Pamba.Facts]::GetTickCount64())")
            $at += $Gap
        }
        $ticks -join ' '
    }
}

function Get-Focus {
    [CmdletBinding()]
    [OutputType([string])]
    param()
    process {
        $held = [Windows.Automation.AutomationElement]::FocusedElement
        if ($null -eq $held) { return 'focus: nothing' }
        $now = $held.Current
        "focus: `"$($now.Name)`" $($now.ControlType.ProgrammaticName) $($now.ClassName)"
    }
}

foreach ($line in Get-Content -LiteralPath $Steps) {
    $step = $line.Trim()
    if ($step.Length -eq 0) { continue }
    $verb, $rest = $step -split '\s+', 2
    try {
        switch ($verb) {
            'front' {
                $process = Get-Process -Name $rest | Select-Object -First 1
                $window = $process.MainWindowHandle
                if ($window -eq [IntPtr]::Zero) { throw "process $rest has no window to bring to the front" }
                [void][Pamba.Facts]::SetForegroundWindow($window)
                $script:front = [Windows.Automation.AutomationElement]::FromHandle($window)
                Start-Sleep -Milliseconds 400
            }
            'find' { Find-Place -Name $rest }
            'click' { Send-Click -Name $rest }
            'edge' { Send-Click -Name $rest -Edge }
            'drag' { Send-Drag -Name $rest }
            'twice' {
                $name, $gap = $rest -split '\s+(?=\d+$)'
                Send-Click -Name $name
                Start-Sleep -Milliseconds ([int] $gap)
                Send-Click -Name $name
            }
            'key' {
                Send-Key -Key $rest -Down $true
                Start-Sleep -Milliseconds 30
                Send-Key -Key $rest -Down $false
            }
            'type' {
                $digits, $gap = $rest -split '\s+'
                if ($digits -notmatch '^[0-9]+$') { throw "type sends digits alone: $digits" }
                # Start-Sleep keeps to Windows' timer, a sixty-fourth of a second, so the digits are
                # spaced by a stopwatch from one start, and written once they are all sent.
                $clock = [System.Diagnostics.Stopwatch]::StartNew()
                $ticks = [System.Collections.Generic.List[string]]::new()
                $at = 0
                foreach ($digit in $digits.ToCharArray()) {
                    while ($clock.Elapsed.TotalMilliseconds -lt $at) { }
                    $code = [byte] [char] $digit
                    $scan = [byte] [Pamba.Facts]::MapVirtualKey($code, 0)
                    [Pamba.Facts]::keybd_event($code, $scan, 0, [UIntPtr]::Zero)
                    [Pamba.Facts]::keybd_event($code, $scan, 2, [UIntPtr]::Zero)
                    $ticks.Add("$digit@$([Pamba.Facts]::GetTickCount64())")
                    $at += [int] $gap
                }
                Write-Act -Text "typed $digits $gap ms apart: $($ticks -join ' ')"
            }
            'ahead' {
                $name, $keys, $gap = $rest -split '\|'
                $at = Get-Place -Name $name
                Move-Pointer -X $at.X -Y $at.Y
                Write-Act -Text "left button down on $name"
                [Pamba.Facts]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
                Start-Sleep -Milliseconds 40
                [Pamba.Facts]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
                $released = [Pamba.Facts]::GetTickCount64()
                $sent = Send-KeySequence -Keys $keys -Gap ([int] $gap)
                Write-Act -Text "left button up on $name at $released, then sent $keys $gap ms apart: $sent"
            }
            'held-in' {
                $name, $keys, $gap = $rest -split '\|'
                $at = Get-Place -Name $name
                Move-Pointer -X $at.X -Y $at.Y
                [Pamba.Facts]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
                $pressed = [Pamba.Facts]::GetTickCount64()
                $sent = Send-KeySequence -Keys $keys -Gap ([int] $gap)
                [Pamba.Facts]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
                Write-Act -Text "left button down on $name at $pressed, $keys sent $gap ms apart while it was held: $sent; released"
            }
            'value' {
                Find-Place -Name $rest
                $element = $places[$rest].Element
                $value = $element.GetCurrentPattern([Windows.Automation.ValuePattern]::Pattern).Current.Value
                $answer = "value: `"$rest`" holds `"$value`""
                Write-Act -Text $answer
                $answers.Add($answer)
            }
            'toggled' {
                Find-Place -Name $rest
                $element = $places[$rest].Element
                $toggle = $null
                $answer = if ($element.TryGetCurrentPattern([Windows.Automation.TogglePattern]::Pattern, [ref] $toggle)) {
                    "toggled: `"$rest`" is $($toggle.Current.ToggleState)"
                } else {
                    "toggled: `"$rest`" is no toggle"
                }
                Write-Act -Text $answer
                $answers.Add($answer)
            }
            'selection' {
                Find-Place -Name $rest
                $element = $places[$rest].Element
                $ranges = $element.GetCurrentPattern([Windows.Automation.TextPattern]::Pattern).GetSelection()
                $texts = foreach ($range in $ranges) { "`"$($range.GetText(-1))`"" }
                $answer = "selection: `"$rest`" has $($ranges.Count) range(s): $($texts -join ', ')"
                Write-Act -Text $answer
                $answers.Add($answer)
            }
            'shot' {
                $bounds = $script:front.Current.BoundingRectangle
                $picture = [System.Drawing.Bitmap]::new([int] $bounds.Width, [int] $bounds.Height)
                $canvas = [System.Drawing.Graphics]::FromImage($picture)
                try {
                    $canvas.CopyFromScreen([int] $bounds.Left, [int] $bounds.Top, 0, 0, $picture.Size)
                    $taken = [System.IO.Path]::GetFileNameWithoutExtension($Out)
                    $path = Join-Path (Split-Path -Parent $Out) "$taken-$rest.png"
                    $picture.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
                } finally {
                    $canvas.Dispose()
                    $picture.Dispose()
                }
                Write-Act -Text "shot $rest"
            }
            'down-and-back' {
                $window = [IntPtr] $script:front.Current.NativeWindowHandle
                [void][Pamba.Facts]::ShowWindow($window, 6)
                Write-Act -Text 'window put down'
                Start-Sleep -Milliseconds 600
                [void][Pamba.Facts]::ShowWindow($window, 9)
                [void][Pamba.Facts]::SetForegroundWindow($window)
                Write-Act -Text 'window taken up again'
            }
            'focus-on' {
                $at = Get-Place -Name $rest
                $at.Element.SetFocus()
                Write-Act -Text "keyboard stood on $rest"
            }
            'key-twice' {
                $key, $gap = $rest -split '\s+'
                if (-not $keyNames.ContainsKey($key)) { throw "a key this script does not know: $key" }
                $code = [byte] $keyNames[$key]
                $scan = [byte] [Pamba.Facts]::MapVirtualKey($code, 0)
                $clock = [System.Diagnostics.Stopwatch]::StartNew()
                [Pamba.Facts]::keybd_event($code, $scan, 0, [UIntPtr]::Zero)
                $first = [Pamba.Facts]::GetTickCount64()
                Start-Sleep -Milliseconds 30
                [Pamba.Facts]::keybd_event($code, $scan, 2, [UIntPtr]::Zero)
                while ($clock.Elapsed.TotalMilliseconds -lt [int] $gap) { }
                [Pamba.Facts]::keybd_event($code, $scan, 0, [UIntPtr]::Zero)
                $second = [Pamba.Facts]::GetTickCount64()
                Start-Sleep -Milliseconds 30
                [Pamba.Facts]::keybd_event($code, $scan, 2, [UIntPtr]::Zero)
                Write-Act -Text "$key twice, $gap ms apart: down at $first and $second"
            }
            'chord' {
                $held, $pressed = $rest -split '\s+'
                Send-Key -Key $held -Down $true
                Send-Key -Key $pressed -Down $true
                Start-Sleep -Milliseconds 30
                Send-Key -Key $pressed -Down $false
                Send-Key -Key $held -Down $false
            }
            'hold' {
                $key, $length = $rest -split '\s+'
                # KeyboardDelay 0 to 3 is a quarter of a second to one second; KeyboardSpeed 0 to 31 is about 2.5 to
                # 30 repeats a second.
                $delay = 250 * ([System.Windows.Forms.SystemInformation]::KeyboardDelay + 1)
                $rate = 2.5 + [System.Windows.Forms.SystemInformation]::KeyboardSpeed * 27.5 / 31
                $every = [int](1000 / $rate)
                Write-Act -Text "hold $key for $length ms: repeats after $delay ms, every $every ms"
                $started = [Pamba.Facts]::GetTickCount64()
                Send-Key -Key $key -Down $true
                Start-Sleep -Milliseconds $delay
                while (([Pamba.Facts]::GetTickCount64() - $started) -lt [int] $length) {
                    Send-Key -Key $key -Down $true
                    Start-Sleep -Milliseconds $every
                }
                Send-Key -Key $key -Down $false
            }
            'tap' {
                $at = Get-Place -Name $rest
                if (-not $script:fingers) {
                    if (-not [Pamba.Facts]::InitializeTouchInjection(1, 1)) { throw 'Windows refused to let a finger be injected' }
                    $script:fingers = $true
                }
                Write-Act -Text "finger down on $rest"
                if (-not [Pamba.Facts]::Finger($at.X, $at.Y, 0x10006)) { throw "the finger did not go down on $rest" }
                Start-Sleep -Milliseconds 60
                if (-not [Pamba.Facts]::Finger($at.X, $at.Y, 0x40000)) { throw "the finger did not come up on $rest" }
                Write-Act -Text "finger up on $rest"
            }
            'pen' {
                $at = Get-Place -Name $rest
                if ($script:pen -eq [IntPtr]::Zero) {
                    $script:pen = [Pamba.Facts]::CreateSyntheticPointerDevice(3, 1, 1)
                    if ($script:pen -eq [IntPtr]::Zero) { throw "Windows refused a pen: $([Runtime.InteropServices.Marshal]::GetLastWin32Error())" }
                }
                # In range above the place, down, up, and out of range again.
                foreach ($flags in 0x20002, 0x10006, 0x40002, 0x20000) {
                    if (-not [Pamba.Facts]::Pen($script:pen, $at.X, $at.Y, [uint32] $flags)) {
                        throw "the pen's input 0x$('{0:X}' -f $flags) was refused: $([Runtime.InteropServices.Marshal]::GetLastWin32Error())"
                    }
                    Write-Act -Text "pen 0x$('{0:X}' -f $flags) on $rest"
                    Start-Sleep -Milliseconds 40
                }
            }
            'invoke' {
                $at = Get-Place -Name $rest
                Write-Act -Text "invoke $rest"
                $at.Element.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
                Write-Act -Text "invoked $rest"
            }
            'invoke-apart' {
                $at = Get-Place -Name $rest
                $shell = [PowerShell]::Create()
                [void] $shell.AddScript({
                        param($Element, $Name, $Log)
                        $Element.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
                        $bytes = [System.Text.UTF8Encoding]::new($false).GetBytes(
                            "hand tick=$([Pamba.Facts]::GetTickCount64()) invoked apart $Name`n")
                        $stream = [System.IO.FileStream]::new($Log, [System.IO.FileMode]::Append,
                            [System.Security.AccessControl.FileSystemRights]::AppendData, [System.IO.FileShare]::ReadWrite,
                            4096, [System.IO.FileOptions]::None)
                        try { $stream.Write($bytes, 0, $bytes.Length) } finally { $stream.Dispose() }
                    }).AddArgument($at.Element).AddArgument($rest).AddArgument($script:log)
                Write-Act -Text "invoke apart $rest"
                $script:apart.Add([pscustomobject]@{ Shell = $shell; Handle = $shell.BeginInvoke(); Name = $rest })
            }
            'settle' {
                foreach ($asked in $script:apart) {
                    try {
                        [void] $asked.Shell.EndInvoke($asked.Handle)
                        if ($asked.Shell.HadErrors) {
                            $failed = "invoke apart $($asked.Name) failed: $($asked.Shell.Streams.Error -join '; ')"
                            $answers.Add($failed)
                            Write-Act -Text $failed
                        }
                    } finally {
                        $asked.Shell.Dispose()
                    }
                }
                $script:apart.Clear()
                Write-Act -Text 'settled'
            }
            'focus' {
                $held = Get-Focus
                $answers.Add($held)
                Write-Act -Text $held
            }
            'click-time' {
                # SPI_SETDOUBLECLICKTIME, written to the person's profile and announced, as the mouse settings write it.
                if (-not [Pamba.Facts]::SystemParametersInfo(0x0020, [uint32] $rest, [IntPtr]::Zero, 3)) {
                    throw "Windows refused the double-click time $rest"
                }
                $read = "double-click time set $rest, read back $([Pamba.Facts]::GetDoubleClickTime())"
                $answers.Add($read)
                Write-Act -Text $read
            }
            'double-time' {
                $read = "double-click time $([Pamba.Facts]::GetDoubleClickTime())"
                $answers.Add($read)
                Write-Act -Text $read
            }
            'load' {
                $script = Join-Path $PSScriptRoot 'Use-Processor.ps1'
                $idFile = Join-Path ([System.IO.Path]::GetTempPath()) "presses-load-$PID.txt"
                # An earlier run's file is the only one there can be, and its absence is no fault.
                Remove-Item -LiteralPath $idFile -ErrorAction Ignore
                $script:load = Start-Process -FilePath powershell -WindowStyle Hidden -PassThru -ArgumentList '-NoProfile',
                    '-ExecutionPolicy', 'Bypass', '-File', $script, '-Seconds', $rest, '-PidFile', $idFile
                # Use-Processor.ps1 starts one worker for each logical processor and writes their ids once all have
                # started; reading until all are there keeps a half-written file from being counted.
                $script:loadIds = @()
                $until = [DateTime]::UtcNow.AddSeconds(15)
                while ($script:loadIds.Count -lt [Environment]::ProcessorCount -and [DateTime]::UtcNow -lt $until) {
                    Start-Sleep -Milliseconds 100
                    if (Test-Path -LiteralPath $idFile) {
                        $script:loadIds = @(Get-Content -LiteralPath $idFile | Where-Object { $_ } | ForEach-Object { [int] $_ })
                    }
                }
                Write-Act -Text "processors loaded by $($script:loadIds.Count) workers for $rest s"
            }
            'loaded' {
                $read = "load: $(Get-CountingWorker) of $($script:loadIds.Count) workers counting"
                $answers.Add($read)
                Write-Act -Text $read
            }
            'unload' {
                if ($null -eq $script:load) { throw 'no load was started' }
                $read = "load ended $($script:load.WaitForExit(60000)), workers left $(Get-CountingWorker)"
                $script:load = $null
                $answers.Add($read)
                Write-Act -Text $read
            }
            'mark' {
                $answers.Add("mark: $rest")
                Write-Act -Text "mark: $rest"
                $script:marked = @(Get-Content -LiteralPath $script:log -Encoding UTF8).Count
            }
            'taken' {
                $since = @(Get-Content -LiteralPath $script:log -Encoding UTF8) | Select-Object -Skip $script:marked
                foreach ($line in $since) {
                    if ($line -match ' step: (.*)$') {
                        $answers.Add("taken: $($Matches[1] -replace ', carried drawing \d+, now drawing \d+', '')")
                    }
                }
            }
            'count' {
                # Get-Process errs where no process of the name stands, and that is the answer none.
                $standing = "standing $rest`: $(@(Get-Process -Name $rest -ErrorAction Ignore).Count)"
                $answers.Add($standing)
                Write-Act -Text $standing
            }
            'paste' {
                [System.Windows.Forms.Clipboard]::SetText($rest)
                Write-Act -Text "clipboard holds $rest"
            }
            'cover' {
                $script:cover = [System.Windows.Forms.Form]::new()
                $script:cover.Text = 'Cover'
                $script:cover.StartPosition = [System.Windows.Forms.FormStartPosition]::Manual
                $script:cover.Bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
                $script:cover.TopMost = $true
                $script:cover.Show()
                Write-Act -Text "covered by a window over $($script:cover.Bounds)"
            }
            'uncover' {
                $script:cover.Close()
                $script:cover.Dispose()
                Write-Act -Text 'uncovered'
            }
            'wait' { Start-Sleep -Milliseconds ([int] $rest) }
            default { throw "a step this script does not know: $step" }
        }
    }
    catch [System.Management.Automation.RuntimeException] {
        $answers.Add("failed: $step - $($_.Exception.Message)")
        Write-Act -Text "failed: $step - $($_.Exception.Message)"
    }
}

if ($null -ne $script:load) {
    $read = "load ended $($script:load.WaitForExit(60000)), workers left $(Get-CountingWorker)"
    $answers.Add($read)
    Write-Act -Text $read
}
Set-Content -LiteralPath $Out -Value $answers -Encoding utf8
