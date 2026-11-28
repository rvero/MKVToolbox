# MKVToolbox

O MKVToolbox é um aplicativo de desktop para trabalhar com arquivos Matroska, como vídeos MKV. Ele reúne ferramentas para visualizar, extrair e organizar faixas de vídeo, áudio e legendas, além de editar capítulos e criar novos arquivos por multiplexação.

O aplicativo permite abrir vários arquivos em abas e visualizar o vídeo com o player integrado. O projeto ainda está em desenvolvimento.

## Funcionalidades

- **Extrair conteúdo:** extraia todas as faixas, capítulos e fontes de um arquivo ou escolha um item individualmente.
- **Multiplexar:** reúna as faixas e os capítulos selecionados em um novo arquivo Matroska, escolhendo o nome e o local de destino.
- **Editar faixas:** altere propriedades como nome, idioma e sinalizadores das faixas de vídeo, áudio e legendas.
- **Adicionar e excluir faixas:** adicione arquivos ao projeto ou remova os itens que não deseja incluir no resultado. A remoção pode ser desfeita com `Ctrl+Z`.
- **Editar capítulos:** crie e organize capítulos, altere nomes, idiomas e tempos ou importe e exporte capítulos em XML.
- **Editar cabeçalho:** altere informações do arquivo e das faixas em uma cópia do MKV.
- **Visualizar vídeos:** assista à prévia com o player integrado, navegue pela linha do tempo e alterne as faixas de áudio e legendas disponíveis.
- **Trabalhar em abas:** abra vários arquivos ao mesmo tempo e alterne entre eles na área de trabalho.
- **Visualizar fontes:** veja as fontes anexadas ao arquivo e uma prévia ao passar o mouse sobre seus nomes.
- **Personalizar a interface:** escolha entre os temas disponíveis e altere a fonte dos textos nas preferências.

## Como baixar

Acesse a [página de versões do MKVToolbox](https://github.com/rvero/MKVToolbox/releases/latest) e baixe o arquivo correspondente ao seu sistema:

### Windows

Baixe `MKVToolbox-Windows-x86_64-Setup.exe`, abra o instalador e siga as instruções na tela.

### Linux

Baixe `MKVToolbox-x86_64.AppImage`. No terminal, entre na pasta onde o arquivo foi salvo e execute:

```bash
chmod +x MKVToolbox-x86_64.AppImage
./MKVToolbox-x86_64.AppImage
```

As versões disponibilizadas são para computadores com arquitetura x86_64. Dependendo do sistema, o AppImage pode precisar do FUSE.

### Atualizações

O aplicativo consulta a última versão estável ao iniciar e pede confirmação antes de baixar uma atualização. Também é possível usar **Ajuda → Verificar atualizações**. O arquivo baixado é conferido com o tamanho e SHA-256 informados pela Release; no Linux o AppImage é substituído e entra em uso ao reiniciar. No Windows, o instalador é aberto após o download e o aplicativo é fechado. Conclua as edições pendentes antes de abrir o instalador. É necessário poder gravar na pasta onde o AppImage está localizado.

A verificação automática funciona no AppImage e no aplicativo instalado no Windows. Compilações de desenvolvimento não se atualizam dessa forma. Se não houver conexão, o aplicativo continua funcionando normalmente. O primeiro uso desse recurso exige instalar ou baixar uma versão que já o contenha.

## Tecnologias utilizadas

- [Rust](https://www.rust-lang.org/): linguagem de programação do aplicativo.
- [egui e eframe](https://github.com/emilk/egui): interface gráfica e janela do aplicativo.
- [MKVToolNix](https://mkvtoolnix.download/): ferramentas para identificar, extrair, multiplexar e editar arquivos Matroska.
- [mpv / libmpv](https://mpv.io/): reprodução e prévia dos vídeos.
- [Lucide](https://lucide.dev/): ícones da interface.
- [Inno Setup](https://jrsoftware.org/isinfo.php) e [linuxdeploy](https://github.com/linuxdeploy/linuxdeploy): criação do instalador para Windows e do AppImage para Linux.
- [GitHub Actions](https://github.com/features/actions): compilação e publicação das versões.

## Extração e multiplexação

Em **Arquivo → Extrair**, escolha o nome e o local de uma nova pasta. Os arquivos extraídos serão organizados nela por tipo. Para extrair apenas uma faixa, fonte ou capítulos, use o menu de contexto do item e escolha o nome do arquivo. Em **Arquivo → Multiplexar**, escolha o nome e o local do MKV resultante. O aplicativo não substitui arquivos existentes.

## Editor de cabeçalho

Em **Arquivo → Editar cabeçalho**, abra um MKV ou use o arquivo da aba ativa. A primeira versão edita o título, o nome e o idioma das faixas, além dos sinalizadores disponíveis na janela. A saída é uma cópia produzida com `mkvpropedit`; os arquivos de origem e as demais edições pendentes da aba não são alterados. Propriedades avançadas do Header Editor ainda não estão completas.

## Desenvolvimento

As instruções para compilar, testar e publicar o projeto estão em [DESENVOLVIMENTO.md](DESENVOLVIMENTO.md).
