# Segurança

A revisão atual, a matriz de 20 superfícies, as fontes consultadas, os controles
implementados e os limites operacionais estão em
[docs/seguranca-financeiro-2026-11-07.md](docs/seguranca-financeiro-2026-11-07.md).

Relate suspeitas por um canal privado aos responsáveis pela plataforma. Não
publique senhas, tokens, CPFs, certificados, chaves ou dados de clientes em
issues, capturas ou logs públicos.

A validação anterior ao deploy verifica testes com PostgreSQL, análise de código,
WASM, RustSec, npm, Gitleaks e integridade de migrações/Actions. Há verificações
diárias de dependências e propostas semanais de atualização pelo Dependabot.
Um resultado limpo é referente às regras e bases consultadas, não uma garantia
contra todas as vulnerabilidades.

Para conter um incidente financeiro, desative novas compras e/ou o modo de
Produção com um administrador autorizado. Pix já emitidos continuam sendo
conciliados. Preserve evidências, confira recebimentos no Inter e revogue
credenciais comprometidas no provedor antes de renovar a configuração. Teste
restauração do banco e dos volumes com as chaves de proteção; perdê-las impede
ler as integrações salvas.

Não exponha a porta interna 8080 à internet. Confiança em cabeçalhos de proxy
somente na implantação que mantém a porta em loopback e valida seu proxy.
Controle revisões do ambiente production no GitHub e proteja os acessos externos
com MFA. Recuperação administrativa é manual, com senha aleatória temporária
no arquivo protegido do servidor; não remove o autenticador do Financeiro.


O servidor Dioxus 0.7.10 usa uma correção local em
[vendor/dioxus-server](vendor/dioxus-server/SECURITY-PATCH.md) para remover o
`chrono` sem manutenção (RUSTSEC-2026-0543). O cache usa tempo da biblioteca
padrão, com testes e integridade verificada por hashes. A auditoria continua
bloqueando avisos; não foi criada uma exceção para o advisory.
