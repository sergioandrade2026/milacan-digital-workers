# Milacan — especificação vigente

## Especificação vigente — 16/11/2026

- Plataforma exclusiva da Milacan, sem planos ou assinaturas. O administrador controla módulos, e a conta ativa os recursos liberados. Dados históricos são preservados.
- Meta e WhatsApp são configurados pelo usuário no site da Meta e no n8n. Remover da plataforma as telas/APIs de App ID, App Secret, Configuration ID, WABA, conexão OAuth/Embedded Signup, callback, verify token, relay e workers de mensagens. Nenhuma chamada à Meta deve ser necessária para salvar filtros ou consultar contexto.
- Fluxo: **WhatsApp Trigger → filtro de mensagem de texto → POST HTTP de contexto → AI Agent/Gemini → Send message**. Remetente e texto vêm do gatilho original, sem roteamento de clientes. Notificações de entrega/leitura não geram resposta.
- `POST /api/v1/attendant/solicitar-contexto-service` e `/api/v1/attendant/context` retornam JSON puro, sem corpo obrigatório. Autenticação por `Authorization: Bearer nms_…`, com hash no banco, rotação/revogação e expiração de 90 dias. A chave resolve somente a conta Milacan já vinculada; chaves `nma_…` continuam restritas à mesma conta. Não aceitar grants Meta `nmc_…` nem seleção de telefone/empresa por header. Sessão do navegador não substitui a chave.
- Preservar filtros de categorias, itens excluídos, publicação, módulos e campos. Preços/estoque exigem Financeiro/WMS e permissão de exibição/compartilhamento por item. Campos bloqueados não são enviados. Contexto pausado, conta/módulo bloqueado ou credencial revogada/expirada impedem a consulta. Limite de 60 consultas/minuto, JSON minificado/gzip/no-store. Sem telefone obrigatório ou conexão Meta para liberar contexto.
- O n8n consulta a cada mensagem, não mantém cópia do catálogo e envia a resposta diretamente pelo nó WhatsApp. As execuções do exemplo não são persistidas. Falhas HTTP interrompem o fluxo, sem usar contexto anterior.
- A composição Docker cria `milacan-context`, com alias `milacan-platform` para a plataforma. O deploy associa somente o único n8n oficial configurado para `n8n.numamatsu.site`, após healthcheck, sem reiniciar ou reconfigurar credenciais. URL interna: `http://milacan-platform:8080/api/v1/attendant/solicitar-contexto-service`; alternativa HTTPS pública preservada. `localhost` do n8n não é a plataforma. Associação da rede deve ser preservada na composição do n8n quando ele for recriado.
- `integrations/n8n/Milacan.json` é o arquivo enviado pelo usuário atualizado, preservando referências de credenciais, modelo Gemini, número, destinatário e nós existentes. O novo nó HTTP exige seleção de credencial Header Auth. Os modelos genéricos e o download administrativo não contêm referências pessoais. Todos são exportados inativos até configuração/publicação.
- Marca Milacan; manter nomes técnicos, domínio, crates, schema, variáveis e volumes existentes por compatibilidade. Schemas e migrações Meta históricos ficam preservados, mas não registram endpoints ou workers ativos. Não apagar dados financeiros ou catálogos.
- Pix Inter PJ continua exclusivamente produção, com credenciais/certificados administrados na plataforma, MFA e confirmação bancária autenticada. Não alterar essa integração ao simplificar o Atendente.

## Produto e regras

- Instalação exclusiva da **Milacan**, sem ofertas de planos. Os módulos são liberados pela administração. Pix de produção depende de credenciais Inter PJ válidas; entrega externa de e-mail permanece dependente de integração própria.
- Rotas: `/` apresentação comercial; `/entrar`, `/cadastro`; cliente `/app/perfil`; administração `/admin`; Portfólio `/app/portfolio`; publicação `/p/<slug>`, com páginas `/sobre`, `/contato`, `/produtos/<id>` e `/servicos/<id>`. Sessão ativa redireciona páginas de entrada para o painel correspondente. Logout revoga sessão e expira cookies.
- Cadastro individual/corporativo cria usuário, conta, proprietário sem assinatura ou plano. Exigir nome completo, e-mail, senha, CPF ou razão social/CNPJ/responsável, telefone e endereço completo; somente nome fantasia e complemento opcionais. Validar no navegador e servidor. CPF/CNPJ e e-mail normalizados únicos; identificador de usuário opaco, único e imutável. Login por e-mail/identificador. Senha: 8–16 caracteres, maiúscula ASCII, número e símbolo, sem espaços.
- Identidade pode participar de várias contas; servidor resolve conta e permissões pela sessão. Alterações de e-mail/senha exigem senha atual, rotacionam sessão corrente e revogam as demais; recuperação revoga todas. Confirmação de e-mail configurável, sem entrega externa implementada.
- Admin global provisionado por CLI, nunca por cadastro público. Navegação: **Dashboard → Usuários → Módulos**. Gerir cadastros, estados de conta/usuário, tipos de conta e disponibilidade dos módulos; proteger último administrador e proprietário. Não retornar senhas/hashes.
- Cliente: **Meu perfil → Módulos → aplicações habilitadas**. Perfil inclui cadastro e acesso; equipe/permissões pertencem à conta. Sem assinaturas, contratação demonstrativa ou quotas comerciais; os módulos são liberados pelo administrador.
- Módulo exige implementação, disponibilidade global, ativação pela conta e permissão do integrante. Desativação global desliga ativações; reativação não as restaura. Remoção retira direitos/ativações e preserva dados; bootstrap não restaura módulo removido. Auditar alterações.
- Portfólio por conta: CRUD de produtos/serviços e categorias/subcategorias. Item exige nome, tipo, descrição e categoria principal; ID automático; imagem, subcategoria, atributos, preço opcional; saldo gerido exclusivamente no WMS. Preço em centavos; ausência não significa zero. UUID único global. Validar hierarquia, duplicidades, ciclos e dependências antes de editar/excluir categorias.
- Imagens PNG/JPEG/WebP decodificadas e validadas, até 5 MB e 4096×4096; nomes opacos, upload em blocos, arquivos fora de assets públicos. Persistir imagens em `NUMAMATSU_PORTFOLIO_DATA_DIR/images/<conta>/`; acesso público exige publicação e elegibilidade da conta/módulo.
- Publicação: slug único `/p/<slug>`, marca, Sobre, Contato, templates Executivo/Minimalista e paletas Grafite/Oceano/Champagne. Somente itens ativos selecionados. Preço/estoque inicialmente ocultos e removidos da resposta pública pelo servidor; UUID automático sempre público. Rota `/p/slug` não é destino DNS.

## Implementação e operação

- Rust 2021, Dioxus **0.7.10**, Tailwind; workspace com um processo. `apps/platform`: HTTP/UI/composição; `projects/core`: identidade, contas, permissões, administração e auditoria; `contracts`: contratos; `ui`: componentes; `portfolio`: catálogo/publicação/mídia; `catalog`: reserva interna; `wms`: estoque, reposição, notificações e POST ao fornecedor. Infraestrutura compartilhada de banco separada do domínio. Regras fora das telas, SQL parametrizado e isolamento obrigatório por conta.
- Organização por funcionalidade: `domain` regras/tipos, `application` casos de uso, `ports` contratos, `infrastructure` persistência. Módulos não consultam tabelas do core; HTTP resolve sessão antes de chamar casos de uso. Core sem servidor: `cargo check -p numamatsu-core`. CSS pré-compilado em `apps/platform/assets`; para regenerar Tailwind, executar `npm install` e `npm run css` em `apps/platform`. Node não é necessário em produção.
- Banco: **PostgreSQL/Supabase**, projeto `cquaguxzhdkuiwhqjcwc`, schema privado `numamatsu`. `DATABASE_URL` é obrigatória, conexão Session pooler/5432 em IPv4 e TLS validado. Credenciais só no ambiente do servidor, nunca no Git ou navegador. Infraestrutura compartilhada em `projects/storage`; sem fallback SQLite. Migrações históricas SQLite preservadas; baselines PostgreSQL em `migrations/postgres/`. Checksums imutáveis, transações e locks por schema/funcionalidade. Importação explícita com backup via `scripts/import-sqlite.py`, nunca limpeza no startup/deploy. Imagens continuam em armazenamento persistente local.
- Segurança: Argon2id; tokens aleatórios armazenados como hash, expiração e uso único; rate limit; cookies HttpOnly/SameSite/Secure com `__Host-` em HTTPS; CSRF/Origin; autorização por operação; auditoria; transações e quotas concorrentes; validação de mídia/caminhos; backups restauráveis. Não expor dados por assets, cache compartilhado ou API pública do Supabase.
- UX responsiva, acessível e pt-BR; marca azul/índigo/ciano; dashboard administrativo distinto do cliente. Botões, foco, labels, estados de carregamento e erros acionáveis. Apresentação comercial apenas com capacidades reais, sem percentuais/garantias não medidos. Bloquear menu de contexto/cópia fora de campos editáveis, preservando acessibilidade e edição. HTML semântico, metadados, canonical público e `noindex` privado. Dados iniciais SSR via `use_server_future`.
- Local: `scripts/serve-platform.ps1` ou `.cmd`; origem `http://localhost:8080`. Admin: `cargo run -p numamatsu-platform --features server -- admin EMAIL` (senha interativa); `--reset` apenas para admin existente. Na inicialização normal, uma instalação sem nenhum administrador recebe `admin/admin`, com troca obrigatória de senha em `/admin/primeiro-acesso` antes de liberar APIs e painel. Reinicializações nunca recriam ou redefinem administradores existentes, mesmo inativos. `local-admin` continua sendo um provisionamento explícito exclusivamente em debug e localhost.
- EC2 atual: Ubuntu x86_64, `ubuntu@34.230.211.207`, volume EBS 20 GiB. Aplicações Docker separadas: plataforma `/opt/apps/numamatsu` → `127.0.0.1:8080`; n8n `/opt/apps/n8n` → `127.0.0.1:5678`; Nginx Proxy Manager `/opt/apps/nginx-proxy-manager`, portas públicas 80/443 e painel 81. Não alterar n8n/painel ao publicar a plataforma.
- CI/CD: `.github/workflows/deploy.yml` testa PRs e publica pushes/merges em `main`. Build Dioxus no runner Ubuntu 24.04; imagem Docker enviada por SSH; deploy com healthcheck e rollback de imagem. Segredos SSH criptografados no GitHub; `DATABASE_URL` somente na EC2 em `app.env`. Documentação operacional em `deploy/README.md`. Mudanças futuras devem atualizar este contexto. Atualizar também o manual quando houver mudança no uso da plataforma; detalhes de desenvolvimento e infraestrutura ficam neste contexto ou na documentação técnica.
- SSR: o Dioxus renderiza em runtime Tokio de uma thread. O adaptador PostgreSQL usa worker com escopo nesse contexto, sem chamar `block_in_place`; há teste de regressão e smoke test HTTP da imagem Docker antes de enviá-la à EC2.
- Verificar mudanças com testes pertinentes, formatação, Clippy server e build web/wasm. Cobrir autenticação, rollback, unicidade, isolamento, quotas concorrentes e catálogo. Registrar falhas e limitações; não apresentar verificações antigas como atuais.
- O pedido atual autoriza configurar Supabase e CI/CD no repositório e na EC2. O destino antigo `54.152.141.47` e os scripts de deploy systemd/Caddy são históricos; o fluxo atual usa Docker/Nginx Proxy Manager.

## Comandos de referência

```powershell
# PostgreSQL de testes separado; nunca usar o banco de produção como fixture.
$env:DATABASE_TEST_URL='postgresql://postgres:postgres@127.0.0.1:5432/numamatsu_test?sslmode=disable'
cargo test --workspace --features server -- --test-threads=4
cargo clippy --workspace --features server --all-targets -- -D warnings
cargo fmt --all --check
cargo check -p numamatsu-platform --no-default-features --features web --target wasm32-unknown-unknown
# Produção: merge na main inicia o workflow de deploy.
```

## Última especificação — manual obrigatório

Deve existir **`manual.md` na raiz**, destinado a **usuários da plataforma e funcionários da empresa**, sem exigir conhecimentos de TI. É um manual de uso, escrito de forma objetiva e simples, organizado por página e tarefa. Deve explicar cada página, campo, botão e opção disponível, com os nomes exibidos na interface, passos curtos, efeitos das ações, permissões e limitações relevantes para quem utiliza o sistema. Distinguir o uso do cliente das atividades dos funcionários administradores. Não incluir instruções de programação, desenvolvimento, testes de código, banco de dados, servidores, infraestrutura, implantação ou operação técnica. Esses assuntos pertencem a `contexto.md` ou à documentação técnica, como `deploy/README.md`. Exemplos de endereço público e limites de arquivos são permitidos quando ajudam diretamente o usuário a realizar uma tarefa. Toda adição ou remoção de funcionalidade no código exige atualizar o manual na mesma entrega. **Somente o texto referente à última atualização deve estar em verde; todo o restante deve estar em preto normal.** Usar marcação HTML de cor, remover o verde da atualização anterior e preservar sua informação no corpo quando ainda aplicável. Renderizadores que sanitizam estilos, como o GitHub, podem não exibir as cores; manter também data e identificação textual da última atualização.

## Navegação administrativa

A rota `/admin` é a Dashboard, com aba própria e subtítulo Administração › Dashboard. A aba Clientes fica selecionada somente em Clientes, Usuários e Tipos de conta. Dashboard, Usuários e Módulos devem permanecer acessíveis pelo menu.

## Contato dos itens do Portfólio

Em Site e configurações, o cliente pode cadastrar o WhatsApp internacional (código do país, DDD e número). O botão Entrar em contato nos detalhes de produtos e serviços abre `wa.me` com a mensagem “Olá! Gostaria de tirar dúvidas sobre <nome do item>”, codificada para URL. Sem número cadastrado, mantém o destino na página Contato. O campo é opcional e compatível com configurações anteriores.

## Catálogo público por categoria

Na página inicial dos templates Executivo e Minimalista, substituir os filtros em tags por seções de categorias principais com itens publicados. Cada seção usa lista horizontal responsiva com rolagem própria, incluindo itens das subcategorias vinculados à categoria principal. Categorias vazias não aparecem.

## Rodapé e campos obrigatórios do Portfólio

Nos dois templates, todas as páginas públicas têm rodapé com fundo da cor de destaque da paleta e apenas copyright centralizado com nome do Portfólio, sem links. Produtos e serviços exigem somente nome, tipo, descrição e categoria; imagens e demais informações são opcionais na interface e na validação.

## IDs automáticos e imagens otimizadas

Produtos e serviços usam um UUID v4 gerado exclusivamente pelo servidor, sem edição pelo usuário. O campo legado `sku` espelha `id`. A migração Portfólio 003 substitui uma única vez os UUIDs existentes, atualiza referências de imagens e exclusões do Atendente e preserva URLs antigas com aliases por conta. Índices PostgreSQL: UUID global único, catálogo por conta/ordem, aliases únicos, imagens por conta/item e índice parcial para imagens pendentes. Não apagar o catálogo para reiniciar IDs.

Upload PNG/JPEG/WebP até 5 MB e 4096×4096: aplicar orientação EXIF, redimensionar proporcionalmente até 1600 px e gerar miniatura até 800 px. WebP com qualidade adaptativa e transparência; metadados removidos, sem ampliar imagens pequenas. Arquivos salvos atomicamente; leituras usam miniaturas prontas. Imagens PNG antigas são convertidas em lotes no início e sob demanda, preservando o arquivo antigo até a atualização dos metadados. Alvos de tamanho são orientativos e dependem do conteúdo. O ID público e a mensagem de WhatsApp usam o mesmo UUID automático.

## Atendente Comercial integrado

Módulo `projects/commercial-attendant` com domínio e persistência próprios; `apps/platform/src/attendant` adapta autorização, API e UI. Rota `/app/atendente-comercial`, menu e engrenagem; gestão exige `modules.manage`. Portfólio e Atendente devem estar ativos e liberados pela administração para consultas externas. Atendimento pode ser pausado independentemente. Categorias principais selecionadas ou todas; só itens ativos/publicados; descrição/imagens/características opcionais; preço/estoque só quando liberados tanto no módulo quanto no Portfólio. Sem encaminhamento humano ou para terceiros.

Endpoints JSON POST estáveis `/api/v1/attendant/{status,catalog,categories,answer,image}` autenticados exclusivamente por Bearer. Chave aleatória de 256 bits, hash SHA-256 no banco, uma por conta, expiração 90 dias, rotação/revogação. Não aceita account fornecido pelo cliente. Limite persistido de 60 consultas/minuto/conta. DTO omite campos bloqueados. Respostas determinísticas: answered/blocked/choose_item/not_found; identificação pelo ID da mensagem do WhatsApp, código ou nome. Sem LLM ou envio de WhatsApp embutido. Histórico de metadados limitado a últimos 7 dias/50 eventos na UI. Não gravar token ou conteúdo de perguntas/respostas.

Migração independente em `attendant_migrations`, aplicada na inicialização e comando migrate. Blueprint n8n sem credenciais em `integrations/n8n/atendente-comercial.json`; instruções técnicas em `integrations/n8n/README.md`. Conexão real depende de importar o fluxo, configurar credenciais e ligar ao provedor de WhatsApp existente, sem armazenar catálogo/histórico no fluxo.

## Catálogo completo como contexto e simplificação do cliente

O perfil não mostra planos ou limites comerciais; Módulos mostra os nomes amigáveis dos recursos liberados pelo administrador. Domínios permanecem apenas como campo interno legado, sem controles na interface. WhatsApp de contato tem uma única configuração no Portfólio e aparece na página Contato; mensagem genérica nessa página, nome + ID nos itens, independentemente do Atendente estar ativo.

`POST /api/v1/attendant/context` entrega páginas do catálogo autorizado (50 itens por padrão, máximo 100), com `next_cursor`, com categorias usadas e instruções para o agente n8n. Reutiliza autenticação e bloqueios do módulo, DTO de campos permitidos e registros sem conteúdo. JSON minificado com serde_json; quando Accept-Encoding permite gzip, serializa diretamente em GzEncoder com Compression::fast (backend Rust), evitando um buffer de JSON bruto adicional. Content-Encoding gzip, Vary Accept-Encoding, Cache-Control no-store; n8n descompacta pelo protocolo HTTP. Não alegar um algoritmo universalmente mais rápido sem benchmark. Endpoints anteriores preservados para compatibilidade; novo blueprint é um fornecedor interno de contexto para o agente, não um respondedor automático de mensagens. Tela principal simplificada, conexão técnica e histórico recolhidos em detalhes.

## Galeria visual de templates do Portfólio

Site e configurações substitui selects de template/paleta por cartões visuais Executivo/Minimalista. Modal nativo dialog com foco contido, Escape/cancelamento, paletas Grafite/Oceano/Champagne e prévia real sem persistir até Aplicar. Iframes próprios de `/portfolio-preview/:theme/:palette` reutilizam PortfolioFrame/Hero/Catalog e fotos autenticadas da conta; vazios usam exemplos locais ilustrativos. Preview filtra publicação/privacidade, não aceita conta/slug externo, não grava e é noindex/no-store. Mudança de paleta altera classes CSS no iframe já carregado, sem requisição de persistência; viewport 390/1024 com ResizeObserver e limpeza ao desmontar. Header SAMEORIGIN/frame-ancestors self somente na rota privada de preview; demais páginas mantêm DENY/none. API apply_appearance autentica/CSRF, whitelist de tema/paleta, lock na linha da conta e atualiza só esses dois campos; preserva contatos, identidade, privacidade e campos ainda não salvos no formulário. Primeiro cadastro exige nome/slug salvos antes de aplicar. Tailwind mobile first: uma coluna no celular, duas a partir de sm, painel modal de paletas ao lado em lg, rodapé de ações sempre acessível.

## Estúdio de templates multipágina

`projects/portfolio/src/templates` contém DTOs, validação, compilador Rust com scraper/html5ever e persistência. Migração Portfólio 004: templates globais, páginas com índice único `(template,slug)`, seleção por conta e valores por `(account,template)`. Templates novos começam indisponíveis. Exigem uma página inicial (slug vazio) para disponibilização. Exclusão em cascata de páginas, escolhas e valores; indisponibilidade e exclusão retornam às aparências nativas sem apagar configurações do Portfólio.

HTML UTF-8 de até 1 MB/página, sem limite fixo de quantidade de páginas; validar slugs, IDs duplicados, profundidade e número de nós. Compilar em AST serializável de tags/atributos aceitos; ignorar scripts, handlers, URLs executáveis e CSS com imports/URLs. Renderizador cria VNodes Dioxus a partir de templates estáticos finitos, sem `dangerous_inner_html`, compilação de Rust enviado ou alocação estática ilimitada. Tailwind Browser 4.3.5 é empacotado localmente em `assets/template-tailwind.js`, sem CDN; atualizar via `npm run vendor:templates`. O CSS de utilitários importados é gerado no navegador.

Admin `/admin/templates`: criar, editar, importar/colar HTML, nome/slug por página, detectar IDs, campos, prévia, disponibilizar, excluir. APIs exigem admin e CSRF para escrita. Cliente em Site e configurações: galeria, campos personalizados e aplicar. Não aceitar conta do navegador. Fontes automáticas usam Settings; catálogo recebe apenas itens públicos e respeita preço/estoque ocultos. IDs ausentes não são erros; campos obrigatórios sem vínculo não bloqueiam aplicação. Link e imagem atualizam atributos; textos viram nós de texto escapados.

Publicação `/p/:slug` e `/p/:slug/:page`, incluindo Sobre/Contato customizados. Navegação relativa por arquivo/slug é reescrita para o portfólio correto; menu pode ser automático. Prévia privada `/template-preview/:template/:page` (`__home` para início) com frame SAMEORIGIN e noindex, acesso por sessão e permissão. Reutilizar Executivo/Minimalista limpa a escolha customizada, preservando valores para eventual retorno ao template.


## Gestão de estoques

`projects/wms` implementa o módulo `wms` (Gestão de estoques), com domínio/DTOs e persistência PostgreSQL próprios; `apps/platform/src/wms` integra autorização, UI e envio HTTP. Rota `/app/estoques`, permissão `wms.use`, disponibilidade definida pelo administrador e ativação da conta, sem planos.

Saldos são inteiros em milésimos (até 3 decimais); saídas atômicas não permitem saldo negativo. Baixa é estritamente saldo < limite. Avisos por episódio são únicos por conta/item e leitura individual por usuário; resolvem ao repor o saldo. Movimento/auditoria de estoque e histórico dos POSTs são preservados após exclusão lógica.

POST configurado por item (URL HTTPS pública, cabeçalhos e JSON), protegido em repouso com AES-GCM e chave persistente `NUMAMATSU_DATA_DIR/private-integrations/wms-encryption.key` (preservar nos backups). Lista/edição não devolve os cabeçalhos salvos. Nunca executar código do usuário. Dispatcher bloqueia destinos internos, fixa DNS validado, não segue redirects e impõe timeout. Token de idempotência por solicitação. Não aumentar saldo ao enviar compra.

Worker interno verifica a fila a cada ciclo (~30s mais duração dos envios), respeitando intervalo de 1..10080 minutos, switch, estoque baixo e conta e módulos atuais. Claims transacionais e índice único evitam dois envios simultâneos. Falha de rede incerta ou envio interrompido por mais de 5 minutos pausa automático, exigindo verificação do fornecedor. Ativação/edição agenda primeiro envio após intervalo; manual também posterga o próximo automático. Testes usam PostgreSQL isolado e não enviam compras reais.


### Origem única dos produtos no WMS

WMS não cadastra nem exclui produtos. A projeção `numamatsu_catalog::items::StockProduct` é fornecida pelo repositório do catálogo (atualmente em Portfólio), com consulta por conta retornando apenas ID, nome, atividade, sem quantidades. A composição em `apps/platform/src/wms/catalog.rs` sincroniza automaticamente antes dos acessos WMS e por conta no worker; o dispatcher verifica a existência/atividade no catálogo novamente antes do POST. Produtos não publicados são incluídos; serviços são excluídos.

`wms_items.id` é o mesmo UUID do produto, com vínculo `catalog_id`, e nome vem apenas do catálogo. A migração WMS 002 arquiva registros anteriores sem apagar o histórico; nunca associar por nome. Sincronização em lote com JSONB e índices por conta/ID evita N consultas por produto. Novos produtos começam com saldo zero no WMS; edições de nome ou recargas do catálogo preservam o saldo movimentado no WMS, unidade, limite e POST. Produto inativo pausa automação/alertas, mas admite movimentações; removido ou convertido para serviço é arquivado, mantendo histórico. Reativação não religa automático sem ação do usuário. API `save` rejeita criação independente e ignora alterações de nome/saldo inicial enviadas pelo navegador. Exclusão de produto ocorre somente no catálogo.


### Estoque exclusivo do WMS e exposição no portfólio

Catálogo não recebe nem persiste quantidades: o campo de edição foi removido, e o repositório descarta `Item.stock` na escrita/leitura do cadastro. O campo opcional `Item.stock` é apenas uma projeção pública numérica (serde_json::Number para manter frações) enriquecida na composição HTTP; nunca é a fonte de saldo. Projeção StockProduct não transporta quantidades. Migração WMS 003 transfere saldos legados do JSON de catálogo para o WMS uma única vez, sem sobrescrever movimentos existentes, e retira a chave do catálogo.

`apps/platform/src/wms/publication.rs` concentra a política: zerar projeções recebidas; só preencher saldo de produtos com módulo WMS e conta ativos e `show_stock=1` por item. Falhas de consulta ocultam a quantidade. Aplicar a mesma política a páginas clássicas, templates personalizados, prévias e contexto do Atendente (que ainda exige seu checkbox próprio). Serialização omite estoque oculto; caches incluem o saldo e visibilidade. As opções de visibilidade e compartilhamento pertencem ao WMS por produto; o Portfólio não edita mais preços ou estoque. Gravações forjadas não contornam a política.


### Financeiro e contexto integrado

`projects/finance` mantém preços em centavos, descontos em basis points e pedidos de compra (simulações apenas históricas), todos com chave de conta e índices por conta/data/produto. A migração inicial transfere preços legados e remove o campo do JSON do catálogo. `Item.price` passa a ser somente uma projeção, descartada na escrita e leitura do cadastro. Não alterar migrações publicadas.

Módulo `finance`, permissão `finance.use` (proprietário/gestor por padrão; demais membros precisam de autorização). Permissões respeitam a liberação administrativa e a ativação da conta. Cada preço tem `show_price` e `share_price`; cada produto WMS tem `show_stock` e `share_stock` (migração 004 preserva a preferência pública anterior). A projeção comercial requer ambas as permissões do item e o checkbox do Atendente. API pública e contextos nunca usam preço/estoque do catálogo. Caches recebem somente DTOs já filtrados.

Checkout `/p/:slug/comprar/:item`: exige conta Milacan, produto/publicação/módulos válidos e configuração Inter de produção. Valida nome e CPF; o CPF do pedido bancário é criptografado. QR/código vêm do Inter. Somente conciliação autenticada confirma a venda; copiar não confirma. Pedidos simulados históricos são preservados, mas não há nova simulação pública. Validade é configurada no administrador. Sem movimentação automática de estoque nesta entrega. Consulte `docs/inter-pix-backend.md`.


### Invariantes corrigidas na revisão de 06/11/2026

Storage faz leasing curto por consulta: repositórios ociosos não reservam conexões. Apenas Transaction retém checkout; COMMIT/ROLLBACK libera e cada novo empréstimo restaura o schema. Não reintroduzir conexões reservadas durante espera de n8n/HTTP ou consultas de outros módulos.

`module_registry::catalog_mutation` fornece a Transaction ao callback, que retorna resultado, contagem anterior e posterior. Usar `Repository::save_item_in/remove_item_in/count_in` com essa mesma transação; não chamar `save_item/remove_item` com uma segunda conexão dentro do callback. Locks seguem core → portfolio. Uso, item, vínculos de imagens e auditoria confirmam juntos. Remoção física de arquivos somente após commit. Acima da cota, permitir edições e reduções; bloquear crescimento.

Planos antigos ficam apenas no histórico e não decidem permissões ou quotas. Login compara o hash verificado novamente dentro da transação de criação da sessão. WMS/Financeiro/Atendente recusam versões de banco futuras.

Mídia: máximo de 12 imagens por item, 8 partes incompletas e 48 imagens não vinculadas por conta; partes expiram após uma hora e órfãos são limpos após 24 horas ao enviar. Descarte somente de IDs próprios e não vinculados; preservar imagens de itens salvos. Decodificação tem duas vagas e até oito esperas. Migração Portfólio 007 indexa órfãos. Ver relatório técnico `docs/auditoria-2026-11-06.md` para evidências e alerta transitivo lru ainda pendente no Dioxus.

## Correções de conexão e atualização — 10/11/2026

O Financeiro remove o polling de relatório a cada 15 segundos, pois restart do use_server_future pode suspender a página. Atualizar dados consulta relatórios e preços sob ação do usuário; filtros e salvamento de preço continuam reativos. A verificação automática de Pix no Checkout não foi removida.

### Sessão após links externos — 11/11/2026

Foi corrigido o caso em que um link externo para o painel levava ao login e a tentativa de entrar retornava “Seu acesso já está ativo”. O resultado anônimo da leitura SSR (cookies SameSite=Strict ausentes na entrada externa) ficava retido na hidratação. GuestOnly e Shell agora usam uma revalidação da sessão na própria origem após montar. Shell não redireciona no servidor por essa leitura anônima inicial e só navega ao login após confirmação no cliente. O formulário confere a sessão antes de autenticar e resolve a corrida com outra aba sem tentar substituir sessão ativa. Os endpoints protegidos continuam revalidando sessão e autorização; não se relaxaram cookies ou CSRF.

Chromium com a aplicação real local, viewport móvel e admin demonstrativo: login normal; link externo ao painel administrativo; link externo ao login com sessão ativa; e formulário antigo enquanto outra aba autentica. Todos passaram. Script de reprodução local em /workspace/work/whatsapp-debug/login-browser.cjs, sem dependência adicionada à aplicação. A dependência rustix também foi atualizada para 1.1.6 por RUSTSEC-2026-0486; auditoria negando warnings aprovada.


## Correção da verificação de segurança — 16/11/2026

O CI bloqueava antes da implantação por RUSTSEC-2026-0523/0524 (`quinn-proto` 0.11.18) e RUSTSEC-2026-0538 (`quinn-udp` 0.5.15). O lockfile foi atualizado para 0.11.19 e 0.5.16, respectivamente, preservando a verificação `cargo audit --deny warnings`, sem exceções aos alertas. A API de contexto exige o vínculo da conta única da Milacan, sem usar configuração Meta.


## Proteção do catálogo contra importações concorrentes — 17/11/2026

A listagem administrativa, o seletor de itens do atendente e o catálogo público usam paginação por cursor `(created_at,id)` com busca no banco, não filtragem de uma lista completa em memória. As telas mostram 12 itens por página. A consulta técnica de contexto mantém lotes padrão de 50 itens e máximo de 100. A migração Portfólio 009 cria o índice por conta e ordem de navegação. Templates/previews usam uma primeira página limitada; o componente público permite navegar e buscar no catálogo completo.

O contexto HTTP também é paginado: `cursor`, `search`, `id`, `limit` são parâmetros de query; `next_cursor=null` indica o fim. Filtros de publicação, categoria e exclusão são aplicados em SQL antes do limite e a projeção de preço/estoque continua sendo revalidada em cada página. Nunca tratar uma página parcial como ausência de produto ou de preço.

Os blueprints n8n consultam até 20 páginas sequenciais (intervalo de 300 ms), unem os dados e só depois chamam o agente uma vez. Se ainda houver cursor ou o contexto unido exceder 1 milhão de caracteres, a execução falha explicitamente; não inventa uma resposta com catálogo incompleto. Para catálogos maiores, consultar por nome/ID, em vez de aumentar indiscriminadamente o limite. Não armazenar contexto entre mensagens.

Gravações de produtos não fazem mais contagens completas na rota da plataforma. O cadastro atualiza `core_usage` pelo delta (+1 criação, 0 edição, -1 exclusão), na mesma transação que os dados e a auditoria. A transação usa admissão de até 100 ms no pool e `pg_try_advisory_xact_lock` por conta, sem disputar os bloqueios globais core/portfolio. Uma escrita concorrente da mesma conta é recusada prontamente. `lock_timeout=1s`, `statement_timeout=5s` e `idle_in_transaction_session_timeout=10s` limitam a espera restante. Limites finitos no método de compatibilidade do repositório continuam sendo validados; a rota Milacan usa o limite técnico e não conta a tabela.

Essas mudanças protegem novos acessos; não apagam dados criados por automações e não demonstram a causa original da indisponibilidade.

A tela de preços usa a mesma paginação e consulta apenas os preços dos IDs da página. O relatório financeiro agrega contagem e até três exemplos no SQL, sem carregar todos os produtos para gerar insights. O contador de uso pressupõe uma base inicial reconciliada; sementes/ferramentas que escrevem fora da API do host devem usar `report_items` uma vez ao importar, em vez de depender de recontagem a cada edição.


## Dependência de tempo do servidor — 17/11/2026

O patch local `vendor/dioxus-server` mantém o framework/CLI estável 0.7.10 e remove `chrono` do grafo, usando `SystemTime`/`Duration` no cache SSR. Preserva nomes de arquivo em segundos Unix hexadecimais; corrige a idade negativa de entradas em memória, rejeita timestamps futuros e usa aritmética verificada na leitura. `RenderFreshness::timestamp()` retorna `SystemTime`. O patch é documentado, tem licenças preservadas, hashes de integridade e testes de validade/arquivos legados em `apps/platform/tests/dioxus_cache_time.rs`. Não adicionar ignore de RustSec; manter `cargo audit --deny warnings`.

O build de CSS usa `@tailwindcss/postcss` 4.3.5 e PostCSS 8.5.33 por `npm run css`, sem a dependência de watcher/picomatch da CLI. Ativos Tailwind e o bundle de templates são versionados localmente.


## Domínios próprios sem planos

O cadastro, a autorização de HTTPS e a abertura de domínios próprios não consultam assinaturas, versões de planos ou cotas comerciais. A tela mostra apenas a quantidade de domínios cadastrados, sem “de 1000”. Um domínio precisa ter vínculo único, DNS e propriedade verificados, conta ativa e Portfólio disponível conforme a administração de módulos. A permissão legada de gerenciar planos não é concedida às sessões nem aos integrantes. As tabelas e migrações antigas permanecem apenas como histórico compatível, sem controlar o acesso ao recurso.

## Recuperação do domínio próprio — 27/11/2026

- O domínio próprio aponta exclusivamente para o portfólio publicado na raiz, sem `/p/slug`. Login, painel e administração permanecem em `numamatsu.site`; rotas privadas em um domínio de portfólio respondem 404.
- A coleta de pilhas em produção identificou os dois trabalhadores SSR esperando chamadas PostgreSQL de `PublicPhoto`, inclusive criação de schema e configuração de sessão. Não foi um erro de DNS ou certificado.
- O transporte do banco usa `tokio-postgres` com um runtime de I/O dedicado, mantendo a interface dos repositórios e o pool de seis conexões. Conexão tem prazo de 15 segundos e cada operação, inclusive validação do pool e `SET`, de 35 segundos. Uma conexão expirada é fechada e descartada. Não há repetição automática de gravações: após timeout o resultado deve ser conferido.
- A criação de schema é executada apenas na primeira inicialização bem-sucedida de cada schema no processo; abrir repositórios para fotos e consultas não repete DDL. A trava do cache não é mantida durante I/O.
- Fotos públicas continuam verificando domínio, módulo, publicação do produto e vínculo da imagem. Não consultam financeiro, estoque nem configurações de apresentação para cada foto.
- Testar expiração com PostgreSQL indisponível/lento, descarte e substituição da conexão, transações e SSR de uma thread. A manutenção temporária de `cortarcusto.site` deve ser retirada após deploy e validação; não manter configurações de incidente como parte da instalação normal.

## Fotos públicas sem bloqueio do SSR — 27/11/2026

- A validação em produção encontrou cerca de 30 segundos de espera antes do primeiro byte do portfólio com 12 fotos. `PublicPhoto` não deve resolver consultas SQL nem incorporar imagens base64 no HTML do servidor. Renderizar `img` com URL da miniatura protegida e usar o carregamento nativo do navegador.
- `GET /api/v1/portfolio/photo?slug=...&item=...&image=...` verifica domínio, módulo, produto ativo e publicado e vínculo da imagem antes de responder WebP. Dados inválidos, produtos privados e imagens de outra conta respondem 404. Manter `no-store` para respeitar alterações de publicação.
- A leitura de imagens roda fora dos trabalhadores SSR, com no máximo três leituras simultâneas. A espera pela fila é assíncrona, preservando capacidade do banco e a resposta do painel e do n8n. As APIs privadas de upload/prévia base64 são preservadas.

## Listas por categoria e rolagem automática — 28/11/2026

- No editor de templates, escolha um ID de contêiner da página (por exemplo, `<div id="lista-mesas"></div>`) e a origem **Lista de produtos e serviços por categoria**. Surge o campo **Categoria da lista**. Selecione Mesas, Cadeiras ou outra categoria cadastrada. Use IDs diferentes para listas que precisam de categorias distintas.
- A personalização do template também permite selecionar a categoria de cada lista. Uma página `mesas.html`, com slug `mesas`, pode apresentar somente os produtos e serviços publicados da categoria Mesas e de suas subcategorias. A origem Catálogo continua exibindo a lista geral.
- O site público carrega 24 itens por lote. Ao chegar perto do final, acrescenta os próximos 24, com um indicador de semicírculo girando no centro inferior. Os itens já carregados permanecem; falhas exibem Tentar novamente. Navegadores sem observador de interseção recebem Carregar mais. A paginação administrativa continua em 12 itens e os lotes do contexto n8n continuam independentes.
- O filtro de categoria é aplicado no SQL antes de LIMIT, com paginação por cursor. A categoria pertence à conta do portfólio; produtos privados, inativos e de outras contas não entram. Uma lista sem categoria válida fica vazia, sem recorrer ao catálogo geral. Publicação, preços e estoque continuam respeitando os módulos e filtros existentes.
