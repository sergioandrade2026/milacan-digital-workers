# Um único atendimento para todas as empresas

Cada cliente mantém seu próprio negócio, conta de WhatsApp e número na Meta. A Numamatsu usa um aplicativo próprio de integração para receber a autorização dessas empresas. O cliente não precisa criar aplicativo de desenvolvedor, ter um n8n, cadastrar URLs ou fornecer tokens ao atendente.

A autorização acontece pelo botão **Conectar WhatsApp**, nas configurações do Atendente Comercial. A Meta confirma o acesso ao negócio e ao número. Não basta digitar um telefone no Portfólio para assumir esse número.

## Configuração única da Numamatsu

1. Configure e obtenha a aprovação do aplicativo da Numamatsu na Meta como provedor da integração, com WhatsApp Embedded Signup e permissões de gerenciamento e mensagens para empresas externas. Os dados de um aplicativo de teste, por si só, não liberam contas de todos os clientes. A liberação depende da análise da Meta.
2. Em **Administração → Módulos → Atendente Comercial → Configurar**, informe os dados desse aplicativo e da configuração de cadastro. Cadastre na Meta o endereço de recebimento mostrado pela plataforma e o token de verificação. Configure os domínios e URLs autorizados exigidos pela Meta para `numamatsu.site`.
3. Clique em **Baixar fluxo único** e importe o arquivo em `n8n.numamatsu.site`. O arquivo também está em `deploy/n8n-shared-whatsapp.json`.
4. No nó **Receber mensagem da plataforma**, selecione uma credencial **Header Auth** com nome `x-numamatsu-webhook-key`. O valor deve ser igual à **Chave de recebimento do n8n** salva na Numamatsu.
5. No nó **Gemini da plataforma**, selecione a credencial Gemini já usada pela Numamatsu. Ela é única; não crie credenciais Meta ou Gemini por cliente.
6. Publique o fluxo. Salve na Numamatsu a URL de produção `https://n8n.numamatsu.site/webhook/numamatsu-whatsapp` e ative a integração. Se a URL gerada pelo n8n for diferente, ajuste apenas esse endereço global.

O fluxo novo usa o gatilho **Webhook** da plataforma. O WhatsApp Trigger e o nó de envio da Meta de um fluxo antigo ficam ligados a credenciais específicas e devem ser desativados na passagem para este fluxo. Não conecte memória compartilhada ao Gemini. Remova catálogos antigos de prompts e memórias antes da troca.

## O que cada cliente faz

1. Prepara o próprio negócio e número no WhatsApp oficial da Meta.
2. Ativa os módulos necessários no seu plano e clica em **Conectar WhatsApp** na Numamatsu.
3. Autoriza o próprio negócio na janela da Meta e escolhe os produtos e informações que o atendente pode conhecer.

O cliente não informa endereço do n8n, chave da plataforma ou credenciais de outra empresa. O WhatsApp do atendente pode ser diferente do contato público cadastrado no Portfólio.

## Caminho das mensagens

A Meta entrega a mensagem à Numamatsu. A plataforma identifica a empresa pelo número receptor verificado e guarda o atendimento numa fila protegida. O n8n recebe uma autorização temporária para aquele atendimento, busca o catálogo filtrado e usa o Gemini. Por fim, devolve apenas a resposta e a versão do contexto à Numamatsu.

A Numamatsu envia pelo número correto, usando a autorização daquela empresa. Tokens da Meta nunca são enviados ao n8n. O fluxo não escolhe empresa, remetente ou destinatário. Se o catálogo mudar durante a resposta, será necessário consultar o contexto novamente.

A implementação atual responde mensagens de texto recebidas. O QR Pix continua sendo simulação e este fluxo não confirma pagamentos. Sem a configuração e aprovação da Meta e sem publicar o fluxo no n8n, a conexão oficial não entra em operação.

## Limites de execução e revisão do contexto

O arquivo exportado recusa execuções com mais de um item: cada mensagem deve manter seu próprio grant e contexto. Não agrupe empresas em um único item ou execução de IA. A plataforma limita a duas execuções simultâneas por empresa nos quatro workers existentes, preserva ordenação por conversa e não cobra da cota de contexto a conferência interna da revisão antes do envio.

Essas mudanças no arquivo não importam, publicam nem substituem o fluxo ativo do n8n automaticamente. A conexão inicial continua dependendo da configuração correta de WhatsApp Embedded Signup na Meta, fora do processamento de mensagens do n8n.
