# Milacan — Pix Inter PJ em produção

O administrador configura a conta PJ recebedora em **Dashboard → Inter PJ · Pix** (também em **Módulos → Financeiro → Configurar**). Primeiro define a conta Milacan desta instalação. O vínculo é único e auditado; outra empresa não pode substituí-lo pela interface. As contas e cobranças antigas são preservadas.

## Configuração

Preencha Client ID, Client Secret, certificado PEM, chave privada PEM sem senha, chave Pix cadastrada na conta Inter PJ e conta corrente opcional (somente números). Validade: 1–1440 minutos. Consulta: 15–300 segundos. Os hosts oficiais do Inter são fixos, TLS validado e sem redirecionamentos.

O backend força modo e ambiente de produção em toda gravação administrativa. Exige senha atual e TOTP novo ou código de recuperação de uso único. Antes de persistir, verifica configuração, OAuth2/mTLS e revalida autorização. Campos secretos vazios preservam os valores anteriores. O retorno ao formulário nunca inclui Client Secret, certificado ou chave privada.

Não existe botão para ativar simulador ou selecionar sandbox na interface. Configurações legadas de teste não são convertidas em produção automaticamente: precisam ser salvas e validadas pelo administrador. Sem produção configurada, o checkout rejeita a compra; nunca cria pedido de teste como fallback. O endpoint legado de confirmar simulação rejeita todas as chamadas.

## Compra e conciliação

1. O servidor verifica empresa Milacan, publicação, produto ativo/publicado, Financeiro liberado/ativo e preço vigente.
2. Valida nome e CPF (formato e dígitos; não consulta Receita Federal). O preço vem do servidor.
3. Persiste pedido e reserva idempotente com txid antes da comunicação bancária.
4. O worker consulta antes de emitir, usa PUT no mesmo txid e obtém o QR e o Pix copia e cola do Inter.
5. Copiar somente copia. O comprador paga no banco de sua preferência.
6. A conciliação autenticada valida txid, chave, valor, calendário e identificadores dos recebimentos. Recebimento e venda real são registrados na mesma transação; repetição não duplica receita.
7. A página acompanha o estado e permite retomada por identificador opaco em sessionStorage, sem guardar CPF ou credenciais no navegador.

Não é necessário usar n8n ou webhook bancário para confirmar. A fila, tentativas, leases e versões de credenciais são persistidas. Falhas de rede não recriam cobranças com outro txid. Desativar Financeiro bloqueia novas emissões, mas mantém conciliação das antigas. Expiradas são conferidas por até 48 horas para recebimentos tardios. Dados inconsistentes ficam em conferência, sem confirmação falsa.

## Segredos e operação

Credenciais e payload com CPF usam AES-256-GCM e vínculo à conta/solicitação. Preserve `$NUMAMATSU_DATA_DIR/private-integrations/inter-encryption.key` e o volume em backups; não renomeie o diretório por causa da marca. Réplicas precisam compartilhar a chave protegida. Nunca colocar segredos no Git, logs, frontend ou n8n.

O worker já é iniciado pela aplicação. A política de emissão agora exige também o vínculo Milacan. Vendas históricas de teste ficam separadas e não são receita real; a consulta dessas vendas não permite emitir novas simulações. Não foram adicionados reembolsos, cancelamentos bancários, Pix recorrente ou movimentação automática de estoque.

Salvar exige credenciais reais válidas da conta PJ e permissões `cob.read cob.write` habilitadas no Inter. Verificar conexão comprova autenticação, não um recebimento completo. A entrega de código não equivale à configuração bancária em produção: não foram fornecidos segredos nem realizado Pix real nesta sessão.

As revisões datadas anteriores descrevem o sistema à época; a especificação atual em `contexto.md` prevalece sobre trechos antigos de planos, multiempresa e simulação.
