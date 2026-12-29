# Start-Process supplies SW_HIDE even for GUI subsystem hosts.
$ErrorActionPreference = 'Stop'
$parent = Get-Process -Id $env:BENCHMARK_PARENT
$root = (Get-Location).Path
$game = Start-Process -FilePath $env:BENCHMARK_ENGINE -ArgumentList '--disc' -WorkingDirectory "$root/play" -WindowStyle Hidden -PassThru -RedirectStandardError "$root/stderr.log" -RedirectStandardOutput "$root/stdout.log"
try {
    $game.Id | Set-Content "$root/game.pid"
    while (!$game.WaitForExit(250)) {
        if ($parent.HasExited -or (Test-Path -LiteralPath "$root/stop")) { break }
    }
} finally {
    if (!$game.HasExited) {
        $game.Kill()
        $game.WaitForExit()
    }
}
