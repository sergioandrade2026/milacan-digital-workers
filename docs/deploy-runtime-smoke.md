# Teste de inicialização da imagem antes do deploy

O workflow executa `bash deploy/smoke-runtime.sh numamatsu-platform:$GITHUB_SHA` após criar a imagem e antes de acessar a EC2.

A aplicação exige TLS para PostgreSQL fora do loopback, inclusive um banco em outro container. O teste anterior iniciava `postgres:17` sem TLS e informava `sslmode=disable`; a aplicação recusava essa conexão e encerrava antes de atender às páginas. Isso foi reproduzido em Docker local: saída 1, tentativas de conexão recusadas e pool indisponível.

O teste agora gera uma CA temporária e um certificado com SAN para o hostname do banco, inicia o PostgreSQL com TLS e monta somente o certificado público da CA na aplicação. `SSL_CERT_FILE` fica restrito ao container de teste. Não altera os certificados, as credenciais nem a política de conexão da produção.

A imagem normaliza a leitura dos arquivos públicos pelo usuário sem privilégios, inclusive quando o diretório de build usa umask restritivo. A raiz continua somente leitura; os diretórios temporários e de dados são montagens limitadas.

Verificações reais:

- Inicialização com usuário sem privilégios, capabilities removidas, no-new-privileges, raiz read-only e limites de processos/memória/CPU.
- Páginas `/`, `/entrar` e `/cadastro`, além do Host da plataforma.
- Sessão PostgreSQL efetivamente cifrada, conferida em `pg_stat_ssl`.
- Uma segunda instância, sem confiança na CA e com URL solicitando conexão sem TLS, deve encerrar com erro: a aplicação continua impondo TLS e rejeitando certificado não confiável.
- Falhas de inicialização imprimem estado, código de saída, OOM e logs dos containers antes da limpeza. O teste interrompe a espera se o processo já morreu.

Validação local: a falha anterior foi reproduzida com a imagem Ubuntu 24.04 e o binário de desenvolvimento já disponível; o script corrigido passou com PostgreSQL 17 real em Docker, incluindo a rejeição da CA não confiável. A imagem release atual será compilada e submetida ao mesmo script no GitHub Actions. Nenhuma infraestrutura publicada foi acessada nesses testes.
