<p align="center">
  <img src="assets/optiscaler.png" width="112" alt="Ícone do OptiScaler">
</p>

<h1 align="center">OptiScaler</h1>

<p align="center">
  Gerenciador nativo do OptiScaler para Windows 11: encontra seus jogos, baixa os componentes oficiais e instala, atualiza ou remove upscalers e geração de quadros na pasta de cada jogo, com backup dos arquivos originais.
</p>

<p align="center">
  <img alt="Rust 2021" src="https://img.shields.io/badge/Rust-2021-DEA584?style=flat-square">
  <img alt="Windows 11 x64" src="https://img.shields.io/badge/Windows%2011-x64-0078D4?style=flat-square">
  <img alt="egui 0.36.2" src="https://img.shields.io/badge/egui-0.36.2-FF6B2B?style=flat-square">
  <img alt="Licença GPL-3.0-or-later" src="https://img.shields.io/badge/licen%C3%A7a-GPL--3.0--or--later-3DA639?style=flat-square">
  <a href="https://github.com/w32x"><img alt="GitHub w32x" src="https://img.shields.io/badge/GitHub-w32x-181717?style=flat-square&logo=github&logoColor=white"></a>
</p>

## O que é

OptiScaler Client reúne num só lugar o trabalho de instalar o [OptiScaler](https://github.com/optiscaler/OptiScaler) e seus componentes acessórios. O scanner procura jogos instalados em Steam, Epic, GOG, EA, Ubisoft, Battle.net, Heroic, Xbox e Lutris, além de pastas personalizadas, e você também pode adicionar um jogo manualmente pelo executável. O app consulta os lançamentos no GitHub, baixa e extrai os pacotes (ZIP e 7z), guarda um cache local e instala na pasta do jogo trocando as DLLs com backup do que existia antes.

A interface (Rust e egui 0.36.2) segue o padrão carvão e âmbar: trilho de 184 px com Jogos e Configurações, lista de jogos com capa, painel de detalhe e selos de versão alinhados ao nome do componente. Ícone Lucide embutido, acrílico do DWM e MSAA 4x.

## Funcionalidades

- **Descoberta de jogos**: Steam, Epic, GOG, EA, Ubisoft, Battle.net, Heroic, Xbox, Lutris, pastas personalizadas e adição manual; lista de exclusões configurável.
- **Componentes** (versões e download pelo GitHub oficial):

  | Componente | Repositório |
  | --- | --- |
  | OptiScaler | `optiscaler/OptiScaler` |
  | Fakenvapi | `optiscaler/fakenvapi` |
  | DLSSG to FSR3 | `Nukem9/dlssg-to-fsr3` |
  | FSR 4 | `Optiscaler-Client/OptiScaler-Extras` |
  | OptiPatcher | `optiscaler/OptiPatcher` |
  | DLSS Enabler | `Optiscaler-Client/OptiScaler-DlssEnabler` |

- **Instalação com backup**: copia as DLLs de suporte listadas em `support_files.txt` e o `OptiScaler.ini` modelo; arquivos do jogo que serão substituídos vão para um backup antes. `Remover OptiScaler` e `Remover OptiPatcher` restauram os originais. `Remover jogo` apaga só a entrada da lista.
- **OptiPatcher separado**: instala e remove o patcher de forma independente do OptiScaler.
- **Capas e perfis**: capa guardada em `%LOCALAPPDATA%\OptiScaler\covers` com o nome do executável (reaproveitada ao adicionar o mesmo jogo de novo); perfis em `%LOCALAPPDATA%\OptiScaler\profiles`.
- **Persistência**: `games.json`, `config.json`, `profiles/`, `covers/` e cache de downloads em `%LOCALAPPDATA%\OptiScaler`.

## Como usar

1. Inicie o `OptiScaler.exe`. O manifesto é `asInvoker`: o app roda com a permissão do usuário. Se a pasta do jogo estiver em um local protegido (por exemplo, dentro de `Program Files`), abra o OptiScaler como administrador para conseguir gravar nela.
2. **Jogos**: o scanner lista o que já está instalado nas plataformas detectadas. Use `Adicionar jogo` para apontar um executável ou pasta fora das plataformas.
3. Selecione o jogo no painel esquerdo. Em **Configurações**, confira a lista de componentes, as versões disponíveis e o que já está `Aplicado`. O download precisa de rede para consultar os releases no GitHub.
4. No detalhe do jogo, use `Instalar OptiScaler` (e `Instalar OptiPatcher` se o jogo pedir). Depois ajuste o `OptiScaler.ini` na pasta do jogo (DirectX 11, DirectX 12 ou Vulkan, upscaler e frame generation) conforme o título.
5. Para desfazer, clique em `Remover OptiScaler` / `Remover OptiPatcher`: os arquivos originais guardados no backup voltam para o lugar.

## Como compilar

Pré-requisitos: Windows 11 x64, Rust com alvo MSVC e Visual Studio Build Tools (workload C++).

```powershell
cargo build --release
cargo test --release
```

Executável em `target\release\OptiScaler.exe`. O `build.rs` embute o manifesto (`comctl32` v6, DPI por monitor, `asInvoker`) e o ícone `assets/icon.ico`, usado também na janela.

## Estrutura

```text
OptiScaler/
├─ assets/
│  ├─ icons/            ícones SVG (check, chevron-left, folder, games, play, plus, settings, steam)
│  ├─ OptiScaler.ini    INI modelo copiado na instalação
│  ├─ optiscaler.png    ícone deste README
│  └─ icon.ico          ícone do exe e da janela
├─ src/
│  ├─ app.rs            trilho (Jogos, Configurações), lista, detalhe e ajustes
│  ├─ scanner.rs        descoberta de jogos e plataformas
│  ├─ network.rs        consulta de releases e download dos componentes
│  ├─ install.rs        instalação, backup, remoção e restauração
│  ├─ store.rs          persistência em %LOCALAPPDATA%\OptiScaler
│  ├─ model.rs          Game, Platform, ComponentKind, AppConfig, Profile
│  ├─ componentes.rs    botões, selos, centro visual
│  ├─ backdrop.rs       acrílico do DWM
│  ├─ icones.rs, tema.rs
│  ├─ lib.rs
│  └─ main.rs           arranque, ícone da janela, MSAA 4x
├─ build.rs             manifesto e ícone do executável
└─ Cargo.toml
```

<p align="center">Feito por <a href="https://github.com/w32x">@w32x</a></p>
