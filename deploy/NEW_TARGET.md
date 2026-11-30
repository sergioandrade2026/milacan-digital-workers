# Novo destino — Milacan Digital Workers

## Estado da preparação

- Origem do código: `sergioandrade2026/numamatsu`, branch `main`, commit
  `7e285e1d94236a5e59a401dbf90501b0e93fbd63`.
- Repositório de destino: `sergioandrade2026/milacan-digital-workers`, privado.
- O pipeline `Milacan Digital Workers CI/CD` verifica PRs e pushes na `main`.
- A implantação fica desativada até a variável de repositório `CD_ENABLED` ter o
  valor `true`. Sem isso, o CI roda e o job de deploy aparece como ignorado.
- O IP, domínio e credenciais da nova AWS ainda precisam ser fornecidos.

## 1. Publicar a cópia no GitHub

O repositório deve ser criado como **privado e vazio**, sem README, licença ou
`.gitignore`. A conexão usada pelo assistente precisa ter acesso de escrita a ele.
Não publique a cópia por cima do repositório de origem.

O checkout preparado tem o remote `origin` apontando para o novo repositório.
Depois de confirmar o acesso, publique a branch com histórico:

```bash
git remote -v
git push origin main
```

As branches históricas de diagnóstico, recuperação e experimentação não precisam
ser publicadas para migrar o aplicativo. O histórico completo da `main` permanece.

## 2. Preparar a nova máquina

Quando o acesso for fornecido, conferir sistema operacional, memória, disco,
portas ocupadas e serviços existentes antes de instalar algo. O build ocorre no
runner do GitHub; a máquina de destino executa a imagem pronta.

Pré-requisitos do destino Linux:

- Docker Engine e plugin Docker Compose v2.
- `bash`, `curl`, `python3`, `flock` e acesso SSH.
- Usuário de implantação autorizado a executar Docker e os comandos `sudo` do
  script de deploy sem interação.
- Conexão com um PostgreSQL apropriado para este projeto, com TLS e certificado
  verificados. O banco da instalação atual não é selecionado automaticamente.
- Proxy HTTPS encaminhando o domínio escolhido para `127.0.0.1:8080`.
- Acesso externo ao SSH conforme a política da máquina; portas 80/443 para o
  proxy. PostgreSQL não precisa ser exposto publicamente na máquina da aplicação.

Preparar `/opt/apps/numamatsu` para o usuário de implantação. O nome interno foi
mantido para compatibilidade com os scripts existentes e não depende do nome do
repositório. Criar ali um `app.env` privado com as configurações do novo destino:

```dotenv
DATABASE_URL=postgresql://USUARIO:SENHA_CODIFICADA@HOST:5432/BANCO?sslmode=require
NUMAMATSU_DATABASE_SCHEMA=milacan_digital_workers
NUMAMATSU_ORIGIN=https://DOMINIO-DO-NOVO-DESTINO
NUMAMATSU_DOMAIN_TARGET=DOMINIO-DO-NOVO-DESTINO
NUMAMATSU_LOCAL_MAIL=0
NUMAMATSU_REQUIRE_EMAIL_VERIFICATION=0
```

Substituir os placeholders no servidor, sem colocar credenciais no Git. O schema
deve ser deliberadamente escolhido. Se for necessária uma migração da instalação
atual, alinhar banco, arquivos persistentes, segredos de criptografia e janela de
troca antes do primeiro deploy; esta preparação não executa essa migração.

A imagem roda como UID/GID `10001`, com dados em `data/core` e `data/portfolio`.
O script de implantação ajusta os diretórios persistentes e aplica migrações.
O proxy deve usar o mesmo endereço definido em `NUMAMATSU_ORIGIN` e na variável
`PUBLIC_ORIGIN` do Actions. O serviço fica em loopback; não exponha 8080 diretamente.

## 3. Configurar o GitHub Actions

No **novo repositório**, criar o environment `production` e configurar os seguintes
secrets nele ou no próprio repositório:

| Secret | Conteúdo |
| --- | --- |
| `EC2_HOST` | IP público ou hostname da nova máquina, sem protocolo ou porta |
| `EC2_USER` | Usuário SSH da nova máquina |
| `EC2_SSH_KEY` | Chave privada exclusiva de implantação, cuja pública foi autorizada no destino |
| `EC2_KNOWN_HOSTS` | Chave pública SSH do destino em formato known_hosts, com fingerprint confirmado por canal confiável |

Os valores de secrets do repositório original não são clonados pelo Git.
A senha do PostgreSQL e as configurações de runtime ficam no `app.env` do servidor.
Não enviar chaves privadas para commits, issues ou logs.

Em **Settings → Secrets and variables → Actions → Variables**, definir variáveis
de **repositório**:

| Variável | Valor inicial/final |
| --- | --- |
| `PUBLIC_ORIGIN` | URL pública da nova instalação, preferencialmente HTTPS e sem caminho |
| `CD_ENABLED` | `false` durante a preparação; `true` somente quando o destino estiver pronto |
| `SETUP_N8N_CONTEXT` | `false`; habilitar somente após revisar o domínio e a identificação do n8n no novo destino |
| `SETUP_CUSTOM_DOMAINS` | `false`; habilitar somente após adaptar e testar a configuração Caddy para o novo domínio |
| `LEGACY_MAINTENANCE_ENABLED` | Manter ausente ou `false`; os workflows históricos de recuperação/reset ainda exigem revisão para o novo destino |

`CD_ENABLED` precisa ser uma variável de repositório, pois controla a seleção do
job antes de carregar o environment `production`.

Os recursos opcionais n8n e HTTPS de domínios próprios tinham referências ao
domínio de origem. Eles ficam desativados nesta preparação para não executar
configurações antigas no novo destino. O proxy HTTPS do domínio principal pode
ser configurado separadamente. Revisar esses recursos ao receber os dados reais.

## 4. Primeiro deploy e atualizações

1. Confirmar que os testes do primeiro push passaram.
2. Preparar servidor, proxy, banco e `app.env`.
3. Preencher secrets e `PUBLIC_ORIGIN` do novo repositório.
4. Definir `CD_ENABLED=true`.
5. Em **Actions → Milacan Digital Workers CI/CD → Run workflow**, escolher `main`.
6. Acompanhar `verify` e `deploy`. O pipeline valida a configuração, compila
   Dioxus, testa a imagem, envia por SSH e confere a saúde interna e a URL pública.
7. Conferir o commit em `/opt/apps/numamatsu/deployed-revision` e testar a aplicação.

Depois disso, merges e pushes em `main` implantam automaticamente. PRs apenas
executam verificações. A chave SSH do destino é verificada; o pipeline não usa
`StrictHostKeyChecking=no`.

Quando chegar a hora de usar a máquina do professor, preparar o novo destino,
planejar os dados e trocar esses valores de destino. Se só houver um ambiente
ativo por vez, não é necessário manter uma dependência de implantação com o
repositório `numamatsu`.
