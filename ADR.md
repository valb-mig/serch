# Decisões de arquitetura

## ADR-001: Rust, GTK4 e WebKitGTK

**Context.** O navegador precisa ser leve e fácil de customizar por uma pessoa só. O Gecko era o motor preferido, mas não tem API oficial para desktop: usar exigiria manter um fork. A interface do Blood no Linux ainda não mostra o conteúdo de outro motor.

**Decision.** Rust com GTK4 e WebKitGTK 6.0. A página é um widget comum do GTK e a aparência é CSS.

**Consequences.** O motor é atualizado pelo sistema. Não há extensões de navegador, e o WebRTC está desligado no WebKitGTK 2.54.

## ADR-002: Só Linux

**Context.** O protocolo de desktop pede Linux e Windows desde a primeira versão. O WebKitGTK não roda no Windows.

**Decision.** O Serch é só para Linux.

**Consequences.** Os tópicos de Windows do protocolo não se aplicam. O `core` não conhece GTK nem WebKit, para que uma troca de motor não refaça as regras.

## ADR-003: Aba parada sai da memória

**Context.** Com 5 páginas carregadas, o Serch e o Zen gastaram quase o mesmo: cerca de 1,2 GB. O WebKit não é mais leve por página.

**Decision.** Depois de 5 minutos fora de vista, o processo da página é encerrado. O WebKit guarda o histórico da aba, a rolagem e os formulários, e recarrega a página quando ela volta. As regras de quem não pode ser descarregado ficam em `core/src/rest.rs`.

**Consequences.** Um app web que guarda estado só na memória volta do começo. Popup e página que o abriu dividem o mesmo processo, então nenhum dos dois é descarregado.

## ADR-004: Bloqueio de anúncios pelo filtro do WebKit

**Context.** O WebKitGTK não roda extensões, então não há uBlock.

**Decision.** Usar o filtro de conteúdo do próprio WebKit com a EasyList já convertida pela Adblock Plus. A lista é baixada, não vai no repositório.

**Consequences.** O bloqueio acontece no motor, sem script na página, mas cobre menos que o uBlock. Dependemos de quem publica a lista convertida.

**Update.** A lista convertida pela Adblock Plus parou em maio de 2025. O Serch passou a usar as do [ublock-webkit-filters](https://github.com/bnema/ublock-webkit-filters), convertidas todo dia: EasyList e três do uBlock Origin. Elas viram uma lista só, porque no WebKit uma exceção só vale dentro da própria lista. Em 30 de dezembro de 2026 eram 147.059 regras, e o WebKit aceita 150 mil. Se passar disso, o Serch tira as do uBlock, uma por vez. Com 4 páginas abertas, a lista nova gastou de 40 a 70 MB a mais que a antiga.

## ADR-005: SQLite do sistema

**Context.** Histórico e abas precisam de busca e de gravação segura se o app cair.

**Decision.** `rusqlite` ligado ao SQLite do sistema, que o WebKitGTK já exige.

**Consequences.** Nenhuma biblioteca a mais para instalar. Se o banco não abrir, o Serch funciona sem salvar e avisa no terminal.

## ADR-006: A página ocupa a janela, e o resto flutua

**Context.** Uma lateral fixa tira 236 px da página o tempo todo, e metade das vezes ninguém está olhando para ela.

**Decision.** A página vai de borda a borda. A barra de cima veste a cor do primeiro pixel da página, lida da miniatura, ou a `theme-color` enquanto ela carrega. As abas ficam numa lateral que desliza da borda direita. O desenho está no Mocha, ideia `serch`, v2.

**Consequences.** As abas ficam escondidas por padrão. A lateral segue o tom da página, não o do sistema. A borda direita também é da barra de rolagem: só os últimos 4 px abrem a lateral, e nunca com o botão do mouse preso ou sobre a barra de cima, onde ficam os botões da janela.

## ADR-007: Vidro só em área pequena

**Context.** Com uma página rolando em 1600×900, numa Intel UHD 630, a lateral com `backdrop-filter` manteve 61 quadros por segundo e usou 39% da GPU. O mesmo efeito na janela inteira caiu para 29.

**Decision.** Vidro de verdade na lateral e no comando, que ficam abertos por pouco tempo. O fundo do Ctrl+Tab é uma foto da página, desfocada uma vez só ao abrir.

**Consequences.** O fundo do Ctrl+Tab fica parado enquanto ele está aberto. Cada aba guarda uma miniatura de até 760 px de largura na memória.

## ADR-008: Outros programas falam com o Serch pelo terminal

**Context.** O protocolo de desktop pede uma resposta sobre CLI, MCP, API e SDK. Hoje o binário só aceita endereços para abrir. As abas e o histórico só são vistos pela janela.

**Decision.** O Serch terá uma CLI no próprio binário, para listar abas e buscar no histórico. MCP fica de fora por enquanto. API e SDK também, porque nada os chamaria.

**Consequences.** A CLI ainda não existe. Quando for feita, usa as mesmas regras do `core` que a janela, com `--help`, `--json` e erros no stderr.

## ADR-009: Popup é julgado por quem o abriu

**Context.** O WebKit libera qualquer popup aberto durante um clique. Sites de anúncio usam esse clique para abrir outra página, e o endereço muda sempre, então a lista não pega todos.

**Decision.** Link ou formulário acionado pela pessoa abre em aba nova. O que um script abre passa se for do mesmo site ou se parecer login, pelo endereço. O resto é bloqueado, com aviso. O WebKit já barra o script que abre janela sem clique nem tecla, então a abertura sem gesto na página veio do menu do botão direito, e passa. Um clique abre no máximo uma aba. A regra fica em `core/src/popup.rs`.

**Consequences.** Um pagamento que abre em outro site pode ser bloqueado na primeira vez: abrir pelo aviso libera o par de sites até o Serch fechar. Um anúncio que passa antes por um endereço do próprio site ainda abre. O popup que abre vazio aparece por um instante antes de fechar, e o pedido pode chegar ao servidor do anúncio.
