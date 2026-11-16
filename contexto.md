# Milacan — especificação vigente

## Refatoração para uma empresa — 15/11/2026

Estas regras substituem as descrições históricas de multiempresa, planos e checkout simulado neste documento e nas revisões datadas.

- A marca do produto é **Milacan**. A instalação e o n8n em `n8n.numamatsu.site` atendem somente a Milacan. O domínio operacional, nome do repositório, crates Rust, schema PostgreSQL, variáveis `NUMAMATSU_*`, caminhos persistentes e identificadores dos protocolos são mantidos por compatibilidade. Renomear a marca não migra DNS, certificados ou dados.
- Não há sistema comercial de planos, assinaturas, upgrades, downgrades ou quotas vinculadas a planos. Menus, ofertas públicas e cartão de plano do perfil foram retirados. APIs antigas de alteração rejeitam o uso. Tabelas e migrações históricas ficam preservadas; novos cadastros não criam assinatura. Endpoints legados de assinatura rejeitam a operação, sem consultar condições históricas.
- Em **Dashboard → Inter PJ · Pix**, o administrador escolhe explicitamente a conta existente da Milacan. O vínculo é único, auditado e idempotente; a tela não permite trocar para outra empresa. Outras contas históricas não recebem contexto do agente nem novas cobranças. Nenhum cadastro, venda ou catálogo é apagado ou misturado automaticamente.
- O administrador libera ou bloqueia módulos em **Módulos**, sem plano intermediário. A ativação pela conta e as permissões dos integrantes continuam sendo verificadas. Desabilitar globalmente desativa as ativações existentes; reabilitar não as restaura automaticamente. Os dados são preservados. Limites técnicos independentes permanecem para impedir entradas inválidas.
- O atendente opera exclusivamente sobre a conta vinculada da Milacan. Portfólio e Atendente precisam estar ativos, a conta e proprietário elegíveis e o atendimento habilitado. Preços dependem do Financeiro e da autorização de exibição/compartilhamento; estoque depende do WMS e das autorizações correspondentes. Categorias, exclusões de itens, descrição, imagens e características continuam filtradas no backend.
- O agente obtém contexto **via HTTP a cada mensagem**, sem escolher empresa por telefone do consumidor, UUID fornecido no texto ou parâmetro do fluxo. O webhook Meta é validado pela plataforma; a credencial temporária vincula empresa, conexão, mensagem e destinatário. O endpoint `/api/v1/attendant/solicitar-contexto-service` revalida o vínculo Milacan e os módulos e retorna somente campos autorizados, JSON minificado/gzip/no-store. A resposta usa `/api/v1/attendant/responder-service`, com revisão de contexto e deduplicação. O agente não recebe credenciais bancárias.
- O fluxo importável é `deploy/n8n-shared-whatsapp.json`, também servido pelo download administrativo e espelhado nos exemplos de contexto. Apesar do nome histórico do arquivo, atende somente a Milacan. Usa o Gemini, sem memória de catálogo, não salva execuções e vem inativo/sem credenciais. A importação, credenciais do webhook/Gemini e ativação precisam ser feitas no n8n conectado; o repositório por si só não altera a instância em execução.
- Pix público é **exclusivamente produção Inter PJ**. Configuração administrativa aceita Client ID, Client Secret, certificado PEM, chave privada PEM sem senha, chave Pix, conta corrente opcional, validade e intervalo de consulta. O backend força ambiente e modo de produção, exige senha e TOTP/recuperação e verifica OAuth2/mTLS antes de persistir. Campos secretos vazios preservam os salvos; segredos não retornam à interface nem entram no Git.
- Sem configuração de produção válida, a compra fica indisponível; nunca retorna ao simulador. Copiar o Pix apenas copia. A API de confirmação simulada rejeita chamadas. Somente conciliação autenticada no Inter registra pagamento real, com txid/valor/recebimento validados e idempotência. O worker continua conferindo cobranças antigas, inclusive as anteriores à refatoração. Vendas históricas de teste são preservadas para consulta e não viram receita real.
- O backend existente mantém criptografia AES-GCM, versões de credenciais, fila durável, recuperação após falha e confirmação transacional. Nenhuma chave foi inventada e nenhum pagamento real deve ser declarado validado sem operação bancária efetiva. Habilitação bancária, credenciais e certificado devem ser os da conta PJ já criada pelo responsável.


Fonte única de especificações para mantenedores e agentes. Plataforma modular pt-BR em `numamatsu.site`; identidade da plataforma independente da marca dos clientes. Não restaurar a aplicação legada.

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

`POST /api/v1/attendant/context` entrega todo o catálogo autorizado, sem paginação, com categorias usadas e instruções para o agente n8n. Reutiliza autenticação e bloqueios do módulo, DTO de campos permitidos e registros sem conteúdo. JSON minificado com serde_json; quando Accept-Encoding permite gzip, serializa diretamente em GzEncoder com Compression::fast (backend Rust), evitando um buffer de JSON bruto adicional. Content-Encoding gzip, Vary Accept-Encoding, Cache-Control no-store; n8n descompacta pelo protocolo HTTP. Não alegar um algoritmo universalmente mais rápido sem benchmark. Endpoints anteriores preservados para compatibilidade; novo blueprint é um fornecedor interno de contexto para o agente, não um respondedor automático de mensagens. Tela principal simplificada, conexão técnica e histórico recolhidos em detalhes.

## WhatsApp oficial da Milacan por conexão verificada

O novo fluxo usa Meta Cloud API e Embedded Signup. O número do Portfólio é apenas contato público: não comprova posse nem escolhe tenant. O cliente autoriza a conexão pela Meta; o servidor troca código, valida app/permissões/escopo WABA e telefone verificado. Vínculo exclusivo por phone_number_id, token cifrado AES-256-GCM com conta como AAD; segredos fora do banco e do Git. Migração Atendente 003 aditiva, recibos e tentativas de conexão com expiração.

Meta envia webhook para a plataforma, que valida desafio GET e assinatura HMAC-SHA256 do POST original. Roteia por phone_number_id + WABA confirmados e verifica bloqueios antes de encaminhar ao único n8n. Evento inclui credencial temporária autenticada com propósito e geração, válida por cinco minutos. POST /api/v1/attendant/solicitar-contexto-service não recebe parâmetros nem corpo: identidade só em Authorization. Revalida conexão, conta Milacan e módulos; usa os DTOs/filtros/exclusões para gerar contexto completo, JSON minificado/gzip/no-store. Desconectar/reconectar invalida grants anteriores. Nunca inferir tenant por telefone pessoal do consumidor ou texto.

A tabela items compartilhada e os índices Portfólio 002 permanecem. Settings.excluded_items BTreeSet default vazio mantém todos marcados, inclusive novos, e aplica exclusões a todos os caminhos. Rotas legadas por UUID/empresa/slug só aceitam chaves por conta nma_; chave central nms_ não é mais aceita para resolver contextos entre contas. Admin mostra preparação da Meta; cliente não configura endpoints nem segredos. Mensagens públicas voltam a texto simples: genérica no contato; nome e ID comercial no produto, sem acrescentar UUIDs para roteamento.

Guia operacional em integrations/meta/README.md e blueprint em integrations/n8n/. A configuração externa da Meta, aprovação para empresas terceiras, agente e envio real no n8n ainda exigem credenciais/acesso e validação ponta a ponta; não declarar conectado/publicado só por compilar. Deduplicação local com recibos e lease não garante exactly-once remoto: n8n deve ser idempotente por event_id. Nenhum encaminhamento para terceiros quando houver bloqueio.

## Configuração da integração pelo administrador

Toda a lógica de conexão/roteamento/filtros permanece no app. `/admin/atendente-comercial` possui formulário Meta/n8n e controle de pausa global; DTO administrativo não contém segredos salvos. IDs, versão, URL, indicadores de segredo e estado são públicos apenas ao administrador autenticado. Save/generate exigem admin e CSRF; vazio preserva segredo, sob lock transacional. Meta 004 cifra a configuração global em AES-256-GCM com AAD específico. Chave de proteção gerada pelo app, arquivo privado atômico/persistente fora do banco; falha fechada se a chave desaparecer após haver dados cifrados. Chave de ambiente antiga preservada por compatibilidade. Configuração salva tem prioridade sobre env, inclusive pausa; sem restart e sem endpoint por cliente. Alterar app ID com vínculos existentes é bloqueado. Guias operacionais atualizados; manual continua objetivo e sem instruções de infraestrutura.

## Galeria visual de templates do Portfólio

Site e configurações substitui selects de template/paleta por cartões visuais Executivo/Minimalista. Modal nativo dialog com foco contido, Escape/cancelamento, paletas Grafite/Oceano/Champagne e prévia real sem persistir até Aplicar. Iframes próprios de `/portfolio-preview/:theme/:palette` reutilizam PortfolioFrame/Hero/Catalog e fotos autenticadas da conta; vazios usam exemplos locais ilustrativos. Preview filtra publicação/privacidade, não aceita conta/slug externo, não grava e é noindex/no-store. Mudança de paleta altera classes CSS no iframe já carregado, sem requisição de persistência; viewport 390/1024 com ResizeObserver e limpeza ao desmontar. Header SAMEORIGIN/frame-ancestors self somente na rota privada de preview; demais páginas mantêm DENY/none. API apply_appearance autentica/CSRF, whitelist de tema/paleta, lock na linha da conta e atualiza só esses dois campos; preserva contatos, identidade, privacidade e campos ainda não salvos no formulário. Primeiro cadastro exige nome/slug salvos antes de aplicar. Tailwind mobile first: uma coluna no celular, duas a partir de sm, painel modal de paletas ao lado em lg, rodapé de ações sempre acessível.

## Estúdio de templates multipágina

`projects/portfolio/src/templates` contém DTOs, validação, compilador Rust com scraper/html5ever e persistência. Migração Portfólio 004: templates globais, páginas com índice único `(template,slug)`, seleção por conta e valores por `(account,template)`. Templates novos começam indisponíveis. Exigem uma página inicial (slug vazio) para disponibilização. Exclusão em cascata de páginas, escolhas e valores; indisponibilidade e exclusão retornam às aparências nativas sem apagar configurações do Portfólio.

HTML UTF-8 de até 1 MB/página, sem limite fixo de quantidade de páginas; validar slugs, IDs duplicados, profundidade e número de nós. Compilar em AST serializável de tags/atributos aceitos; ignorar scripts, handlers, URLs executáveis e CSS com imports/URLs. Renderizador cria VNodes Dioxus a partir de templates estáticos finitos, sem `dangerous_inner_html`, compilação de Rust enviado ou alocação estática ilimitada. Tailwind Browser 4.3.3 é empacotado localmente em `assets/template-tailwind.js`, sem CDN; atualizar via `npm run vendor:templates`. O CSS de utilitários importados é gerado no navegador.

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

POST `/api/v1/attendant/solicitar-contexto-service` não aceita seleção de empresa. Grant assinado resolve a mensagem da Milacan. A chave permanente `nms_`, quando usada para consulta de contexto, resolve exclusivamente a conta Milacan vinculada pelo administrador, sem header de telefone; o header antigo `x-whatsapp-phone-number-id` é rejeitado. Revogação, expiração, pausa e módulos são rechecados. O fluxo recomendado usa grants por mensagem; sem contexto autorizado, a execução para. Não persistir catálogo ou usar respostas antigas como fonte.


### WhatsApp Milacan: fluxo único e envio pela plataforma

A Milacan possui uma conexão Meta verificada (WABA/phone_number_id), autorizada no aplicativo configurado pelo administrador. Não há seleção de empresas externas. O servidor bloqueia eventos das contas históricas e mantém autenticação, geração da conexão e validação do destinatário. Não prometer autorização de produção sem a liberação efetiva da Meta nem inventar IDs/segredos.

O fluxo recomendado é `deploy/n8n-shared-whatsapp.json`: Webhook autenticado → contexto por grant → Gemini sem memória → resposta via Milacan → confirmação. Nenhum token OAuth ou credencial Meta de cliente vai ao n8n. Apenas a chave global de entrada e uma credencial Gemini são configuradas no n8n. O subfluxo anterior com WhatsApp Trigger e chave nms_ fica para compatibilidade, foi substituído pelo fluxo exclusivo da Milacan.

Migração Atendente 005: fila durável de mensagens cifradas, ordem de chegada por conversa, pool de quatro workers independentes, novas tentativas limitadas, expiração e supressão de duplicatas. Meta webhook confirma após persistir, não espera o Gemini. Tokens de evento são assinados, duram cinco minutos e ficam vinculados à conta, número receptor, geração da conexão, mensagem de origem e destinatário original.

POST `/api/v1/attendant/responder-service` aceita exclusivamente `{text,context_revision}` e grant `nmc_` em Authorization. Nunca aceitar conta, número de origem, destinatário ou token Meta no corpo. Revalida módulos, conta, conexão e hash da projeção autorizada antes do envio. Hash é produzido de forma incremental sem segunda cópia JSON. Mudanças no catálogo/permissões invalidam respostas preparadas com contexto anterior. OAuth do cliente é decifrado somente no servidor e usado em `/{version}/{phone_id}/messages`; pedido inclui o ID da mensagem original e um identificador opaco para reconciliação de status. Respostas registradas não são reenviadas em duplicatas; resultados incertos ficam bloqueados até confirmação, evitando envios duplicados. Nenhum POST real a Meta/n8n deve ocorrer em testes; usar servidor HTTP local simulado.

O WhatsApp conectado prevalece sobre o contato público do Portfólio nas configurações do atendente. Desconectar invalida os grants pela remoção/geração da conexão e cancela mensagens pendentes. O contato público do Portfólio continua independente. Download administrativo do fluxo em `/api/v1/attendant/fluxo-compartilhado` não contém credenciais.


### Invariantes corrigidas na revisão de 06/11/2026

Storage faz leasing curto por consulta: repositórios ociosos não reservam conexões. Apenas Transaction retém checkout; COMMIT/ROLLBACK libera e cada novo empréstimo restaura o schema. Não reintroduzir conexões reservadas durante espera de n8n/HTTP ou consultas de outros módulos.

`module_registry::catalog_mutation` fornece a Transaction ao callback, que retorna resultado, contagem anterior e posterior. Usar `Repository::save_item_in/remove_item_in/count_in` com essa mesma transação; não chamar `save_item/remove_item` com uma segunda conexão dentro do callback. Locks seguem core → portfolio. Uso, item, vínculos de imagens e auditoria confirmam juntos. Remoção física de arquivos somente após commit. Acima da cota, permitir edições e reduções; bloquear crescimento.

Planos antigos ficam apenas no histórico e não decidem permissões ou quotas. Login compara o hash verificado novamente dentro da transação de criação da sessão. WhatsApp desconecta e cancela a fila atomicamente. WMS/Financeiro/Atendente recusam versões de banco futuras.

Mídia: máximo de 12 imagens por item, 8 partes incompletas e 48 imagens não vinculadas por conta; partes expiram após uma hora e órfãos são limpos após 24 horas ao enviar. Descarte somente de IDs próprios e não vinculados; preservar imagens de itens salvos. Decodificação tem duas vagas e até oito esperas. Migração Portfólio 007 indexa órfãos. Ver relatório técnico `docs/auditoria-2026-11-06.md` para evidências e alerta transitivo lru ainda pendente no Dioxus.

## Correções de conexão e atualização — 10/11/2026

O Financeiro remove o polling de relatório a cada 15 segundos, pois restart do use_server_future pode suspender a página. Atualizar dados consulta relatórios e preços sob ação do usuário; filtros e salvamento de preço continuam reativos. A verificação automática de Pix no Checkout não foi removida.

O cadastro Meta passa por preparação seguida de clique nativo em Continuar na Meta; FB.login não é executado automaticamente após requisições assíncronas. A preparação expira em 120 segundos e a interação aberta em 300 segundos. O diagnóstico usa somente estados conhecidos e indicadores de presença, nunca credenciais.

Na entrega compartilhada, o claim limita cada conta a duas execuções com lease ativo. Um advisory lock transacional por schema/conta e uma nova leitura impedem ultrapassar esse teto por corrida entre conversas distintas. A consulta inicial continua com SKIP LOCKED e ordenação por conversa. A revisão interna do contexto mantém autorização e projeção, mas não consome outra consulta externa da cota. O workflow exportado recusa lotes de múltiplos itens por execução.

Estas alterações não configuram a Meta, não substituem o workflow em produção e não implementam ainda outbox canônico ou migração do caminho legado de credenciais globais. Publicação autorizada pelo usuário em 10/11/2026 pelo workflow de verificação e deploy da main.

### Recuperação da conexão Meta por ativos autorizados

Código OAuth sem FINISH pode seguir ao servidor após a espera complementar. A resolução usa apenas o target_ids de whatsapp_business_management em debug_token autenticado, com exatamente uma WABA distinta; app/permissões/expiração, telefone verificado/coexistência e unicidade por cliente continuam obrigatórios. Ausência e ambiguidade são erros acionáveis. Retorno accessToken sem code não é convertido em conexão nem persistido. O checklist administrativo mostra os IDs públicos salvos, distingue permissões de ativos e orienta conferir o portfólio correto. Estas correções não criam nem alteram ativos na Meta; a autorização real e o compartilhamento do WhatsApp continuam necessários.


### Conexão WhatsApp por navegação completa — 11/11/2026

A pedido do usuário, a conexão via SDK/popup foi removida e substituída por páginas HTML isoladas e OAuth na mesma aba. A autorização continua usando o aplicativo e Configuration ID da Milacan, com Embedded Signup v4/coexistência. É obrigatório cadastrar na Meta o retorno exato https://numamatsu.site/api/v1/attendant/meta/oauth/callback. O webhook de mensagens não mudou.

O POST inicial exige sessão/CSRF/origem e gera state por conta, hash no banco, uso único e TTL dez minutos. O retorno GET só renderiza uma ponte; o POST na própria origem restaura cookies Strict sem relaxá-los e revalida a empresa antes de consumir state ou trocar o código. Backend exige os mesmos checks de app/escopos/WABA/número Business verificado e exclusividade, e inclui redirect_uri na troca OAuth. Não há SDK, popup, iframe ou mensagens do Facebook no frontend. CSP do painel não precisa mais de recursos Meta; as páginas da conexão têm política ainda mais restrita.

A fila, os grants por atendimento, o isolamento entre empresas e o único n8n permanecem. Não há alteração de banco ou migração destrutiva. A autorização do usuário nesta conversa inclui identificar, refatorar, corrigir e publicar o necessário. A conclusão real depende de configurar o retorno e validar a conta elegível na Meta; testes simulados não comprovam essa autorização. Consulte docs/whatsapp-business-coexistencia.md.


### Sessão após links externos — 11/11/2026

Foi corrigido o caso em que um link externo para o painel levava ao login e a tentativa de entrar retornava “Seu acesso já está ativo”. O resultado anônimo da leitura SSR (cookies SameSite=Strict ausentes na entrada externa) ficava retido na hidratação. GuestOnly e Shell agora usam uma revalidação da sessão na própria origem após montar. Shell não redireciona no servidor por essa leitura anônima inicial e só navega ao login após confirmação no cliente. O formulário confere a sessão antes de autenticar e resolve a corrida com outra aba sem tentar substituir sessão ativa. Os endpoints protegidos continuam revalidando sessão e autorização; não se relaxaram cookies ou CSRF.

Chromium com a aplicação real local, viewport móvel e admin demonstrativo: login normal; link externo ao painel administrativo; link externo ao login com sessão ativa; e formulário antigo enquanto outra aba autentica. Todos passaram. Script de reprodução local em /workspace/work/whatsapp-debug/login-browser.cjs, sem dependência adicionada à aplicação. A dependência rustix também foi atualizada para 1.1.6 por RUSTSEC-2026-0486; auditoria negando warnings aprovada.


### Correção do formulário OAuth — 12/11/2026

A página nova de conexão usava no-referrer, que no Chromium transforma Origin em null nos POSTs de formulário. Isso fazia oauth/start falhar antes de abrir a Meta. Reproduzido no Chromium com formulário nativo, sem alterar cookies ou origem artificialmente. Corrigido com Referrer-Policy same-origin apenas nas páginas OAuth e preservação dessa política pelo gateway; o restante continua no-referrer. CSRF e origem exata continuam sendo verificados. Os testes agora conferem a política efetiva e os cabeçalhos enviados pelo navegador nos dois POSTs.

## App e número únicos da Meta

O atendimento usa **um único app da Meta e um único número de WhatsApp da Milacan**. A configuração do app é única no administrador e a conta Milacan possui uma só conexão ativa (registro único por conta). Trocar o número substitui essa conexão e invalida credenciais temporárias anteriores; não adiciona outro número ao atendimento. Contas históricas não podem configurar, conectar ou gerar credenciais de atendimento. A plataforma valida os webhooks e encaminha as mensagens autorizadas ao n8n, sem seleção de clientes.

## Correção da verificação de segurança — 16/11/2026

O CI bloqueava antes da implantação por RUSTSEC-2026-0523/0524 (`quinn-proto` 0.11.18) e RUSTSEC-2026-0538 (`quinn-udp` 0.5.15). O lockfile foi atualizado para 0.11.19 e 0.5.16, respectivamente, preservando a verificação `cargo audit --deny warnings`, sem exceções aos alertas. A conexão e a gestão do Atendente também exigem o vínculo da conta única da Milacan; o app Meta global e o registro único de conexão por conta limitam o atendimento efetivo a um app e um número.
