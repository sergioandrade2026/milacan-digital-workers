param([string]$BaseUrl = 'http://localhost:8080')
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Net.Http
$handler = [Net.Http.HttpClientHandler]::new()
$handler.AllowAutoRedirect = $false
$client = [Net.Http.HttpClient]::new($handler)
$client.Timeout = [TimeSpan]::FromSeconds(15)
try {
    $cases = @(@{Path='/';Status=200},@{Path='/entrar';Status=200},@{Path='/cadastro';Status=200},@{Path='/app';Status=303},@{Path='/admin';Status=303},@{Path='/app/perfil';Status=303},@{Path='/data/core.sqlite3';Status=404},@{Path='/data/mail';Status=404},@{Path='/pagina-inexistente';Status=404})
    foreach ($case in $cases) {
        $response = $client.GetAsync($BaseUrl.TrimEnd('/') + $case.Path).GetAwaiter().GetResult()
        $body = $response.Content.ReadAsStringAsync().GetAwaiter().GetResult()
        if ([int]$response.StatusCode -ne $case.Status) {throw "$($case.Path): esperado $($case.Status), recebido $([int]$response.StatusCode)"}
        if ($case.Status -eq 303) {
            if ([string]$response.Headers.Location -ne '/entrar') {throw 'Destino de autenticação incorreto'}
            if ([string]$response.Headers.CacheControl -ne 'no-store') {throw 'Resposta privada pode ser cacheada'}
        }
        if ($body.Contains('SQLite format 3')) {throw 'Arquivo privado exposto'}
        if ($response.Headers.GetValues('X-Frame-Options') -notcontains 'DENY') {throw 'Proteção contra framing ausente'}
        if ($case.Path -eq '/') {
            $styles = [regex]::Matches($body,'href="([^"<>]*\.css)"')
            if ($styles.Count -lt 2) {throw 'Assets de estilo não encontrados'}
            foreach ($style in $styles) {
                $uri = [Uri]::new([Uri]$BaseUrl,$style.Groups[1].Value)
                $asset = $client.GetAsync($uri).GetAwaiter().GetResult()
                if (-not $asset.IsSuccessStatusCode) {throw "CSS indisponível: $uri"}
            }
        }
        Write-Output "OK $($case.Status) $($case.Path)"
        $response.Dispose()
    }
} finally {$client.Dispose();$handler.Dispose()}
