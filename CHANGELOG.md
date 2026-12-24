# Mudanças

O que mudou em cada versão, da mais nova para a mais antiga. A numeração segue o [versionamento semântico](https://semver.org/lang/pt-BR/): enquanto o app está em 0.x, o número do meio sobe com novidades e o último, só com correções.

## [Não publicado]

### Corrigido
- A tela Datas não quebra mais com uma data anual em 29 de fevereiro. Nos anos comuns ela conta como 1º de março, igual à TV.
- Depois de confirmar uma gravação em versão não testada do Luma, o formulário é limpo e o envio de várias imagens continua, em vez de parar na primeira.
- Remover um fundo confere se a cópia guardada abre de verdade, e uma foto que falha não impede a cópia das outras.
- Uma imagem editada e salva com o mesmo nome é lida de novo.
- Imagens soltas com a TV fora do ar esperam a conexão, em vez de se perderem.
- Liberar RAM não oferece nada quando a TV não diz qual app está na tela.
- Séries avisa quando o TVmaze não responde, em vez de ficar em "Buscando data".

## [0.1.0] - 2026-12-23

Primeira versão, só em código-fonte: ainda não há instalador.

### Adicionado
- **Início:** conexão com a TV por PIN, uso de RAM, imagem atual da tela e nome na saudação.
- **Liberar RAM:** fecha os apps que você instalou e estão em segundo plano, com confirmação.
- **Fundos:** adicionar imagens com recorte 16:9, ver o quanto têm de preto puro, remover várias de uma vez e controlar o rodízio.
- **Widgets:** mover, ligar, desligar e editar. Cada um é testado no motor do Luma antes de ser salvo.
- **Datas:** contagem para as datas que você escolher.
- **Séries:** próximos episódios, com dados do TVmaze.
- **Desfazer:** toda mudança guarda antes uma cópia, que pode ser restaurada.
- Aviso diferente para TV fora do ar e para Luma fechado.
