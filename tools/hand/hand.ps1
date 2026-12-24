<#
.SYNOPSIS
    Does with the pointer and the keys what a person at the machine would, one step after another, writes what a step
    asks for, and stops at the first thing she should have seen and did not.

.DESCRIPTION
    Run on the signed-in desktop: a session with no desktop has no pointer. It runs under Windows PowerShell 5.1,
    which a clean Windows 11 has, since UI Automation's managed client is a .NET Framework assembly. Places are in
    the screen's own pixels. One hand has the desktop at a time, since two would take each other's keys: a second
    waits for the first to end. A step that types stops the hand where another program's window is in front. Each line
    of the steps file is one step:

      # WORDS             nothing: what a reader of the steps is told
      program NAME ARGS   starts NAME.exe of the folder PROGRAMS, brings its window to the front, and ends it after the
                          last step
      front PROCESS       brings the first window of a process, by its number or its name, to the front, so that the
                          steps after it fall on it
      move X Y            the pointer to a place
      click X Y           the left button pressed and released there
      with KEY NAME       as ON, with KEY held down: ctrl or shift
      twice NAME          as ON, twice, as a double click
      on NAME             the same at the middle of the first element of the front window whose UI Automation name
                          is NAME, else the first whose name begins with NAME, so that steps hold at any scale
      at PX PY            the same at a place in hundredths of the front window's width and height, from its top left
      double X Y          twice, as a double click
      drag X1 Y1 X2 Y2    the left button down at the first place, across in twenty moves, up at the second
      linger MS NAME      the left button down where ON would press, held there so long without a move, and let go:
                          a hand that rests on a thing while the window changes under it
      across NAME         the same from just inside the left edge of the element ON finds by NAME to just inside its
                          right edge, at its middle height
      pull NAME RIGHT DOWN  the same from the middle of the element ON finds by NAME, so far to the right and down
      carry NAME > OTHER  the same from the middle of the one element to the middle of the other
      bring FILE > NAME   the same from Explorer: a file FILE of a new folder, in an Explorer window put beside the front
                          window, onto the element
      selected NAME       writes the text selected in the element ON finds by NAME, as UI Automation reads it, or that
                          it offers no text
      keys TEXT           keys as System.Windows.Forms.SendKeys writes them: ^c is Ctrl+C, {TAB} is Tab; {SPACE} is the
                          space bar
      type MS TEXT        TEXT a letter at a time, MS apart
      held MS KEY         the key KEY, enter or space, held down so long, as Windows repeats a key that is held
      right NAME          the right button pressed and released where ON would press
      resize X Y W H      moves and sizes the front window, in the screen's own pixels
      fill, restore       has the front window fill its screen, or stand as it stood before
      wait MS             a pause
      clear               empties the clipboard
      clipboard           writes the clipboard's text
      formats             writes which of the formats that keep a copy out of clipboard history and off the person's
                          other devices the clipboard holds, or none
      hold MS TEXT        holds the clipboard open, as another program would, while the keys TEXT are sent and for MS
                          after them
      layout ID           gives the front window the keyboard layout ID, such as 00000415 for Polish (Programmers),
                          where AltGr+C types a letter, or 00000409 for US
      cursor              writes which of Windows' pointer shapes is shown: arrow, text, west-east and so on
      touch X1 Y1 X2 Y2   a finger down at the first place, across in twenty moves, up at the second
      sees WORDS          stops the hand unless, within five seconds, something in the front window is called WORDS or
                          holds them
      unseen WORDS        stops the hand where anything in the front window is called WORDS or holds them
      in-sight NAME       as SEES, for the element ON finds by NAME: it stands inside the front window, on the screen
      keyboard NAME       as SEES, for the keyboard: what holds it is called NAME
      told NAME > WORDS   as SEES, for what a screen reader says after the name of what is called NAME and can be pressed
      copied TEXT         as SEES, for the clipboard's text, where \t is a tab and \n the end of a line
      tap NAME            a finger put down and lifted where ON would press
      taps X Y N MS       a finger put down and lifted at a place N times, MS apart: two of them 120 apart are a
                          double tap
      rest MS NAME        a finger put down there and kept still so long before it is lifted
      slide NAME RIGHT DOWN  as PULL, by a finger
      take NAME RIGHT DOWN  as SLIDE, once the finger has rested there for half a second
      pinch NAME FROM TO  two fingers put down about that middle, FROM pixels apart, moved until they are TO apart
      focus               writes the name, kind and class of the control that holds the keyboard
      wheel X Y N [ctrl]  the pointer to a place and the wheel turned N notches there, away from her where N is above
                          nought, with Ctrl held where the step says so
      read                writes the front window as UI Automation reads it: each control's kind and name, one to a
                          line, a child two spaces in from what holds it, with what it holds where it holds a value
                          and where it stands on the screen

.PARAMETER Steps
    The file of steps, one to a line.

.PARAMETER Out
    The file the answers are written to, one line for each step that asks, and why the hand stopped where it did.

.PARAMETER Programs
    The folder of the programs a PROGRAM step names.
#>
[CmdletBinding()]
[OutputType([void])]
param(
    [Parameter(Mandatory)]
    [ValidateScript({ Test-Path -LiteralPath $_ -PathType Leaf })]
    [string] $Steps,

    [Parameter(Mandatory)]
    [ValidateNotNullOrEmpty()]
    [string] $Out,

    [ValidateScript({ Test-Path -LiteralPath $_ -PathType Container })]
    [string] $Programs
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, WindowsBase, System.Windows.Forms
Add-Type -Namespace Pamba -Name Hand -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
[DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(System.IntPtr context);
[DllImport("user32.dll")] public static extern bool SetForegroundWindow(System.IntPtr window);
[DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, System.UIntPtr extra);
[DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, System.UIntPtr extra);
[DllImport("user32.dll")] public static extern System.IntPtr LoadCursor(System.IntPtr module, System.IntPtr name);

[StructLayout(LayoutKind.Sequential)] public struct Point { public int X; public int Y; }
[StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left; public int Top; public int Right; public int Bottom; }
[StructLayout(LayoutKind.Sequential)] public struct CursorInfo { public int Size; public int Flags; public System.IntPtr Cursor; public Point At; }
[DllImport("user32.dll")] public static extern bool GetCursorInfo(ref CursorInfo info);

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
[DllImport("user32.dll", SetLastError = true)] public static extern bool OpenClipboard(System.IntPtr owner);
[DllImport("user32.dll")] public static extern bool CloseClipboard();
[DllImport("user32.dll")] public static extern uint EnumClipboardFormats(uint format);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClipboardFormatName(uint format, System.Text.StringBuilder name, int size);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern System.IntPtr LoadKeyboardLayout(string id, uint flags);
[DllImport("user32.dll")] public static extern System.IntPtr GetForegroundWindow();
[DllImport("user32.dll")] public static extern bool PostMessage(System.IntPtr window, uint message, System.IntPtr w, System.IntPtr l);

public static string[] FormatNames() {
    var names = new System.Collections.Generic.List<string>();
    if (!OpenClipboard(System.IntPtr.Zero)) { throw new System.InvalidOperationException("the clipboard is held"); }
    try {
        uint format = 0;
        while ((format = EnumClipboardFormats(format)) != 0) {
            var name = new System.Text.StringBuilder(256);
            if (GetClipboardFormatName(format, name, name.Capacity) > 0) { names.Add(name.ToString()); }
        }
    } finally { CloseClipboard(); }
    return names.ToArray();
}

[DllImport("user32.dll", SetLastError = true)] public static extern bool InitializeTouchInjection(uint most, uint mode);
[DllImport("user32.dll", SetLastError = true)] public static extern bool InjectTouchInput(uint count, [In] TouchInfo[] contacts);

public static string Cursor() {
    CursorInfo info = new CursorInfo();
    info.Size = Marshal.SizeOf(typeof(CursorInfo));
    if (!GetCursorInfo(ref info)) { return "unknown"; }
    string[] names = { "arrow", "text", "wait", "cross", "up", "northwest-southeast", "northeast-southwest", "west-east", "north-south", "all", "no", "hand", "starting", "help" };
    int[] ids = { 32512, 32513, 32514, 32515, 32516, 32642, 32643, 32644, 32645, 32646, 32648, 32649, 32650, 32651 };
    for (int at = 0; at < ids.Length; at++) {
        if (LoadCursor(System.IntPtr.Zero, new System.IntPtr(ids[at])) == info.Cursor) { return names[at]; }
    }
    return "another shape (" + info.Cursor.ToString() + ")";
}

// Fingers at places, x and y in turn: flags 0x10006 is down, 0x20006 a move in contact, 0x40000 up.
public static bool Fingers(int[] places, uint flags) {
    TouchInfo[] contacts = new TouchInfo[places.Length / 2];
    for (int at = 0; at < contacts.Length; at++) {
        int x = places[2 * at], y = places[2 * at + 1];
        contacts[at].Pointer.Kind = 2;
        contacts[at].Pointer.Id = (uint)at;
        contacts[at].Pointer.Flags = flags;
        contacts[at].Pointer.Pixel.X = x;
        contacts[at].Pointer.Pixel.Y = y;
        contacts[at].TouchMask = 0x7;
        contacts[at].Orientation = 90;
        contacts[at].Pressure = 32000;
        contacts[at].Contact.Left = x - 2; contacts[at].Contact.Right = x + 2;
        contacts[at].Contact.Top = y - 2; contacts[at].Contact.Bottom = y + 2;
    }
    return InjectTouchInput((uint)contacts.Length, contacts);
}
'@

$moveTo = 0x8001
$leftDown = 0x0002
$leftUp = 0x0004

function Move-Pointer {
    [CmdletBinding()]
    [OutputType([void])]
    param([Parameter(Mandatory)][int] $X, [Parameter(Mandatory)][int] $Y)
    process {
        # A move in the units of real input, 0 to 65535 across the screen, so that a program sees a pointer that
        # travelled and not one that was set down.
        $across = [uint32][Math]::Round($X * 65535 / ($screen.Width - 1))
        $down = [uint32][Math]::Round($Y * 65535 / ($screen.Height - 1))
        [Pamba.Hand]::mouse_event($moveTo, $across, $down, 0, [UIntPtr]::Zero)
        Start-Sleep -Milliseconds 30
    }
}

function Send-LeftButton {
    [CmdletBinding()]
    [OutputType([void])]
    param([Parameter(Mandatory)][bool] $Down)
    process {
        $flag = if ($Down) { $leftDown } else { $leftUp }
        [Pamba.Hand]::mouse_event($flag, 0, 0, 0, [UIntPtr]::Zero)
        Start-Sleep -Milliseconds 40
    }
}

function Invoke-Click {
    [CmdletBinding()]
    [OutputType([void])]
    param([Parameter(Mandatory)][int] $X, [Parameter(Mandatory)][int] $Y)
    process {
        Assert-Front
        Move-Pointer -X $X -Y $Y
        Send-LeftButton -Down $true
        Send-LeftButton -Down $false
    }
}

function Assert-Front {
    [CmdletBinding()]
    [OutputType([void])]
    param()
    process {
        # A dialog of the program's own is another window of the same process.
        if ($null -eq $script:front) { return }
        $now = [Pamba.Hand]::GetForegroundWindow()
        $holder = if ($now -eq [IntPtr]::Zero) { $null } else { [Windows.Automation.AutomationElement]::FromHandle($now).Current }
        if ($null -eq $holder -or $holder.ProcessId -ne $script:front.Current.ProcessId) {
            throw "`"$(if ($null -ne $holder) { $holder.Name })`" is in front, and would take what this hand does"
        }
    }
}

function Get-FrontWindow {
    [CmdletBinding()]
    [OutputType([System.Windows.Rect])]
    param()
    process {
        if ($null -eq $script:front) { throw 'a step that places itself on the front window needs a front step before it' }
        $script:front.Current.BoundingRectangle
    }
}

function Find-NamedElement {
    [CmdletBinding()]
    [OutputType([Windows.Automation.AutomationElement])]
    param([Parameter(Mandatory)][ValidateNotNullOrEmpty()][string] $Name)
    process {
        [void](Get-FrontWindow)
        $all = $script:front.FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition)
        foreach ($element in $all) {
            if ($element.Current.Name -ceq $Name) { return $element }
        }
        foreach ($element in $all) {
            if ($element.Current.Name.StartsWith($Name, [System.StringComparison]::Ordinal)) { return $element }
        }
        throw "nothing in the front window has a name that begins with `"$Name`""
    }
}

function Find-Named {
    [CmdletBinding()]
    [OutputType([System.Windows.Rect])]
    param([Parameter(Mandatory)][ValidateNotNullOrEmpty()][string] $Name)
    process { (Find-NamedElement -Name $Name).Current.BoundingRectangle }
}

function Send-Drag {
    [CmdletBinding()]
    param(
        [Parameter(Mandatory)][int] $X1,
        [Parameter(Mandatory)][int] $Y1,
        [Parameter(Mandatory)][int] $X2,
        [Parameter(Mandatory)][int] $Y2
    )
    process {
        Assert-Front
        Move-Pointer -X $X1 -Y $Y1
        Send-LeftButton -Down $true
        foreach ($part in 1..20) {
            Move-Pointer -X ($X1 + [int](($X2 - $X1) * $part / 20)) -Y ($Y1 + [int](($Y2 - $Y1) * $part / 20))
        }
        Send-LeftButton -Down $false
    }
}

function Show-Front {
    [CmdletBinding()]
    [OutputType([void])]
    param([Parameter(Mandatory)][IntPtr] $Window)
    process {
        # Windows lets a program put a window in front only where that program had the last input, and a hand
        # started with no window has had none until it strikes a key: Alt alone does nothing by itself.
        if ([Pamba.Hand]::GetForegroundWindow() -ne $Window) {
            [Pamba.Hand]::keybd_event(0x12, 0, 0, [UIntPtr]::Zero)
            [void][Pamba.Hand]::SetForegroundWindow($Window)
            [Pamba.Hand]::keybd_event(0x12, 0, 2, [UIntPtr]::Zero)
        }
        $script:front = [Windows.Automation.AutomationElement]::FromHandle($Window)
        Start-Sleep -Milliseconds 400
        Assert-Front
    }
}

function Wait-Until {
    [CmdletBinding()]
    [OutputType([void])]
    param([Parameter(Mandatory)][scriptblock] $Condition, [Parameter(Mandatory)][string] $Otherwise)
    process {
        $began = [Diagnostics.Stopwatch]::StartNew()
        while (-not (& $Condition)) {
            if ($began.Elapsed.TotalSeconds -gt 5) { throw $Otherwise }
            Start-Sleep -Milliseconds 100
        }
    }
}

function Test-Seen {
    [CmdletBinding()]
    [OutputType([bool])]
    param([Parameter(Mandatory)][string] $Words)
    process {
        foreach ($element in $script:front.FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition)) {
            if ($element.Current.Name -ceq $Words) { return $true }
            $held = $null
            if ($element.TryGetCurrentPattern([Windows.Automation.ValuePattern]::Pattern, [ref] $held) -and $held.Current.Value -ceq $Words) { return $true }
        }
        $false
    }
}

function Get-Middle {
    [CmdletBinding()]
    [OutputType([array])]
    param([Parameter(Mandatory)][ValidateNotNullOrEmpty()][string] $Name)
    process {
        $named = Find-Named -Name $Name
        [int]($named.Left + $named.Width / 2), [int]($named.Top + $named.Height / 2)
    }
}

function Split-Pull {
    [CmdletBinding()]
    [OutputType([array])]
    param([Parameter(Mandatory)][string] $Given)
    process {
        if ($Given -notmatch '^(?<name>.+) (?<first>-?\d+) (?<second>-?\d+)$') { throw 'this step names what it takes hold of and two numbers' }
        $Matches.name, [int] $Matches.first, [int] $Matches.second
    }
}

function Send-Touch {
    [CmdletBinding()]
    [OutputType([void])]
    param([Parameter(Mandatory)][int[]] $From, [Parameter(Mandatory)][int[]] $To, [int] $Moves = 20, [int] $Rests = 0)
    process {
        if (-not $script:fingers) {
            if (-not [Pamba.Hand]::InitializeTouchInjection(2, 1)) { throw 'Windows refused to let a finger be injected' }
            $script:fingers = $true
        }
        Assert-Front
        if (-not [Pamba.Hand]::Fingers($From, 0x10006)) { throw "no finger went down at $From" }
        Start-Sleep -Milliseconds 30
        # Windows lifts a finger it hears nothing of, so one that rests says again and again where it is.
        for ($rested = 0; $rested -lt $Rests; $rested++) {
            [void][Pamba.Hand]::Fingers($From, 0x20006)
            Start-Sleep -Milliseconds 30
        }
        foreach ($move in 1..$Moves) {
            $now = foreach ($at in 0..($From.Count - 1)) { $From[$at] + [int](($To[$at] - $From[$at]) * $move / $Moves) }
            [void][Pamba.Hand]::Fingers($now, 0x20006)
            Start-Sleep -Milliseconds 30
        }
        [void][Pamba.Hand]::Fingers($To, 0x40000)
        Start-Sleep -Milliseconds 120
    }
}

function Send-File {
    [CmdletBinding()]
    [OutputType([void])]
    param([Parameter(Mandatory)][string] $Name, [Parameter(Mandatory)][string] $Onto)
    process {
        $folder = New-Item -ItemType Directory -Path (Join-Path ([System.IO.Path]::GetTempPath()) "hand-$([Guid]::NewGuid().ToString('N').Substring(0, 8))")
        $script:brought.Add($folder.FullName)
        Set-Content -LiteralPath (Join-Path $folder.FullName $Name) -Value 'brought by a hand' -Encoding utf8
        $taker = $script:front
        $script:explorer = $null
        $script:item = $null
        Start-Process -FilePath explorer.exe -ArgumentList $folder.FullName
        $folders = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ClassNameProperty, 'CabinetWClass')
        Wait-Until -Otherwise 'Explorer showed no window' -Condition {
            $script:explorer = [Windows.Automation.AutomationElement]::RootElement.FindAll([Windows.Automation.TreeScope]::Children, $folders) |
                Where-Object { $_.Current.Name -like "*$($folder.Name)*" } | Select-Object -First 1
            $null -ne $script:explorer
        }
        try {
            # Each to its own half of the screen, so that neither covers what the other shows.
            $half = [int]($screen.Width / 2)
            $script:explorer.GetCurrentPattern([Windows.Automation.TransformPattern]::Pattern).Move(0, 0)
            $script:explorer.GetCurrentPattern([Windows.Automation.TransformPattern]::Pattern).Resize($half - 10, 600)
            $taker.GetCurrentPattern([Windows.Automation.TransformPattern]::Pattern).Move($half, 0)
            $items = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::ListItem)
            Wait-Until -Otherwise 'Explorer did not show the file' -Condition {
                $script:item = $script:explorer.FindFirst([Windows.Automation.TreeScope]::Descendants, $items)
                $null -ne $script:item -and -not $script:item.Current.BoundingRectangle.IsEmpty
            }
            $from = $script:item.Current.BoundingRectangle
            $to = Find-Named -Name $Onto
            $script:front = $script:explorer
            Show-Front -Window ([IntPtr] $script:explorer.Current.NativeWindowHandle)
            Send-Drag -X1 ([int]($from.Left + 40)) -Y1 ([int]($from.Top + $from.Height / 2)) -X2 ([int]($to.Left + $to.Width / 2)) -Y2 ([int]($to.Top + 30))
        } finally {
            $script:explorer.GetCurrentPattern([Windows.Automation.WindowPattern]::Pattern).Close()
        }
        Show-Front -Window ([IntPtr] $taker.Current.NativeWindowHandle)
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

# Aware of each screen's own scale, so that UI Automation's places, the screen's size and the pointer's moves are all in
# its pixels at the scale it shows now: a process aware only of the scale at sign-in is given places scaled to that
# one, and its steps land beside what they name once the scale has changed. -4 asks for that awareness, version 2.
if (-not [Pamba.Hand]::SetProcessDpiAwarenessContext([IntPtr] -4)) { [void][Pamba.Hand]::SetProcessDPIAware() }
$screen = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$script:fingers = $false
$script:front = $null
$script:started = $null
# The folders made for files brought from Explorer, which go as the hand ends.
$script:brought = [System.Collections.Generic.List[string]]::new()
$answers = [System.Collections.Generic.List[string]]::new()

$desktop = [System.Threading.Mutex]::new($false, 'Global\pamba-hand')
try {
    if (-not $desktop.WaitOne([TimeSpan]::FromMinutes(5))) { throw 'another hand has had the desktop for five minutes' }
} catch [System.Threading.AbandonedMutexException] {
    # The hand before ended without letting go, and the desktop is this one's now.
    Write-Verbose 'the hand before did not end by itself'
}
$step = ''
try {
    foreach ($line in Get-Content -LiteralPath $Steps -Encoding utf8) {
        $step = $line.Trim()
        if ($step.Length -eq 0 -or $step.StartsWith('#')) { continue }
        $verb, $rest = $step -split '\s+', 2
        $places = if ($null -ne $rest -and $verb -in 'move', 'click', 'double', 'drag') { $rest -split '\s+' | ForEach-Object { [int] $_ } } else { @() }
        switch ($verb) {
            'front' {
                $process = if ($rest -match '^\d+$') { Get-Process -Id ([int] $rest) } else { Get-Process -Name $rest | Where-Object { $_.MainWindowHandle -ne [IntPtr]::Zero } | Select-Object -First 1 }
                $window = if ($null -eq $process) { [IntPtr]::Zero } else { $process.MainWindowHandle }
                if ($window -eq [IntPtr]::Zero) { throw "process $rest has no window to bring to the front" }
                Show-Front -Window $window
            }
            'program' {
                if (-not $Programs) { throw 'a program step needs the folder of the programs' }
                $named, $given = $rest -split '\s+', 2
                $start = @{ FilePath = Join-Path $Programs "$named.exe"; PassThru = $true }
                if ($given) { $start.ArgumentList = $given }
                $script:started = Start-Process @start
                Wait-Until -Otherwise "$named showed no window" -Condition {
                    $script:started.Refresh()
                    $script:started.MainWindowHandle -ne [IntPtr]::Zero
                }
                Show-Front -Window $script:started.MainWindowHandle
            }
            'sees' { Wait-Until -Otherwise 'it was never seen' -Condition { Test-Seen -Words $rest } }
            'unseen' { if (Test-Seen -Words $rest) { throw 'it is there' } }
            'in-sight' {
                Wait-Until -Otherwise 'it was never in sight' -Condition {
                    $now = (Find-NamedElement -Name $rest).Current
                    -not $now.IsOffscreen -and (Get-FrontWindow).Contains($now.BoundingRectangle)
                }
            }
            'keyboard' {
                Wait-Until -Otherwise "the keyboard never came there: $(Get-Focus)" -Condition {
                    $held = [Windows.Automation.AutomationElement]::FocusedElement
                    $null -ne $held -and $held.Current.Name -ceq $rest
                }
            }
            'told' {
                $name, $words = $rest -split ' > ', 2
                Wait-Until -Otherwise 'it was never told so' -Condition {
                    # A dialog's press may be called as what opened it is.
                    @($script:front.FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition) |
                        Where-Object { $_.Current.Name -ceq $name -and $_.Current.HelpText -ceq $words }).Count -gt 0
                }
            }
            'copied' {
                $text = $rest.Replace('\t', "`t").Replace('\n', "`r`n")
                Wait-Until -Otherwise 'it was never on the clipboard' -Condition { [System.Windows.Forms.Clipboard]::GetText().TrimEnd() -ceq $text }
            }
            'move' { Move-Pointer -X $places[0] -Y $places[1] }
            'click' { Invoke-Click -X $places[0] -Y $places[1] }
            'on' {
                $named = Find-Named -Name $rest
                Invoke-Click -X ([int]($named.Left + $named.Width / 2)) -Y ([int]($named.Top + $named.Height / 2))
            }
            'with' {
                $key, $name = $rest -split '\s+', 2
                $code = switch ($key) { 'ctrl' { 0x11 } 'shift' { 0x10 } default { throw "a key this step does not hold: $key" } }
                $named = Find-Named -Name $name
                [Pamba.Hand]::keybd_event($code, 0, 0, [UIntPtr]::Zero)
                try { Invoke-Click -X ([int]($named.Left + $named.Width / 2)) -Y ([int]($named.Top + $named.Height / 2)) }
                finally { [Pamba.Hand]::keybd_event($code, 0, 2, [UIntPtr]::Zero) }
            }
            'twice' {
                $named = Find-Named -Name $rest
                Move-Pointer -X ([int]($named.Left + $named.Width / 2)) -Y ([int]($named.Top + $named.Height / 2))
                foreach ($press in 1..2) {
                    Send-LeftButton -Down $true
                    Send-LeftButton -Down $false
                }
            }
            'at' {
                $parts = $rest -split '\s+' | ForEach-Object { [int] $_ }
                $bounds = Get-FrontWindow
                Invoke-Click -X ([int]($bounds.Left + $bounds.Width * $parts[0] / 100)) -Y ([int]($bounds.Top + $bounds.Height * $parts[1] / 100))
            }
            'double' {
                Move-Pointer -X $places[0] -Y $places[1]
                foreach ($press in 1..2) {
                    Send-LeftButton -Down $true
                    Send-LeftButton -Down $false
                }
            }
            'drag' { Send-Drag -X1 $places[0] -Y1 $places[1] -X2 $places[2] -Y2 $places[3] }
            'linger' {
                $long, $name = $rest -split '\s+', 2
                $x, $y = Get-Middle -Name $name
                Assert-Front
                Move-Pointer -X $x -Y $y
                Send-LeftButton -Down $true
                Start-Sleep -Milliseconds ([int] $long)
                Send-LeftButton -Down $false
            }
            'across' {
                $named = Find-Named -Name $rest
                $middle = [int]($named.Top + $named.Height / 2)
                Send-Drag -X1 ([int]$named.Left + 2) -Y1 $middle -X2 ([int]$named.Right - 2) -Y2 $middle
            }
            'pull' {
                $name, $right, $down = Split-Pull -Given $rest
                $x, $y = Get-Middle -Name $name
                Send-Drag -X1 $x -Y1 $y -X2 ($x + $right) -Y2 ($y + $down)
            }
            'carry' {
                $name, $other = $rest -split ' > ', 2
                if ($null -eq $other) { throw 'a carry names what is carried and what it is carried onto' }
                $from, $to = (Get-Middle -Name $name), (Get-Middle -Name $other)
                Send-Drag -X1 $from[0] -Y1 $from[1] -X2 $to[0] -Y2 $to[1]
            }
            'bring' {
                $file, $onto = $rest -split ' > ', 2
                if ($null -eq $onto) { throw 'a bring names the file and what it is brought onto' }
                Send-File -Name $file -Onto $onto
            }
            'selected' {
                $pattern = $null
                if ((Find-NamedElement -Name $rest).TryGetCurrentPattern([Windows.Automation.TextPattern]::Pattern, [ref] $pattern)) {
                    $ranges = @($pattern.GetSelection() | ForEach-Object { $_.GetText(-1) })
                    $answers.Add("selected: `"$($ranges -join '|')`"")
                } else {
                    $answers.Add('selected: no text offered')
                }
            }
            'keys' {
                Assert-Front
                [System.Windows.Forms.SendKeys]::SendWait($rest.Replace('{SPACE}', ' '))
                Assert-Front
                Start-Sleep -Milliseconds 120
            }
            'type' {
                $apart, $text = $rest -split '\s+', 2
                foreach ($letter in $text.ToCharArray()) {
                    Assert-Front
                    [System.Windows.Forms.SendKeys]::SendWait([string] $letter)
                    Start-Sleep -Milliseconds ([int] $apart)
                }
            }
            'held' {
                $for, $key = $rest -split '\s+', 2
                $code = switch ($key) { 'enter' { 0x0D } 'space' { 0x20 } default { throw "a key this step does not hold: $key" } }
                Assert-Front
                $began = [Diagnostics.Stopwatch]::StartNew()
                [Pamba.Hand]::keybd_event($code, 0, 0, [UIntPtr]::Zero)
                try {
                    # Windows' own pause before it repeats a key, then about thirty to the second.
                    Start-Sleep -Milliseconds ([Math]::Min(500, [int] $for))
                    while ($began.ElapsedMilliseconds -lt [int] $for) {
                        [Pamba.Hand]::keybd_event($code, 0, 0, [UIntPtr]::Zero)
                        Start-Sleep -Milliseconds 33
                    }
                } finally { [Pamba.Hand]::keybd_event($code, 0, 2, [UIntPtr]::Zero) }
                Start-Sleep -Milliseconds 120
            }
            'right' {
                $named = Find-Named -Name $rest
                Move-Pointer -X ([int]($named.Left + $named.Width / 2)) -Y ([int]($named.Top + $named.Height / 2))
                [Pamba.Hand]::mouse_event(0x0008, 0, 0, 0, [UIntPtr]::Zero)
                Start-Sleep -Milliseconds 40
                [Pamba.Hand]::mouse_event(0x0010, 0, 0, 0, [UIntPtr]::Zero)
                Start-Sleep -Milliseconds 300
            }
            'resize' {
                $to = $rest -split '\s+' | ForEach-Object { [int] $_ }
                $change = $script:front.GetCurrentPattern([Windows.Automation.TransformPattern]::Pattern)
                $change.Move($to[0], $to[1])
                $change.Resize($to[2], $to[3])
                Start-Sleep -Milliseconds 300
            }
            'fill' {
                $script:front.GetCurrentPattern([Windows.Automation.WindowPattern]::Pattern).SetWindowVisualState('Maximized')
                Start-Sleep -Milliseconds 500
            }
            'restore' {
                $script:front.GetCurrentPattern([Windows.Automation.WindowPattern]::Pattern).SetWindowVisualState('Normal')
                Start-Sleep -Milliseconds 500
            }
            'wait' { Start-Sleep -Milliseconds ([int] $rest) }
            'clear' { [System.Windows.Forms.Clipboard]::Clear() }
            'clipboard' { $answers.Add("clipboard: `"$([System.Windows.Forms.Clipboard]::GetText())`"") }
            'formats' {
                $kept = @([Pamba.Hand]::FormatNames() | Where-Object { $_ -in 'ExcludeClipboardContentFromMonitorProcessing', 'CanIncludeInClipboardHistory', 'CanUploadToCloudClipboard' })
                $answers.Add("formats: $(if ($kept.Count -eq 0) { 'none' } else { $kept -join ', ' })")
            }
            'hold' {
                $for, $keys = $rest -split '\s+', 2
                if (-not [Pamba.Hand]::OpenClipboard([IntPtr]::Zero)) { throw 'the clipboard could not be held' }
                try {
                    Assert-Front
                    [System.Windows.Forms.SendKeys]::SendWait($keys)
                    Start-Sleep -Milliseconds ([int] $for)
                } finally { [void][Pamba.Hand]::CloseClipboard() }
            }
            'layout' {
                $layout = [Pamba.Hand]::LoadKeyboardLayout($rest, 1)
                if ($layout -eq [IntPtr]::Zero) { throw "Windows has no keyboard layout $rest" }
                # WM_INPUTLANGCHANGEREQUEST: the window's thread takes the layout as if she had switched to it.
                [void][Pamba.Hand]::PostMessage([Pamba.Hand]::GetForegroundWindow(), 0x0050, [IntPtr]::Zero, $layout)
                Start-Sleep -Milliseconds 300
            }
            'cursor' { $answers.Add("cursor: $([Pamba.Hand]::Cursor())") }
            'touch' {
                $from = $rest -split '\s+' | ForEach-Object { [int] $_ }
                Send-Touch -From $from[0, 1] -To $from[2, 3]
            }
            'tap' {
                $at = Get-Middle -Name $rest
                Send-Touch -From $at -To $at -Moves 1
            }
            'taps' {
                $given = $rest -split '\s+' | ForEach-Object { [int] $_ }
                foreach ($tap in 1..$given[2]) {
                    Send-Touch -From $given[0, 1] -To $given[0, 1] -Moves 1
                    if ($tap -lt $given[2]) { Start-Sleep -Milliseconds $given[3] }
                }
            }
            'rest' {
                $for, $name = $rest -split '\s+', 2
                $at = Get-Middle -Name $name
                Send-Touch -From $at -To $at -Moves ([int] $for / 30)
            }
            'slide' {
                $name, $right, $down = Split-Pull -Given $rest
                $at = Get-Middle -Name $name
                Send-Touch -From $at -To ($at[0] + $right), ($at[1] + $down)
            }
            'take' {
                $name, $right, $down = Split-Pull -Given $rest
                $at = Get-Middle -Name $name
                Send-Touch -From $at -To ($at[0] + $right), ($at[1] + $down) -Rests 17
            }
            'pinch' {
                $name, $from, $to = Split-Pull -Given $rest
                $x, $y = Get-Middle -Name $name
                Send-Touch -From ($x - $from / 2), $y, ($x + $from / 2), $y -To ($x - $to / 2), $y, ($x + $to / 2), $y
            }
            'focus' { $answers.Add((Get-Focus)) }
            'wheel' {
                $parts = $rest -split '\s+'
                Move-Pointer -X ([int] $parts[0]) -Y ([int] $parts[1])
                $turn = [int] $parts[2]
                $held = $parts.Count -gt 3 -and $parts[3] -eq 'ctrl'
                # MOUSEEVENTF_WHEEL takes a notch as 120, signed, in an unsigned word.
                $notch = [BitConverter]::ToUInt32([BitConverter]::GetBytes([int](120 * [Math]::Sign($turn))), 0)
                if ($held) { [Pamba.Hand]::keybd_event(0x11, 0, 0, [UIntPtr]::Zero) }
                try {
                    foreach ($each in 1..[Math]::Abs($turn)) {
                        [Pamba.Hand]::mouse_event(0x0800, 0, 0, $notch, [UIntPtr]::Zero)
                        Start-Sleep -Milliseconds 30
                    }
                } finally {
                    if ($held) { [Pamba.Hand]::keybd_event(0x11, 0, 2, [UIntPtr]::Zero) }
                }
                Start-Sleep -Milliseconds 120
            }
            'read' {
                $walker = [Windows.Automation.TreeWalker]::ControlViewWalker
                $pending = [System.Collections.Generic.Stack[object]]::new()
                $pending.Push(@($script:front, 0))
                while ($pending.Count -gt 0) {
                    $element, $depth = $pending.Pop()
                    $current = $element.Current
                    # An element the program took out since it was found has no kind.
                    if ($null -eq $current.ControlType) { continue }
                    $kind = $current.ControlType.ProgrammaticName -replace '^ControlType\.', ''
                    $said = ('  ' * $depth) + "$kind `"$($current.Name)`""
                    $held = $null
                    if ($element.TryGetCurrentPattern([Windows.Automation.ValuePattern]::Pattern, [ref] $held)) { $said += " = `"$($held.Current.Value)`"" }
                    $bounds = $current.BoundingRectangle
                    if ($bounds -is [System.Windows.Rect] -and -not $bounds.IsEmpty) { $said += " at $([int] $bounds.Left) $([int] $bounds.Top) $([int] $bounds.Width) $([int] $bounds.Height)" }
                    $answers.Add($said)
                    # Pushed last to first, so that the first child is read next.
                    $children = [System.Collections.Generic.List[object]]::new()
                    $child = $walker.GetFirstChild($element)
                    while ($null -ne $child) { $children.Add($child); $child = $walker.GetNextSibling($child) }
                    for ($at = $children.Count - 1; $at -ge 0; $at--) { $pending.Push(@($children[$at], ($depth + 1))) }
                }
            }
            default { throw "a step this script does not know: $step" }
        }
    }
} catch {
    $answers.Add("stopped at `"$step`": $_")
    throw
} finally {
    Set-Content -LiteralPath $Out -Value $answers -Encoding utf8
    if ($null -ne $script:started -and -not $script:started.HasExited) { $script:started.Kill() }
    foreach ($folder in $script:brought) { Remove-Item -LiteralPath $folder -Recurse -Force }
    $desktop.ReleaseMutex()
    $desktop.Dispose()
}
