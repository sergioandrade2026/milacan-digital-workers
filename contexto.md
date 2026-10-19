# Numamatsu

Fonte única de especificações para mantenedores e agentes. Plataforma modular pt-BR em `numamatsu.site`; identidade da plataforma independente da marca dos clientes. Não restaurar a aplicação legada.

## Produto e regras

- Oferta pública: somente **Basic com Portfólio**. Publicar novos planos apenas com módulos já implementados. WMS, pagamentos reais, entrega externa de e-mail e domínios personalizados permanecem futuros; não anunciá-los como disponíveis.
- Rotas: `/` apresentação comercial; `/entrar`, `/cadastro`; cliente `/app/perfil`; administração `/admin`; Portfólio `/app/portfolio`; publicação `/p/<slug>`. Sessão ativa redireciona páginas de entrada para o painel correspondente. Logout revoga sessão e expira cookies.
- Cadastro individual/corporativo cria usuário, conta, proprietário e um plano Basic. Exigir nome completo, e-mail, senha, CPF ou razão social/CNPJ/responsável, telefone e endereço completo; somente nome fantasia e complemento opcionais. Validar no navegador e servidor. CPF/CNPJ e e-mail normalizados únicos; identificador de usuário opaco, único e imutável. Login por e-mail/identificador. Senha: 8–16 caracteres, maiúscula ASCII, número e símbolo, sem espaços.
- Identidade pode participar de várias contas; servidor resolve conta e permissões pela sessão. Alterações de e-mail/senha exigem senha atual, rotacionam sessão corrente e revogam as demais; recuperação revoga todas. Confirmação de e-mail configurável, sem entrega externa implementada.
- Admin global provisionado por CLI, nunca por cadastro público. Navegação: **Clientes → Planos → Módulos**. Gerir cadastros, estados de conta/usuário, assinaturas, tipos de conta, limites e disponibilidade; proteger último administrador e proprietário. Não retornar senhas/hashes.
- Cliente: **Meu perfil → Planos → Módulos → aplicações habilitadas**. Perfil inclui cadastro e acesso; equipe/permissões pertencem à conta. Uma assinatura vigente; downgrade exige uso dentro dos limites. Limites versionados preservam contratos; direitos de módulos têm efeito imediato. Contratação demonstrativa somente se habilitada, sem cobrança.
- Módulo exige implementação, disponibilidade global, inclusão no plano, ativação pela conta e permissão do integrante. Desativação global desliga ativações; reativação não as restaura. Remoção retira direitos/ativações e preserva dados; bootstrap não restaura módulo removido. Auditar alterações.
- Portfólio por conta: CRUD de produtos/serviços e categorias/subcategorias. Item exige nome, descrição, categoria principal e imagem; subcategoria, SKU, atributos, preço e estoque opcionais. Preço em centavos; ausência não significa zero. SKU único por conta. Validar hierarquia, duplicidades, ciclos e dependências antes de editar/excluir categorias.
- Imagens PNG/JPEG/WebP decodificadas e validadas, até 5 MB e 4096×4096; nomes opacos, upload em blocos, arquivos fora de assets públicos. Persistir imagens em `NUMAMATSU_PORTFOLIO_DATA_DIR/images/<conta>/`; acesso público exige publicação e elegibilidade da conta/módulo.
- Publicação: slug único `/p/<slug>`, marca, Sobre, Contato, templates Executivo/Minimalista e paletas Grafite/Oceano/Champagne. Somente itens ativos selecionados. Preço/estoque/SKU inicialmente ocultos e removidos da resposta pública pelo servidor. Rota `/p/slug` não é destino DNS.

## Implementação e operação

- Rust 2021, Dioxus **0.7.10**, Tailwind; workspace com um processo. `apps/platform`: HTTP/UI/composição; `projects/core`: identidade, contas, permissões, administração, planos e auditoria; `contracts`: contratos; `ui`: componentes; `portfolio`: catálogo/publicação/mídia; `catalog` e `wms`: reservas internas. Infraestrutura compartilhada de banco separada do domínio. Regras fora das telas, SQL parametrizado e isolamento obrigatório por conta.
- Organização por funcionalidade: `domain` regras/tipos, `application` casos de uso, `ports` contratos, `infrastructure` persistência. Módulos não consultam tabelas do core; HTTP resolve sessão antes de chamar casos de uso. Core sem servidor: `cargo check -p numamatsu-core`. CSS pré-compilado em `apps/platform/assets`; para regenerar Tailwind, executar `npm install` e `npm run css` em `apps/platform`. Node não é necessário em produção.
- Banco atual: **SQLite** (`data/core.sqlite3` e `projects/portfolio/data/portfolio.sqlite3`); imagens no diretório do Portfólio. `NUMAMATSU_DATA_DIR` e `NUMAMATSU_PORTFOLIO_DATA_DIR` alteram os caminhos. Preservar dados existentes e fazer backup consistente antes de migrações; migrações aplicadas têm checksum e não devem ser editadas.
- **Tarefa futura para Claude Code:** substituir SQLite por PostgreSQL hospedado no Supabase, projeto `kpalnmqzmkxbrsospuyc`, com migrações, transações, isolamento e testes. Supabase é o destino PostgreSQL, não um banco distinto dele. O `.env` contém somente uma conexão de referência com `[YOUR-PASSWORD]`, não é usado pela versão SQLite e fica fora do Git. Nenhuma limpeza/migração remota foi executada nesta entrega. Revalidar escopo da limpeza antes de executá-la; preservar schemas internos e nunca limpar no startup/deploy. Nunca versionar senhas/chaves.
- Segurança: Argon2id; tokens aleatórios armazenados como hash, expiração e uso único; rate limit; cookies HttpOnly/SameSite/Secure com `__Host-` em HTTPS; CSRF/Origin; autorização por operação; auditoria; transações e quotas concorrentes; validação de mídia/caminhos; backups restauráveis. Não expor dados por assets, cache compartilhado ou API pública do Supabase.
- UX responsiva, acessível e pt-BR; marca azul/índigo/ciano; dashboard administrativo distinto do cliente. Botões, foco, labels, estados de carregamento e erros acionáveis. Apresentação comercial apenas com capacidades reais, sem percentuais/garantias não medidos. Bloquear menu de contexto/cópia fora de campos editáveis, preservando acessibilidade e edição. HTML semântico, metadados, canonical público e `noindex` privado. Dados iniciais SSR via `use_server_future`.
- Local: `scripts/serve-platform.ps1` ou `.cmd`; origem `http://localhost:8080`. Admin: `cargo run -p numamatsu-platform --features server -- admin EMAIL` (senha interativa); `--reset` apenas para admin existente. `local-admin` permite `admin/admin` exclusivamente em debug e origem localhost; não provisionar automaticamente nem usar essa senha em produção.
- EC2: Ubuntu x86_64, `ubuntu@54.152.141.47`; aplicação `~/projeto/current`, releases em `~/projeto/releases`, ambiente `~/projeto/platform.env`, arquivos persistentes em `~/projeto/data`. Serviço `numamatsu-direct`, bind `127.0.0.1:8080`; Caddy 80/443 com Let's Encrypt, HTTPS `https://numamatsu.site`, HTTP 308 preservando URI e IP HTTP 421. Modelos em `deploy/`; build Linux no Windows com Zig/WSL e envio por `scripts/deploy-ec2.ps1`. `systemctl daemon-reload` após alterar unidade. Não publicar dados/segredos no pacote.
- Verificar mudanças com testes pertinentes, formatação, Clippy server e build web/wasm. Cobrir autenticação, rollback, unicidade, isolamento, quotas concorrentes e catálogo. Registrar falhas e limitações; não apresentar verificações antigas como atuais.
- Entrega atual: preparar código/documentação local; usuário fará build local. Só depois de aprovado, enviar ao GitHub. Manutenção posterior por Claude Code/GitHub Actions; contexto e manual devem acompanhar cada mudança. Não publicar/deployar automaticamente nesta etapa.
- Repositório de destino: `https://github.com/sergioandrade2026/numamatsu`. Auditoria EC2 em 18/10/2026: pacote histórico local/remoto SHA-256 `1f022a9c6e13d92ed5e262c2447ef1c5884e440278dfc2fd67350d552087442f`; executável histórico local/em execução `6a075de17ac38c0a8a6f12b97b9b42c19778fc033302558145425f5e23d6515a`. Caddy/instalador HTTPS iguais aos remotos; instalador local já incorpora origem HTTPS e bind privado; modelo `deploy/numamatsu-direct.service` corresponde à unidade remota. EC2 contém binário/assets, sem checkout do fonte: igualdade do pacote histórico não comprova igualdade byte a byte do fonte atual. Scripts `.sh` devem usar LF, garantido por `.gitattributes`. Evidências temporárias em `.tmp/ec2-audit`, fora do Git.
- Build Linux release atual validado em 18/10/2026: pacote `facffbde83c7d9dc6c99b820c6509000df4758ac2f2c47748ddf39e10fa00ca6`, executável `708f4ad981cee24686e3a92649ac0e72ec24b266f5f1670fbf96b32a6de65993`. Os cinco assets gerados são idênticos aos do pacote publicado. Novo servidor testado na própria EC2 com porta/diretório/banco temporários: `/`, `/entrar`, `/cadastro` 200; `/admin`, `/app/perfil` 303; CSS/JS servidos e banco SQLite criado. Ambiente temporário encerrado/removido; produção preservada. O serviço remoto já sinalizava `NeedDaemonReload=yes`; não executar alterações na produção sem solicitação.
- Verificação desta organização (18/10/2026): 20 testes passaram; Clippy server sem avisos; formatação e sintaxe dos scripts PowerShell verificadas. SQLite mantido; EC2 e Supabase não foram alterados.

## Comandos de referência

```powershell
# Desenvolvimento (Dioxus CLI em .tools/dx.exe)
.\scripts\serve-platform.ps1
# Verificação
cargo test --workspace --features server
cargo clippy --workspace --features server --all-targets -- -D warnings
cargo fmt --all --check
cargo check -p numamatsu-platform --no-default-features --features web --target wasm32-unknown-unknown
# Bundle de produção local
.\.tools\dx.exe bundle --package numamatsu-platform --platform web --fullstack --release --locked
# Linux: requer target x86_64-unknown-linux-gnu e Zig 0.13.0
.\scripts\build-linux.ps1
# Enviar à EC2 somente quando solicitado
.\scripts\deploy-ec2.ps1
```

O build Linux usa `python -m pip install --target .tmp/linux-build-tools ziglang==0.13.0` e `rustup target add x86_64-unknown-linux-gnu`. Pacote gerado em `.tmp/artifacts/numamatsu-linux.tar.gz`. A implantação preserva `platform.env`, bancos e imagens. Caddy: modelo `deploy/Caddyfile`, instalação por `deploy/install-ec2-https.sh`. Diagnóstico via SSH: `sudo systemctl status numamatsu-direct caddy --no-pager` e `sudo journalctl -u numamatsu-direct -n 100 --no-pager`. O ambiente da EC2 pode exigir `sudo systemctl daemon-reload` por alteração de unidade já existente; esta entrega não altera serviços remotos.

## Última especificação — manual obrigatório

Deve existir **`manual.md` na raiz**, com manual completo de usuário da plataforma, seus fluxos, permissões, limitações e instruções de uso. Toda adição ou remoção de funcionalidade no código exige atualizar o manual na mesma entrega. **Somente o texto referente à última atualização deve estar em verde; todo o restante deve estar em preto normal.** Usar marcação HTML de cor, remover o verde da atualização anterior e preservar sua informação no corpo quando ainda aplicável. Renderizadores que sanitizam estilos, como o GitHub, podem não exibir as cores; manter também data e identificação textual da última atualização.
