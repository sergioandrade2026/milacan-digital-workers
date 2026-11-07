# Inter PJ Pix — Teste e Produção

## Configuração no administrador

Abra **Módulos → Financeiro → Configurar**, selecione o cliente e configure:

- **Modo Produção** desligado: compra simulada, como antes. Copiar confirma somente uma venda de teste.
- **Modo Produção** ligado: cobrança Pix real do Inter, confirmada exclusivamente por consulta autenticada ao banco.
- **Validade do Pix**: de 1 minuto a 24 horas.
- **Intervalo de verificação**: de 15 a 300 segundos.
- **Ambiente Inter**, Client ID, Client Secret, certificado PEM, chave privada PEM sem senha, chave Pix e conta corrente opcional.

Produção exige o ambiente de produção do Inter. Ao salvar nesse modo, a plataforma valida os campos e autentica com OAuth2 e mTLS antes de persistir a ativação. O modo Teste pode ser salvo sem credenciais; campos secretos vazios preservam os anteriores. Configuração e troca de modo são exclusivas do administrador e exigem a senha atual. Mudanças de/para Produção exigem também o autenticador TOTP ou um código de recuperação de uso único, configurados em Segurança bancária. Contas existentes continuam em Teste após a migração.

O ambiente Sandbox do banco é uma opção técnica de autenticação/homologação; o modo público Teste sempre mantém o simulador local, sem emitir cobranças bancárias. O botão **Testar conexão salva** verifica a autenticação, sem criar Pix.

A variável antiga `NUMAMATSU_INTER_PRODUCTION_ENABLED` não é mais utilizada: o modo salvo no administrador é a configuração efetiva por cliente. Não é necessário editar o servidor para alternar o modo.

## Compra em produção

1. O servidor identifica a empresa pelo portfólio e confere conta, publicação, módulo e preço.
2. O visitante informa nome e CPF. A validação de CPF confere formato e dígitos verificadores; não consulta a Receita Federal.
3. O pedido e a solicitação idempotente são gravados antes de contatar o banco. Valor, desconto e item vêm do servidor. A resposta inicial pode mostrar **Preparando seu Pix**.
4. O conciliador consulta o txid; somente cria a cobrança por PUT se ela ainda não existe e a conexão atual continua habilitada para essa criação.
5. O código e o QR reais são obtidos do Inter. Copiar apenas copia: não confirma pagamento nem registra venda.
6. O conciliador confere txid, chave, valor, calendário, recebimentos e seus identificadores. Somente uma confirmação bancária válida registra a venda real.
7. A página acompanha o estado automaticamente e retorna ao produto/serviço após a confirmação. A aba guarda somente o identificador imprevisível da compra em sessionStorage, permitindo retomada ao recarregar, sem armazenar CPF ou credenciais no navegador.

O link com slug e o domínio próprio usam o mesmo fluxo, com verificação da origem HTTPS exata e CSRF. Uma consulta pública exige conta, item e identificador corretos e não retorna CPF, nome do comprador ou credenciais.

## Confirmação automática e recuperação

A aplicação inicia um conciliador com até quatro consultas concorrentes. A fila, os bloqueios temporários de processamento, as tentativas, os estados e os erros são persistidos no PostgreSQL. Não é preciso configurar webhook do Inter nem n8n para receber confirmação.

Novas tentativas usam o mesmo txid e o mesmo payload, consultando antes de criar. Uma falha de rede depois de um PUT não gera outra cobrança. O token de processamento impede que um trabalhador antigo altere o resultado de outro.

Os recebimentos têm unicidade por ambiente bancário e endToEndId. Recebimentos, estado da cobrança e venda são atualizados na mesma transação. Uma confirmação repetida não duplica receita. O horário de recebimento do banco determina a data da venda.

Erros de autenticação e rede permanecem na fila; respostas inconsistentes exigem conferência e não produzem confirmação falsa. Cobranças expiradas continuam sendo conferidas por até 48 horas desde a criação para capturar uma confirmação tardia. Pendências sem resposta conclusiva continuam sendo verificadas. Cobranças recusadas/encerradas não são recriadas automaticamente.

Selecionar Teste não cancela Pix já emitidos: as cobranças reais existentes continuam sendo conciliadas. Solicitações ainda não emitidas não criam novos Pix de produção depois da desativação. Alterações de conexão preservam versões criptografadas para consultar cobranças anteriores, e certificados/segredos da mesma identidade podem ser renovados.

## Financeiro e relatórios

Vendas simuladas e reais ficam separadas. O filtro **Vendas exibidas** permite consultar o modo atual, as vendas reais ou as de teste, sem alterar o modo de cobrança. Indicadores, gráficos, insights e CSV usam a seleção correspondente. Os relatórios são atualizados periodicamente enquanto o painel está visível.

A aba **Pagamentos Pix** mostra as últimas 100 cobranças reais e seus estados, incluindo pendências e problemas de consulta. Dados inconsistentes ou devoluções detectadas exigem conferência no Inter. Este módulo não inicia devoluções, cancelamentos bancários, Pix recorrente ou cobranças com vencimento; não há automação de movimentação de estoque nessa entrega.

## Credenciais e operação

As credenciais e o pedido bancário (incluindo CPF) usam AES-256-GCM com vínculo à empresa e à solicitação. A chave fica em `$NUMAMATSU_DATA_DIR/private-integrations/inter-encryption.key`, com permissão restrita. Preserve o volume e seus backups. Réplicas precisam compartilhar essa mesma chave protegida.

Os hosts são oficiais e fixos; TLS é validado e redirecionamentos são recusados. OAuth usa `cob.read cob.write`, cache limitado por empresa e credenciais e uma renovação após HTTP 401. O cartão/configuração não recebe endpoint arbitrário do usuário.

Os campos devem pertencer à conta Inter PJ recebedora e a chave Pix precisa estar cadastrada nela. A autenticação não comprova um pagamento de ponta a ponta: o recebimento efetivo depende da conta habilitada no banco e do pagamento feito pelo comprador.

Referência: [SDK oficial Inter](https://github.com/inter-co/pj-sdk-python/tree/594744c905ca402d9771f943753420ce334eb594), comparando OAuth, mTLS, cobrança imediata e consulta. Os testes usam PostgreSQL e servidor bancário local exigindo certificado de cliente. Nenhuma cobrança ou transferência real foi feita durante a implementação.

A revisão de segurança e seus limites estão em [seguranca-financeiro-2026-11-07.md](seguranca-financeiro-2026-11-07.md). O banco também impõe invariantes de liquidação/imutabilidade e a trilha financeira append-only.
