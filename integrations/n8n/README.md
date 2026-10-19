# Contexto do catálogo para o atendente n8n

O n8n fornece o agente e a conexão com o WhatsApp. A plataforma fornece **o catálogo completo autorizado como JSON de contexto**, sem paginação e sem conceder acesso ao banco. A conexão de contato do WhatsApp é configurada apenas no Portfólio, não novamente no Atendente.

## Conectar o agente

1. Cadastre o WhatsApp de contato no Portfólio. Ative os módulos Portfólio e Atendente Comercial. Escolha categorias e informações, marque Atendimento ativo e salve.
2. Na seção recolhida **Integração com n8n**, gere uma chave. Guarde-a em uma credencial **Header Auth** do n8n: nome `Authorization`, valor `Bearer SUA_CHAVE`. Não inclua o segredo em URLs, prompts ou mensagens. A chave identifica uma conta e pode ser revogada/substituída; expira em 90 dias.
3. No fluxo do seu agente, adicione um nó HTTP Request: método **POST**, URL `https://numamatsu.site/api/v1/attendant/context`, corpo JSON `{}`, autenticação pela credencial acima. A resposta é JSON; o n8n anuncia suporte a gzip e faz a descompactação HTTP automaticamente.
4. Use o resultado como contexto do agente a cada atendimento/pergunta. Acrescente a mensagem recebida separadamente, preservando nome e ID fornecidos pelo botão do Portfólio. Não inclua a chave no contexto. Não use fonte alternativa para recuperar dados omitidos e não reutilize contexto anterior após mudanças nas permissões.
5. A mensagem genérica do contato é “Olá! Gostaria de obter mais informações.”. Nos itens: “Olá! Gostaria de tirar dúvidas sobre Nome (ID: código)”. O número e os links do Portfólio funcionam mesmo com o Atendente desativado; apenas a consulta ao contexto fica bloqueada.

O arquivo `atendente-comercial.json` é um **subfluxo interno para fornecer contexto ao agente**, não um fluxo para responder diretamente ao cliente com o JSON inteiro. Ele vem desativado e sem credenciais. Configure uma credencial Header Auth no Webhook interno e outra no nó de consulta da plataforma. Conecte esse subfluxo como ferramenta/fonte de contexto do seu fluxo existente. As execuções do modelo não armazenam dados de sucesso, erro ou execução manual. Credenciais e conexões devem ficar separadas por conta.

## Contrato do contexto

`POST /api/v1/attendant/context`, corpo `{}`, `Authorization: Bearer ...`.

Resposta: `version`, `business`, `instructions`, `categories` e `items`. `items` contém **todos** os produtos e serviços ativos, publicados e pertencentes às categorias autorizadas. Nome, ID, tipo e categoria são identificação básica. Descrição, imagens e características dependem dos controles do módulo. Preço e estoque exigem liberação tanto no módulo como no Portfólio. Campos não autorizados são omitidos antes da serialização. Valores de preço usam centavos de real.

`images`, quando liberado, contém referências para consulta autenticada pelo endpoint de imagem. Não são incorporados arquivos base64 no contexto completo, evitando aumentar desnecessariamente o JSON.

Não há acesso a usuários, outras contas, tabelas arbitrárias ou alterações do catálogo. A autorização é recalculada em toda requisição. Módulo desativado, atendimento pausado, conta suspensa, plano sem o módulo ou chave revogada impedem acesso. O número de WhatsApp não altera essas verificações.

A API serializa JSON minificado com `serde_json`. Com `Accept-Encoding: gzip`, usa gzip de baixa latência (`flate2`, backend Rust, nível rápido), escrevendo a serialização diretamente no compactador para evitar outro buffer com o JSON bruto. Sem suporte negociado, entrega JSON sem compactação. Respeita `gzip;q=0`. Responde `Content-Encoding: gzip` quando aplicável, `Vary: Accept-Encoding`, `Content-Type: application/json` e `Cache-Control: no-store`. Não usa base64, arquivo ZIP, formato proprietário ou dupla compactação. Isso reduz os bytes de transporte; não reduz os tokens após o agente descompactar o contexto.

Não há um algoritmo universalmente superior: gzip foi escolhido pela compatibilidade automática com o n8n e por equilibrar custo de CPU e tamanho. A serialização não aceita SQL nem executa conteúdo de descrições. Se uma informação comercial está dentro de um campo de texto liberado, ela faz parte daquele conteúdo: mantenha textos coerentes com as permissões ou bloqueie o campo.

## Endpoints anteriores, preservados para compatibilidade

Todos usam POST, JSON e a mesma chave. Não exigem cookies do painel.

| Caminho | Corpo | Resultado |
| --- | --- | --- |
| `/api/v1/attendant/status` | `{}` | Estado efetivo, WhatsApp do Portfólio e instruções. |
| `/api/v1/attendant/catalog` | `{"query":{"id":"","search":"Mesa","offset":0}}` | Busca paginada, até 20 itens. Para contexto completo, use `/context`. |
| `/api/v1/attendant/categories` | `{}` | Categorias autorizadas com itens publicados. |
| `/api/v1/attendant/answer` | `{"question":{"text":"Qual o preço?","id":"MESA-01","topic":"auto"}}` | Resposta determinística antiga; não é necessária no novo fluxo de contexto do agente. |
| `/api/v1/attendant/image` | `{"item":"identificador recebido em images","image":"identificador da imagem"}` | Prévia de imagem autorizada. |

Sem chave: 401. Atendimento/módulo/conta indisponível: 403. Imagem bloqueada/inexistente: 404. Consulta inválida: 400. Limite de 60 consultas/minuto/conta: 429. O contexto não retorna dados em caso de bloqueio. O histórico registra somente operação, resultado e horário dos últimos 7 dias; nunca tokens, perguntas ou catálogo. Uma cópia já entregue a um sistema externo não pode ser recolhida: mantenha o contexto atualizado e desative persistência de dados no fluxo.
