# Luma Control

App para Linux que gerencia a tela inicial do launcher [Luma](https://github.com/ecklf/lg-luma) em TVs LG webOS com root, sem mexer em código.

Projeto pessoal, sem ligação com a LG nem com o autor do Luma.

![Tela inicial do app, com a imagem da TV, a RAM livre e as últimas mudanças](docs/img/inicio.webp)

![Tela de widgets, com a grade da TV](docs/img/widgets.webp)

Prints feitos com uma TV simulada.

## O que faz

- **Início:** conexão, RAM, imagem atual da TV, nome na saudação, liberar RAM e desfazer mudanças.
- **Fundos:** adicionar imagens com recorte 16:9, ver o quanto têm de preto puro (bom para OLED), remover e controlar o rodízio.
- **Widgets:** mover, ligar, desligar e editar. Cada widget é testado no motor do Luma antes de ser salvo.
- **Datas:** contagem para as datas que você escolher.
- **Séries:** próximos episódios, com dados do [TVmaze](https://www.tvmaze.com/api).

## O que falta

- Eventos do Google Agenda.
- Troca de ícones e nomes de apps, tela de ajustes e instalador.

## Precisa de

- TV com root e o Luma instalado. Testado em uma LG C1, webOS 6, com o Luma 3.26.0.
- PC na mesma rede, com um chaveiro do sistema (Secret Service), como GNOME Keyring ou KWallet.
- [Glasshouse](https://github.com/rorygallagher2024/glasshouse) na TV e um token de leitura, só para mostrar a RAM.
- Acesso SSH por chave, só para liberar RAM e copiar os fundos que já estavam na TV.

## Usar

Ainda não há instalador: o app roda a partir do código. Precisa de Rust, Node com `pnpm` e das [dependências do Tauri 2](https://v2.tauri.app/start/prerequisites/).

```sh
pnpm install
pnpm app
```

Na TV, abra no Luma **Central de Controle → Emparelhamento de dispositivos → Emparelhar um dispositivo** e digite no app o IP da TV e o PIN.

## Segurança

- Toda mudança guarda antes uma cópia, e **Desfazer** restaura.
- O acesso ao Luma e os tokens ficam no chaveiro do sistema, nunca em arquivo aberto.
- O app não altera o sistema da LG, o root, o bloqueio de atualizações nem o botão Home.

## Desenvolver

```sh
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
pnpm typecheck && pnpm build
```

Os testes usam uma TV de mentira e nunca acessam a real.

## Documentação

- [Design](DESIGN.md)
- [Versões](CHANGELOG.md)

## Licença

[GPL-3.0](LICENSE). Você pode usar, estudar, mudar e distribuir. Quem distribuir uma versão modificada precisa liberar o código dela também.
