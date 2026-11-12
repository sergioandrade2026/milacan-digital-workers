# Conectar o WhatsApp Business por navegação completa

A conexão foi reescrita em 11/11/2026. O caminho anterior com SDK do Facebook, popup, iframe, listeners nativos em elementos Dioxus e mensagens `WA_EMBEDDED_SIGNUP` foi removido. O processamento de mensagens continua usando o único n8n e as credenciais verificadas por empresa.

## Configuração administrativa obrigatória na Meta

No aplicativo integrador da Numamatsu:

1. Configure Facebook Login for Business com **Login OAuth do cliente**, **Login OAuth da Web**, HTTPS e correspondência estrita do endereço de retorno.
2. Cadastre exatamente este endereço em **URIs de redirecionamento OAuth válidos**:

   `https://numamatsu.site/api/v1/attendant/meta/oauth/callback`

3. Use um Configuration ID de **WhatsApp Embedded Signup v4**, com WhatsApp Cloud API, token de usuário do sistema, ativo de contas WhatsApp e permissões `whatsapp_business_management` e `whatsapp_business_messaging`. O Configuration ID não é o App ID. A configuração precisa ser compatível com coexistência para manter o aplicativo Business conectado.
4. Confira app em produção, acesso avançado/aprovações e elegibilidade para atender empresas externas. Configuração de teste não libera todos os clientes.
5. Mantenha o webhook de mensagens separado: `https://numamatsu.site/api/v1/attendant/meta/webhook`.

A interface administrativa apresenta o endereço de retorno e os IDs públicos salvos. O código da plataforma não consegue cadastrar esse endereço nem aprovar permissões no painel da Meta. Essas alterações externas devem ser feitas por quem administra o aplicativo.

## Experiência do cliente

1. Abra Atendente Comercial e clique em **Conectar WhatsApp**.
2. Na página de conexão, clique em **Continuar na Meta**. A autorização abre na mesma aba, sem popup.
3. Autorize a empresa e o WhatsApp Business existente na Meta. A confirmação do aplicativo/QR depende do que a Meta disponibilizar para a conta elegível.
4. Ao retornar, a Numamatsu confirma o vínculo no servidor e volta ao atendimento com o estado atualizado.

A plataforma não pede App Secret, token ou URL do n8n ao cliente. Não exclua a conta Business do celular nem faça migração para API exclusiva para contornar uma recusa da Meta.

## Implementação e limites

- GET `/api/v1/attendant/meta/connect` autentica e confere autorização de gerenciamento e módulo antes de apresentar um formulário HTML comum.
- POST `/api/v1/attendant/meta/oauth/start` exige sessão, origem exata e CSRF; cria state aleatório de uso único, vinculado à empresa, com expiração de dez minutos. O banco guarda somente seu hash.
- A navegação usa `https://www.facebook.com/{version}/dialog/oauth` com Configuration ID, `response_type=code`, `display=page`, endereço de retorno fixo e extras de Embedded Signup v4/coexistência. Não solicita token no navegador.
- O POST inicial retorna uma página de transição da própria plataforma. Um pequeno script local navega na mesma aba; há um link manual equivalente. Isso evita que `form-action` bloqueie uma cadeia de redirecionamentos para outro domínio. Não é necessário permitir recursos da Meta na CSP da Numamatsu.
- O GET de retorno **não autoriza nem grava uma conexão**. Apresenta um formulário de confirmação na própria origem, gera CSRF e remove código/state do histórico antes de enviar o POST. Isso permite manter todos os cookies de sessão `SameSite=Strict`; não se enfraqueceu a política global de cookies.
- O POST final reautentica o cliente, exige CSRF e origem, revalida acesso e consome state apenas daquela empresa. Só depois troca o código usando exatamente o mesmo `redirect_uri` e valida app, permissões, WABA, telefone verificado e `is_on_biz_app` pela Graph API.
- Sem uma única WABA e um único número elegível, a conexão é recusada com orientação. Não escolhe o primeiro número de uma lista. Um número já vinculado a outra empresa é recusado.
- Não chama `/{phone_id}/register`, não modifica PIN, não exclui conta e não migra o número automaticamente. As conexões existentes continuam válidas.
- As páginas HTML isoladas não hidratam Dioxus, não carregam SDK externo, não usam localStorage nem cookies de terceiros e têm CSP restrita. A alternativa manual funciona mesmo sem JavaScript nessas páginas. A navegação inicial dentro do painel continua usando a aplicação existente.
- O callback contém um código temporário na URL, como no fluxo OAuth. As páginas de formulário usam `no-store` e `Referrer-Policy: same-origin`: não enviam referência para sites externos, mas preservam a origem nos POSTs locais para validar CSRF. O restante da plataforma mantém `no-referrer`; o gateway não registra query strings, cookies nem corpos de requisições. Nenhum token Meta vai ao n8n.

## Verificação

Testes locais cobrem montagem da URL sem segredos, escape de campos, origem/CSRF, retorno inválido, tentativa de outra empresa, replay e preservação da CSP. Um teste no Chromium com provedor simulado verifica a mesma aba, ausência de popups/bloqueios CSP e restauração da sessão Strict no POST, em desktop e viewport móvel; também cobre o caminho manual com JavaScript desabilitado.

Esses testes não constituem autorização real na Meta. O fluxo real depende do Configuration ID, do endereço de retorno cadastrado e das permissões/ativos disponibilizados pela Meta. Uma resposta de login comum sem WhatsApp compartilhado não será transformada em conexão.

Referências: [Facebook Login manual](https://developers.facebook.com/docs/facebook-login/guides/advanced/manual-flow/), [Embedded Signup v4](https://developers.facebook.com/documentation/business-messaging/whatsapp/embedded-signup/version-4), [coexistência](https://developers.facebook.com/documentation/business-messaging/whatsapp/embedded-signup/onboarding-business-app-users). A leitura direta da Meta foi limitada por acesso/HTTP 429; também foram consultados os espelhos públicos de documentação em `kapso-meta-docs/documentation` e a implementação manual em `estvita/separator`. Não se afirma homologação do aplicativo ou do número.

## Entrada por links externos

O painel e a tela de login revalidam a sessão depois que a página abre na própria origem. A ausência inicial de cookie Strict em um acesso vindo de outro site não é tomada como prova definitiva de logout. O login também reconhece sessões abertas em outra aba antes de tentar autenticar novamente. A verificação de acesso no servidor permanece obrigatória em cada operação protegida. Esse comportamento foi testado no Chromium com a aplicação real local em viewport móvel.

## Correção da origem dos formulários — 12/11/2026

No Chromium, `Referrer-Policy: no-referrer` em uma página que envia um formulário HTML por POST resulta em `Origin: null`. A proteção CSRF corretamente recusa esse envio. As páginas isoladas da conexão passaram a usar `same-origin`, e o gateway preserva essa política explícita. A checagem de origem exata e CSRF permanece obrigatória. Os testes HTTP agora conferem a política após o gateway, e o teste de navegador verifica o Origin real dos formulários de início e retorno.

O teste de regressão de navegador está em `apps/platform/tests/browser/oauth-forms.cjs`. Ele usa as rotas HTTP reais com uma sessão de cliente da fixture, preserva os cabeçalhos em um proxy local e substitui somente a página da Meta. O retorno usa state inválido para comprovar a recusa local sem trocar código ou chamar a Graph API. Para executar, use um PostgreSQL de testes isolado em `DATABASE_TEST_URL`, Chromium e `playwright-core` instalado em um diretório de ferramentas:

```sh
NUMAMATSU_ORIGIN=http://127.0.0.1:18080 \
NUMAMATSU_OAUTH_BROWSER_TEST="$PWD/apps/platform/tests/browser/oauth-forms.cjs" \
PLAYWRIGHT_CORE_PATH=/caminho/para/playwright-core \
cargo test -p numamatsu-platform --features server \
  http_customer_cannot_change_another_tenant_or_platform_configuration -- --nocapture
```
