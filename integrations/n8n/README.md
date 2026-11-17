# Milacan — Meta e WhatsApp diretamente no n8n

## Fluxo

**WhatsApp Trigger → Mensagem de texto? → Buscar contexto Milacan (HTTP) → Unir páginas autorizadas → AI Agent + Gemini → Send message**.

A Meta envia mensagens diretamente ao n8n. O n8n consulta o contexto da plataforma em cada mensagem, entrega esse JSON junto com o texto original ao agente e envia a resposta diretamente ao remetente pelo nó WhatsApp. O filtro de texto ignora notificações de entrega/leitura e mensagens de mídia sem texto. Nenhuma mensagem do WhatsApp passa por um webhook ou fila da plataforma.

## Arquivos

- `integrations/n8n/Milacan.json`: arquivo enviado pelo usuário, atualizado com HTTP, filtro de texto e prompt com contexto. Preserva IDs/referências das credenciais de WhatsApp e Gemini, o número remetente, o modelo e os IDs dos nós originais. Não contém os valores secretos das credenciais.
- `deploy/n8n-shared-whatsapp.json`: modelo genérico disponibilizado no download administrativo. O nome histórico do arquivo é mantido por compatibilidade, mas o fluxo não é compartilhado entre clientes. Os outros exemplos de contexto espelham esse modelo.

Os arquivos ficam **inativos** até a configuração da nova credencial HTTP e a publicação no n8n. Execuções de sucesso, erro e manuais não ficam salvas no exemplo. O histórico de conversas não é usado como fonte de catálogo.

## Configurar a plataforma

1. A instalação continua sendo exclusiva da conta Milacan definida na administração. Não há planos nem seleção de clientes na requisição.
2. Libere e ative Portfólio e Atendente. Em Atendente Comercial, escolha categorias, itens e campos e marque **Contexto disponível ao n8n**. Salve.
3. Abra **Administrador → Módulos → Atendente Comercial → Configurar**. A tela contém apenas a API HTTP e a chave de acesso.
4. Clique **Gerar chave** (ou use uma chave de serviço já cadastrada e ainda válida). Ela vale por 90 dias. Substituir ou revogar invalida a anterior; o valor só é exibido quando gerado.

Não cadastrar App ID, App Secret, Configuration ID, WABA, número, callback ou token de verificação da Meta na plataforma. Não é necessário cadastrar WhatsApp de contato para liberar contexto. O contato público do Portfólio continua opcional e independente.

## Configurar o HTTP no n8n

No nó **Buscar contexto Milacan**:

- Method: **POST**.
- URL interna: `http://milacan-platform:8080/api/v1/attendant/solicitar-contexto-service`.
- Alternativa HTTPS: `https://numamatsu.site/api/v1/attendant/solicitar-contexto-service`.
- Authentication: **Generic Credential Type → Header Auth**.
- Na nova credencial Header Auth: **Name = Authorization**, **Value = Bearer CHAVE_DA_PLATAFORMA**. Existe um espaço entre Bearer e a chave `nms_…`. Não usar o token da Meta nesse campo.
- Send Body: desligado. Response Format: **JSON**. Sem cabeçalho de empresa, telefone ou `x-numamatsu-webhook-key`.

A API aceita a chave de serviço `nms_…` e resolve somente a Milacan; as chaves de conta `nma_…` continuam compatíveis e limitadas à mesma conta. Grants Meta `nmc_…` não são aceitos. A pausa do contexto, revogação/expiração da chave, conta suspensa ou módulo desabilitado bloqueiam a consulta. Erros HTTP interrompem o fluxo antes do agente e do envio, sem continuar com dados antigos.

O retorno é JSON puro, sem wrapper de server function, com `company_id`, `instructions`, `categories`, `items` e revisão. Suporta gzip e `Cache-Control: no-store`. Mantém limite de 60 consultas/minuto. Categorias, itens excluídos e publicação são filtrados no servidor. Preço exige Financeiro ativo e exibição/compartilhamento por item; estoque exige WMS e permissões equivalentes. Campos bloqueados são omitidos, não apenas marcados como ocultos.

O texto do agente vem de `$('WhatsApp Trigger').item.json.messages[0].text.body`. O contexto vem do resultado HTTP (`$json`). O destinatário de Send message continua sendo `$('WhatsApp Trigger').item.json.messages[0].from`.

## Mesma máquina, contêineres diferentes

`localhost` dentro do n8n aponta para o próprio contêiner do n8n. A composição da plataforma cria a rede Docker `milacan-context` e o alias `milacan-platform`. Após o healthcheck, o deploy conecta a essa rede somente o único contêiner oficial n8n com domínio `n8n.numamatsu.site`, sem alterar credenciais ou reiniciá-lo. Ausência ou ambiguidade apenas gera aviso e mantém a URL HTTPS utilizável.

Para preservar a rede quando o contêiner do n8n for recriado, acrescente na composição do n8n uma rede externa `milacan-context` ao serviço, mantendo também suas redes atuais. Não retire sua rede de proxy. Alternativamente, use a URL HTTPS, que não depende dessa associação. A porta da plataforma permanece publicada somente em loopback; não abrir 8080 na internet. A autenticação por chave continua obrigatória na rede interna.

## Meta e envio

O usuário configura todo o app no site da Meta e conecta o WhatsApp Trigger e Send message no n8n. O callback informado à Meta deve ser o exibido pelo **WhatsApp Trigger**, inclusive seu mecanismo de verificação, e não o webhook antigo da plataforma. Não é o webhook POST do fluxo antigo. Não existe mais OAuth/Embedded Signup, relay de resposta ou armazenamento de credenciais Meta ativo na plataforma.

Depois de configurar a credencial HTTP, publique o fluxo no n8n e teste uma mensagem de texto de outro WhatsApp. O código e o JSON não alteram automaticamente a instância n8n nem o aplicativo Meta.


## Atualização para contexto paginado

A API agora retorna no máximo 50 itens por padrão e 100 quando solicitado; `next_cursor` indica outra página. Nunca considerar a primeira página como o catálogo completo. `POST .../solicitar-contexto-service?cursor=CURSOR` continua sem body; `search`, `id` e `limit` são parâmetros opcionais. Cada consulta revalida módulos, publicação, exclusões e permissões de preço/estoque. A rota de contexto de um produto retorna apenas o produto selecionado, não os demais itens da conta.

Em um fluxo já configurado, preserve o WhatsApp Trigger, suas URLs, as credenciais e o número de envio. Copie somente a opção **Pagination** do node HTTP e o novo node **Unir páginas autorizadas**, conectando HTTP → Unir páginas → AI Agent. A associação dos itens à mensagem original é preservada, inclusive quando uma execução recebe mensagens diferentes.

Pagination: **Update a Parameter in Each Request**, parâmetro Query `cursor` com expressão `{{ $pageCount === 0 ? '' : $response.body.next_cursor }}`; conclusão **Other**, expressão `{{ !$response.body.next_cursor }}`; **Max Pages = 20**, intervalo **300 ms**. Não ativar retry ilimitado. Os JSONs já incluem essas opções.

O agregador para antes do agente se houver mais páginas após o limite ou se o contexto exceder 1 milhão de caracteres. Para um catálogo maior, use `search` (nome) ou `id` antes da paginação, em vez de enviar todo o catálogo para o modelo. Essa configuração limita a carga e evita responder incorretamente que um produto/preço não existe porque estava em outra página. A cota de 60 consultas/minuto continua vigente e conta páginas, não apenas conversas.
