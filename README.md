<h1 align="center">Serch</h1>

<p align="center">Navegador leve para Linux, feito para uso pessoal e para ser fácil de mudar. A página ocupa a janela inteira, as abas aparecem quando você precisa, e o motor é o WebKit.</p>

## O que faz

- A barra de cima veste a cor do site e mostra só o endereço. Quando algo acontece, como um download, som em outra aba ou um servidor local que subiu, ela avisa ali por 3 segundos.
- As abas ficam numa lateral de vidro, que abre ao encostar o mouse na borda direita. No pé dela estão voltar, avançar, recarregar, bloqueio e downloads.
- `Ctrl+Tab` funciona como o Alt+Tab do sistema: um toque volta para a página anterior, e segurar o Ctrl mostra as páginas lado a lado.
- Um comando só para buscar, digitar endereço, trocar de aba, reabrir o que já visitou e abrir servidores locais. `gh dono/repo`, `npm pacote` e `mdn assunto` vão direto ao lugar.
- Mostra os servidores rodando na sua máquina, com o nome do projeto.
- Tira da memória a aba parada há 5 minutos. Ela volta de onde estava ao ser aberta, com o que foi digitado em formulários. Abas com som, câmera, inspetor ou ligadas a um popup ficam.
- Reabre as abas da última vez e só carrega cada uma quando você entra nela.
- Bloqueia anúncios com as listas do uBlock Origin e a EasyList, baixadas na primeira vez e renovadas toda semana. A data da lista aparece ao passar o mouse no botão de bloqueio.
- Um clique abre no máximo uma aba. Popup para outro site é bloqueado, e o aviso no topo abre a página se você quiser. Links comuns e janelas de login passam.
- Guarda histórico, abas e cookies só no seu computador.

## Rodar

Precisa de Rust, GTK 4.20 ou mais novo (testado no 4.24), WebKitGTK 6.0 e do `glib-compile-resources`. No Arch: `sudo pacman -S gtk4 webkitgtk-6.0 glib2`.

```sh
just dev
just dev https://github.com
```

| Atalho | Faz |
|---|---|
| `Ctrl+T` / `Ctrl+W` | abre / fecha aba |
| `Ctrl+L` | busca ou endereço na aba atual |
| `Ctrl+H` | histórico (`Shift+Delete` apaga o item) |
| `Ctrl+J` | downloads |
| `Ctrl+Shift+B` | liga ou desliga o bloqueio de anúncios e popups |
| `Ctrl+Tab` | página anterior; com o Ctrl preso, escolhe entre as abertas |
| `Ctrl+Shift+S` | mostra ou esconde a lateral |
| `Alt+←` / `Alt+→` | volta / avança |
| `Ctrl+R` ou `F5` | recarrega |
| `F12` | abre o inspetor |
| `Ctrl+clique` ou botão do meio | abre o link em outra aba |

## Onde mudar

- Aparência: `crates/app/src/style.css`
- Atalhos: `KEYS` em `crates/app/src/main.rs`
- Buscador, `gh`, `npm` e `mdn`: `crates/core/src/address.rs`
- Tempo até descarregar uma aba: `SERCH_IDLE`, em segundos, como em `SERCH_IDLE=60 just dev`
- Listas de anúncios: `LISTS` e `NAMES` em `crates/app/src/shield.rs`
- O que conta como popup indesejado: `crates/core/src/popup.rs`

## Desenvolvimento

```sh
just check
just test
just build
```

## Arquitetura

A janela é um processo só. O WebKit roda as páginas em processos separados e isolados, e a rede em outro.

```mermaid
flowchart LR
  window[Janela<br/>GTK4] -->|IPC| page[Páginas<br/>WebKitWebProcess]
  window -->|IPC| net[Rede<br/>WebKitNetworkProcess]
  page -->|IPC| net
  net -->|HTTP| web[Sites]
  net -->|SQL| cookies[(Cookies<br/>SQLite)]
  window -->|SQL| base[(Histórico e abas<br/>SQLite)]
  window -->|HTTP| ads[Listas de anúncios]
  window -->|leitura| proc[Servidores locais<br/>/proc]
```

## Docs

- [Decisões de arquitetura](ADR.md)

## Licença

[MIT](LICENSE). As listas de anúncios são baixadas pelo app e não fazem parte deste repositório. A [EasyList](https://easylist.to/pages/licence.html) e as do [uBlock Origin](https://github.com/uBlockOrigin/uAssets) têm licença própria. A fonte Schibsted Grotesk tem licença OFL, em `assets/fonts/`, e os ícones são do [Lucide](https://lucide.dev), com licença ISC, em `assets/icons/`.
