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

## ADR-005: SQLite do sistema

**Context.** Histórico e abas precisam de busca e de gravação segura se o app cair.

**Decision.** `rusqlite` ligado ao SQLite do sistema, que o WebKitGTK já exige.

**Consequences.** Nenhuma biblioteca a mais para instalar. Se o banco não abrir, o Serch funciona sem salvar e avisa no terminal.
