# WhatsApp configurado diretamente na Meta e no n8n

A conexão OAuth/Embedded Signup pela plataforma foi removida. As instruções antigas de retorno OAuth, conexão, verify token e callback da plataforma não se aplicam mais.

Configure o app no site da Meta e use o callback exibido pelo **WhatsApp Trigger** do n8n. O n8n recebe e envia as mensagens; a Milacan apenas responde à consulta de contexto HTTP autenticada.

O arquivo `integrations/n8n/Milacan.json` preserva as referências de credenciais e o número do fluxo enviado pelo usuário. Selecione a credencial HTTP de contexto e publique no n8n após a implantação da API simplificada. Consulte [o guia atual](../integrations/n8n/README.md).
