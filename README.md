# MoonVault

<p align="center">
  <img src="logos/moonvault-logo.png" alt="MoonVault" width="280">
</p>

<p align="center">
  <a href="https://github.com/CTRL-Tito/MoonVault/releases/latest/download/MoonVault-Windows-x64-With-Tools.zip"><img src="https://img.shields.io/badge/Baixar_para_Windows-7C3AED?style=for-the-badge" alt="Baixar MoonVault para Windows (64 bits, com ferramentas incluídas)"></a>
  <a href="https://github.com/CTRL-Tito/MoonVault/releases/latest/download/MoonVault-Linux-x64.AppImage"><img src="https://img.shields.io/badge/Baixar_para_Linux-334155?style=for-the-badge" alt="Baixar MoonVault para Linux (AppImage de 64 bits)"></a>
</p>

**Português (Brasil)** · [English](https://github.com/CTRL-Tito/MoonVault/blob/main/README.en.md)

Criei o MoonVault para uso pessoal, sem intenção de lucro, e decidi disponibilizá-lo publicamente no GitHub. É apenas mais uma interface gráfica para o yt-dlp, com o FFmpeg para mesclar faixas, converter formatos e fazer cortes. [CTRL-Tito](https://github.com/CTRL-Tito) · [yt-dlp](https://github.com/yt-dlp/yt-dlp) · [FFmpeg](https://ffmpeg.org/)

A primeira versão usava Electron pela facilidade de desenvolvimento. Depois, seguindo a tendência de criar aplicativos desktop em Rust, decidi reescrever o MoonVault em Rust com GPUI. [GPUI](https://gpui.rs/)

![Tela de downloads do MoonVault](assets/screenshots/moonvault_download_main.png)

## Usar a versão pronta no Windows

Os pacotes para Windows de 64 bits (x64) são portáteis. Na área **Assets** da release, escolha um dos ZIPs abaixo. As duas versões já incluem o aplicativo compilado e dispensam Rust e Visual Studio. [Releases do MoonVault](https://github.com/CTRL-Tito/MoonVault/releases)

### Com ferramentas incluídas

1. Baixe `MoonVault-Windows-x64-With-Tools.zip`.
2. Extraia todo o ZIP para uma pasta. Mantenha a pasta `bin` ao lado de `moonvault.exe`.
3. Abra `moonvault.exe`.

O pacote inclui yt-dlp, FFmpeg, ffprobe e QuickJS. O QuickJS é o runtime JavaScript usado pelo yt-dlp no YouTube. O aplicativo encontra essas ferramentas na pasta `bin`, sem precisar incluí-las no `PATH`.

### Sem ferramentas incluídas

1. Baixe `MoonVault-Windows-x64-App-Only.zip` e extraia todo o conteúdo.
2. Abra `moonvault.exe`. Se faltarem ferramentas, escolha **Baixar e instalar** para adicioná-las à pasta `bin` ao lado do app. Use uma pasta onde você tenha permissão de escrita.
3. Se fechar o aviso, abra-o novamente em **Configurações → Ferramentas → Instalar ferramentas ausentes**.

O instalador usa o GitHub para baixar yt-dlp e Deno, e o Gyan para baixar FFmpeg e ffprobe. Ele instala o que estiver faltando e aproveita o Deno, Node.js ou QuickJS que você já tiver instalado. Você também pode instalar as ferramentas manualmente.

Se você já tem essas ferramentas no `PATH`, pode usar as instalações existentes. Para instalá-las pelo WinGet, execute no PowerShell.

```powershell
winget install --id yt-dlp.yt-dlp -e
winget install --id Gyan.FFmpeg -e
```

Depois, abra um novo PowerShell e confirme as instalações com `yt-dlp --version`, `ffmpeg -version` e `ffprobe -version`.

Para manter as ferramentas na mesma pasta do aplicativo, baixe `yt-dlp.exe` e extraia `ffmpeg.exe` e `ffprobe.exe` da pasta `bin` do ZIP do FFmpeg. Coloque os três executáveis nesta estrutura. [Executável oficial do yt-dlp](https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe) · [FFmpeg para Windows](https://www.gyan.dev/ffmpeg/builds/)

```text
MoonVault/
├── moonvault.exe
└── bin/
    ├── yt-dlp.exe
    ├── ffmpeg.exe
    └── ffprobe.exe
```

Para baixar do YouTube com este pacote, instale também um runtime JavaScript compatível. O yt-dlp recomenda o Deno, que pode ser instalado com `winget install --id DenoLand.Deno -e`. O MoonVault também detecta versões compatíveis do Node.js e do QuickJS (`qjs.exe`). [Guia de JavaScript do yt-dlp para YouTube](https://github.com/yt-dlp/yt-dlp/wiki/EJS) · [Instalação do Deno](https://docs.deno.com/runtime/getting_started/installation/)

## Usar o AppImage no Linux

Baixe `MoonVault-Linux-x64.AppImage` na área **Assets**. O pacote usa as instalações de yt-dlp, FFmpeg e ffprobe disponíveis no seu `PATH`. Para o YouTube, instale também um runtime JavaScript compatível, como Deno. [Releases do MoonVault](https://github.com/CTRL-Tito/MoonVault/releases) · [Guia de JavaScript do yt-dlp](https://github.com/yt-dlp/yt-dlp/wiki/EJS)

```bash
chmod +x MoonVault-Linux-x64.AppImage
./MoonVault-Linux-x64.AppImage
```

Em sistemas sem FUSE, execute com `./MoonVault-Linux-x64.AppImage --appimage-extract-and-run`. [Execução de AppImages sem FUSE](https://docs.appimage.org/user-guide/troubleshooting/fuse.html)

## Fazer um download

1. Na aba **Baixar**, cole um link e escolha **Vídeo** ou **Áudio** e o formato de saída. Use **Ver qualidades** para consultar os formatos oferecidos pelo site ou **Ler playlist** para selecionar itens.
2. Em **Mais opções**, você pode escolher a pasta de destino, personalizar o nome, definir um trecho e incluir legendas, capítulos, miniatura ou descrição conforme a mídia.
3. Clique em **Baixar** ou **Adicionar à fila**. A aba **Fila** mostra o progresso em porcentagem e a velocidade de transferência. No **Histórico**, você pode localizar um download, abrir o arquivo quando disponível ou repetir a tarefa.

O app exporta vídeo em MP4, WebM, MKV ou MOV e áudio em MP3, M4A, Opus, FLAC ou WAV. As notificações de conclusão e falha abrem o histórico ao serem clicadas e podem ser desativadas nas configurações.

Em **Configurações**, você também pode ajustar o limite de downloads simultâneos, verificar as ferramentas, atualizar o executável independente do yt-dlp e escolher temas como Catppuccin Mocha, Rosé Pine Dawn, AMOLED, Nord, Everforest e Tokyo Night.

## Compilar o MoonVault no próprio PC

<details>
<summary>Ver pré-requisitos e comandos para Windows x64</summary>

### 1. Instalar os pré-requisitos

- **Visual Studio Build Tools**. No Visual Studio Installer, selecione **Desenvolvimento para desktop com C++**. Confirme que as ferramentas MSVC x64/x86 e o Windows 11 SDK 10.0.26100 estão selecionados. O GPUI usa o `fxc.exe` desse SDK para compilar os shaders. [Downloads do Visual Studio](https://visualstudio.microsoft.com/downloads/) · [Componentes do Build Tools](https://learn.microsoft.com/en-us/visualstudio/install/workload-component-id-vs-build-tools)
- **Git para Windows** e **Rustup**, que instala o Rust e o Cargo. Use os instaladores oficiais ou execute os comandos abaixo no PowerShell. [Git para Windows](https://git-scm.com/install/windows) · [Rustup](https://rustup.rs/)

```powershell
winget install --id Git.Git -e
winget install --id Rustlang.Rustup -e
```

Abra um novo PowerShell e instale a versão estável do Rust para Windows x64 com MSVC. [Rustup no Windows](https://rust-lang.github.io/rustup/installation/windows.html)

```powershell
rustup toolchain install stable-x86_64-pc-windows-msvc
```

### 2. Baixar o código e compilar

```powershell
git clone https://github.com/CTRL-Tito/MoonVault.git
Set-Location MoonVault
cargo +stable-x86_64-pc-windows-msvc build --locked --release
```

O Cargo baixa as dependências Rust na primeira compilação e gera `target\release\moonvault.exe`. Para compilar e abrir o app em um único comando, rode na raiz do projeto.

```powershell
cargo +stable-x86_64-pc-windows-msvc run --locked --release
```

Se a compilação indicar que `fxc.exe` não foi encontrado, confirme a instalação do SDK. Se o SDK estiver em outro diretório, defina `GPUI_FXC_PATH` com o caminho completo do `fxc.exe` antes de repetir o build.

### 3. Disponibilizar as ferramentas de download

O Cargo compila o aplicativo. Para fazer downloads, instale as ferramentas seguindo a seção [Sem ferramentas incluídas](#sem-ferramentas-incluídas). Você pode deixá-las no `PATH`, em `target\release\bin` ao lado do executável ou na pasta `bin` da raiz do projeto ao iniciar o aplicativo a partir dela.

As tags de release usam `vDD.MM.AAAA` (dia, mês e ano). No `Cargo.toml`, escreva dia e mês sem zero à esquerda porque o Cargo exige SemVer. Por exemplo, `1.2.2027` corresponde à tag `v01.02.2027`. Ao mudar a versão do pacote, rode `cargo update --workspace` para atualizar o lockfile antes de criar a tag.

</details>

## Política de privacidade

Não coleto nem retenho dados pessoais ou estatísticas de uso. O MoonVault não envia telemetria para mim. Não tenho acesso ao que você faz no aplicativo, aos links que insere, aos seus arquivos nem às comunicações entre o seu computador e os serviços acessados pelo software.

As preferências, a fila e o histórico, quando habilitado, são armazenados no seu computador em `%APPDATA%\moonvault\native.json` no Windows. O histórico pode ser desativado nas configurações e apagado na aba **Histórico**. Se ainda houver um `config.json` da versão Electron, o app pode importar esses dados na primeira abertura. A variável `MOONVAULT_DATA_DIR` permite escolher outro diretório.

O yt-dlp se conecta aos sites para consultar e baixar mídia, e o aplicativo busca miniaturas nos servidores de origem quando disponíveis. Se um site exigir login, você pode escolher um arquivo `cookies.txt` ou um navegador em **Configurações → Autenticação**. O yt-dlp lê os cookies para autenticar a requisição. Os serviços externos tratam essas requisições de acordo com as próprias políticas.

Ao abrir no Windows, o MoonVault consulta a API pública do GitHub para verificar se há uma versão mais recente disponível. A consulta não inclui links de mídia, histórico nem dados de autenticação.

Se você autorizar a instalação das ferramentas, o MoonVault se conecta ao GitHub e ao Gyan para baixar os pacotes e suas somas de verificação.

## Responsabilidade pelo conteúdo baixado

Não me responsabilizo pelo conteúdo que cada usuário decide baixar. Não tenho acesso aos arquivos baixados nem meios de bloquear downloads. Cabe a quem usa o MoonVault obter as permissões necessárias e respeitar os direitos autorais, os termos dos serviços e a legislação aplicável.

## Sugerir temas e melhorias

Para solicitar um novo tema, sugerir uma melhoria ou relatar um problema, abra uma issue no GitHub. Para temas, inclua o nome da paleta ou uma referência visual. Para problemas, informe a versão do MoonVault e os passos para reproduzir o erro. [Issues do MoonVault](https://github.com/CTRL-Tito/MoonVault/issues)

## Licença

O MoonVault é distribuído sob a licença MIT. As fontes Instrument Sans e Fira Code usam a SIL Open Font License. O campo de texto foi adaptado de um exemplo do GPUI sob a Apache 2.0. [MIT](LICENSE) · [Instrument Sans](assets/fonts/InstrumentSans-OFL.txt) · [Fira Code](assets/fonts/FiraCode-OFL.txt) · [Apache 2.0](assets/GPUI-LICENSE-APACHE)
