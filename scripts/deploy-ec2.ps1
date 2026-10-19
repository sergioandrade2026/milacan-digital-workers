param(
    [string]$InstanceIp = '54.152.141.47',
    [string]$KeyPath = (Join-Path $env:USERPROFILE 'Downloads/numamatsu.pem'),
    [string]$Origin = 'https://numamatsu.site'
)
$ErrorActionPreference = 'Stop'
$workspace = Split-Path -Parent $PSScriptRoot
Push-Location $workspace
try {
    if (!(Test-Path $KeyPath)) { throw 'Chave SSH nao encontrada.' }
    $packagePath = Join-Path $workspace '.tmp/artifacts/numamatsu-linux.tar.gz'
    if (!(Test-Path $packagePath)) { throw 'Gere a build Linux antes de enviar.' }
    $originUri = $null
    if (![Uri]::TryCreate($Origin, [UriKind]::Absolute, [ref]$originUri) -or
        $originUri.Scheme -notin @('http', 'https') -or
        $originUri.UserInfo -or $originUri.Query -or $originUri.Fragment -or
        $originUri.AbsolutePath -ne '/') {
        throw 'Origin deve conter apenas protocolo, host e porta, sem caminho.'
    }
    $Origin = $originUri.GetLeftPart([UriPartial]::Authority)
    $destination = "ubuntu@${InstanceIp}"
    & scp -i $KeyPath -o BatchMode=yes $packagePath deploy/install-ec2-direct.sh "${destination}:~/"
    if ($LASTEXITCODE -ne 0) { throw 'Falha ao enviar o pacote por SCP.' }
    & ssh -i $KeyPath -o BatchMode=yes $destination "bash ~/install-ec2-direct.sh ~/numamatsu-linux.tar.gz '$Origin'"
    if ($LASTEXITCODE -ne 0) { throw 'Falha na instalacao ou verificacao do servico.' }
    $expected = (Get-FileHash $packagePath -Algorithm SHA256).Hash.ToLowerInvariant()
    $remoteHash = & ssh -i $KeyPath -o BatchMode=yes $destination 'sha256sum ~/numamatsu-linux.tar.gz'
    if ($LASTEXITCODE -ne 0 -or !$remoteHash.StartsWith($expected)) { throw 'SHA-256 local e remoto nao coincidem.' }
    Write-Output 'Upload, instalacao, resposta HTTP local e SHA-256 verificados.'
    Write-Output "Endereco: $Origin/"
} finally { Pop-Location }
