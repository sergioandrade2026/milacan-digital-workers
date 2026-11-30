# Domínios próprios do Portfólio

## Administração e cliente

Em Administração → Planos, informe **Número máximo de domínios próprios** nos planos que terão esse recurso. Zero desabilita o cadastro. O controle usa a versão atual do plano e não depende do nome Basic/Pro. Como a contratação paga ainda não integra um gateway de assinatura, a autorização é o limite cadastrado pelo administrador.

O proprietário entra em Portfólio → Configurações → Domínio próprio, cadastra o endereço e recebe dois registros: TXT de comprovação e CNAME de apontamento. Para o domínio raiz, use A com o IPv4 mostrado em vez de CNAME, mantendo o TXT. No painel do provedor, o campo nome pode ser relativo: para `www.loja.com.br`, TXT `_numamatsu.www`; para `loja.com.br`, TXT `_numamatsu` e A `@`. Confira a forma aceita pelo provedor. Não apague registros de e-mail (MX). Use DNS direto, sem proxy/CDN neste fluxo.

Depois da propagação, **Verificar conexão** consulta DNS público e ativa o vínculo somente quando o token exato e o apontamento estão corretos. **Remover domínio** desfaz o vínculo e libera a cota. Cada hostname é um vínculo separado: raiz e www exigem dois cadastros caso queira ambos. O link `/p/slug` permanece disponível.

## Publicação e HTTPS

O deploy instala `numamatsu-domains.caddy` e acrescenta a política global `on_demand_tls` ao Caddy existente sem substituir os sites específicos, inclusive n8n. A configuração é validada antes da recarga, com cópia de segurança e restauração em falha. Políticas on-demand de outra aplicação exigem revisão e não são sobrescritas.

O Caddy solicita autorização em `http://127.0.0.1:8080/api/v1/domains/allow-tls?domain=...`. Apenas domínio previamente verificado, com verificação recente, conta e Portfólio ativos e cota de plano válida recebe HTTP 200. Os demais recebem 403. O certificado é emitido automaticamente no primeiro acesso HTTPS. Portas 80/443 devem estar públicas; a aplicação permanece em loopback. Preserve o armazenamento padrão de certificados do Caddy.

O destino DNS padrão é `milacandigitalworkers.site`, que já aponta para a plataforma. `NUMAMATSU_DOMAIN_TARGET` pode definir outro hostname público da mesma instalação. `NUMAMATSU_DOMAIN_IPV4` pode fixar o IPv4 exibido para registros A; sem ele, a tela consulta o A do destino. Não configure um CDN compartilhado como destino.

O HTTPS automático é ativado pelo deploy, sem editar variáveis no servidor. A opção temporária `NUMAMATSU_CUSTOM_DOMAIN_TLS` não é mais utilizada. O workflow **Activate portfolio domain HTTPS** permite ativar e conferir o proxy sem reconstruir a aplicação; ele também é executado ao publicar alterações nos scripts de ativação.

Antes de alterar qualquer arquivo ativo, o instalador adapta e valida a configuração candidata com o Caddy, compara as rotas de `milacandigitalworkers.site` e seus subdomínios e testa os sites existentes por HTTPS com verificação de certificado. O endpoint de autorização precisa recusar um nome não cadastrado com HTTP 403. Depois da recarga, as respostas HTTPS dos hosts protegidos são conferidas novamente. Falha na validação, recarga ou nas respostas restaura o Caddyfile e o fragmento anteriores. A aplicação não sofre downgrade por falha nessa etapa.

O instalador registra o resultado em `data/core/custom-domain-tls.json` no volume persistente, com permissão restrita ao usuário da aplicação. O painel do cliente mostra **HTTPS automático pronto** somente após a ativação validada. Enquanto isso, mostra **HTTPS em preparação** e permite preparar os registros DNS. O botão de abrir o domínio fica disponível após a validação DNS e a ativação HTTPS.

Em instalações diretas antigas, execute `activate-custom-domains.sh` no servidor, ao lado dos demais scripts Python, `configure-custom-domains.sh` e `numamatsu-domains.caddy`, depois de atualizar a aplicação. Nginx sem Caddy não obtém certificados por este mecanismo.

A verificação do CI inclui emissão TLS real com a autoridade interna do Caddy, bloqueio de nomes não autorizados e preservação dos certificados do site principal e do n8n. Não há DNS público nem emissão de certificados de produção nesses testes. Casos de falha na recarga e nas respostas de ambos os sites comprovam a restauração dos arquivos anteriores.

## Segurança e operação

- Domínios são normalizados, únicos e indexados por host; IPs, URLs, curingas, nomes locais e subdomínios da própria Numamatsu são recusados.
- Cadastro e remoção bloqueiam a linha da conta em transação. O contador de domínios é atualizado na mesma transação e integra as restrições de troca de plano.
- Verificação pertence à conta e ao token atual. Remover e cadastrar novamente gera outro token; uma resposta de verificação antiga não ativa o novo vínculo.
- Um trabalhador revalida DNS a cada seis horas. Falha de rede não é tratada como comprovação negativa, mas verificações com mais de 24 horas deixam de autorizar acesso e emissão TLS até nova validação.
- O domínio resolve uma única conta; consultas públicas de outro slug naquele Host são recusadas. `X-Forwarded-Host` não determina o cliente.
- O domínio próprio mostra somente páginas públicas. Login, painel e configurações ficam no domínio da plataforma. Cookies continuam host-only; CSRF do checkout verifica o domínio validado e a origem HTTPS exata. Os endpoints privados mantêm a origem da plataforma.
- Links de catálogo, detalhes, contato, templates e checkout usam caminhos sem `/p/slug` no domínio próprio. A compra permanece simulada.

Os testes locais usam domínios e estados DNS de fixtures, sem alterar DNS público ou emitir certificados reais. A conexão efetiva de um domínio depende dos registros DNS do proprietário e da execução bem-sucedida do deploy do Caddy.

Quando o Caddy não está disponível no servidor, a atualização da aplicação termina com um aviso e o estado de HTTPS dos domínios próprios é gravado como desativado. Isso não publica domínios próprios: a ativação dedicada continua exigindo Caddy e todas as verificações do proxy. Falhas de validação em um Caddy existente continuam interrompendo a etapa.
