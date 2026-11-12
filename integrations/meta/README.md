# WhatsApp oficial da Meta — preparação da plataforma

A integração foi preparada no código, mas não está conectada a um aplicativo Meta nem ao n8n real. A Meta deve aprovar a configuração antes de liberar conexões de empresas externas. Não existe promessa de custo zero para todos os tipos de mensagem.

## Cadastro da administração

1. Acesse https://developers.facebook.com/apps/ e crie um aplicativo empresarial com o caso de uso/produto WhatsApp. Vincule o portfólio empresarial da Numamatsu e faça a configuração de teste da Cloud API. Os nomes das telas podem variar.
2. Para atender empresas clientes, configure **Facebook Login for Business / WhatsApp Embedded Signup** como provedor de tecnologia. Conclua a verificação empresarial, revisão do aplicativo e acesso avançado exigidos pela Meta. Desenvolvimento e números de teste não substituem essa aprovação. Consulte https://developers.facebook.com/docs/whatsapp/embedded-signup/.
3. Cadastre `numamatsu.site` como domínio. Ative Login OAuth do cliente e Login OAuth da Web e cadastre `https://numamatsu.site/api/v1/attendant/meta/oauth/callback` como URI de redirecionamento OAuth válido. Configure política de privacidade, exclusão de dados e os demais requisitos do aplicativo. Crie uma configuração de Embedded Signup v4 com coexistência que emita código de autorização e conceda `whatsapp_business_management` e `whatsapp_business_messaging`, com acesso ao WABA escolhido. O novo fluxo usa navegação na mesma aba, sem SDK ou eventos de sessão no navegador.
4. No dashboard da Numamatsu, abra **Administração → Módulos → WhatsApp oficial e n8n**. Preencha **ID do aplicativo Meta**, **ID da configuração de cadastro**, **Versão da API** e **Segredo do aplicativo Meta**. Os IDs e o segredo vêm do aplicativo da Meta, não do número de WhatsApp do cliente.
5. Importe o modelo no n8n conforme `../n8n/README.md`, ative-o e cole sua URL de produção no campo **URL de produção do fluxo n8n**. Use **Gerar novo token** para a **Chave de recebimento do n8n**, copie o novo valor e configure-o na credencial Header Auth do Webhook, com nome `x-numamatsu-webhook-key`.
6. No painel, gere o **Token de verificação da Meta** e copie-o. Cadastre na Meta o **Endereço de recebimento na Meta** mostrado pelo app, normalmente **https://numamatsu.site/api/v1/attendant/meta/webhook**, com esse mesmo token. Assine o campo `messages` do objeto `whatsapp_business_account`. Grave primeiro os valores no app para que a Meta consiga verificar o callback; se alterar um token existente, coordene a atualização dos dois lados.
7. Marque **Integração ativa** e clique em **Salvar configuração**. As mudanças entram em vigor nas próximas requisições; não é necessário alterar arquivos de ambiente ou reiniciar a aplicação. O servidor valida o desafio GET e a assinatura HMAC-SHA256 do POST original. O recebimento da Meta acontece na plataforma, não diretamente no n8n.
8. Na conta de teste, abra Atendente Comercial → Conectar WhatsApp e conclua o cadastro/validação do número na página oficial da Meta. O app troca o código no servidor, valida aplicativo, permissões e WABA, confirma o número verificado, registra o telefone para Cloud API e assina os eventos do WABA.
9. Teste com dois clientes, enviando mensagens sem ID de produto. Confirme isolamento, exclusões, campos bloqueados, desconexão e integração pausada. Configure também o agente e o envio de respostas no fluxo real antes de liberar consumidores.

## Configuração e proteção

Somente administradores da plataforma, com primeiro acesso concluído, podem ler ou salvar esta tela. Escritas e geração de tokens exigem sessão e CSRF. O DTO de leitura contém somente campos públicos e indicadores de segredo cadastrado; nenhum segredo persistido é enviado ao navegador, inclusive no HTML SSR. Os campos secretos ficam vazios ao reabrir. Vazio mantém o valor mais recente, sob bloqueio transacional para evitar restaurar um segredo antigo durante salvamentos concorrentes. Um valor preenchido o substitui. Os botões de mostrar revelam apenas valores novos digitados ou gerados na sessão atual.

A migração Atendente 004 armazena a configuração global cifrada com AES-256-GCM em `attendant_integration_config`. O app gera automaticamente uma chave privada em `NUMAMATSU_DATA_DIR/private-integrations/meta-encryption.key`, com diretório 0700 e arquivo 0600, publicado atomicamente. No contêiner atual, o arquivo fica no volume persistente `/data/core/private-integrations/`. Inclua essa pasta no backup privado, separadamente do banco; perder a chave impede abrir a configuração e as credenciais de WhatsApp. A chave não fica no dashboard, no banco ou no Git. O app não cria outra chave se já houver dados cifrados e a original estiver indisponível.

Compatibilidade: as antigas variáveis Meta/n8n servem como fallback somente até o primeiro salvamento no dashboard. Depois, o registro cifrado é a fonte principal, inclusive quando pausado. Se a instalação já usava `META_TOKEN_ENCRYPTION_KEY`, mantenha essa chave no servidor: ela continua protegendo os dados existentes e não pode ser removida sem uma migração de chaves. Instalações novas não precisam dessas variáveis para configurar a integração.

**Integração ativa** desligada pausa conexão, callbacks e contexto das empresas sem apagar os vínculos. Trocar o ID do aplicativo é impedido enquanto houver WhatsApps vinculados; desconecte-os antes da troca para não reutilizar autorizações de outro aplicativo. A URL do n8n aceita somente HTTPS em `n8n.numamatsu.site/webhook/`, porta 443, sem usuário, senha, query ou fragmento. Não há chamadas externas durante o salvamento; salvar não comprova aprovação/credenciais válidas na Meta.

Sem configuração completa, o aplicativo continua funcionando; a tela do cliente informa que a conexão oficial está em preparação. A integração ainda não está conectada à Meta ou ao n8n real nesta etapa.

## Identidade e contexto sem parâmetros

- O número de contato preenchido no Portfólio não comprova posse e não vincula conta de WhatsApp.
- Somente o código de autorização trocado com a Meta e as verificações de WABA/número autorizam uma conexão. O frontend não pode determinar sozinho a empresa/telefone conectado.
- `attendant_meta_connections.account` é a conta da sessão autorizada, `phone_id` é único, `generation` muda na reconexão e o token do provedor é cifrado com o UUID da conta como dado autenticado. A chave não está no banco; trocar o ciphertext entre contas não funciona.
- Cada evento validado é roteado pelo `metadata.phone_number_id` e pelo WABA do evento, ambos assinados pela Meta. Nunca pelo telefone do consumidor, texto da mensagem, ID comercial ou nome de produto.
- A plataforma encaminha ao n8n uma mensagem com credencial `nmc_` de cinco minutos, vinculada a conta, conexão, geração e mensagem. O n8n chama **POST `/api/v1/attendant/solicitar-contexto-service`**, sem query, parâmetros de rota ou corpo, com `Authorization: Bearer <context_token>`.
- O servidor revalida a conexão e os bloqueios de conta/plano/módulos e gera o DTO completo filtrado, sem paginação. Desmarcados, privados, inativos e categorias bloqueadas são excluídos; campos não permitidos não são serializados. JSON minificado, gzip negociado, `no-store`.
- Desconectar apaga o vínculo local e invalida imediatamente as credenciais em circulação. Reconectar muda a geração. A desconexão local não desregistra o número na Meta nem interfere em outros aplicativos do cliente; permissões externas podem ser revogadas também na Meta.
- A chave global antiga `nms_` deixou de ser aceita nas rotas de contexto por referência. Rotas legadas só aceitam credenciais `nma_` da própria conta. Não use essas rotas no novo fluxo.

## Entrega e limites

A plataforma mantém recibos por ID da mensagem Meta, sem armazenar corpo da conversa nessa tabela. Eventos concluídos são ignorados em novas entregas; uma falha no n8n retorna erro para a Meta tentar novamente. Há uma concessão temporária para concorrência e limpeza de recibos após sete dias. A entrega é **pelo menos uma vez** em falhas ambíguas: o fluxo real deve ser idempotente por `event_id` antes de produzir efeitos, pois um timeout depois do processamento remoto não prova que o n8n não executou.

O modelo n8n é somente uma entrada autenticada e consulta de contexto. Não inclui credenciais, modelo de IA, agente configurado, conexão real com a Meta ou envio de mensagens. A integração real ainda precisa desses passos e de teste ponta a ponta. Não encaminhar perguntas para terceiros; dados bloqueados permanecem bloqueados. O token do provedor nunca é enviado ao n8n.
