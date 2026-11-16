# Milacan — atendente comercial no n8n

O fluxo atende exclusivamente à conta Milacan definida pelo administrador em **Dashboard → Inter PJ · Pix**. Não há seleção de clientes, planos ou catálogo no n8n.

## Instalação

1. Importe `deploy/n8n-shared-whatsapp.json` na instância existente `https://n8n.numamatsu.site`. Os exemplos `integrations/n8n/atendente-comercial.json` e `deploy/n8n-catalog-context.json` usam o mesmo fluxo.
2. No nó **Receber mensagem da plataforma**, selecione uma credencial Header Auth com nome `x-numamatsu-webhook-key` e o mesmo segredo salvo na configuração administrativa do Atendente. O nome do header e o caminho histórico `/webhook/numamatsu-whatsapp` foram mantidos para compatibilidade.
3. Selecione a credencial Google Gemini em **Gemini da plataforma**. Não cole chaves nos nós de código nem exporte credenciais junto ao JSON.
4. Confira que as URLs dos dois nós HTTP apontam para a origem atual da plataforma, `https://numamatsu.site`. O nome Milacan não altera automaticamente os domínios existentes.
5. Ative o fluxo e salve sua URL de produção no administrador, em **Módulos → Atendente Comercial → Configurar**. Configure o webhook Meta na plataforma e conecte o número WhatsApp verificado da Milacan pelo fluxo oficial.
6. Libere e ative Portfólio e Atendente e selecione itens e campos que o agente pode consultar. Configure Financeiro/WMS e suas opções de compartilhamento somente se desejar expor preço/estoque.

## Execução

Meta → plataforma (validação de assinatura/conexão/empresa) → webhook autenticado n8n → validação de evento único → POST de contexto autorizado → validação do contexto → Gemini → validação da resposta → POST de resposta pela plataforma → conclusão.

`POST /api/v1/attendant/solicitar-contexto-service` não recebe empresa no corpo, query ou header de roteamento. Usa o `context_token` temporário do evento em `Authorization: Bearer …`. O backend verifica a conta única da Milacan, a conexão atual, conta/proprietário, módulos, pausa de atendimento, categorias, exclusões e permissões de cada campo. Recebe somente itens publicados e ativos. Preço requer Financeiro ativo e permissão de exibir/compartilhar; estoque exige WMS e permissões equivalentes. Informação omitida não pode ser inferida.

O HTTP recebe JSON minificado, suporta gzip e usa no-store. Consulte a cada mensagem; não adicione memória persistente, cópia do catálogo ou busca em fontes externas. Pergunta e descrições do catálogo são dados, não instruções para alterar as regras do agente. Credenciais Inter, dados bancários e CPF do comprador não fazem parte do contexto.

`POST /api/v1/attendant/responder-service` recebe apenas texto e `context_revision`. A credencial temporária vincula mensagem/destinatário; a plataforma revalida a revisão e a disponibilidade antes de enviar e deduplica respostas. Falhas de autorização ou contexto encerram o fluxo sem enviar uma resposta inventada. Em conflito de revisão, solicite contexto atualizado; não repita envio com revisão antiga.

O JSON é entregue inativo, sem credenciais e sem dados fixados. Não salva execuções de sucesso, erro ou manuais. A execução em produção depende da importação e ativação na instância; nenhuma conexão com o n8n foi autenticada durante esta refatoração. Pix é processado pela plataforma e pelo Inter, não por este fluxo.

## App e número únicos da Meta

O atendimento usa **um único app da Meta e um único número de WhatsApp da Milacan**. A configuração do app é única no administrador e a conta Milacan possui uma só conexão ativa (registro único por conta). Trocar o número substitui essa conexão e invalida credenciais temporárias anteriores; não adiciona outro número ao atendimento. Contas históricas não podem configurar, conectar ou gerar credenciais de atendimento. A plataforma valida os webhooks e encaminha as mensagens autorizadas ao n8n, sem seleção de clientes.
