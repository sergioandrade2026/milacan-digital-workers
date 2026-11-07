# Revisão da integração Inter PJ Pix — 06/11/2026

**Registro histórico:** os bloqueadores de implementação descritos abaixo foram tratados na entrega dos modos Teste/Produção. Consulte o [funcionamento atual](inter-pix-backend.md). A validação na conta real depende das credenciais e dos pagamentos do cliente; os testes da implementação usam banco simulado com mTLS.

## Resultado

A integração está implementada para a etapa solicitada: configurar credenciais, autenticar, criar e consultar cobranças no backend, mantendo o checkout público simulado. **Ela ainda não representa um fluxo completo de recebimento real em produção.**

Referência técnica examinada: SDK oficial `inter-co/pj-sdk-python`, commit `594744c905ca402d9771f943753420ce334eb594`. A comparação verifica os hosts, OAuth, mTLS, escopos, rotas de cobrança e campos retornados. Não substitui homologação na conta do Inter nem certifica mudanças posteriores da documentação bancária.

## O que está implementado e verificado

| Recurso | Situação |
| --- | --- |
| Configuração visual por cliente no administrador | Ambiente, Client ID, Client Secret, certificado, chave privada, chave Pix e conta corrente opcional. |
| Proteção das credenciais | AES-256-GCM, vínculo criptográfico com a conta, armazenamento persistente da chave; segredos não retornam ao navegador. |
| Autorização da plataforma | Configuração administrativa exige administrador; operações privadas exigem conta, módulo e proprietário válidos. Escritas usam CSRF. |
| Autenticação bancária | OAuth2 Client Credentials com mTLS, escopos `cob.read cob.write`, token reutilizado durante a operação e renovado uma vez em HTTP 401. |
| Comunicação | Hosts oficiais fixos de sandbox e produção, validação TLS, redirecionamentos desativados, timeout e limite de resposta. |
| Criação de cobrança imediata | `PUT /pix/v2/cob/{txid}`; valor e desconto calculados no servidor, nome e CPF validados. |
| Repetição de solicitação | Reserva persistida por empresa e identificador; mesmo txid e mesmo payload após erro, consultando antes de tentar criar novamente. |
| Consulta | `GET /pix/v2/cob/{txid}` com verificação de identidade bancária e isolamento de empresa. |
| QR code e copia e cola | QR gerado do código retornado pelo banco. Nenhum endereço de QR arbitrário é acessado. |
| Expiração | Corrigida nesta revisão: criação e duração informadas pelo banco, aceitando a duração original da solicitação se o banco omitir esse campo. |
| Verificação de pagamento | Confere txid, chave, valor, recebimentos positivos, duplicidade dos identificadores na resposta e devoluções. Datas e estruturas inválidas são recusadas. |
| Checkout público | Continua com QR e código simulados; Copiar não confirma nem cria cobrança Inter. |
| Proteção de produção | Criação bancária em produção continua bloqueada sem `NUMAMATSU_INTER_PRODUCTION_ENABLED=1`. |

## Correções desta revisão

A expiração anteriormente vinha da reserva local. Uma tentativa enviada depois de um atraso podia aparecer expirada antes do prazo bancário. A resposta agora usa `calendario.criacao + calendario.expiracao` do banco e devolve esse vencimento ao chamador. O limite local da reserva continua impedindo a criação de uma solicitação abandonada; ele não determina mais o estado de uma cobrança já existente no banco.

A leitura de recebimentos também foi reforçada: estruturas inválidas de `pix` ou `devolucoes`, valores não positivos e uma chave recebedora divergente no recebimento não podem confirmar pagamento.

## O que falta antes de ativar compras reais

1. **Estado financeiro persistente.** Hoje a tabela Inter guarda a solicitação, valor e referência idempotente; o resultado de pagamento é obtido por consulta. É necessário persistir estados, transições e recebimentos com unicidade de `endToEndId`, sem duplicar baixas ou vendas após reinícios e novas tentativas.
2. **Confirmação automática.** Implementar consulta periódica autenticada ou webhook seguro do Inter. Webhook não é obrigatório se houver reconciliação periódica confiável. A etapa atual não possui nenhum dos dois mecanismos automáticos.
3. **Registro de vendas reais.** Integrar o pagamento confirmado aos pedidos, vendas e BI, mantendo separação entre teste e produção. A baixa de estoque precisa obedecer às regras do módulo WMS e ser idempotente quando aplicável.
4. **Checkout real com ativação explícita.** O visitante atualmente não chama a API bancária; os endpoints Inter são privados. Uma compra real precisará emitir e acompanhar a cobrança sem expor credenciais, sem aceitar valor do navegador e sem tratar o clique em Copiar como confirmação bancária. A simulação foi preservada por solicitação do usuário.
5. **Homologação no Inter.** Conferir credenciais, certificado, permissões e chave Pix na conta correta; testar criação, consulta, expiração, pagamento, falhas e novas tentativas. O botão atual de teste confirma autenticação OAuth/mTLS; ele não gera uma cobrança nem comprova todo esse ciclo.

Sem essas etapas, não se deve apresentar o módulo como recebimento Pix real de ponta a ponta, mesmo que a autenticação funcione.

## Recursos adicionais fora da etapa solicitada

Não foram implementados cancelamento/alteração de cobrança, devolução Pix, listagem bancária paginada, cobrança com vencimento, lote ou Pix recorrente. Esses serviços fazem parte de outros fluxos da API e não são requisitos para a base atual de cobrança imediata. Também não há versionamento de conexões para trocar de conta/Client ID/chave Pix preservando histórico; alterações de identidade bancária são bloqueadas após a primeira reserva. A renovação de certificado e segredo da mesma conexão continua permitida.

## Validação

Testes locais de mTLS e OAuth, renovação de token, redirecionamentos, isolamento entre empresas, criptografia, repetição de solicitação e conferência do pagamento. A revisão adicionou testes de calendário bancário, prazo local divergente, datas inválidas, estruturas de recebimento/devolução inválidas e chave recebedora divergente. Não houve chamada à conta real do Inter nem cobrança bancária.

Resultado desta revisão: 100 testes da workspace aprovados, incluindo 14 do Financeiro; Clippy sem avisos e compilação web/WASM aprovados. O comportamento público de compra não foi alterado.
