# MoonVault

<p align="center">
  <img src="logos/moonvault-logo.png" alt="MoonVault" width="280">
</p>

MoonVault é um downloader de vídeo e áudio para desktop, escrito em Rust com [GPUI](https://gpui.rs/). O [yt-dlp](https://github.com/yt-dlp/yt-dlp) obtém os arquivos e o [FFmpeg](https://ffmpeg.org/) faz a conversão, a mesclagem e os cortes.

- Vídeo em MP4, WebM, MKV ou MOV e áudio em MP3, M4A, Opus, FLAC ou WAV.
- Análise de links, seleção de qualidade e seleção de itens de uma playlist.
- Fila persistente e histórico pesquisável, com opção para baixar novamente.
- Pasta e nome personalizados, cortes por tempo, legendas, capítulos, miniaturas e descrição.
- Instrument Sans e Fira Code embutidas. Catppuccin Mocha, Rosé Pine Dawn, AMOLED, Nord, Everforest, Tokyo Night e modo Sistema.

## Executar

As versões compiladas ficam nas [Releases do MoonVault](https://github.com/SiirMoon/MoonVault/releases). Extraia todo o pacote antes de executar. No Windows, abra `moonvault.exe`. No Linux, instale o pacote `ffmpeg` da sua distribuição e execute `./moonvault` em uma sessão gráfica com suporte a Vulkan.

Para compilar, instale o Rust estável. No Windows, use o toolchain MSVC, Visual Studio Build Tools com a carga de trabalho **Desenvolvimento para desktop com C++** e um Windows SDK com `fxc.exe`. No Ubuntu 24.04, instale as bibliotecas usadas pelo GPUI.

```sh
sudo apt install build-essential pkg-config libfontconfig1-dev libfreetype6-dev   libwayland-dev libxkbcommon-dev libxkbcommon-x11-dev libx11-xcb-dev   libxcb1-dev libxcb-shape0-dev libxcb-xfixes0-dev libvulkan1
```

```sh
cargo run --locked --release
```

O app procura yt-dlp e FFmpeg em `bin/` ao lado do executável e no `PATH`. Ao executar a partir do checkout, também procura em `bin/` na raiz do projeto. Coloque o `ffprobe` junto do FFmpeg. Para o YouTube, o pacote portátil de Windows inclui QuickJS e o MoonVault também reconhece instalações compatíveis de Deno e Node. Consulte o [guia de runtimes do yt-dlp](https://github.com/yt-dlp/yt-dlp/wiki/EJS) para outras instalações. É possível verificar as ferramentas e atualizar o executável independente do yt-dlp em **Configurações → Ferramentas**.

## Dados e autenticação

No Windows, os dados ficam em `%APPDATA%\moonvault\native.json`. No Linux, ficam em `$XDG_CONFIG_HOME/moonvault/native.json` ou `~/.config/moonvault/native.json`. Na primeira abertura, o app importa as configurações, os itens pendentes e o histórico de `config.json` da versão Electron, se houver. A variável `MOONVAULT_DATA_DIR` permite escolher outro diretório para esses dados.

Para sites que exigem login, selecione um arquivo `cookies.txt` ou um navegador em **Configurações → Autenticação**. O MoonVault delega a leitura dos cookies ao yt-dlp.

A fila usa um download simultâneo por padrão nas instalações novas. Aumente o limite em **Configurações → Downloads** se quiser rodar tarefas em paralelo.

## Licença

[MIT](LICENSE). As fontes são distribuídas sob a [SIL Open Font License](assets/fonts/InstrumentSans-OFL.txt). O campo de texto é adaptado de um exemplo do GPUI sob a [Apache 2.0](assets/GPUI-LICENSE-APACHE).
