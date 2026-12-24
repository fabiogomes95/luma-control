# Design do Luma Control

Ferramenta de controle: escura, densa e discreta. Parece um painel de ajustes do sistema, não um dashboard. Quem chama atenção é a imagem da TV, não a interface.

Os valores vivem em `src/styles/tokens.css`. Este arquivo explica quando usar cada um.

## Cores

Só tema escuro.

| Papel | Token | HEX | Uso |
| --- | --- | --- | --- |
| Fundo (60%) | `--bg` | `#111315` | Janela e interior dos campos |
| Superfície (30%) | `--surface` | `#181b1e` | Menu lateral, moldura da tela da TV e miniaturas |
| | `--surface-raised` | `#212529` | Botões, item ativo do menu, janelas e blocos de widget |
| Linhas | `--line` | `#2c3136` | Divisórias e bordas comuns |
| | `--line-strong` | `#6b737c` | Borda de campo e de janela, borda sob o mouse, scrollbar |
| Texto | `--text` | `#e8eaed` | Conteúdo |
| | `--text-muted` | `#a3abb3` | Rótulos, metadados, placeholder |
| Acento (10%) | `--accent` | `#e2a33c` | Botão principal, item ativo, seleção e foco |
| | `--accent-hover` | `#edb556` | Botão principal sob o mouse |
| | `--on-accent` | `#17120a` | Texto sobre o acento |
| Estado | `--ok` | `#7fc79a` | Só o ponto de `TV conectada` |
| | `--warning` | `#e8b04f` | Avisos e `Luma fechado` / `Falta parear` |
| | `--danger` | `#f08a80` | Mensagem de erro |

- `TV fora do ar` é estado normal: ponto neutro, sem cor de alerta.
- O acento e o alerta são âmbares parecidos. Por isso, aviso sempre leva ícone e texto; nunca só a cor.
- A barra de RAM é neutra (`--text-muted`): mostra um dado, não um problema.

## Tipografia

- Inter, com Noto Sans e a fonte do sistema como reserva.
- 14 px no corpo, 18 px no título da tela, 13 px no título de bloco e 26 px no número da RAM. Pesos 400, 500 e 600.
- Classe `.num` (`tabular-nums`) em RAM, porcentagens, intervalos, datas e status.

## Medidas

- Menu lateral de 184 px. Início e Widgets têm uma coluna auxiliar de 272 px; telas de lista vão até 768 px (`.narrow`).
- Botão de 32 px, campo de 34 px, linha de lista de 42 px. Raio de 6 px em tudo.
- Separar por espaço, peso e linha fina. Sem card dentro de card, sombra ou animação de enfeite.

## Componentes

- Ícone só pelo `Icon`: `lucide-react`, 16 px, traço 1,75.
- Uma ação principal por tela (`.button.primary`); as de linha usam `.button.quiet`.
- `Notice` para aviso na tela; `Confirm` só onde o `CLAUDE.md` pede confirmação, como reiniciar a TV ou remover algo.
- Imagem antiga da TV fica esmaecida (`.stale`), nunca some.

## Estados

Toda tela trata carregando, vazio, TV fora do ar e erro sem o layout pular: linhas de resultado e de erro têm altura reservada.
