# Revisão de lógica, segurança e desempenho — 06/11/2026

Escopo: código de todos os módulos, APIs e persistência PostgreSQL, mais testes locais de regressão e concorrência. Base da revisão: `6d5dd80`. As alterações deste trabalho incluem as correções abaixo.

Não foi uma auditoria do banco publicado nem um teste de invasão da infraestrutura. Não houve acesso às credenciais de produção, ao painel da AWS, à configuração real do Supabase ou ao fluxo publicado do n8n. As chamadas de envio da Meta usadas nos testes apontam para um servidor HTTP local simulado. O Pix permanece deliberadamente simulado.

## Falhas encontradas e corrigidas

| ID | Prioridade | Falha e consequência | Correção e evidência |
| --- | --- | --- | --- |
| A01 | Alta | Catálogo e uso do plano eram confirmados em conexões/transações separadas. Uma falha na atualização do uso podia retornar erro depois de o item já ter sido gravado ou apagado. Acima de uma nova cota, até editar ou reduzir o catálogo retornava erro após persistir. | Catálogo, imagens vinculadas, contagem e auditoria agora usam a mesma transação. Arquivos só são apagados depois do commit. Teste injeta uma exceção no UPDATE do uso e confirma rollback da criação e da exclusão, preservando imagens. Acima da cota, editar/reduzir continua permitido; crescer permanece bloqueado. |
| A02 | Alta | O login podia validar a senha antiga antes de uma redefinição e criar uma sessão depois da invalidação das sessões. | Revalidação do hash, estado e condição administrativa dentro da transação de criação da sessão. Teste confirma que uma credencial verificada antes do reset não cria uma sessão depois dele. Um reset com senha válida também limpa a obrigação de trocar a senha inicial. |
| A03 | Alta | Repositórios ociosos reservavam conexões do pool. Uma requisição consultando vários módulos podia esgotar as seis conexões de produção junto com outras requisições. | Checkouts curtos por operação; somente transações retêm conexão. O esquema e os timeouts são restaurados em cada checkout. Testes mantêm 70 repositórios ociosos, alternam esquemas e verificam commit/rollback sem contaminar a próxima consulta. |
| A04 | Média | Parâmetros inteiros eram convertidos de i64 para INT4 com cast truncador. | Conversão verificada rejeita valores fora da faixa. Teste usa i64::MAX e confirma erro em vez de conversão silenciosa. |
| A05 | Média | Editar um plano apagava e reescrevia os módulos de todas as versões antigas, destruindo o histórico. | Novos módulos são gravados só na nova versão. Assinaturas acompanham a política atual, e a autorização resolve a versão mais recente mesmo para registros antigos. Teste confere a preservação dos módulos históricos. |
| A06 | Alta | Uploads interrompidos e imagens nunca associadas a itens podiam crescer sem limite; decodificações simultâneas consumiam muita memória. | Limite de 8 uploads incompletos e 48 imagens sem uso por conta; limpeza de partes antigas e órfãos; até 12 imagens por item; até 2 decodificações simultâneas e 8 em espera. Descarte autenticado só apaga imagens ainda não vinculadas da própria conta. A tela descarta novos uploads removidos ou cancelados. Testes cobrem saturação, descarte e isolamento. |
| A07 | Média | Desconectar WhatsApp cancelava a fila e removia a conexão em gravações independentes. Uma falha intermediária podia deixar um estado parcial. | Cancelamento da fila, remoção da conexão e remoção da tentativa de cadastro passam a usar um único commit. Testes de conexão e grants continuam passando. |
| A08 | Média | A consulta de um preço carregava todos os preços da conta; o relatório de itens não vendidos fazia comparação quadrática entre catálogo e ranking. | Busca de preço pela chave conta/item, projeção em lote apenas dos IDs solicitados e HashSet no cruzamento do relatório. Os testes mantêm valores, descontos, filtros e isolamento. |
| A09 | Média | WMS, Financeiro e Atendente não recusavam explicitamente um esquema de banco mais recente que o binário. | Verificação de versão antes das migrações. Testes inserem uma versão futura e confirmam recusa de abertura. Migrações já publicadas não foram alteradas. |
| A10 | Alta | O lockfile continha versões com sete avisos de vulnerabilidade RustSec, além de um aviso de segurança de I/O do Tokio e uma versão retirada de yoke-derive. | Atualização compatível das dependências abaixo. Nova execução do cargo audit retorna zero vulnerabilidades conhecidas, mantendo visível o alerta transitivo descrito a seguir. |

A correção do histórico impede novas sobrescritas; não reconstrói versões que já tenham sido sobrescritas antes desta revisão.

## Dependências atualizadas

| Dependência | Antes | Depois |
| --- | --- | --- |
| ctutils | 0.4.3 | 0.4.8 |
| rustls | 0.23.45 | 0.23.46 |
| rustls-webpki | 0.103.15 | 0.103.16 |
| webpki-roots | 1.0.9 | 1.0.11 |
| tokio | 1.53.1 | 1.54.1 |
| yoke-derive | 0.8.3 | 0.8.4 |

Ferramenta utilizada: cargo-audit 0.22.2.

Base RustSec consultada: commit `26fd2d43f7280a1fb925a3743ec463017afe7119`, atualizada em 05/11/2026. Alertas corrigidos: RUSTSEC-2026-0385, 0346, 0347, 0348, 0349, 0381 e 0382; também foi removido o aviso Tokio RUSTSEC-2026-0386.

## Alerta de dependência que permanece

**RUSTSEC-2026-0253 — lru 0.16.4, trazido por dioxus-server 0.7.10.** A correção publicada exige lru >=0.18.2, fora da faixa aceita pelo framework atual. O defeito depende de um destrutor de chave que entre em panic durante `pop`, seguido de reutilização do cache após capturar esse panic. O uso examinado no Dioxus é `LruCache<String, (DateTime<Utc>, Vec<u8>)>`; não foi demonstrado esse caminho de exploração no código da plataforma.

A dependência continua afetada. O alerta não foi ignorado ou ocultado. Resolver requer atualizar o framework e seu CLI em conjunto ou manter um backport revisado; isso não foi misturado às correções locais sem validar a migração do Dioxus. Não interpretar “zero vulnerabilidades” do campo principal do cargo audit como “zero alertas”: permanece um aviso `unsound`.

## Cobertura da revisão

| Área | Verificações realizadas |
| --- | --- |
| Identidade e administração | Senhas e hashes, confirmação/reset, rotação/invalidação de sessões, acesso administrativo, CSRF, cookies, estado de usuários e contas. Não foi reintroduzido bloqueio temporal de login. |
| Contas, equipe, planos e módulos | Isolamento, permissões e convites com consentimento, limite de integrantes, proteção do proprietário, atualizações de planos, ativação global e por conta, histórico e cotas. |
| Catálogo, Portfólio e templates | Ownership de itens/fotos/categorias, IDs, rollback, publicações, filtros de preço/estoque, importação HTML e escape de texto, limites de documento, cache de prévias e mídia. |
| WMS | Saldo em ponto fixo, movimentos transacionais, saldo não negativo, sincronização com catálogo, alertas, autorização de automação e bloqueios de URLs/cabeçalhos do fornecedor. |
| Financeiro | Valores em centavos, descontos, CPF por dígitos verificadores, preço decidido no servidor, idempotência/expiração da simulação, consultas de BI e isolamento de vendas. |
| Atendente, Meta e n8n | Número receptor verificado, grants limitados, fila durável, destino vinculado à mensagem, deduplicação, contexto filtrado e revisão, revogação e credenciais cifradas. Envio validado com provedor HTTP simulado para duas empresas. |
| Infraestrutura compartilhada | Leasing de conexões, esquema de cada consulta, transações, locks, rollback, conversões numéricas, migrações e dependências. |

## Validação

- 85 testes automatizados passando com PostgreSQL separado para testes.
- `cargo fmt --all --check`.
- `cargo clippy --workspace --features server --all-targets --locked -- -D warnings`.
- Compilação web para `wasm32-unknown-unknown`.
- `cargo audit --json`: zero vulnerabilidades conhecidas; um aviso transitivo `unsound` de lru, mantido visível acima.
- Conferência no navegador dos fluxos de cadastro/edição, estoque, preço, compra simulada e relatórios em larguras mobile e desktop.

Esta revisão não substitui monitoramento contínuo de dependências, teste de carga da infraestrutura publicada ou confirmação das configurações de produção.
