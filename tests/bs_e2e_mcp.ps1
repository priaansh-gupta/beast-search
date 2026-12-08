<#
.SYNOPSIS
End-to-end tests of both MCP transports (stdio + Streamable HTTP) against bs.exe.
Covers stdio early-EOF, SSRF rejection, lean schema bounds, and HTTP 401/403/405/202 checks.
#>
param(
    [string]$Binary = ""
)

$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Net.Http

$repoRoot = Split-Path -Parent $PSScriptRoot
if ([string]::IsNullOrWhiteSpace($Binary)) {
    $debugExe = Join-Path $repoRoot "target\debug\bs.exe"
    $releaseExe = Join-Path $repoRoot "target\release\bs.exe"
    if (Test-Path $debugExe) {
        $Binary = $debugExe
    } elseif (Test-Path $releaseExe) {
        $Binary = $releaseExe
    } else {
        $env:LIBCLANG_PATH = "C:\Program Files\LLVM\bin"
        $cmakeBin = "C:\Program Files (x86)\Microsoft Visual Studio\18\BuildTools\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin"
        $env:CMAKE = "$cmakeBin\cmake.exe"
        $env:PATH = "$cmakeBin;C:\Strawberry\perl\bin;$env:LOCALAPPDATA\bin\NASM;C:\Program Files\LLVM\bin;$env:PATH"
        cargo build -p bs-cli | Out-Host
        if ($LASTEXITCODE -ne 0) { throw "Failed to build bs-cli" }
        $Binary = $debugExe
    }
}

$script:Pass = 0
$script:Fail = 0

function Check-Any {
    param(
        [string]$Name,
        [string]$Output,
        [string[]]$Patterns
    )
    foreach ($p in $Patterns) {
        if ($Output -like "*$p*") {
            $script:Pass++
            Write-Host "  ok    $Name"
            return
        }
    }
    $script:Fail++
    Write-Host "  FAIL  $Name"
    $preview = if ($Output.Length -gt 300) { $Output.Substring(0, 300) } else { $Output }
    Write-Host "        $preview"
}

function New-ToolCall {
    param([int]$Id, [string]$Name, [string]$ArgsJson)
    return "{`"jsonrpc`":`"2.0`",`"id`":$Id,`"method`":`"tools/call`",`"params`":{`"name`":`"$Name`",`"arguments`":$ArgsJson}}"
}

function Get-FreeTcpPort {
    $listener = [System.Net.Sockets.TcpListener]::new([System.Net.IPAddress]::Loopback, 0)
    $listener.Start()
    $port = $listener.LocalEndpoint.Port
    $listener.Stop()
    return $port
}

function Invoke-RawHttp {
    param(
        [string]$Method,
        [string]$Url,
        [hashtable]$Headers = @{},
        [string]$Body = ""
    )
    $handler = [System.Net.Http.HttpClientHandler]::new()
    $client = [System.Net.Http.HttpClient]::new($handler)
    $client.Timeout = [TimeSpan]::FromSeconds(30)
    try {
        $req = [System.Net.Http.HttpRequestMessage]::new([System.Net.Http.HttpMethod]::new($Method), $Url)
        foreach ($kv in $Headers.GetEnumerator()) {
            $req.Headers.TryAddWithoutValidation($kv.Key, $kv.Value) | Out-Null
        }
        if ($Method -eq "POST") {
            $req.Content = [System.Net.Http.StringContent]::new($Body, [System.Text.Encoding]::UTF8, "application/json")
        }
        $resp = $client.SendAsync($req).GetAwaiter().GetResult()
        $text = $resp.Content.ReadAsStringAsync().GetAwaiter().GetResult()
        return [PSCustomObject]@{
            Status = [int]$resp.StatusCode
            Body   = $text
        }
    } finally {
        $client.Dispose()
        $handler.Dispose()
    }
}

$INIT = '{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"check","version":"1"}}}'
$SEARCHED = @('"1. ', '\n1. ', 'No results found')

Write-Host "stdio ($Binary)"
$stdioLines = @(
    $INIT,
    '{"jsonrpc":"2.0","method":"notifications/initialized"}',
    '{"jsonrpc":"2.0","id":99,"method":"tools/list"}',
    (New-ToolCall 1 "search" '{"query":"wikipedia","limit":3}'),
    (New-ToolCall 2 "fetch" '{"url":"https://example.com/"}'),
    (New-ToolCall 3 "fetch" '{"url":"http://192.168.1.1/"}'),
    (New-ToolCall 4 "search" '{"query":"!!w wikipedia"}')
) -join "`n"

$psi = [System.Diagnostics.ProcessStartInfo]::new($Binary, "mcp")
$psi.RedirectStandardInput = $true
$psi.RedirectStandardOutput = $true
$psi.RedirectStandardError = $true
$psi.UseShellExecute = $false
$psi.CreateNoWindow = $true
$proc = [System.Diagnostics.Process]::Start($psi)
$utf8NoBom = [System.Text.UTF8Encoding]::new($false)
$inputBytes = $utf8NoBom.GetBytes($stdioLines + "`n")
$proc.StandardInput.BaseStream.Write($inputBytes, 0, $inputBytes.Length)
$proc.StandardInput.BaseStream.Flush()
$proc.StandardInput.Close()
$stderrTask = $proc.StandardError.ReadToEndAsync()
$stdoutAll = $proc.StandardOutput.ReadToEnd()
$stderrAll = $stderrTask.GetAwaiter().GetResult()
$proc.WaitForExit()

$outLines = @($stdoutAll -split "`r?`n" | Where-Object { $_.Trim().Length -gt 0 })
$nonJsonLines = @(
    $outLines | Where-Object {
        try {
            $parsed = $_ | ConvertFrom-Json
            $parsed.jsonrpc -ne "2.0"
        } catch {
            $true
        }
    }
).Count

Check-Any "initialize" $stdoutAll @('"name":"beast-search"', '"name": "beast-search"')
Check-Any "stdout has only JSON-RPC" "lines=$nonJsonLines" @("lines=0")

$toolsLine = ($outLines | Where-Object { $_ -match '"id"\s*:\s*99' }) -join "`n"
$toolsObj = $toolsLine | ConvertFrom-Json
$toolsCompact = ($toolsObj.result.tools | ConvertTo-Json -Compress -Depth 10)
Check-Any "lean tools/list count=2 and <=1100 chars (len=$($toolsCompact.Length))" "count=$($toolsObj.result.tools.Count);ok=$($toolsCompact.Length -le 1100)" @("count=2;ok=True")

$searchLine = ($outLines | Where-Object { $_ -match '"id"\s*:\s*1\b' }) -join "`n"
$fetchLine = ($outLines | Where-Object { $_ -match '"id"\s*:\s*2\b' }) -join "`n"
$ssrfLine = ($outLines | Where-Object { $_ -match '"id"\s*:\s*3\b' }) -join "`n"
$bangLine = ($outLines | Where-Object { $_ -match '"id"\s*:\s*4\b' }) -join "`n"

Check-Any "search" $searchLine $SEARCHED
Check-Any "fetch" $fetchLine @('# Example Domain')
Check-Any "fetch rejects private IPs" $ssrfLine @('is not a public address')
Check-Any "search rejects !! shortcuts" $bangLine @('shortcuts are not supported')

Write-Host "http"
$port = Get-FreeTcpPort
$httpUrl = "http://127.0.0.1:$port/mcp"
$httpProc = Start-Process -FilePath $Binary -ArgumentList @("mcp", "--http", "--host", "127.0.0.1", "--port", "$port") -PassThru -WindowStyle Hidden
try {
    $ready = $false
    for ($i = 0; $i -lt 50; $i++) {
        try {
            $probe = Invoke-RawHttp -Method "POST" -Url $httpUrl -Body $INIT
            if ($probe.Status -eq 200) { $ready = $true; break }
        } catch {}
        Start-Sleep -Milliseconds 150
    }
    if (-not $ready) { throw "HTTP MCP server failed to start on $httpUrl" }

    $rInit = Invoke-RawHttp -Method "POST" -Url $httpUrl -Body $INIT
    Check-Any "initialize" $rInit.Body @('"protocolVersion":"2025-11-25"', '"protocolVersion": "2025-11-25"')

    $rNotif = Invoke-RawHttp -Method "POST" -Url $httpUrl -Body '{"jsonrpc":"2.0","method":"notifications/initialized"}'
    Check-Any "notification returns 202" "status=$($rNotif.Status)" @("status=202")

    $rSearch = Invoke-RawHttp -Method "POST" -Url $httpUrl -Body (New-ToolCall 1 "search" '{"query":"wikipedia","limit":3}')
    Check-Any "search" $rSearch.Body $SEARCHED

    $rFetch = Invoke-RawHttp -Method "POST" -Url $httpUrl -Body (New-ToolCall 2 "fetch" '{"url":"https://example.com/"}')
    Check-Any "fetch" $rFetch.Body @('# Example Domain')

    $rGet = Invoke-RawHttp -Method "GET" -Url $httpUrl
    Check-Any "GET returns 405" "status=$($rGet.Status)" @("status=405")

    $rDel = Invoke-RawHttp -Method "DELETE" -Url $httpUrl
    Check-Any "DELETE returns 405" "status=$($rDel.Status)" @("status=405")

    $rCors = Invoke-RawHttp -Method "POST" -Url $httpUrl -Headers @{ "Origin" = "https://site.example" } -Body $INIT
    Check-Any "cross-origin request returns 403" "status=$($rCors.Status)" @("status=403")

    $rReddit = Invoke-RawHttp -Method "POST" -Url $httpUrl -Body (New-ToolCall 3 "fetch" '{"url":"https://www.reddit.com/r/programming/"}')
    if ($rReddit.Body -like "*/r/programming/comments/*") {
        $script:Pass++
        Write-Host "  ok    Reddit bot check"
    } elseif ($rReddit.Body -match "HTTP (403|429)") {
        Write-Host "  skip  Reddit bot check: blocked by Reddit"
    } else {
        $script:Fail++
        Write-Host "  FAIL  Reddit bot check"
    }
} finally {
    if ($httpProc -and -not $httpProc.HasExited) {
        Stop-Process -Id $httpProc.Id -Force
    }
}

Write-Host "http auth"
$authPort = Get-FreeTcpPort
$authUrl = "http://127.0.0.1:$authPort/mcp"
$authProc = Start-Process -FilePath $Binary -ArgumentList @("mcp", "--http", "--host", "127.0.0.1", "--port", "$authPort", "--auth-token", "test-secret-token") -PassThru -WindowStyle Hidden
try {
    $ready = $false
    for ($i = 0; $i -lt 50; $i++) {
        try {
            $probe = Invoke-RawHttp -Method "GET" -Url $authUrl
            if ($probe.Status -eq 401) { $ready = $true; break }
        } catch {}
        Start-Sleep -Milliseconds 150
    }
    if (-not $ready) { throw "Authenticated HTTP MCP server failed to start on $authUrl" }

    $rNoAuth = Invoke-RawHttp -Method "POST" -Url $authUrl -Body '{"jsonrpc":"2.0","id":0,"method":"ping"}'
    Check-Any "missing auth returns 401" "status=$($rNoAuth.Status)" @("status=401")

    $rBadAuth = Invoke-RawHttp -Method "POST" -Url $authUrl -Headers @{ "Authorization" = "Bearer wrong" } -Body '{"jsonrpc":"2.0","id":0,"method":"ping"}'
    Check-Any "wrong auth returns 401" "status=$($rBadAuth.Status)" @("status=401")

    $rGoodAuth = Invoke-RawHttp -Method "POST" -Url $authUrl -Headers @{ "Authorization" = "Bearer test-secret-token" } -Body '{"jsonrpc":"2.0","id":0,"method":"ping"}'
    Check-Any "valid auth returns 200" "status=$($rGoodAuth.Status);body=$($rGoodAuth.Body)" @('status=200;body={"id":0,"jsonrpc":"2.0","result":{}}', 'status=200;body={"jsonrpc":"2.0","id":0,"result":{}}')
} finally {
    if ($authProc -and -not $authProc.HasExited) {
        Stop-Process -Id $authProc.Id -Force
    }
}

Write-Host "$($script:Pass) passed, $($script:Fail) failed"
if ($script:Fail -ne 0) {
    exit 1
}
exit 0
