# WhatsApp oficial da Meta — preparação da plataforma

A integração foi preparada no código, mas não está conectada a um aplicativo Meta nem ao n8n real. A Meta deve aprovar a configuração antes de liberar conexões de empresas externas. Não existe promessa de custo zero para todos os tipos de mensagem.

## Cadastro da administração

1. Acesse https://developers.facebook.com/apps/ e crie um aplicativo empresarial com o caso de uso/produto WhatsApp. Vincule o portfólio empresarial da Numamatsu e faça a configuração de teste da Cloud API. Os nomes das telas podem variar.
2. Para atender empresas clientes, configure **Facebook Login for Business / WhatsApp Embedded Signup** como provedor de tecnologia. Conclua a verificação empresarial, revisão do aplicativo e acesso avançado exigidos pela Meta. Desenvolvimento e números de teste não substituem essa aprovação. Consulte https://developers.facebook.com/docs/whatsapp/embedded-signup/.
3. Cadastre `numamatsu.site` como domínio e origem HTTPS permitida para o SDK. Configure política de privacidade, exclusão de dados e os demais requisitos do aplicativo. Crie uma configuração de Embedded Signup que emita código de autorização e conceda `whatsapp_business_management` e `whatsapp_business_messaging`, com acesso ao WABA escolhido. Habilite os eventos de sessão versão 3.
4. Configure as variáveis abaixo no arquivo privado `app.env` da plataforma na EC2. Não cadastre segredos no Portfólio, em commits, mensagens ou no fluxo exportado. A chave de criptografia precisa permanecer estável entre deploys; sua perda impede recuperar credenciais armazenadas.
5. Importe o modelo do n8n e configure sua autenticação conforme `../n8n/README.md`. Ative o fluxo de produção.
6. Cadastre na Meta o callback **https://numamatsu.site/api/v1/attendant/meta/webhook**, com o token de verificação correspondente. Assine o campo `messages` do objeto `whatsapp_business_account`. O servidor valida o desafio GET e a assinatura HMAC-SHA256 do corpo original POST. O recebimento da Meta acontece na plataforma, não diretamente no n8n.
7. Reinicie a aplicação para carregar as variáveis. Na conta de teste, abra Atendente Comercial → Conectar WhatsApp e conclua o cadastro/validação do número na janela oficial da Meta. A plataforma troca o código no servidor, valida o aplicativo, permissões e WABA, confirma que o número está verificado, registra o telefone para Cloud API e assina o WABA para receber eventos.
8. Teste com dois clientes, enviando mensagens sem ID de produto. Confirme isolamento, exclusões, campos bloqueados, desconexão e módulo desligado. Somente após isso libere clientes externos e configure o agente real e o envio de respostas.

## Variáveis privadas do servidor

| Variável | Conteúdo |
|---|---|
| `META_APP_ID` | ID público do aplicativo empresarial |
| `META_SIGNUP_CONFIG_ID` | ID público da configuração de Embedded Signup |
| `META_GRAPH_VERSION` | Versão da Graph API; padrão `v23.0`, revisar com o aplicativo |
| `META_APP_SECRET` | Segredo do aplicativo, somente no servidor |
| `META_VERIFY_TOKEN` | Segredo aleatório de ao menos 32 caracteres usado para verificar o callback |
| `META_TOKEN_ENCRYPTION_KEY` | Chave aleatória de 32 bytes representada por 64 caracteres hexadecimais, usada em AES-256-GCM |
| `NUMAMATSU_N8N_WEBHOOK_URL` | URL de produção HTTPS do Webhook importado em `n8n.numamatsu.site` |
| `NUMAMATSU_N8N_WEBHOOK_KEY` | Segredo aleatório de ao menos 32 caracteres, igual ao Header Auth do Webhook n8n |

`openssl rand -hex 32` permite gerar cada segredo localmente. Grave os valores somente no gerenciador de segredos/arquivo privado apropriado. Não substitua chaves de criptografia existentes ao atualizar o aplicativo. O deploy lê `app.env` e não o sobrescreve.

Sem configuração completa, o aplicativo continua funcionando; a tela mostra que a conexão oficial está em preparação. Isso é disponibilidade de configuração, não comprovação de que as credenciais funcionam na Meta.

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
