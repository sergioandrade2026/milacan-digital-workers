# Milacan Digital Workers

Cópia independente do projeto privado `sergioandrade2026/numamatsu`, com o código
e o histórico da branch `main` até `7e285e1d94236a5e59a401dbf90501b0e93fbd63`.

O código da aplicação foi preservado. Os ajustes desta cópia ficam na implantação,
nos workflows e na documentação do novo destino. Nomes internos de pacotes Rust,
variáveis `NUMAMATSU_*`, imagem Docker e diretório `/opt/apps/numamatsu` continuam
compatíveis com o aplicativo original.

O CI executa os testes em pushes e pull requests para `main`. O CD usa o GitHub
Actions e só é habilitado após configurar a nova máquina. Consulte o guia
[Novo destino e CI/CD](deploy/NEW_TARGET.md).

A cópia do Git não inclui banco de dados, imagens enviadas, credenciais do Inter,
credenciais do n8n/Meta, secrets/variables do GitHub, environments, issues, PRs ou
histórico de execuções do Actions. A migração dos dados e a troca de DNS serão
tratadas separadamente quando o destino estiver disponível.
