<h1 align="center">Serch</h1>

<p align="center">Navegador leve para Linux, feito para uso pessoal e para ser fácil de mudar. Abas na lateral, visual em CSS e motor WebKit.</p>

## O que faz

- Um comando só para buscar, digitar endereço, trocar de aba, reabrir o que já visitou e abrir servidores locais. `gh dono/repo`, `npm pacote` e `mdn assunto` vão direto ao lugar.
- Mostra os servidores rodando na sua máquina, com o nome da pasta do projeto.
- Tira da memória a aba parada há 5 minutos. Ela volta de onde estava ao ser aberta, com o que foi digitado em formulários. Abas com som, câmera, inspetor ou ligadas a um popup ficam.
- Reabre as abas da última vez e só carrega cada uma quando você entra nela.
- Bloqueia anúncios com a lista EasyList, baixada na primeira vez e renovada toda semana.
- Guarda histórico, abas e cookies só no seu computador.

## Rodar

Precisa de Rust, GTK 4.20 ou mais novo e WebKitGTK 6.0. No Arch: `sudo pacman -S gtk4 webkitgtk-6.0`.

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
| `Ctrl+Shift+B` | liga ou desliga o bloqueio de anúncios |
| `Ctrl+Tab` / `Ctrl+Shift+Tab` | próxima aba / aba anterior |
| `Alt+←` / `Alt+→` | volta / avança |
| `Ctrl+R` ou `F5` | recarrega |
| `F12` | abre o inspetor |
| `Ctrl+clique` ou botão do meio | abre o link em outra aba |

## Onde mudar

- Aparência: `crates/app/src/style.css`
- Atalhos: `KEYS` em `crates/app/src/main.rs`
- Buscador, `gh`, `npm` e `mdn`: `crates/core/src/address.rs`
- Tempo até descarregar uma aba: `SERCH_IDLE`, em segundos, como em `SERCH_IDLE=60 just dev`
- Lista de anúncios: `LIST` em `crates/app/src/shield.rs`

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
  window -->|HTTP| ads[EasyList]
  window -->|leitura| proc[Servidores locais<br/>/proc]
```

## Docs

- [Decisões de arquitetura](ADR.md)

## Licença

[MIT](LICENSE). A EasyList é baixada pelo app, não faz parte deste repositório e tem [licença própria](https://easylist.to/pages/licence.html).
