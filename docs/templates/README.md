# Preparação de templates

No painel do administrador, abra **Módulos → Portfólio → Configurar**. A caixa **Criar novo template** fica no topo. Não é necessário ZIP, Rust, RSX ou recompilar a aplicação. Abra **Editar e configurar → Páginas → Adicionar página** para enviar cada HTML. A importação transforma o documento em uma árvore de elementos Dioxus.

## Exemplo pronto

Os arquivos de `exemplo/` podem ser importados individualmente:

| Arquivo | Nome | Slug |
| --- | --- | --- |
| `index.html` | Início | vazio |
| `sobre.html` | Sobre | `sobre` |
| `contato.html` | Contato | `contato` |

Depois, cadastre os campos (clique nos **IDs encontrados** para começar):

| ID | Tipo | Preenchimento |
| --- | --- | --- |
| `titulo` | Texto curto | Nome do Portfólio |
| `chamada` | Texto longo | Preenchido pelo cliente |
| `sobre` | Texto longo | Sobre do Portfólio |
| `contato` | Texto longo | Contato do Portfólio |
| `whatsapp` | Endereço de link | Número do WhatsApp |
| `catalogo` | Texto curto | Catálogo de produtos e serviços |
| `menu` | Texto curto | Menu de páginas |
| `marca-rodape` | Texto curto | Nome do Portfólio |

Salve os campos, confira a prévia e clique em **Disponibilizar**. Os clientes poderão escolher o template e preencher `chamada` com seus próprios dados. O link de WhatsApp usa o número salvo no Portfólio e a mensagem genérica de contato.

## Convenções

- HTML em UTF-8, até 1 MB por arquivo. Sem quantidade fixa máxima de páginas.
- Uma página inicial por template, com slug vazio. Os demais slugs usam letras minúsculas, números e hífens. `produtos` e `servicos` são reservados ao catálogo.
- IDs únicos por página. O mesmo ID pode ser reutilizado em outras páginas para receber o mesmo valor. IDs inexistentes são ignorados e sinalizados no editor.
- Classes Tailwind 4 são processadas pelo runtime local da plataforma; não inclua CDN ou scripts Tailwind. Prefixos responsivos, estados e valores arbitrários são suportados.
- Links relativos como `sobre.html`, `./sobre.html#equipe` ou `/sobre` são convertidos para `/p/<endereço-do-cliente>/sobre`. O nome do arquivo enviado e o slug identificam o destino. Fragmentos `#id`, HTTPS, e-mail e telefone também são aceitos. Links internos sem destino válido ficam como `#`.
- Imagens usam URLs HTTPS ou caminhos absolutos internos. A importação não inclui arquivos de imagens, fontes ou pacotes ZIP.
- Para textos, prefira IDs em `h1`, `p` ou `span`, sem envolver outros campos dentro deles.
- Texto é aplicado no conteúdo do elemento, imagem no `src` de `img` e link no `href` de `a`. Conteúdo preenchido pelo cliente é tratado como texto; não admite HTML executável.
- Use um contêiner como `section`, `div` ou `nav` para campos de catálogo e menu. Seus filhos serão substituídos pelo componente correspondente.
- Scripts, handlers como `onclick`, iframes, embeds e URLs executáveis são removidos. CSS inline e blocos `style` simples são aceitos; imports, expressões e URLs dentro do CSS não são importados. Avisos aparecem na página salva.
- É possível editar o HTML e os campos depois. Essas alterações se aplicam aos clientes que usam o template. Indisponibilizar pausa o uso e retorna ao estilo nativo; reativar restaura as escolhas e valores. Excluir remove também os valores personalizados desse template, com confirmação no painel.

## Biblioteca e prévias

Executivo e Minimalista são cadastrados uma vez, com três páginas e campos prontos. A instalação preserva posteriores edições e exclusões do administrador. A biblioteca de administrador e cliente tem busca, cartões grandes, seletor de páginas e rolagem independente. O editor abre em uma janela com três abas; os campos ficam recolhidos até serem abertos.

Os cartões usam snapshots isolados em vez de carregar o aplicativo Dioxus/WASM em cada iframe. IntersectionObserver solicita apenas prévias próximas da tela; as demais não montam iframes. O cache LRU de conteúdo é limitado e compartilha a geração simultânea da mesma prévia. A autorização e os filtros da conta são executados antes da consulta ao cache. Alterações de HTML, campos e dados invalidam a chave. A prévia compacta mostra até três itens ilustrativos do catálogo; a visualização completa continua disponível no editor. A consulta da biblioteca lê metadados armazenados e não carrega as árvores HTML de todas as páginas.

## Página de produto ou serviço

Executivo e Minimalista incluem `item.html`, compartilhada por produtos e serviços. No editor da página, marque **Página de detalhes de produtos e serviços** e mantenha um slug não vazio. Cadastre um contêiner HTML (ex.: `<div id="dados-item"></div>`) e um campo com esse ID e origem **Dados do produto ou serviço**. O componente insere fotos, nome, descrição, ID, campos preenchidos permitidos e o botão de WhatsApp. Preço e estoque são filtrados no servidor antes da resposta; não dependem de ocultação por CSS.

Cada template aceita uma página de detalhes. Ela não aparece no menu público: abre pelo endereço `/p/{slug}/produtos/{id}` ou `/p/{slug}/servicos/{id}`. Os cartões usam links reais para esses endereços. A prévia administrativa inclui um item ilustrativo; a prévia do cliente usa um item publicado. Modelos sem página de detalhes continuam usando a apresentação padrão. A atualização acrescenta essa página aos dois modelos padrão já instalados sem sobrescrever as demais páginas ou recriar modelos excluídos.

## Listas por categoria e rolagem automática — 28/11/2026

- No editor de templates, escolha um ID de contêiner da página (por exemplo, `<div id="lista-mesas"></div>`) e a origem **Lista de produtos e serviços por categoria**. Surge o campo **Categoria da lista**. Selecione Mesas, Cadeiras ou outra categoria cadastrada. Use IDs diferentes para listas que precisam de categorias distintas.
- A personalização do template também permite selecionar a categoria de cada lista. Uma página `mesas.html`, com slug `mesas`, pode apresentar somente os produtos e serviços publicados da categoria Mesas e de suas subcategorias. A origem Catálogo continua exibindo a lista geral.
- O site público carrega 24 itens por lote. Ao chegar perto do final, acrescenta os próximos 24, com um indicador de semicírculo girando no centro inferior. Os itens já carregados permanecem; falhas exibem Tentar novamente. Navegadores sem observador de interseção recebem Carregar mais. A paginação administrativa continua em 12 itens e os lotes do contexto n8n continuam independentes.
- O filtro de categoria é aplicado no SQL antes de LIMIT, com paginação por cursor. A categoria pertence à conta do portfólio; produtos privados, inativos e de outras contas não entram. Uma lista sem categoria válida fica vazia, sem recorrer ao catálogo geral. Publicação, preços e estoque continuam respeitando os módulos e filtros existentes.

## Filtro de categoria pela URL

Em listas gerais de catálogo, links como `<a href="#cat-cadeiras">Cadeiras</a>` selecionam a categoria pelo nome cadastrado. Use minúsculas, hífens em vez de espaços e sem acentos: Móveis em Aço corresponde a `#cat-moveis-em-aco`. Uma variação simples de singular/plural com `s` final também é aceita quando não existe um nome exato e a correspondência é única: `#cat-plataformas` pode selecionar Plataforma. Também é aceito `#cat-<id-da-categoria>` para distinguir categorias com o mesmo nome.

O endereço completo, como `/catalogo#cat-cadeiras`, funciona ao abrir diretamente a página. Trocar o fragmento e usar Voltar/Avançar atualiza o filtro e reinicia a paginação em lotes de 24. A busca de texto continua sendo aplicada dentro da categoria selecionada. Os links `#catalog-grid`, `#catalogo` e o fragmento vazio retornam à lista geral.

A plataforma marca os links selecionados com `aria-current="true"`. Grupos de abas com um link de lista geral e links de categoria no mesmo elemento pai reutilizam as classes visuais dos estados ativo e inativo do próprio template. Categorias inexistentes ou nomes ambíguos mostram uma lista vazia; outros fragmentos de navegação permanecem independentes. Listas configuradas com uma categoria fixa no editor e prévias não são alteradas pelo fragmento da URL. Scripts próprios do HTML continuam sendo ignorados na importação.
