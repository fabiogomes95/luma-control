# Luma Control

App desktop Linux (Wayland) para gerenciar a tela inicial do launcher Luma numa TV LG webOS com root.
Uso pessoal diário. Interface em português.

## Stack
- Tauri 2. Backend Rust com `tokio`; frontend React + TypeScript estrito + Vite + `lucide-react`. Gerenciador: `pnpm`.
- `src-tauri/src/core/`: regras, rede, SSH, imagem, backup e chaveiro. Não importa nada do Tauri.
- `src-tauri/src/commands/`: camada fina que expõe o core. `src/`: só interface, sem regra de negócio.

## Telas
Início, Fundos, Widgets, Datas, Séries, Apps, Ajustes.
Fora da v1, não implementar: serviços da LG e privacidade, botões do controle, versão para celular.

## Protocolo
- API oficial do Luma (porta 8787, pareada por PIN) sempre que ela cobrir a ação. Não fechar o Luma para gravar.
- SSH só para ícones e nomes de apps, reinício da TV e print quando a API não servir.
- Qualquer outro uso de SSH exige aprovação do usuário e registro aqui.
- Exceção aprovada: ler por SSH (só leitura) os fundos já existentes, para poder desfazer a remoção deles.
- Pedido do usuário: liberar RAM fecha por SSH só apps instalados por ele, fora da tela e com confirmação. Nunca sistema da LG, Luma, Home Chooser ou Homebrew Channel.
- RAM: Glasshouse, somente com o token de leitura.
- Widget Lua só é salvo depois de passar no preview do motor do Luma.
- Checar a versão do Luma antes de gravar. Versão não testada: avisar e pedir confirmação.

## Segurança
- Backup automático antes de TODA mudança. Se o backup falhar, a mudança não acontece.
- Desfazer restaura o estado de verdade e confere o resultado na TV.
- Confirmação explícita antes de reiniciar a TV ou remover qualquer item.
- Cookie do Luma, tokens e link do Google Agenda só no chaveiro (Secret Service). Nunca em arquivo, log ou erro.
- PROIBIDO tocar no sistema da LG, root, bloqueio de updates, SSHD, `init.d` ou botão Home.
- Git sem IP real, chave, token, backup, print ou dado pessoal. Exemplos usam `192.0.2.10`.

## Robustez
- TV offline é estado normal. Sem `unwrap()`, `expect()` ou `panic!` fora de testes.
- Todo acesso à rede e ao SSH tem timeout curto e erro tipado, com mensagem clara em português.
- Gravações na TV são serializadas; nunca duas ao mesmo tempo. Nunca repetir gravação sozinho.

## Visual
- Ferramenta de controle: escura, densa, discreta. Sem cara de dashboard genérico de IA.
- 60% fundo neutro, 30% superfícies e navegação, 10% destaque só em ação primária e estado ativo.
- Cores só por tokens CSS. Contraste mínimo WCAG AA.
- Separar por espaço, peso e contraste. Sem card dentro de card, gradiente, sombra pesada ou animação de enfeite.
- `tabular-nums` em RAM, porcentagens, intervalos, datas e status.
- Sem emoji. Ícones só `lucide-react`, com o mesmo `strokeWidth`.
- Toda tela trata carregando, vazio, offline e erro sem o layout pular.

## Verificação (rodar antes de dizer que terminou)
- `cargo check --manifest-path src-tauri/Cargo.toml`
- `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings`
- `cargo test --manifest-path src-tauri/Cargo.toml` (usa servidor falso; nunca a TV real)
- `pnpm typecheck && pnpm build`

## Processo
- Etapas: 1 Base e Início; 2 Fundos; 3 Widgets, Datas e Séries; 4 Google Agenda; 5 Apps e instalador.
- Não pular etapa. Cada uma termina com teste do usuário e "ok" explícito.
- Teste na TV real que grava algo: avisar antes, dizer o que muda e desfazer no fim.
- Commits sem coautoria de IA.
