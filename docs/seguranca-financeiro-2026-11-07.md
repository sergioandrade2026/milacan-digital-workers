# Revisão de segurança da plataforma e do Pix — 07/11/2026

Base: `e8aa453`. Escopo: código, PostgreSQL de testes, navegador local e configuração de entrega. Modelo de ameaças: visitante malicioso, cliente tentando atravessar contas, integrante sem permissão, sessão roubada, repetição/concorrência, respostas bancárias inconsistentes, arquivos e integrações hostis e dependência comprometida.

Esta é uma revisão de engenharia com testes de regressão, não certificação de conformidade, garantia de ausência de vulnerabilidades ou pentest da infraestrutura publicada. Não houve acesso ao AWS/Supabase/n8n de produção, cobrança bancária real ou varredura de terceiros.

## Fontes e erros recorrentes pesquisados

As fontes foram consultadas em seus repositórios públicos oficiais. O acesso direto a páginas de OWASP, BCB, Stripe e PortSwigger foi recusado pela política de rede do ambiente; isso não foi tratado como documentação lida.

- [OWASP API Security Top 10 2023](https://github.com/OWASP/API-Security/blob/master/editions/2023/en/0x11-t10.md): autorização por objeto/propriedade/função, consumo de recursos, abuso de fluxos, SSRF, configuração e consumo inseguro de APIs.
- [OWASP ASVS — codificação e sanitização](https://github.com/OWASP/ASVS/blob/master/5.0/en/0x10-V1-Encoding-and-Sanitization.md): validação nas fronteiras e codificação contextual.
- [OWASP — autorização de transações](https://github.com/OWASP/CheatSheetSeries/blob/master/cheatsheets/Transaction_Authorization_Cheat_Sheet.md): decisão no servidor, controles no momento da operação, sequência de etapas, limites de tentativas e diferença entre login e autorização financeira. A fonte descreve ataques reais de malware bancário/Tatanga e a troca indevida de autenticação por autorização; não atribuímos esses incidentes à plataforma.
- [OWASP — prevenção de SSRF](https://github.com/OWASP/CheatSheetSeries/blob/master/cheatsheets/Server_Side_Request_Forgery_Prevention_Cheat_Sheet.md): impedir destinos internos, validar DNS e não seguir redirecionamentos.
- [Banco Central — API Pix/OpenAPI](https://github.com/bacen/pix-api/blob/master/openapi.yaml) e [limites do próprio repositório](https://github.com/bacen/pix-api/blob/master/readme.md): formatos de txid/endToEndId, valores decimais, calendário, estados e recebimentos. O próprio BCB informa que os requisitos de segurança transcendem essa especificação e remetem aos manuais.
- [RUSTSEC-2026-0253](https://rustsec.org/advisories/RUSTSEC-2026-0253.html): caso concreto de uso de memória já liberada na dependência `lru`. Um destrutor de chave que falhava em `pop()` deixava ponteiros inválidos e a reutilização do cache podia corromper memória. Aplicamos o método corrigido da [versão oficial 0.18.2](https://github.com/jeromefroe/lru-rs/blob/0.18.2/src/lib.rs) à versão compatível com o framework e testamos a falha/continuação.

A API Pix não é uma lista completa de obrigações legais. A plataforma faz checkout para o recebedor usando o Inter como PSP; não se apresenta como participante direto do SPI/DICT nem como custodiante. Controles de KYC, limites bancários, bloqueio cautelar, MED e obrigações do participante permanecem no banco. Não foi criada uma simulação de MED nem uma “validação na Receita” baseada somente em dígitos do CPF. A incidência jurídica sobre a operação concreta precisa de validação especializada dos manuais/regulamentos atuais, LGPD, contratos e do modelo de negócio.

## Falhas demonstradas e correções

1. **Reutilização concorrente de link de recuperação:** a leitura do token e sua exclusão eram operações distintas. Agora `DELETE ... RETURNING` consome o token na mesma transação da mudança de senha. Duas tentativas paralelas têm exatamente um sucesso.
2. **Login concorrente com redefinição:** conferir o hash e gravar a sessão não bloqueava a linha do usuário. Agora há `FOR UPDATE`, e a invalidação de sessões serializa com a criação. O teste de credencial verificada antes do reset continua falhando de forma segura.
3. **Link antigo após reset administrativo:** o reset invalidava sessões, mas preservava links de recuperação. Agora também revoga esses links.
4. **Sessão roubada alterando o recebedor:** configuração bancária exigia apenas sessão/CSRF. Agora exige a senha atual; mudanças de/para Produção exigem também TOTP ou recuperação de uso único. Revogação é conferida novamente após a autenticação externa no Inter.
5. **Evidência financeira dependia somente do Rust:** novas proteções PostgreSQL impedem alterar termos do pedido/requisição, apagar pedidos bancários, rebaixar uma liquidação ou alterar/apagar recebimentos/auditoria. Triggers diferidas exigem compatibilidade entre cobrança, modo, pedido, data e soma dos recebimentos antes do commit.
6. **DTO incorreto poderia ser persistido por uso futuro do repositório:** `apply` agora também compara IDs, txid, item, ambiente, estado, valor e total dos recebimentos na camada de persistência.
7. **Código Pix era tratado como texto opaco confiável:** agora há parser TLV limitado, CRC16, identificação Pix, modalidade dinâmica, moeda BRL, país, localização e conferência de valor/txid quando presentes. O servidor nunca segue a URL do QR. O CRC detecta corrupção; a autenticidade continua dependendo de TLS/mTLS e da resposta autenticada do banco.
8. **Valores bancários aceitavam formato de apresentação:** a fronteira do Inter agora exige decimal canônico com duas casas; vírgulas, sinais, notação científica e formatos incompletos não são aceitos.
9. **CSV com fórmula precedida por espaços:** a defesa anterior só retirava caracteres perigosos no primeiro byte. Agora identifica fórmulas após espaços e prefixa apóstrofo, preservando o nome, além de escapar aspas/separadores.
10. **CSS com escapes:** as buscas literais não cobriam `@\\69mport`/`u\\72l`. CSS com escapes/comentários é recusado na importação, mantendo a lista de elementos/atributos permitidos.
11. **PostgreSQL remoto podia negociar conexão sem TLS se a URL fosse mal configurada:** transporte remoto agora exige TLS com validação de certificado/hostname. Exceção de conexão local existe para desenvolvimento/testes.
12. **Mensagens de banco nos logs:** substituídas por SQLSTATE/categoria fixa para evitar valores pessoais ou segredos em erros.
13. **Borda HTTP sem controles globais:** adicionados limite real de corpo, prazo de leitura, capacidade simultânea, limite de trabalho de senha, quota de API, recusa de compressão de entrada e cabeçalhos ambíguos.
14. **Envio reservado depois de desativar módulo:** a conciliação conferia o modo do Inter, mas não a disponibilidade atual do Financeiro antes de emitir um Pix ainda não criado. Agora o app injeta uma política de autorização, negada por padrão e revalidada antes do PUT. Pagamentos já emitidos continuam sendo consultados. Teste TLS comprova ausência de PUT com módulo pausado.
15. **Entrega sem bloqueio de novas vulnerabilidades:** adicionados RustSec/npm na validação que precede o deploy e numa rotina diária, commits imutáveis de Actions e verificações de segredos/migrações/backport.

## Matriz das 20 superfícies prioritárias

Não existe uma lista universal de “todas as medidas conhecidas”. As vinte superfícies abaixo foram priorizadas para esta arquitetura. “Existente” indica uma proteção revisada/testada que não foi inventada novamente nesta entrega.

| # | Superfície / CID | Controles e evidência |
|---|---|---|
| 1 | Autenticação e brute force — C/I/D | Argon2 com salt, erro genérico de login, senhas até 128 caracteres, quota HTTP e no máximo dois trabalhos públicos de senha simultâneos. Sem bloqueio longo da conta de login. |
| 2 | Sessão roubada/fixação — C/I | Token aleatório, digest no banco, expiração, cookies host-only HttpOnly/Secure/SameSite, rotação e invalidação em troca/reset; segunda confirmação para o banco. |
| 3 | Recuperação/MFA/replay — C/I | Consumo transacional único, reset administrativo revoga links; TOTP por administrador com janela limitada, passo monotônico e bloqueio de reutilização; oito códigos de recuperação de uso único armazenados por digest. Segredo cifrado com AAD por administrador. |
| 4 | IDOR/BOLA e multi-tenant — C/I | Conta vem da sessão ou publicação, autorização e consultas compostas por conta/item; capacidade imprevisível por compra; testes de leitura e escrita cruzadas. Existente, mantido. |
| 5 | Escalada funcional/propriedades — C/I | Banco apenas administrador; API privada do banco exige proprietário; permissões de equipe e allowlists de DTO/configuração; campos secretos não retornam ao formulário. |
| 6 | CSRF/origem/domínio forjado — I | Token aleatório e comparação em tempo constante, origem exata, domínio próprio verificado. Refresh privado do Pix agora exige CSRF também. Host encaminhado não seleciona outro tenant. |
| 7 | SQL injection — C/I/D | Parâmetros vinculados; nomes de esquema validados; fragmentos de relatório só usam enums internos, não entrada livre. Testes com payloads SQL e isolamento. |
| 8 | XSS/HTML/CSS — C/I | Escape contextual Dioxus, allowlist de compilação e URLs, scripts/event handlers descartados, bloqueio de CSS escapado; CSP complementar. Prévias isoladas. |
| 9 | Clickjacking, MIME e vazamento por referência — C/I | CSP frame-ancestors self, SAMEORIGIN, nosniff, no-referrer, Permissions-Policy e HSTS quando origem é HTTPS. |
| 10 | Upload/path traversal/bomba de imagem — C/I/D | Formatos/dimensões/tamanho e ownership, nomes de armazenamento gerados, quotas de partes/órfãos e decodificação limitada. Revisado com testes existentes. |
| 11 | SSRF/DNS rebinding/redirecionamentos — C/I | Inter usa hosts oficiais fixos/mTLS; fornecedor WMS exige HTTPS público, DNS resolvido/validado e fixado no envio, sem redirects, cabeçalhos controlados. QR não é buscado pelo servidor. |
| 12 | Webhook falso e n8n atravessando contas — C/I | HMAC Meta, número receptor comprovado, deduplicação de evento, grant expirável ligado a conta/remetente/destinatário, revisão do contexto e filtros por módulo/item. Existente, mantido. |
| 13 | Adulteração de preço, desconto, modo ou QR — I | Valor vem do servidor em centavos e é congelado; modo esperado é conferido; Teste nunca confirma pedido real; QR validado e banco autenticado. |
| 14 | Replay/idempotência/dupla cobrança — I | Mesmo token/txid/payload, consulta antes de PUT, leases persistentes e recibo globalmente único por ambiente/endToEndId. Testes de falha de rede após criação. |
| 15 | Corrida, commit parcial e liquidação falsa — I | Locks, recibos+cobrança+pedido na mesma transação, triggers diferidas, termos imutáveis e estado pago monotônico. Testes tentam forjar pagamento diretamente por SQL. |
| 16 | Resposta externa hostil/inconsistente — I/D | Corpo bancário limitado, timeout, OAuth com escopos, TLS/mTLS, calendário/txid/chave/valores/recibos conferidos; inconsistência ou devolução detectada vai para conferência. |
| 17 | Segredos/PII/cache/planilhas — C/I | AES-GCM com vínculo à conta, arquivo de chave restrito/persistente, no-store em APIs, segredo não volta ao formulário, logs sem corpo/query/CPF/token; CSV neutraliza fórmulas. |
| 18 | DoS/automação excessiva — D | Corpo API de 2 MiB, leitura em 10 s, resposta em até 60 s, 64 requisições admitidas, dois trabalhos de senha, mapa de quotas limitado, conta com quota persistente de pedidos; workers com concorrência limitada. |
| 19 | Dependências/CI/container — C/I/D | Correção revisada do lru, RustSec/npm/Gitleaks bloqueantes e verificações diárias, Actions por SHA, migrações imutáveis, container sem root/capabilities, no-new-privileges, raiz read-only, tmpfs limitado, limites CPU/memória/processos. |
| 20 | Reconhecimento, falhas silenciosas e rastreabilidade — C/I/D | Decoys passivos para /.env, /.git, wp-admin, phpMyAdmin e probes conhecidos: sempre 404, nunca credenciais falsas ou execução. Eventos JSON limitados globalmente a 120 por minuto, com limite adicional por origem para decoys, request ID e auditoria financeira append-only/transacional. |

## Operação e limites importantes

- **Autenticador:** Admin → Módulos → Financeiro → Configurar → Segurança bancária. Confirme a senha, leia o QR no autenticador, informe o código e guarde os oito códigos de recuperação. Para uma alteração em Produção, use um código ainda não utilizado. Reset de senha não desliga MFA. Não há endpoint para remover o fator somente com a sessão/senha.
- **Proxy:** `NUMAMATSU_TRUST_PROXY=1` é definido no Compose exclusivamente com a porta publicada em `127.0.0.1`. O Caddy sobrescreve/adiciona o IP do cliente; não exponha a porta 8080 diretamente. Fora dessa implantação, não habilite confiança em cabeçalhos sem validar a rede. A quota HTTP é por processo; a quota de pedidos e MFA é persistente. Réplicas/ataques volumétricos precisam de limite compartilhado/edge.
- **DoS:** os limites locais reduzem exaustão de app; não impedem saturação do link ou ataque distribuído à infraestrutura. Timeouts não desfazem efeitos já confirmados: consulte o mesmo pedido/txid antes de repetir.
- **CSP:** Dioxus 0.7.10 usa bootstrap inline/eval; essas exceções foram mantidas explicitamente para não quebrar a aplicação. Não é uma CSP estrita por nonce e não substitui a sanitização. TOTP protege mudanças bancárias, não é MFA global de login nem é resistente a phishing como WebAuthn.
- **Banco:** triggers defendem erros da aplicação e SQL ordinário, não um superusuário/owner comprometido que possa desligá-las. A conta atual também aplica migrações; separação completa de credenciais de migrador/runtime e RLS exigem uma migração operacional coordenada de todos os módulos, não foram anunciadas como concluídas.
- **Auditoria:** os logs JSON saem no stderr e têm rotação no Docker; a trilha financeira fica no PostgreSQL. Não foi configurado um SOC/SIEM externo ou alerta de plantão. Exporte e retenha trilhas em armazenamento separado com acesso restrito. O decoy é um detector de sondagem, não um serviço vulnerável aberto ao atacante.
- **Continuidade:** preserve e teste restauração do PostgreSQL e dos volumes com chaves; copie os backups cifrados para local separado, defina retenção/recuperação e faça exercício de restauração. Não é possível comprovar backups/retorno de produção sem acesso operacional.
- **Pix:** mTLS/OAuth, formato correto e CPF com dígitos válidos não certificam titularidade da chave nem identidade fiscal do comprador. A validação ponta a ponta da conta Inter/recebimento e a revisão regulatória atual ainda precisam da conta real e do responsável operacional/jurídico.
- **Conciliação posterior:** a venda não é confirmada por navegador nem webhook público. Devoluções inconsistentes detectadas na consulta exigem conferência; este fluxo não implementa MED nem iniciador de devolução, e não consulta indefinidamente pagamentos já encerrados. Processos de estorno e contestação são administrados no banco nesta versão.
- **Acesso administrativo inicial:** admin/admin automático foi limitado à origem local; uma instalação pública nova sem administrador deve provisionar uma senha forte pelo comando administrativo antes de iniciar. Administradores existentes não tiveram a senha alterada. O workflow de recuperação passou a ser somente manual e gera senha temporária aleatória em arquivo 0600 no servidor, sem imprimi-la no GitHub; recuperar exige acesso operacional por SSH. A recuperação não remove o autenticador. O arquivo é `/opt/apps/numamatsu/data/core/admin-recovery.txt`, criado exclusivamente (sem sobrescrever arquivos/links); após usar a senha temporária, o operador deve apagá-lo pelo acesso seguro. Configure revisão no ambiente production do GitHub e MFA no GitHub/AWS/Supabase. Não alteramos essas contas externas neste trabalho.

## Evidências reproduzíveis

`cargo test --workspace --features server --locked -- --test-threads=4` com PostgreSQL exclusivo de testes; `cargo clippy ... -- -D warnings`; compilação WASM; `cargo audit --deny warnings`; `npm audit --audit-level=moderate`; Gitleaks 8.24.3 com arquivo oficial e SHA-256 fixado; `python3 scripts/security/policy.py`; testes de implantação/Caddy e fluxo no navegador.

A revisão inclui testes do backport de memória, disputa de tokens, revogação, MFA/recovery, fraude por SQL, modo/tenant, Pix TLS local, formato/CRC, CSV, CSS, limites HTTP e cabeçalhos. Os resultados finais e o commit de entrega são registrados na mensagem de conclusão. O smoke test de CI usa a imagem release com raiz read-only e as restrições de execução antes de realizar o deploy. Nenhuma homologação bancária real está implícita nesses resultados.

### Resultado desta entrega

- 117 testes Rust aprovados com PostgreSQL separado, mais 11 testes de implantação/recuperação/TLS.
- Clippy com avisos negados e compilação web/WASM aprovados.
- RustSec sem vulnerabilidades/avisos na resolução atual; correção local do lru explicitamente documentada e testada, sem ignorar advisory.
- npm audit sem vulnerabilidades; Gitleaks não encontrou segredos nos arquivos candidatos a versionamento.
- Navegador: checkout de produto/serviço em Teste, CPF, QR, cópia/confirmação, retorno, relatórios, desativação de módulo e larguras 320/390/1440 aprovados.
- Navegador: cadastro do autenticador, QR, código válido, oito recuperações, recusa de senha incorreta e de Produção sem credenciais, permanência em Teste e ausência de erros CSP no fluxo aprovados.
- Base isolada de QA removida. Nenhum cliente real, banco publicado ou pagamento real foi usado. O smoke test da imagem release e o deploy ficam a cargo do GitHub Actions; não foram apresentados como já concluídos.
