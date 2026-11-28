# MKVToolbox

Aplicativo de desktop em Rust para trabalhar com arquivos Matroska. O projeto ainda está em desenvolvimento.

## Estrutura

- `src/`, `assets/` e `Cargo.toml`: código, recursos e manifesto Rust.
- `themes/`: temas editáveis. `nome` é o nome exibido e `color` define a amostra; as demais chaves são cores RGB no formato `#RRGGBB`.
- `PLANEJAMENTO.md` e `REVISAO-UX-UI.md`: planejamento e revisão da interface.

Na estrutura local do projeto, a pasta irmã `Test/` contém ferramentas, compilação, executável e amostras que não devem ser publicadas no repositório. A pasta `Icone/` não faz parte desta reorganização.

## Extração e multiplexação

Em **Arquivo → Extrair**, escolha o nome e o local de uma nova pasta. Os arquivos extraídos serão organizados nela por tipo. Para extrair apenas uma faixa, fonte ou capítulos, use o menu de contexto do item e escolha o nome do arquivo. Em **Arquivo → Multiplexar**, escolha o nome e o local do MKV resultante. O aplicativo não substitui arquivos existentes.

## Editor de cabeçalho

Em **Arquivo → Editar cabeçalho**, abra um MKV ou use o arquivo da aba ativa. A primeira versão edita o título, o nome e o idioma das faixas, além dos sinalizadores disponíveis na janela. A saída é uma cópia produzida com `mkvpropedit`; os arquivos de origem e as demais edições pendentes da aba não são alterados. Propriedades avançadas do Header Editor ainda não estão completas.

## Desenvolvimento no Windows

É necessário um toolchain Rust com alvo MSVC, as ferramentas de compilação do Visual Studio, MKVToolNix e uma biblioteca libmpv compatível. Com as ferramentas locais da pasta `Test`, execute `Test/compilar.ps1` a partir da raiz. A aplicação de teste ficará em `Test/aplicativo/` e carregará os temas de `Code/themes/`.

Os testes de integração atuais dependem de MKVToolNix instalado e das amostras locais em `Test/amostras/`. O episódio de teste não faz parte do código e não deve ser enviado ao GitHub.

## AppImage para Linux (experimental)

A adaptação para Linux e o empacotamento ainda precisam de teste em uma instalação Linux real. No Arch Linux x86_64, copie a pasta `Code` para o computador Linux e instale as ferramentas de desenvolvimento e de mídia:

```bash
sudo pacman -S --needed base-devel rust mkvtoolnix-cli mpv fontconfig
```

Obtenha o linuxdeploy para x86_64 na [página oficial de releases](https://github.com/linuxdeploy/linuxdeploy/releases) e disponibilize-o no `PATH`, ou informe seu caminho na variável `LINUXDEPLOY`. Na pasta copiada `Code`, execute:

```bash
LINUXDEPLOY=/caminho/para/linuxdeploy-x86_64.AppImage bash linux/build-appimage.sh
```

O script tentará criar `target/appimage/MKVToolbox-x86_64.AppImage` contendo o executável, libmpv e as ferramentas necessárias. Para testar, conceda permissão de execução e abra o arquivo gerado. Dependendo do runtime, o linuxdeploy e o AppImage podem precisar de FUSE. Temas editáveis ficam em `~/.config/MKVToolbox/themes/` e as preferências em `~/.config/MKVToolbox/`.

Até a validação nativa, não há garantia de funcionamento da prévia, seleção de arquivos, legendas ou empacotamento em diferentes ambientes gráficos. As janelas de preferências e informações ainda precisam de implementação modal nativa no Linux.

## Antes de publicar

A licença do código próprio ainda não foi escolhida. Revise também as licenças e a origem dos dados de idiomas, ícones e dependências antes de publicar ou redistribuir o projeto. Consulte `assets/LICENCA-CLDR.txt` e o planejamento. Não publique os binários, arquivos pessoais ou amostras de vídeo da pasta `Test`.
