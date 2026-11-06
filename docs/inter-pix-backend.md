# Banco Inter PJ — backend Pix

O checkout público continua **inteiramente simulado**: QR de teste, código de teste, botão Copiar e retorno ao produto. Nenhuma dessas ações chama o Inter. Vendas simuladas continuam separadas de cobranças bancárias.

## Integração disponível

O módulo `numamatsu_finance::inter` implementa OAuth2 Client Credentials com certificado mTLS, criação idempotente de cobrança imediata por `PUT /pix/v2/cob/{txid}` e consulta por `GET` no mesmo endereço. O QR é gerado localmente a partir de `pixCopiaECola` recebido do banco. Os únicos hosts aceitos são os oficiais de sandbox e produção, sem redirecionamentos.

Referência: [SDK oficial Inter em Python](https://github.com/inter-co/pj-sdk-python/tree/594744c905ca402d9771f943753420ce334eb594), especialmente `Constants.py`, `EnvironmentEnum.py`, `TokenUtils.py` e `ImmediateBillingClient.py`.

## Configuração por empresa

As funções privadas Dioxus em `apps/platform/src/finance/inter.rs` exigem sessão válida, módulo Financeiro ativo e proprietário da conta. O servidor identifica a empresa pela sessão; não recebe um identificador de empresa enviado pelo navegador.

- `inter_status`: retorna ambiente e dados mascarados; nunca retorna segredos.
- `inter_save_configuration(configuration, csrf)`: salva Client ID, Client Secret, certificado PEM, chave privada PEM sem senha, chave Pix e conta corrente opcional. Campos secretos vazios preservam os anteriores.
- `inter_check_connection(csrf)`: verifica a autenticação no Inter, sem gerar cobrança.
- `inter_create_charge(input, csrf)`: operação bancária separada do checkout público. Recebe `request_id`, `item_id`, `payer_name` e `cpf`. O preço com desconto é obtido no servidor e o produto deve pertencer à empresa e estar ativo.
- `inter_refresh_charge(id)`: consulta uma cobrança da própria empresa no banco.

O administrador configura as credenciais em **Módulos → Financeiro → Configurar → Credenciais do Inter**. Selecione o cliente, preencha os campos e clique em **Salvar configuração**. Depois, use **Testar conexão salva**. O teste autentica no banco sem gerar cobrança. Cole o conteúdo completo dos arquivos PEM nos campos de certificado e chave privada.

Os endpoints administrativos em `finance/admin.rs` exigem administrador da plataforma, verificam a existência da conta selecionada e aplicam CSRF em gravações e testes de conexão. A resposta carrega somente campos editáveis não secretos; segredos e certificado salvos não são enviados ao navegador. Campos secretos vazios preservam os valores anteriores. As credenciais continuam isoladas por empresa. A interface de compra não foi alterada.

Sandbox é o padrão. Mesmo com configuração de produção salva, criar cobranças reais exige `NUMAMATSU_INTER_PRODUCTION_ENABLED=1` no servidor. Não habilite essa variável para manter as operações bancárias reais bloqueadas. Consultar uma cobrança existente continua permitido.

Solicite no Inter as permissões `cob.read` e `cob.write`. Certificado e chave devem corresponder à aplicação e ao ambiente escolhido. A validação local de CPF verifica formato e dígitos verificadores; não consulta a Receita Federal.

## Persistência e novas tentativas

A migração financeira 002 adiciona configurações e solicitações bancárias separadas das vendas de teste, com índices por empresa, data e produto. Credenciais e solicitação original (incluindo CPF) usam AES-256-GCM, nonce aleatório e vínculo criptográfico com a empresa e a solicitação.

A chave fica em `$NUMAMATSU_DATA_DIR/private-integrations/inter-encryption.key`, com permissão restrita. Preserve esse arquivo no volume persistente e nos backups protegidos. Sem ele os dados não podem ser recuperados; o sistema não substitui uma chave perdida para registros existentes.

Cada compra bancária precisa de um `request_id` de 32 caracteres hexadecimais, mantido pelo chamador até obter um resultado definitivo. O `txid` deriva da empresa e desse identificador. Repetir a solicitação consulta primeiro o banco e reutiliza o mesmo `txid` e o preço original. Alterar produto ou comprador com o mesmo identificador é recusado. Após erro de rede, consulte a cobrança; não gere outro identificador para a mesma compra.

Certificados e segredos podem ser renovados. Depois da primeira solicitação bancária, trocar ambiente, Client ID, conta ou chave Pix é bloqueado para preservar a consulta das cobranças existentes. Uma futura troca de conta precisará de versionamento de conexões.

## Confirmação e limites desta etapa

Somente uma consulta autenticada ao banco retorna `paid=true`, após conferir `txid`, chave Pix, valor original, identificadores dos recebimentos e soma recebida. A expiração usa a criação e o prazo retornados pelo banco, em vez do horário da reserva local. Datas ou estruturas de recebimentos/devoluções inválidas são recusadas. Respostas com devoluções ou valores divergentes são recusadas para revisão. Nenhum callback público aceita uma declaração de pagamento do navegador.

Esta etapa não registra cobranças reais como vendas no BI, não movimenta estoque e não instala webhook bancário nem reconciliação automática. O banco é a fonte do estado retornado por consulta; a tabela local guarda a solicitação idempotente. Esses pontos devem ser conectados quando a compra real substituir a simulação.

A autenticação e o protocolo são testados com servidor HTTPS local exigindo certificado de cliente; não foram fornecidas credenciais reais para homologação no Inter. Não houve cobrança bancária real durante a implementação.

A avaliação de completude e os requisitos pendentes para pagamentos reais estão em [Revisão Inter Pix](revisao-inter-pix.md).
