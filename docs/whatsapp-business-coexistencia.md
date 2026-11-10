# Conectar o aplicativo WhatsApp Business existente

A Numamatsu usa autorização oficial da Meta. A janela do Facebook é esperada: ela autoriza a empresa a usar a integração. O QR de conexão do aplicativo, quando a Meta o oferece para uma conta elegível, aparece nas etapas seguintes do cadastro de WhatsApp Business existente. Não é um QR de WhatsApp Web gerado pelo n8n.

## Preparação única pelo administrador

No aplicativo correto em Meta for Developers:

1. **Configurações do app → Básico → Domínios do app:** `numamatsu.site`, sem `https://` nem caminho. No endereço do site, use `https://numamatsu.site/`.
2. **Login do Facebook para Empresas → Configurações de OAuth:** ative **Login com o SDK do JavaScript**.
3. Em **Domínios permitidos para o SDK JavaScript**, autorize a origem `https://numamatsu.site`.
4. O ID salvo na Numamatsu deve ser da configuração de Cadastro incorporado do WhatsApp, com token de usuário do sistema e as permissões `whatsapp_business_management` e `whatsapp_business_messaging`. Confira a variação e as permissões na Meta; somente salvar as chaves no app não altera a configuração da Meta.
5. Confira a disponibilidade da coexistência e as exigências de aprovação/verificação do aplicativo e da empresa na Meta. O recurso depende da elegibilidade da conta/número e da configuração do provedor.

Não use o webhook de mensagens como URI de login OAuth. O callback `/api/v1/attendant/meta/webhook` continua sendo exclusivo dos eventos do WhatsApp. O n8n não precisa ser autorizado como origem do login que acontece na Numamatsu.

Erros das imagens:

- **“A opção JSSDK não está ativada”**: falta o item 2.
- **“O domínio dessa URL não está incluído nos domínios do app”**: conferir os itens 1 e 3 no mesmo aplicativo cujo ID foi salvo na Numamatsu.

Essas opções são administradas pela Meta e precisam ser salvas lá por quem controla o aplicativo; o servidor da Numamatsu não pode habilitá-las por uma alteração de código local.

## Cliente

1. Mantenha o WhatsApp Business instalado, conectado e atualizado no celular.
2. No cliente da Numamatsu, abra **Atendente Comercial → Conectar WhatsApp**, aguarde a preparação e clique em **Continuar na Meta**.
3. Entre na Meta para autorizar a empresa e siga a conexão do **WhatsApp Business existente**.
4. Quando solicitado pela Meta, use o aplicativo do celular para confirmar a vinculação/ler o QR.
5. Se a Meta não oferecer o uso do aplicativo existente ou informar que a conta não é elegível, interrompa e confira a preparação administrativa. Não exclua a conta do celular nem aceite uma migração para API exclusiva para contornar essa etapa.

## Comportamento implementado

- `FB.login` solicita explicitamente `featureType: 'whatsapp_business_app_onboarding'`, `setup: {}` e `sessionInfoVersion: '3'`.
- A autorização e o evento `WA_EMBEDDED_SIGNUP` podem chegar em qualquer ordem. O cliente combina os dois retornos quando disponíveis e aceita `FINISH_WHATSAPP_BUSINESS_APP_ONBOARDING`; eventos genéricos `FINISH` precisam passar pelas mesmas verificações no servidor. Se apenas o código OAuth chegar, após a espera complementar o servidor tenta resolver exclusivamente a única WABA autorizada pela Meta, sem confiar em IDs escolhidos no navegador.
- Um evento vindo do navegador não comprova a titularidade nem a coexistência: a autorização é trocada no backend, os escopos/app/WABA são verificados e o telefone precisa estar verificado e marcado `is_on_biz_app: true` pela Graph API.
- Quando a Meta omite o ID do telefone no evento de coexistência, só se resolve um único número elegível na WABA. Múltiplos candidatos ou paginação não resolvida são recusados, sem escolher um número arbitrariamente.
- O backend não chama `/{phone_number_id}/register`, não define PIN e não migra automaticamente o número para Cloud API exclusiva. Faz somente a assinatura necessária de eventos após verificar o vínculo.
- O gateway permite o iframe de retorno do SDK em `https://staticxx.facebook.com` como origem exata, sem liberar subdomínios arbitrários. A lista de origens dos eventos de cadastro permanece restrita a `www.facebook.com` e `web.facebook.com`.
- Após receber um código OAuth válido ou um evento de conclusão do cadastro, o site aguarda até 15 segundos pelo retorno complementar. Um callback vazio do SDK não inicia esse prazo: ele pode chegar enquanto a janela da Meta ainda está aberta. O cadastro interativo continua limitado a cinco minutos. O botão Cancelar conexão libera a tentativa e remove os listeners. Nenhum timeout concede acesso.
- Cancelamento, timeout, SDK não carregado, bloqueio de domínio e configuração incompleta têm mensagens distintas. O corpo de resposta da Graph API é limitado durante a leitura.
- Os clientes existentes não são desconectados, e suas credenciais/fluxo n8n permanecem válidos. Novas conexões seguem a coexistência; não foi feita nenhuma chamada real de registro, exclusão ou envio durante os testes.

## Referências e validação

- [Meta — onboarding de usuários do aplicativo Business](https://developers.facebook.com/docs/whatsapp/embedded-signup/custom-flows/onboarding-business-app-users/).
- [Meta — implementação do Embedded Signup](https://developers.facebook.com/docs/whatsapp/embedded-signup/implementation/).
- Referência de interoperabilidade: [Chatwoot, utilitários Embedded Signup](https://github.com/chatwoot/chatwoot/blob/d262508b6b6f7386d05f1470a7e840141c3e561b/app/javascript/dashboard/routes/dashboard/settings/inbox/channels/whatsapp/utils.js) e [resolução de telefone](https://github.com/chatwoot/chatwoot/blob/d262508b6b6f7386d05f1470a7e840141c3e561b/app/services/whatsapp/phone_info_service.rb). Consultados para confirmar tipo do fluxo/evento e possibilidade de ausência do telefone; não são documentação normativa da Meta.

O ambiente recusou acesso direto à documentação web da Meta; não foi alegada uma homologação real do aplicativo/número. Testes locais cobrem eventos e SDK simulados, autorização/isolamento do backend e compilação. A conclusão real depende das opções e da elegibilidade verificadas no painel da Meta.

## Espera pela janela da Meta

O código enviado a `document::eval` precisa aguardar a conclusão de toda a autorização. O wrapper do Dioxus fecha o canal ao terminar o script. Uma função assíncrona iniciada sem `await` encerrava essa espera antes dos callbacks da Meta. Agora o script aguarda uma promessa terminal, resolvida somente após sucesso, cancelamento, erro ou prazo excedido. Receber apenas o código OAuth ainda não conclui: também é necessário o evento com os dados da conta.

O teste JavaScript usa o wrapper do Dioxus, incluindo `dioxus.close()`, e falha se o canal fechar antes do retorno. Foram aprovados 13 testes JavaScript, 18 testes Rust da aplicação e Clippy/WASM. No Chromium, com a Meta simulada, a versão anterior fechou o canal enquanto a janela permanecia aberta; a versão corrigida aguardou código e evento antes de fechar. Isso valida a comunicação local, não uma autorização real da Meta ou o estado do deploy publicado.

## Diagnóstico do retorno no navegador

Durante a conexão, a tela mostra a etapa aguardada e oferece **Diagnóstico da conexão**. O painel informa apenas se chegaram callback do SDK, código de autorização, evento/conclusão do cadastro e mensagem das origens aceitas do Facebook. Também indica mensagens de outras origens oficiais conhecidas (sem aceitá-las como autorização) e bloqueios CSP efetivos de recursos da Meta.

Atualizações de progresso nunca contêm códigos OAuth, tokens, IDs de telefone/WABA, URLs bloqueadas ou payloads do provedor. Só o resultado terminal de sucesso encaminha as credenciais necessárias ao backend, que mantém a verificação da Meta. A recepção de progresso não dispara a conclusão no servidor nem libera o botão. O diagnóstico permanece visível após cancelamento ou erro para permitir investigação no celular.

Esses indicadores não corrigem por si só um retorno ausente. Se a Meta chega à tela de fechar a aba, mas a Numamatsu continua esperando, o painel permite distinguir autorização ausente, evento de cadastro ausente, origem diferente e bloqueio de recurso. Não se deve atribuir o problema a uma dessas causas sem observar os indicadores da tentativa real.

## Preparação e clique direto (alteração local de 09/11/2026)

A primeira ação busca CSRF e nonce e prepara o SDK. O script instala um listener nativo no botão Continuar na Meta e só chama FB.login durante esse novo clique confiável, sem await entre o clique e a chamada. Preparação aguardando clique expira em dois minutos; o cadastro aberto continua limitado a cinco minutos. A tentativa pode ser cancelada durante o carregamento do SDK.

O diagnóstico inclui início do login, ativação do clique, presença de authResponse e de accessToken e um estado do SDK limitado a valores conhecidos. Não exibe o token nem o payload. Um retorno contendo apenas token não é aceito como o código OAuth exigido pelo contrato atual.

Isso remove a fragilidade de ativação expirada demonstrada localmente; não confirma que a configuração da Meta corresponde ao WhatsApp Embedded Signup nem substitui sua revisão administrativa. Login/permissões comuns sem etapas de WhatsApp continuam sendo motivo para conferir o Configuration ID e os acessos na Meta.

## Recuperação de ativos pelo servidor (alteração local)

Um código OAuth válido sem evento FINISH é encaminhado ao backend após a espera complementar de 15 segundos. O backend troca o código e usa a resposta autenticada de debug_token para obter os target_ids de whatsapp_business_management. Somente um alvo numérico distinto pode ser resolvido automaticamente. O app, ambas as permissões e a validade da autorização continuam sendo conferidos; o telefone precisa ser inequivocamente resolvido, verificado e marcado is_on_biz_app pela Graph API. Um número já vinculado a outra conta permanece recusado.

Nenhum alvo compartilhado gera erro específico de ausência de conta WhatsApp compartilhada. Múltiplos alvos sem seleção explícita são recusados, sem escolher o primeiro. Se ao final da espera continuar existindo somente accessToken sem code, a tentativa encerra com instrução para revisar o Configuration ID, sem expor ou encaminhar esse token. Um callback antecipado com token não interrompe o cadastro nem impede um código válido posterior.

O checklist administrativo mostra os IDs públicos efetivamente salvos e explica a diferença entre permissões e ativos, além da necessidade de verificar o portfólio do cliente. Um ID de aplicativo não pode ser salvo como ID de configuração. Essas proteções não criam ativos, não modificam a Meta e não comprovam que o Embedded Signup real está configurado corretamente.
