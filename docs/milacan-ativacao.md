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

A arquitetura é Meta → n8n → consulta HTTP à plataforma → agente → envio WhatsApp no n8n. O administrador configura apenas chave de acesso ao contexto e filtros na Milacan. Nenhum App ID, App Secret, verify token, OAuth ou webhook Meta fica ativo na plataforma.

Importe `integrations/n8n/Milacan.json` para preservar o fluxo fornecido pelo usuário. Selecione a nova credencial HTTP Header Auth (`Authorization: Bearer CHAVE_DA_PLATAFORMA`) e publique. Use a URL interna `http://milacan-platform:8080/api/v1/attendant/solicitar-contexto-service` na rede `milacan-context`, ou a URL HTTPS da plataforma.

A mudança não configura o site da Meta ou credenciais do n8n. O callback da Meta é o exibido pelo WhatsApp Trigger do n8n. Não reutilizar `/api/v1/attendant/meta/webhook` ou o antigo relay da plataforma. As tabelas históricas são preservadas sem uso no fluxo ativo.
