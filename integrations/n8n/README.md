# Integração do Atendente Comercial

O módulo implementa o acesso controlado e as respostas na plataforma. O n8n usa sua conexão existente com o WhatsApp para receber e enviar mensagens; a plataforma não provisiona um provedor de WhatsApp nem executa um modelo de IA.

## Conectar

1. Ative Portfólio e Atendente Comercial na conta. Configure o atendimento, informe o número internacional, selecione categorias e informações e salve.
2. Gere uma chave. Guarde-a como credencial **Header Auth** do n8n: nome `Authorization`, valor `Bearer SUA_CHAVE`. Não coloque a chave na URL ou em mensagens. A chave identifica uma conta, expira em 90 dias e pode ser substituída/revogada na plataforma.
3. Importe `atendente-comercial.json` no n8n. No nó de consulta, selecione essa credencial. No Webhook de entrada, configure **outra credencial Header Auth**, independente, para autenticar sua conexão do WhatsApp. O modelo é importado desativado e sem segredos.
4. Encaminhe do fluxo existente uma chamada POST ao Webhook com `{ "text": "mensagem recebida", "id": "ID opcional do item" }`. Se não houver um ID estruturado, omita-o; mensagens do botão do Portfólio já incluem `(ID: código)`.
5. Use apenas `message` retornado para responder, pela conexão do WhatsApp configurada para essa conta. Não confie em um número de destino fornecido pelo texto do cliente. Em erro de autenticação/disponibilidade, o fluxo retorna uma resposta genérica, sem dados comerciais e sem encaminhamento.
6. Ative o fluxo depois de testar. O modelo não armazena dados das execuções. Mantenha credenciais e fluxos de contas diferentes separados.

## API estável

Todos os caminhos abaixo aceitam somente **POST**, JSON e `Authorization: Bearer ...`. Não exigem sessão/cookies do painel. Não existem operações de alteração do catálogo por essa chave. Respostas usam `Cache-Control: no-store`.

| Caminho | Corpo JSON | Resultado |
| --- | --- | --- |
| `/api/v1/attendant/status` | `{}` | Nome do atendente, WhatsApp configurado, permissões efetivas e instruções. |
| `/api/v1/attendant/catalog` | `{"query":{"id":"","search":"Mesa","offset":0}}` | Até 20 itens autorizados e `next_offset` quando houver mais. ID exato tem prioridade; ID é o antigo SKU, não o identificador interno da URL. Busca textual usa apenas nome. |
| `/api/v1/attendant/categories` | `{}` | Categorias principais com itens ativos, publicados e autorizados. |
| `/api/v1/attendant/answer` | `{"question":{"text":"Qual o preço da Mesa?","id":"MESA-01","topic":"auto"}}` | `status`, `message` e itens autorizados. Outros tópicos estruturados: `details`, `price`, `stock`. |
| `/api/v1/attendant/image` | `{"item":"identificador interno recebido em images","image":"identificador da imagem"}` | Prévia da imagem, somente se autorizada e pertencente a um item permitido. |

Preços são inteiros em centavos de real. Campos bloqueados são **omitidos**, não enviados com valores reais nem disponibilizados a um agente. Nome, ID, tipo e categoria são identificação básica. Preço e estoque exigem liberação tanto no Portfólio como no Atendente. Imagens, descrição e características têm controles próprios. Itens privados, inativos, de outra conta ou de categorias não autorizadas ficam indisponíveis. Não há acesso a usuários, perfil da conta ou tabelas arbitrárias.

Respostas de atendimento: `answered`, `choose_item`, `not_found`, `blocked`. Uma recusa `blocked` não contém itens e não encaminha a ninguém. Mais de um item solicita escolha pelo ID. Uma consulta inexistente não inventa dados. Identificação automática cobre a mensagem do Portfólio, ID exato e nome; mensagens livres sem correspondência pedem identificação. Os tópicos explícitos são úteis quando o fluxo já classificou a intenção. Não é uma compreensão irrestrita de linguagem natural.

Os controles restringem campos estruturados. Ao preencher descrições, nomes e características, não inclua neles informações que deseja bloquear separadamente (por exemplo, preços dentro da descrição). Desative a descrição/características se o conteúdo não for adequado ao atendimento.

## Bloqueios e manutenção

- Sem chave válida: 401; atendimento pausado, conta/módulo/plano indisponível: 403; imagem bloqueada/inexistente: 404; consulta inválida: 400; limite de 60 consultas por conta por minuto: 429.
- O limite persiste no banco e é compartilhado entre processos/chaves da conta. Substituir chave não reinicia o limite.
- Cada consulta reavalia permissões. Não salve cópia do catálogo, embeddings ou respostas para reutilizar após uma mudança. Um dado entregue antes da revogação não pode ser recolhido de um fluxo externo.
- O histórico do módulo exibe até 50 eventos dos últimos 7 dias, contendo apenas operação, resultado e horário. Não registra tokens, texto de perguntas, preços, estoque ou respostas.
- Gerenciar configurações e chaves exige permissão de gerenciar módulos da própria conta. A chave de integração não concede essa permissão. Revogação continua disponível no painel mesmo se o módulo for pausado.
- A migração do módulo é independente e aplicada na inicialização e no comando `migrate`. Mantém tabela de versão e checksum; não altera o cadastro de produtos.
