> Para atender várias empresas no mesmo fluxo, use agora [o fluxo único de WhatsApp](n8n-shared-whatsapp.md). O subfluxo abaixo permanece apenas para compatibilidade com integrações anteriores.

# Catálogo da Numamatsu no n8n

1. Na Numamatsu, abra **Administração → Módulos → Atendente Comercial → Configurar**. Abra **Acesso alternativo à API** e, em **Acesso do n8n ao catálogo**, gere a chave. Ela é exibida somente ao gerar; guarde no gerenciador de credenciais do n8n.
2. Importe `n8n-catalog-context.json` no n8n. No nó **Buscar catálogo autorizado**, escolha uma credencial **Header Auth**: nome `Authorization`, valor `Bearer SUA_CHAVE`. Não cole a chave no código do fluxo.
3. No fluxo atual, coloque **Execute Sub-workflow** depois do **WhatsApp Trigger**, selecione este subfluxo e envie todos os dados do evento. Aguarde sua conclusão.
4. No Gemini, use `system_context` como instrução de sistema e `question` como mensagem do usuário. Não anexe memória antiga do catálogo. Use `reply_to` para responder ao remetente. Não compartilhe memória entre empresas.
5. Cada empresa precisa conectar seu WhatsApp verificado na Numamatsu e ativar Portfólio e Atendente Comercial. Para receber preço ou estoque, o respectivo módulo deve estar ativo, o item deve permitir exibição/compartilhamento e o Atendente deve ter o campo autorizado.

O subfluxo identifica a empresa pelo **phone_number_id do número receptor**, não pelo telefone de quem escreveu ou por um ID informado no texto. Faz POST sem corpo para `https://numamatsu.site/api/v1/attendant/solicitar-contexto-service`. O n8n descompacta a resposta gzip automaticamente.

Se a consulta falhar, pare a resposta comercial. Não use catálogo antigo, cache, dados fixos no prompt nem outras fontes. A API não consegue apagar uma memória que já foi armazenada fora da Numamatsu: remova do agente atual eventuais catálogos anteriores antes de usar este fluxo. Dados bloqueados não devem ser colocados nas descrições de produtos ou em campos personalizados que continuam autorizados.

O arquivo não contém senhas e não publica ou altera seu fluxo atual automaticamente. O pagamento do portfólio permanece em simulação, sem cobrança real pelo Inter.
