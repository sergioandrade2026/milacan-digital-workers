# Um n8n, vários WhatsApps oficiais

O n8n em `https://n8n.numamatsu.site` recebe eventos já validados pela plataforma. Cada cliente conecta seu WhatsApp pela Meta. A administração prepara o aplicativo conforme [o guia da Meta](../meta/README.md).

## Preparar o fluxo

1. Importe `atendente-comercial.json`. Ele vem desativado e sem segredos.
2. No Webhook **Receber evento verificado**, escolha uma credencial Header Auth: nome `x-numamatsu-webhook-key`, valor igual ao campo **Chave de recebimento do n8n** no dashboard do administrador. Nunca retire essa autenticação.
3. Ative o fluxo e cole sua URL de produção em **URL de produção do fluxo n8n** no dashboard. Não use a URL de teste.
4. **Solicitar Contexto Service** já chama o endereço fixo abaixo com a credencial temporária recebida no evento. Não configure uma chave global neste nó e não procure IDs na mensagem.
5. Use a saída desse nó como contexto do seu agente. A mensagem original está em `$('Receber evento verificado').first().json.body.message`. `event_id` permite impedir execuções duplicadas; `company_id` é informação do evento autenticado, não parâmetro para selecionar o catálogo.
6. O nó final apenas confirma o recebimento do modelo. Antes de usar com consumidores, conecte seu agente/fluxo real e estabeleça persistência e idempotência por `event_id` antes de confirmar sucesso. O exemplo não envia respostas ao WhatsApp nem configura um agente de IA.

```text
POST https://numamatsu.site/api/v1/attendant/solicitar-contexto-service
Authorization: Bearer CONTEXT_TOKEN_DO_EVENTO
```

Sem corpo, query, UUID de produto ou ID de empresa. Qualquer mensagem, inclusive “Olá”, chega com a identidade da conexão. A autenticação é obrigatória; retirar parâmetros não significa acesso anônimo.

## Segurança do agente

O resultado tem `company_id`, `version`, `business`, `instructions`, `categories` e `items`. É o catálogo completo permitido, atualizado em cada chamada. Campos opcionais bloqueados não existem no JSON. Itens desmarcados não são enviados. Informações confidenciais escritas dentro de uma descrição liberada fazem parte daquele texto: revise o cadastro.

Não use catálogos anteriores, não misture memória entre empresas e não invente preço/estoque ausente. Separe a memória por empresa, conexão e consumidor. Nunca entregue tokens ao modelo nem envie o JSON inteiro ao consumidor. O workflow exportado desativa gravação de execuções; revise também as políticas globais de logs e a segurança de acesso do n8n.

O n8n descompacta gzip automaticamente. Não é preciso compactar/descompactar manualmente. Respostas 401, 403 ou 429 interrompem a obtenção de contexto; o modelo não transforma falhas em catálogo vazio nem confirma sucesso. Não contorne bloqueios com encaminhamento para terceiros.

A credencial temporária expira após cinco minutos e deixa de funcionar após desconexão/reconexão. A chave do provedor fica cifrada na plataforma, nunca no contexto ou no workflow. Mensagens da Meta só são encaminhadas após assinatura válida e verificação do WABA, conta, plano e módulos. O número escrito no Portfólio não dá acesso à integração.

A plataforma continua com uma tabela compartilhada de produtos, com índices globais de UUID e por conta; carregar o catálogo usa sempre a conta autenticada, sem varredura por texto ou descoberta por produto.
