# Configuração da Meta fora da plataforma

A configuração integrada da Meta foi removida da Milacan. Configure todo o app no site da Meta e as credenciais de WhatsApp diretamente no n8n.

A plataforma fornece apenas contexto filtrado por HTTP, protegido por chave. Use o callback exibido pelo **WhatsApp Trigger** do n8n; as rotas antigas `/api/v1/attendant/meta/*` e `/api/v1/attendant/responder-service` não fazem parte do fluxo e não estão mais registradas.

Veja [a configuração atual e o JSON atualizado](../n8n/README.md).
