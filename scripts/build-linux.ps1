$ErrorActionPreference = 'Stop'
$workspace = Split-Path -Parent $PSScriptRoot
Push-Location $workspace
try {
    $tools = Join-Path $workspace '.tmp/linux-build-tools'
    if (!(Test-Path (Join-Path $tools 'ziglang/zig.exe'))) {
        throw 'Instale o Zig: python -m pip install --target .tmp/linux-build-tools ziglang==0.13.0'
    }
    $cc = Join-Path $workspace '.tmp/zig-linux-cc.cmd'
    $ar = Join-Path $workspace '.tmp/zig-linux-ar.cmd'
    Copy-Item deploy/zig-linux-cc.py .tmp/zig-linux-cc.py -Force
    [IO.File]::WriteAllText($cc, "@echo off`r`npython `"%~dp0zig-linux-cc.py`" %*`r`n", [Text.Encoding]::ASCII)
    [IO.File]::WriteAllText($ar, "@echo off`r`n`"%~dp0linux-build-tools\ziglang\zig.exe`" ar %*`r`n", [Text.Encoding]::ASCII)
    $previousLinker = $env:CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER
    $previousCc = $env:CC_x86_64_unknown_linux_gnu
    $previousAr = $env:AR_x86_64_unknown_linux_gnu
    try {
        $env:CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER = $cc
        $env:CC_x86_64_unknown_linux_gnu = $cc
        $env:AR_x86_64_unknown_linux_gnu = $ar
        & ./.tools/dx.exe bundle --package numamatsu-platform --platform web --fullstack --release --locked '@server' --platform server --target x86_64-unknown-linux-gnu
        if ($LASTEXITCODE -ne 0) { throw 'Falha ao compilar o bundle Linux.' }
        $bundle = Join-Path $workspace 'target/dx/numamatsu-platform/release/web'
        $server = Join-Path $bundle 'server'
        if (!(Test-Path $server)) { throw 'Executavel Linux nao encontrado no bundle.' }
        $stream = [IO.File]::OpenRead($server)
        try {
            $magic = New-Object byte[] 4
            [void]$stream.Read($magic, 0, 4)
            if ([BitConverter]::ToString($magic) -ne '7F-45-4C-46') { throw 'O servidor gerado nao e um executavel ELF Linux.' }
        } finally { $stream.Dispose() }
        $artifactDirectory = Join-Path $workspace '.tmp/artifacts'
        New-Item -ItemType Directory -Path $artifactDirectory -Force | Out-Null
        $packagePath = Join-Path $artifactDirectory 'numamatsu-linux.tar.gz'
        & tar -czf $packagePath -C $bundle .
        if ($LASTEXITCODE -ne 0) { throw 'Falha ao empacotar a build.' }
        Get-FileHash $packagePath -Algorithm SHA256
    } finally {
        $env:CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER = $previousLinker
        $env:CC_x86_64_unknown_linux_gnu = $previousCc
        $env:AR_x86_64_unknown_linux_gnu = $previousAr
    }
} finally { Pop-Location }
