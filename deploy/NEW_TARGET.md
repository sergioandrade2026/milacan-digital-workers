# Milacan Digital Workers — implantação EC2

O repositório implanta em `https://milacandigitalworkers.site` (`32.194.118.224`),
com usuário SSH `ubuntu` e environment `production`.
Pushes na `main` executam as verificações e, com `CD_ENABLED=true`, o deploy.
Pull requests executam apenas verificações. O build da imagem ocorre no GitHub.

## Infraestrutura

- Docker 29.1.3 e Compose 2.40.3.
- Caddy 2.11.9 termina HTTPS em 80/443.
- Aplicação: `127.0.0.1:8080`, diretório `/opt/apps/numamatsu`.
- n8n 2.43.7: `127.0.0.1:5678`, domínio `n8n.milacandigitalworkers.site`.
- Nginx Proxy Manager 2.16.0: portas locais 81, 8081 e 4443.
- Nginx do sistema permanece desativado; Caddy ocupa as portas públicas.
- Aplicação e n8n compartilham a rede Docker `milacan-context`.

O nome interno Numamatsu foi preservado para compatibilidade.
A aplicação usa o mesmo PostgreSQL/Supabase e schema `numamatsu` da origem,
por decisão do proprietário. Alterações de dados e migrações afetam os dois sites.
Os arquivos persistentes e o SQLite do n8n foram copiados; não há sincronização
contínua entre os discos. O n8n mantém 6 workflows e 8 credenciais da cópia inicial,
com 1 workflow ativo em ambas as instâncias por decisão do proprietário.

## GitHub Actions

Segredos de repositório: `EC2_HOST`, `EC2_USER`, `EC2_SSH_KEY`, `EC2_KNOWN_HOSTS`.
A chave do Actions é exclusiva deste destino. A chave SSH do servidor foi
verificada pelo acesso já autenticado; o workflow exige verificação estrita.
O `DATABASE_URL` fica somente em `/opt/apps/numamatsu/app.env` no servidor.

Variáveis de repositório:

| Variável | Valor |
| --- | --- |
| `PUBLIC_ORIGIN` | `https://milacandigitalworkers.site` |
| `CD_ENABLED` | `true` após validar a infraestrutura |
| `SETUP_N8N_CONTEXT` | `true` |
| `SETUP_CUSTOM_DOMAINS` | `false` até validar HTTPS do subdomínio n8n |
| `LEGACY_MAINTENANCE_ENABLED` | ausente/desativada |

Os scripts de proxy, recuperação e identificação do n8n usam o novo domínio.
Os workflows de manutenção continuam bloqueados pela variável própria.

## Operação

Consulte o workflow `Milacan Digital Workers CI/CD` em Actions para acompanhar
as etapas `verify` e `deploy`. O script serializa deploys, testa a imagem,
aplica as migrações e verifica a saúde do contêiner e a URL pública.
A revisão instalada fica em `/opt/apps/numamatsu/deployed-revision`.

O registro DNS A de `n8n.milacandigitalworkers.site` deve apontar para
`32.194.118.224`; o Caddy emite o certificado quando o DNS estiver disponível.
Até lá, o n8n pode ser acessado por túnel SSH, mantendo a porta 5678 em loopback.
