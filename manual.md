<div style="color: #000000;">

# Manual do usuário — Numamatsu

<p style="color: #008000;"><strong>Última atualização — 19/10/2026:</strong> persistência migrada para PostgreSQL/Supabase e workflow de verificação e deploy por merge na main. As telas, permissões e fluxos de acesso permanecem os mesmos. Consulte o resultado da execução no GitHub Actions para confirmar a versão publicada.</p>

A Numamatsu organiza contas, acessos, planos e aplicações em uma plataforma única. A oferta disponível é o plano **Basic com Portfólio**, para cadastrar produtos e serviços e apresentar os itens escolhidos em uma página pública.



## 1. Começar

Acesse `https://numamatsu.site` para ver a apresentação e a oferta disponível. Clique em **Começar** para criar uma conta ou **Entrar** para acessar uma conta existente. Na execução local, use o endereço informado pelo responsável pelo ambiente, normalmente `http://localhost:8080`.

O ambiente publicado pode apresentar uma versão anterior enquanto uma atualização local aguarda validação e implantação.

## 2. Criar sua conta

1. Abra **Começar** ou `/cadastro` e escolha cadastro individual ou organização.
2. Informe seu nome completo, e-mail e senha. No cadastro individual, preencha o CPF; na organização, informe razão social, CNPJ e responsável.
3. Preencha telefone e endereço: CEP, rua, número, bairro, cidade, estado e país. Somente nome fantasia e complemento são opcionais.
4. Use uma senha de 8 a 16 caracteres, com pelo menos uma letra maiúscula, um número e um símbolo, sem espaços.
5. Revise os dados e conclua o cadastro. E-mail e CPF/CNPJ já utilizados não podem ser cadastrados novamente.

O cadastro cria o usuário, sua conta e a assinatura Basic. O usuário que cria a conta é seu proprietário. Conforme a configuração do ambiente, o acesso pode ser imediato ou exigir confirmação de e-mail. A entrega externa de mensagens ainda depende de integração; procure o responsável se a confirmação estiver habilitada e você não receber o link.

CPF/CNPJ precisam ser válidos. Informe telefone com 10 a 15 dígitos, CEP com 8 dígitos e número do endereço somente com dígitos. Os formulários informam campos inválidos ou ausentes.

## 3. Entrar, recuperar acesso e sair

Em **Entrar**, informe e-mail ou identificador de usuário e senha. O identificador é gerado pela plataforma e pode ser consultado no perfil; ele não pode ser escolhido nem alterado.

Se esqueceu a senha, use **Recuperar acesso**, informe o e-mail cadastrado e siga o link de recuperação quando a entrega estiver disponível no ambiente. O link expira e só pode ser utilizado uma vez. A redefinição encerra as sessões anteriores. Se houver muitas tentativas de entrada, aguarde 15 minutos antes de tentar novamente.

Use **Sair** para encerrar a sessão, especialmente em computadores compartilhados. Voltar pelo histórico do navegador não concede acesso às operações privadas após o encerramento.

## 4. Navegação da conta

O painel do cliente apresenta **Meu perfil**, **Planos**, **Módulos** e as aplicações habilitadas. Um integrante pode ver menos opções conforme suas permissões. Uma pessoa pode participar de mais de uma conta; ao trocar de conta, confira os dados e as aplicações da conta ativa antes de editar.

O painel de administração da plataforma é separado e acessível somente a administradores globais. Criar uma conta de organização não concede privilégios administrativos.

## 5. Meu perfil

Consulte e atualize os dados cadastrais, fiscais, telefone e endereço. Mantenha os campos obrigatórios preenchidos e salve as alterações. O plano vigente aparece nesta área.

Para alterar os dados de acesso, informe a senha atual. Uma nova senha deve seguir a mesma política do cadastro. Após uma alteração de acesso concluída, a sessão atual permanece válida e as demais são encerradas. O identificador de usuário permanece o mesmo.

## 6. Planos

Consulte o plano disponível e seus limites antes de selecionar uma opção. A oferta pública atual é **Basic com Portfólio**. Cada conta mantém apenas uma assinatura vigente.

Se a contratação demonstrativa estiver habilitada, selecionar um plano aplica a mudança sem cobrança real. Se estiver desabilitada, solicite a alteração à administração. Pagamentos reais ainda não estão disponíveis. Para reduzir um plano, primeiro ajuste o uso de recursos aos limites da opção desejada.

## 7. Módulos

Abra **Módulos** e ative o Portfólio pelo controle correspondente. A aplicação só pode ser ativada quando estiver disponível na plataforma, incluída no plano e permitida para seu usuário. A aplicação habilitada passa a aparecer na navegação; use a engrenagem para acessar suas configurações, quando apresentada.

Desativar um módulo remove seu acesso pela navegação e impede sua publicação. Os dados são preservados. Se a administração desativar o módulo globalmente, sua conta perde a ativação; após a liberação global, será necessário ativá-lo novamente.

## 8. Portfólio: categorias e subcategorias

1. Ative o Portfólio e abra sua área no painel.
2. Acesse a gestão de categorias dentro do catálogo e crie uma categoria principal.
3. Para organizar subdivisões, crie uma subcategoria vinculada à categoria principal.
4. Ao editar ou excluir uma categoria, reorganize primeiro os itens e as subcategorias que dependem dela.

Nomes duplicados no mesmo grupo não são aceitos. Uma subcategoria não pode pertencer a outra categoria diferente da selecionada no item. A plataforma impede vínculos inválidos e alterações que deixariam dependências inconsistentes.

## 9. Portfólio: produtos e serviços

1. No catálogo, crie um item e selecione produto ou serviço.
2. Informe nome, descrição e categoria principal; adicione pelo menos uma imagem.
3. Se necessário, escolha uma subcategoria e informe SKU, cores, tipos, medidas ou outros atributos disponíveis.
4. Preencha preço e estoque somente se desejar. Serviços não exigem estoque. Deixar o preço vazio significa não informá-lo.
5. Defina o estado ativo/inativo e se o item deve ser publicado; salve.

Para atualizar um item, abra sua edição, faça as alterações e salve. O SKU, quando preenchido, deve ser único dentro da conta. Ao atingir o limite de itens do plano, reorganize o catálogo ou solicite uma opção adequada à administração.

Excluir um item remove seu cadastro e as imagens associadas. Confira a seleção e a confirmação antes de excluir. Tornar um item inativo ou retirá-lo da publicação permite conservar o cadastro para uso posterior.

## 10. Imagens

Envie arquivos PNG, JPEG ou WebP de até **5 MB** e **4096 × 4096 pixels** cada. A plataforma verifica o conteúdo do arquivo, além da extensão. Se houver erro, confira o formato, tamanho e dimensões e tente novamente.

Imagens pertencem à conta e ao item correspondente. Uma imagem de outra conta não pode ser utilizada. Arquivos salvos não ficam automaticamente públicos: a exibição depende da publicação e da disponibilidade da conta e do Portfólio.

## 11. Configurar e publicar a página

Nas configurações do Portfólio, escolha um endereço único, informe o texto da marca e preencha **Sobre** e **Contato**. Selecione o template **Executivo** ou **Minimalista** e uma paleta: **Grafite**, **Oceano** ou **Champagne**. Salve as configurações e confira a página em `/p/seu-endereco`.

Somente itens ativos e selecionados para publicação aparecem para visitantes. Preço, estoque e SKU ficam ocultos inicialmente; habilite os campos desejados nas configurações. Mesmo habilitados, campos não preenchidos não são exibidos. Dados ocultos não são enviados na resposta pública.

Para retirar um item da página, desmarque sua publicação ou torne-o inativo e salve. A suspensão da conta ou indisponibilidade do módulo impede a publicação.

O endereço `/p/seu-endereco` é uma página dentro do site da plataforma. Domínios próprios e um editor completo de páginas ainda não estão disponíveis; apontar DNS para esse caminho não cria um domínio personalizado.

## 12. Equipe e permissões

Quando o acesso de equipe estiver disponível para a conta e seu usuário tiver permissão de gestão, adicione integrantes já cadastrados e defina seus papéis e permissões. A inclusão respeita o limite de integrantes do plano. A assinatura Basic inicial permite um integrante.

O proprietário é responsável pela conta; outros papéis podem ter acesso de gestão, edição ou leitura. Permissões delegadas não podem ultrapassar as do responsável pela alteração. Mudanças de permissão e remoções podem encerrar sessões do integrante. Não é permitido remover o único proprietário por esse fluxo.

## 13. Administração da plataforma

Administradores utilizam o mesmo fluxo de entrada, com uma identidade provisionada separadamente pelo responsável técnico. O painel apresenta **Clientes → Planos → Módulos**.

### Clientes

Consulte contas individuais e organizações, seus dados, proprietários, situação e assinatura. Edite cadastros, atribua planos e suspenda ou reative contas/identidades conforme necessário. Os controles de tipos de cadastro e de acesso ficam nesta seção.

Suspender uma conta impede seu uso e a publicação do Portfólio. Suspender uma identidade afeta seu acesso. A plataforma protege a existência de proprietário disponível e do último administrador ativo. Senhas existentes não podem ser consultadas.

### Planos

Configure nome, disponibilidade, limites e módulos de um plano. Novos planos só podem incluir aplicações implementadas e disponíveis. Alterações de limites geram versões para preservar assinaturas anteriores até uma reatribuição; mudanças nos direitos de módulos têm efeito imediato. O Basic inicial deve permanecer disponível.

Antes de atribuir um plano a uma conta, confira se os recursos utilizados cabem nos novos limites. Uma atribuição substitui a assinatura vigente; não cria duas assinaturas simultâneas.

### Módulos

Controle a disponibilidade global. Desativar impede acesso e publicação e desliga ativações de clientes. Reativar libera a possibilidade de nova ativação, sem restaurá-la automaticamente. Remover retira o módulo dos planos e das ativações, preservando dados operacionais. As alterações são registradas para auditoria.

## 14. Problemas comuns

| Situação | Como proceder |
| --- | --- |
| Cadastro recusado | Confira campos obrigatórios, documento válido, senha e duplicidade de e-mail/CPF/CNPJ. |
| Sessão encerrada | Entre novamente; mudanças de senha, permissões ou situação da conta podem revogar acessos. |
| Módulo indisponível | Confira plano, ativação e permissões; consulte a administração sobre bloqueio global. |
| Limite atingido | Reduza recursos utilizados ou solicite ajuste do plano. |
| Endereço público ocupado | Escolha outro endereço nas configurações. |
| Item não aparece no site | Confira estado ativo, seleção para publicação, configurações e disponibilidade da conta/módulo. |
| Campo comercial não aparece | Confira visibilidade de preço/estoque/SKU e se o campo foi preenchido. |
| Imagem recusada | Use PNG/JPEG/WebP válido dentro dos limites de tamanho e dimensões. |
| Falha ao salvar | Confira conexão e dados; se persistir, informe ao responsável a operação e o horário, sem enviar sua senha. |

## 15. Dados e suporte

Os dados de cada conta são separados por autorização no servidor. Não compartilhe senhas ou links de recuperação. As mensagens de confirmação e recuperação dependem da configuração de entrega do ambiente.

A aplicação utiliza PostgreSQL hospedado no Supabase para identidade, contas e Portfólio. As imagens permanecem em armazenamento persistente na EC2. Backups devem incluir o banco PostgreSQL e essas imagens. O responsável técnico encontra instruções de migração e deploy em `deploy/README.md`.

Para solicitar ajuda, descreva a tela, a operação, a mensagem apresentada e o horário aproximado. Não envie credenciais no relato.

</div>

## Primeiro acesso do administrador

Em uma instalação sem administrador, entre com usuário `admin` e senha `admin`.
O sistema solicita uma senha própria antes de liberar o painel. Use de 8 a 16
caracteres, com uma letra maiúscula, um número e um símbolo. Após salvar, continue
usando o usuário `admin` com a nova senha. Deploys não redefinem essa senha nem
alteram administradores já cadastrados.

## Páginas dos templates do Portfólio

Os templates Executivo e Minimalista usam o endereço principal `/p/seu-negocio`
e páginas próprias em `/p/seu-negocio/sobre` e `/p/seu-negocio/contato`. Os textos
dessas páginas são editados nos campos Sobre e Contato das configurações do
Portfólio. A marca, o template e a paleta escolhidos são compartilhados por todas
as páginas.

Cada item publicado tem uma página de detalhes: `/p/seu-negocio/produtos/ID`
ou `/p/seu-negocio/servicos/ID`. O identificador permanece estável se o nome do
item mudar. O catálogo leva aos detalhes, que incluem descrição completa, galeria
de imagens e um link para a página de contato. Preço, estoque e SKU só aparecem
quando sua exibição é habilitada nas configurações. Itens privados, inativos ou
portfólios desativados não são acessíveis por links diretos.
