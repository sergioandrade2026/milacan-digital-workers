# Operação e deploy

> Este documento preserva o contexto histórico da instalação de origem.
> Para `milacan-digital-workers`, use [Novo destino e CI/CD](NEW_TARGET.md).
> O IP, banco e domínio abaixo não são configurações herdadas do novo repositório.

O destino é `ubuntu@34.230.211.207`, com Docker e Nginx Proxy Manager.
O proxy de `milacandigitalworkers.site` encaminha para `127.0.0.1:8080`; o n8n usa a porta 5678.
O deploy não altera credenciais ou configurações do n8n nem do Proxy Manager. A única associação ao n8n é a rede local de consulta de contexto, sem reinício.

## Atualizar pelo GitHub

1. Edite o código em uma branch pelo GitHub ou por um assistente de código.
2. Abra um pull request para `main` e aguarde `Verify and deploy EC2 / verify`.
3. Faça merge. O workflow compila Dioxus 0.7.10 no runner do GitHub, gera uma
   imagem Docker e envia a versão pronta por SSH à EC2.
4. Acompanhe a execução em **Actions → Verify and deploy EC2**.

Pull requests só verificam o código; o deploy ocorre após um push/merge em `main`.
Também há execução manual em **Run workflow**. Apenas uma implantação por branch
executa por vez. Antes do envio, o runner inicia a imagem com um PostgreSQL
temporário e verifica `/`, `/entrar` e `/cadastro`, incluindo a renderização SSR
real do Dioxus. A verificação de saúde na EC2 também precisa passar; caso falhe, o script
restaura a imagem anterior. Migrações devem ser aditivas e compatíveis com a
versão anterior: o rollback da imagem não desfaz alterações no banco.

## Configuração na EC2

Em `/opt/apps/numamatsu`:

- `compose.yaml`: contêiner da aplicação.
- `.env`: tag imutável da imagem, identificada pelo commit.
- `app.env`: `DATABASE_URL`, `NUMAMATSU_DATABASE_SCHEMA=numamatsu`,
  `NUMAMATSU_ORIGIN=https://milacandigitalworkers.site`, `NUMAMATSU_LOCAL_MAIL=0` e
  `NUMAMATSU_REQUIRE_EMAIL_VERIFICATION=0`. Arquivo privado, fora do Git.
- `data/`: arquivos persistentes de imagens e demais arquivos locais.
- `deployed-revision`: último commit publicado com saúde verificada.

O banco PostgreSQL é o Supabase `cquaguxzhdkuiwhqjcwc`. Use **Connect → Session
pooler**, porta **5432**, em rede IPv4. Percent-encode caracteres especiais da
senha e mantenha TLS ativado (`sslmode=require`). O cliente valida certificado e
hostname. A CA pública Supabase Root 2021 é distribuída com o cliente em
`projects/storage/certs/`, com origem e SHA-256 documentados. As tabelas ficam no schema privado `numamatsu`, separado dos schemas
internos do Supabase e sem exposição pela Data API. A aplicação mantém sua
autenticação, hashes Argon2, sessões e autorização por conta.

O repositório usa os secrets `EC2_HOST`, `EC2_USER`, `EC2_SSH_KEY` e
`EC2_KNOWN_HOSTS`. A chave é exclusiva do pipeline e a chave pública do servidor
é validada; não se usa `StrictHostKeyChecking=no`. A senha do banco não precisa
ser cadastrada no GitHub. O environment é `production`.

```bash
cd /opt/apps/numamatsu
docker compose ps
docker compose logs --tail=100 app
docker compose restart app
```

## Migração de dados SQLite existentes

Os scripts SQLite históricos foram preservados. As novas migrações PostgreSQL
ficam em diretórios `migrations/postgres/`; uma migração aplicada nunca deve ser
editada. A aplicação valida checksums e aplica versões novas sob transação.
Não há limpeza de tabelas no startup ou no deploy.

Para importar uma instalação antiga, mantenha a origem sem escritas durante a
exportação. Inicialize as tabelas com `server migrate` e use o importador explícito:

```bash
python -m pip install 'psycopg[binary]'
# Configure DATABASE_URL no ambiente, sem colocar a senha na linha de comando.
python scripts/import-sqlite.py --core /caminho/core.sqlite3 --portfolio /caminho/portfolio.sqlite3
# Confira as contagens antes de aplicar:
python scripts/import-sqlite.py --core /caminho/core.sqlite3 --portfolio /caminho/portfolio.sqlite3 --apply
```

O importador cria backups consistentes, recusa destino com dados de aplicação e
verifica contagens antes do commit. Históricos de migração SQLite não são
importados como se fossem PostgreSQL. Copie também `images/` para o diretório
persistente do Portfólio e mantenha os backups originais. Nunca envie fixtures de
desenvolvimento para produção como se fossem dados reais.

## Testes locais

Use um PostgreSQL de testes separado. Não aponte `DATABASE_TEST_URL` à produção.
Cada fixture de integração cria um schema isolado no banco de testes.

```powershell
$env:DATABASE_TEST_URL='postgresql://postgres:postgres@127.0.0.1:5432/numamatsu_test?sslmode=disable'
cargo test --workspace --features server -- --test-threads=4
cargo clippy --workspace --features server --all-targets -- -D warnings
cargo fmt --all --check
cargo check -p numamatsu-platform --no-default-features --features web --target wasm32-unknown-unknown
```

As mutações usam locks transacionais separados para core e Portfólio, mantendo
quotas e unicidade sob concorrência. Não combine código que mantenha um lock do
Portfólio e depois tente adquirir o do core: a ordem é core → Portfólio.
O cliente síncrono executa as operações em workers quando chamado pelo runtime
de uma thread do SSR; não usar `block_in_place` nesse modo. Os testes incluem
consultas, transações e liberação da conexão nesse contexto.

## Primeiro acesso administrativo

Na primeira inicialização sem administradores cadastrados, a aplicação cria o
usuário `admin` com a senha inicial `admin`. Entre em `/entrar` e defina uma senha
própria imediatamente. Antes dessa troca, o painel e as APIs protegidas ficam
bloqueados. A nova senha deve ter de 8 a 16 caracteres, com maiúscula, número e
símbolo. O usuário continua sendo `admin`; a senha inicial deixa de funcionar.

Esse provisionamento não altera administradores existentes, nem reativa contas
inativas, e nunca redefine a senha a cada deploy. Para recuperar um administrador
existente, use o comando `server admin EMAIL --reset`, com senha interativa, no
contêiner da aplicação.

## Contexto HTTP do Atendente

Meta e WhatsApp são configurados diretamente no site da Meta e no n8n. A plataforma não recebe webhooks Meta nem envia mensagens. Configure somente a chave de leitura e os filtros do contexto em **Módulos → Atendente Comercial → Configurar**.

A composição cria a rede `milacan-context` e o alias `milacan-platform`. O deploy conecta o único n8n oficial com domínio `n8n.milacandigitalworkers.site` após o healthcheck. Não altera tokens, volumes ou app Meta e não reinicia o n8n. Se não identificar um contêiner único, emite aviso e mantém a alternativa HTTPS. Detalhes e JSON em [integração n8n](../integrations/n8n/README.md).
