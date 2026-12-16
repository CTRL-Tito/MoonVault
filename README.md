# MoonVault

<p align="center">
  <img src="logos/moonvault-logo.png" alt="MoonVault" width="280">
</p>

O [MoonVault](https://github.com/CTRL-Tito/MoonVault) é um downloader de vídeo e áudio para desktop de [CTRL-Tito](https://github.com/CTRL-Tito), escrito em Rust com [GPUI](https://gpui.rs/). O [yt-dlp](https://github.com/yt-dlp/yt-dlp) obtém os arquivos e o [FFmpeg](https://ffmpeg.org/) faz a conversão, a mesclagem e os cortes.

- Vídeo em MP4, WebM, MKV ou MOV e áudio em MP3, M4A, Opus, FLAC ou WAV.
- Análise de links, seleção de qualidade e seleção de itens de uma playlist.
- Fila persistente e histórico pesquisável, com opção para baixar novamente.
- Velocidade e porcentagem de transferência. As notificações de conclusão e falha abrem o histórico quando clicadas e podem ser desativadas nas configurações.
- Pasta e nome personalizados, cortes por tempo, legendas, capítulos, miniaturas e descrição.
- Instrument Sans e Fira Code embutidas. Catppuccin Mocha, Rosé Pine Dawn, AMOLED, Nord, Everforest, Tokyo Night e modo Sistema.

## Executar

O GitHub Actions gera dois pacotes portáteis para Windows x64. Extraia o ZIP escolhido e abra `moonvault.exe`. [Releases do MoonVault](https://github.com/CTRL-Tito/MoonVault/releases)

- **Com ferramentas** inclui yt-dlp, FFmpeg, ffprobe e QuickJS.
- **Sem ferramentas** usa as ferramentas que você instalar em `bin/` ao lado do executável ou disponibilizar no `PATH`.

Para compilar no Windows, instale o Rust estável com o toolchain MSVC, Visual Studio Build Tools com a carga de trabalho **Desenvolvimento para desktop com C++** e um Windows SDK com `fxc.exe`.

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
