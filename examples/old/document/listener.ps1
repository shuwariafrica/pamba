<#
.SYNOPSIS
    Listens on this machine for anything a shown document reaches for, and writes each thing it hears.

.DESCRIPTION
    `hostile.html` aims every fetch a page can make at 127.0.0.1:18999, which this hears, and at a host of the form's
    own under paper-probe.example, which only a watch for name lookups hears. Run this beside the `document` example
    while that file is shown: a document held inert reaches nothing, and the file this writes ends with "heard 0".

    It accepts connections on the loopback address alone, for the seconds given, answers each with an empty reply and
    writes the first line of what was asked. It runs under Windows PowerShell 5.1, which a clean Windows 11 has, and
    under PowerShell 7.

.PARAMETER Out
    The file each thing heard is written to, a line each, and last how many were heard.

.PARAMETER Port
    The port to listen on. `hostile.html` names 18999.

.PARAMETER Seconds
    How long to listen.

.EXAMPLE
    ./listener.ps1 -Out heard.txt -Seconds 60
#>
[CmdletBinding()]
[OutputType([void])]
param(
    [Parameter(Mandatory)]
    [ValidateNotNullOrEmpty()]
    [string] $Out,

    [ValidateRange(1, 65535)]
    [int] $Port = 18999,

    [ValidateRange(1, 3600)]
    [int] $Seconds = 60
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$heard = 0
$listener = [System.Net.Sockets.TcpListener]::new([System.Net.IPAddress]::Loopback, $Port)
$listener.Start()
try {
    Set-Content -LiteralPath $Out -Value "listening on 127.0.0.1:$Port for $Seconds s" -Encoding utf8
    $until = [System.DateTime]::UtcNow.AddSeconds($Seconds)
    while ([System.DateTime]::UtcNow -lt $until) {
        if (-not $listener.Pending()) {
            Start-Sleep -Milliseconds 50
            continue
        }
        $client = $listener.AcceptTcpClient()
        try {
            $client.ReceiveTimeout = 2000
            $stream = $client.GetStream()
            $reader = [System.IO.StreamReader]::new($stream)
            $asked = '(nothing was sent)'
            try {
                $line = $reader.ReadLine()
                if ($null -ne $line) { $asked = $line }
            }
            catch [System.IO.IOException] {
                # A connection opened and left silent is still something heard.
                $asked = '(a connection that sent nothing in time)'
            }
            $heard += 1
            Add-Content -LiteralPath $Out -Value "heard: $asked" -Encoding utf8
            $reply = [System.Text.Encoding]::ASCII.GetBytes("HTTP/1.1 204 No Content`r`nConnection: close`r`n`r`n")
            $stream.Write($reply, 0, $reply.Length)
        }
        finally {
            $client.Close()
        }
    }
}
finally {
    $listener.Stop()
    Add-Content -LiteralPath $Out -Value "heard $heard" -Encoding utf8
}
