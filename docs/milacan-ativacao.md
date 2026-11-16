# Ativação da Milacan

A refatoração remove planos comerciais e reserva o atendimento n8n e as novas cobranças Pix para uma única conta da plataforma. Consulte a especificação vigente em [contexto.md](../contexto.md), o [manual](../manual.md), a [integração Inter](inter-pix-backend.md) e o [fluxo n8n](../integrations/n8n/README.md).

## Atualização da aplicação

A migração aditiva `accounts/004` cria `core_company`, sem excluir contas, planos históricos, catálogos ou vendas. Os nomes do repositório, crates, schema, volumes, variáveis de ambiente e domínios existentes não mudam com a marca.

Após implantar, abra **Inter PJ · Pix** no menu administrativo e defina a conta existente que representa a Milacan. Até essa definição, o contexto do Atendente e as novas compras ficam bloqueados. Não há escolha automática entre contas antigas. Depois de definido, o vínculo não pode ser trocado pela interface; uma troca requer uma migração explícita dos dados.

O administrador continua liberando módulos em **Módulos**. A conta deve ativar os recursos liberados e o responsável deve revisar as permissões da equipe. Direitos e limites dos planos históricos não participam dessas decisões. Desativação global não exclui os dados e reativação global não restaura ativações antigas automaticamente.

## Pix real

Configure o autenticador administrativo e preencha Client ID, Client Secret, certificado, chave privada PEM, chave Pix e conta corrente opcional da conta Inter PJ recebedora. Salvar exige senha e TOTP/recuperação e valida OAuth2/mTLS de produção. Nenhum segredo vem no repositório.

As compras antigas em modo de teste não se tornam reais. O simulador público e sua confirmação estão desativados, inclusive por chamada direta à API. Sem configuração de produção validada, não há compra. O conciliador existente continua verificando cobranças bancárias antigas e somente confirmação válida do Inter registra receita real. Não há devolução bancária ou baixa automática de estoque nesta alteração.

## Atendimento

Importe [o JSON do fluxo](../deploy/n8n-shared-whatsapp.json) no n8n existente, selecione credenciais Header Auth/Gemini e ative-o. O download administrativo entrega o mesmo arquivo, sem segredos e inicialmente inativo. O caminho de webhook e os domínios foram preservados.

O fluxo consulta contexto por HTTP em cada mensagem e responde pela plataforma com revisão do contexto. O backend verifica o vínculo Milacan e todos os módulos e campos permitidos. Tokens de outra conta histórica são bloqueados. A chave permanente de serviço também resolve somente a Milacan; o header antigo de seleção de WhatsApp é rejeitado.

Esta entrega de código não configura credenciais bancárias, não autentica a instância n8n e não comprova recebimento real. Essas etapas dependem dos acessos e dos dados reais da empresa.

## App e número únicos da Meta

O atendimento usa **um único app da Meta e um único número de WhatsApp da Milacan**. A configuração do app é única no administrador e a conta Milacan possui uma só conexão ativa (registro único por conta). Trocar o número substitui essa conexão e invalida credenciais temporárias anteriores; não adiciona outro número ao atendimento. Contas históricas não podem configurar, conectar ou gerar credenciais de atendimento. A plataforma valida os webhooks e encaminha as mensagens autorizadas ao n8n, sem seleção de clientes.
