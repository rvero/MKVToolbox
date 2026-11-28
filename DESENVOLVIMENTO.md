# Desenvolvimento

## Criar uma versão para download

O fluxo **Compilar distribuições** no GitHub Actions pode ser executado manualmente para produzir arquivos de teste. Para publicar uma versão, ajuste `version` em `Cargo.toml`, atualize `Cargo.lock`, teste as duas plataformas e envie uma etiqueta correspondente, por exemplo `v0.1.0`. Quando as duas compilações terminarem, o fluxo publica os arquivos na página Releases. O processo interrompe a compilação se algum dos downloads fixados não corresponder ao SHA-256 esperado.

## Estrutura

- `src/`, `assets/` e `Cargo.toml`: código, recursos e manifesto Rust.
- `themes/`: temas editáveis. `nome` é o nome exibido e `color` define a amostra; as demais chaves são cores RGB no formato `#RRGGBB`.
- `PLANEJAMENTO.md` e `REVISAO-UX-UI.md`: planejamento e revisão da interface.

Na estrutura local do projeto, a pasta irmã `Test/` contém ferramentas, compilação, executável e amostras que não devem ser publicadas no repositório. A pasta `Icone/` não faz parte desta reorganização.

## Desenvolvimento no Windows

É necessário um toolchain Rust com alvo MSVC, as ferramentas de compilação do Visual Studio, MKVToolNix e uma biblioteca libmpv compatível. Com as ferramentas locais da pasta `Test`, execute `Test/compilar.ps1` a partir da raiz. A aplicação de teste ficará em `Test/aplicativo/` e carregará os temas de `Code/themes/`.

Os testes de integração atuais dependem de MKVToolNix instalado e das amostras locais em `Test/amostras/`. O episódio de teste não faz parte do código e não deve ser enviado ao GitHub.

## AppImage para Linux

O AppImage anterior foi testado pelo usuário no Arch Linux. A nova funcionalidade de atualização ainda precisa ser testada em Linux. Para compilar no Arch Linux x86_64, instale as ferramentas de desenvolvimento e de mídia:

```bash
sudo pacman -S --needed base-devel rust mkvtoolnix-cli mpv fontconfig
```

Obtenha o linuxdeploy para x86_64 na [página oficial de releases](https://github.com/linuxdeploy/linuxdeploy/releases) e disponibilize-o no `PATH`, ou informe seu caminho na variável `LINUXDEPLOY`. Na pasta copiada `Code`, execute:

```bash
LINUXDEPLOY=/caminho/para/linuxdeploy-x86_64.AppImage bash linux/build-appimage.sh
```

O script tentará criar `target/appimage/MKVToolbox-x86_64.AppImage` contendo o executável, libmpv e as ferramentas necessárias. Para testar, conceda permissão de execução e abra o arquivo gerado. Dependendo do runtime, o linuxdeploy e o AppImage podem precisar de FUSE. Temas editáveis ficam em `~/.config/MKVToolbox/themes/` e as preferências em `~/.config/MKVToolbox/`.

A compatibilidade em outras distribuições e ambientes gráficos ainda precisa ser validada. As janelas de preferências e informações ainda precisam de implementação modal nativa no Linux.

## Antes de publicar

A licença do código próprio ainda não foi escolhida. Revise também as licenças e a origem dos dados de idiomas, ícones e dependências antes de publicar ou redistribuir o projeto. Consulte `assets/LICENCA-CLDR.txt` e o planejamento. Não publique os binários, arquivos pessoais ou amostras de vídeo da pasta `Test`.
