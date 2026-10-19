# Uma conexão n8n para todos os clientes

## Configuração única

1. Como administrador da plataforma, abra **Módulos → Integração única com n8n** e gere a chave da plataforma.
2. No n8n, crie uma credencial **Header Auth**: nome `Authorization`, valor `Bearer SUA_CHAVE`. Essa credencial é da automação da empresa, não de um cliente. Não a inclua no prompt/contexto, em mensagens ou no navegador dos clientes.
3. Importe `atendente-comercial.json` e selecione a credencial no nó HTTP. Para o fluxo de WhatsApp que você já tem, basta copiar o nó **Obter catálogo autorizado** para ele e entregar `text` (ou `product_id`/`company_id`) como entrada. O nó aceita tanto entrada direta quanto corpo de Webhook. Se preferir usar o modelo como subfluxo HTTP separado, configure também uma credencial Header Auth no Webhook interno. Ative depois de testar.
4. Seu fluxo existente passa ao subfluxo `{"text":"mensagem do WhatsApp"}`. A mensagem gerada pelo botão do produto já inclui `Referência: UUID`. Não há endpoint ou chave para configurar no painel de cada cliente.

O subfluxo consulta a API e devolve o JSON para ser usado como **contexto do agente**, não como uma mensagem a ser enviada inteira ao consumidor. O n8n continua responsável pelo agente e por receber/enviar mensagens no WhatsApp. O fluxo não persiste dados das execuções.

### Chamada mais simples por produto

```text
POST https://numamatsu.site/api/v1/attendant/context/UUID_DO_PRODUTO
Authorization: Bearer CHAVE_DA_PLATAFORMA
Content-Type: application/json

{}
```

O UUID é o identificador interno de 128 bits já existente na URL do produto. Aceita a representação compacta de 32 caracteres hexadecimais e a representação com hífens. Não é o código comercial do campo ID (antigo SKU), que pode se repetir entre clientes. O DTO inclui `uuid` e `id` para distingui-los.

Também é possível passar ao subfluxo `{"product_id":"UUID"}` em vez do texto. A API não aceita um `account_id` do n8n: encontra o dono pelo UUID e usa essa conta em todas as consultas seguintes.

### Contato sem produto

O botão da página Contato inclui `Empresa: UUID_DA_CONTA`. O mesmo subfluxo reconhece essa referência e chama `POST /api/v1/attendant/context/company/UUID_DA_CONTA`. Também aceita `{"company_id":"UUID"}`. Essa referência é estável mesmo se o endereço do Portfólio mudar. O índice da chave primária da conta atende à verificação. A rota antiga `/context/site/slug` e `{"portfolio":"slug"}` permanecem para compatibilidade; não use um slug mutável como identidade permanente da conversa.

Uma mensagem digitada manualmente, sem referência de produto/Portfólio, **não identifica sozinha uma empresa**. O fluxo deve pedir a referência ou reutilizar somente o UUID de produto/empresa já confirmado na mesma conversa. Não adivinhe a empresa pelo telefone pessoal do consumidor ou pelo nome de um produto. Mantenha apenas a referência necessária ao roteamento; busque o contexto atualizado antes de responder. Ao mudar de referência, descarte o contexto anterior e não misture catálogos de contas diferentes.

## O que a API garante

- Uma só tabela `items` compartilhada entre contas, com `account` em cada item.
- Migração PostgreSQL: `CREATE UNIQUE INDEX portfolio_items_uuid ON items(id) INCLUDE(account)` e índice `(account,created_at DESC,id)`. O primeiro permite localizar o dono por igualdade no UUID; o segundo atende ao carregamento ordenado de uma conta. A chave primária composta `(account,id)` continua existindo.
- A credencial da plataforma autoriza somente a automação central a resolver contextos entre clientes. Não é uma credencial para distribuir a empresas clientes. Chaves antigas por conta continuam compatíveis e **não podem** consultar UUIDs/Portfólios de outras contas.
- UUID e slug são referências de roteamento, nunca segredos de autenticação. Sem credencial válida, a API não resolve nem retorna o catálogo.
- Conta ativa, plano compatível, Portfólio ativo, Atendente Comercial ativo e atendimento autorizado são reavaliados em cada consulta.
- Item de referência privado, inativo, de categoria bloqueada ou desmarcado: 404, sem catálogo. Nenhum item desmarcado aparece em contexto, busca, imagens ou respostas dos endpoints antigos.
- Cliente escolhe itens em **Produtos e serviços compartilhados**, com busca por nome/ID. Todos começam marcados; novos itens também entram marcados. A configuração armazena somente UUIDs excluídos, em conjunto ordenado com busca logarítmica, sem conceder acesso a outras contas.
- Os DTOs retornam somente campos permitidos. Preço/estoque exigem liberação no módulo e no Portfólio. Nomes/IDs/tipos são identificação básica. Categorias vazias após filtros não são retornadas. Não há acesso a usuários, tabelas arbitrárias ou alterações no catálogo.

A resposta completa tem `company_id` (UUID da conta resolvida pelo servidor), `version`, `business`, `instructions`, `categories` e `items`, sem paginação. Referências de imagem são consultadas pelo endpoint de imagem, não incorporadas como arquivos base64 gigantes no contexto.

## Transporte e manutenção

JSON minificado por `serde_json`, serializado diretamente no compactador gzip com `flate2`/backend Rust quando `Accept-Encoding` permite. O n8n descompacta automaticamente pelo HTTP. Sem gzip negociado, recebe JSON puro. Respeita `gzip;q=0`; usa `Vary: Accept-Encoding`, `Content-Type: application/json` e `Cache-Control: no-store`. Gzip reduz bytes de transporte, não os tokens após descompactar o contexto.

A chave da plataforma é armazenada somente como hash SHA-256, expira em 90 dias e pode ser substituída/revogada apenas por administradores. A rotação invalida a anterior. Limite de 60 consultas por minuto por conta resolvida. Sem chave válida: 401; módulo/conta/atendimento bloqueado: 403; referência inválida ou item não compartilhado: 404; limite: 429. Os registros contêm apenas operação, resultado e horário, nunca tokens ou catálogos.

O endpoint anterior `POST /api/v1/attendant/context` (sem referência) continua exigindo chave de uma conta e só retorna essa conta. Endpoints antigos de catálogo paginado, respostas, categorias e imagens permanecem protegidos e respeitam as exclusões. A chave central não funciona neles; seu uso é resolver contexto pela referência.

O botão do Portfólio abre o WhatsApp mesmo se o Atendente estiver desligado. Isso não libera a API. Mantenha textos comerciais coerentes com os campos permitidos: um preço escrito dentro de uma descrição liberada faz parte daquela descrição.
