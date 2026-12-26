<p align="center">
  <img src="assets/optiscaler-256.png" width="112" alt="Ícone do OptiScaler: grade de quatro quadrados laranja em quadrado escuro">
</p>

<h1 align="center">OptiScaler</h1>

<p align="center">
  Instala, atualiza e remove o OptiScaler nos seus jogos: encontra as instalações, baixa os componentes oficiais do GitHub e guarda backup das DLLs originais.
</p>

<p align="center">
  <img alt="Rust 2021" src="https://img.shields.io/badge/Rust-2021-DEA584?style=flat-square&logo=rust&logoColor=white">
  <img alt="Windows 11 x64" src="https://img.shields.io/badge/Windows%2011-x64-0078D4?style=flat-square&logo=windows11&logoColor=white">
  <img alt="egui 0.36.2" src="https://img.shields.io/badge/egui-0.36.2-FF6B2B?style=flat-square">
  <img alt="Licença GPL-3.0-or-later" src="https://img.shields.io/badge/licen%C3%A7a-GPL--3.0--or--later-3DA639?style=flat-square">
  <a href="https://github.com/w32x/OptiScaler"><img alt="GitHub w32x" src="https://img.shields.io/badge/GitHub-w32x-181717?style=flat-square&logo=github&logoColor=white"></a>
  <a href="https://github.com/w32x/OptiScaler/stargazers"><img alt="Estrelas no GitHub" src="https://img.shields.io/github/stars/w32x/OptiScaler?style=flat-square&label=estrelas&color=FF6B2B&logo=github&logoColor=white"></a>
</p>

## O que é

OptiScaler Client é o instalador nativo do [OptiScaler](https://github.com/optiscaler/OptiScaler) e dos componentes que ele usa. O scanner procura jogos instalados em Steam, Epic, GOG, EA, Ubisoft, Battle.net, Heroic, Xbox e Lutris, além de pastas personalizadas, e você também pode adicionar um jogo pelo executável. O app consulta os releases no GitHub, baixa e extrai os pacotes (ZIP e 7z), guarda um cache local e instala na pasta do jogo trocando as DLLs com backup do que existia antes.

Feito em Rust com egui 0.36.2 para Windows 11 x64. O manifesto é `asInvoker`: para gravar em pastas protegidas (por exemplo, dentro de `Program Files`), abra o app como administrador.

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

- **Instalação com backup**: os arquivos do jogo que serão substituídos vão para `%LOCALAPPDATA%\OptiScaler\backups\<id do jogo>\<carimbo>` antes de qualquer cópia. As DLLs de suporte são copiadas junto e os nomes ficam em `support_files.txt`, dentro desse backup. `Remover OptiScaler` e `Remover OptiPatcher` restauram os originais; `Remover jogo` tira o jogo da biblioteca e apaga backups e capas recortadas dele, sem mexer nas DLLs instaladas.
- **OptiPatcher separado**: instala e remove o patcher de forma independente do OptiScaler.
- **Capas e perfis**: a capa fica em `%LOCALAPPDATA%\OptiScaler\covers` com o nome do executável, então adicionar o mesmo jogo de novo reaproveita a imagem. Perfis em `%LOCALAPPDATA%\OptiScaler\profiles`.
- **Dados**: tudo fica em `%LOCALAPPDATA%\OptiScaler`: `games.json`, `config.json`, `profiles/`, `covers/`, `cache/` (pacotes baixados) e `backups/`.

## Como usar

1. Inicie o `OptiScaler.exe`.
2. **Jogos**: o scanner lista o que já está instalado nas plataformas detectadas. Use `Adicionar jogo` para apontar um executável ou pasta fora das plataformas.
3. Selecione o jogo na lista. Em **Configurações**, confira os componentes, as versões disponíveis e o que já está `Aplicado`. O download precisa de rede para consultar os releases no GitHub.
4. No detalhe do jogo, use `Instalar OptiScaler` (e `Instalar OptiPatcher` se o jogo pedir). Depois ajuste o `OptiScaler.ini` na pasta do jogo (DirectX 11, DirectX 12 ou Vulkan, upscaler e frame generation) conforme o título.
5. Para desfazer, clique em `Remover OptiScaler` / `Remover OptiPatcher`: os arquivos originais voltam para o lugar.

## Como compilar

Pré-requisitos: Windows 11 x64, Rust com alvo MSVC e Visual Studio Build Tools (workload C++).

```powershell
cargo build --release
cargo test --release
```

Executável em `target\release\OptiScaler.exe`. O `build.rs` embute o manifesto (`comctl32` v6, DPI por monitor, `asInvoker`) e o ícone `assets/icon.ico`.

## Estrutura

```text
OptiScaler/
├─ assets/
│  ├─ icons/            ícones das telas
│  ├─ OptiScaler.ini    INI modelo copiado na instalação
│  ├─ optiscaler-256.png    imagem deste README
│  └─ icon.ico          ícone do exe
├─ src/
│  ├─ app.rs            telas, lista de jogos e detalhe
│  ├─ scanner.rs        descoberta de jogos e plataformas
│  ├─ network.rs        releases e download dos componentes
│  ├─ install.rs        instalação, backup, remoção e restauração
│  ├─ store.rs          dados em %LOCALAPPDATA%\OptiScaler
│  ├─ model.rs          Game, Platform, ComponentKind, AppConfig, Profile
│  ├─ componentes.rs    controles da interface
│  ├─ backdrop.rs, icones.rs, tema.rs   interface (egui)
│  ├─ lib.rs
│  └─ main.rs
├─ build.rs             manifesto e ícone do executável
└─ Cargo.toml
```

## English

OptiScaler Client is a native Windows 11 manager for OptiScaler in Rust and egui: it finds installed games (Steam, Epic, GOG, EA, Ubisoft, Battle.net, Heroic, Xbox and Lutris), downloads official OptiScaler releases and its components (Fakenvapi, DLSSG to FSR3, FSR 4, OptiPatcher, DLSS Enabler), installs, updates or removes them and keeps a backup of the original DLLs before touching any file. No Electron and no web runtime. See the Portuguese sections above for the full details.

<p align="center">Feito por <a href="https://github.com/w32x">@w32x</a> · outros apps: <a href="https://github.com/w32x/ThermalStrike">ThermalStrike</a> · <a href="https://github.com/w32x/ByteClean">ByteClean</a> · <a href="https://github.com/w32x/OptiScaler">OptiScaler</a> · <a href="https://github.com/w32x/WinBoot">WinBoot</a> · <a href="https://w32x.github.io/">site</a></p>

<p align="center">Se este app te poupou tempo, deixa uma estrela no repositório: <a href="https://github.com/w32x/OptiScaler/stargazers">github.com/w32x/OptiScaler</a>.</p>
