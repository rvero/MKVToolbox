<div align="center">

# MKVToolbox

**Visualize, extraia, edite e multiplexe arquivos Matroska, com prévia de vídeo integrada.**

[![Última versão](https://img.shields.io/github/v/release/rvero/MKVToolbox?style=classic)](https://github.com/rvero/MKVToolbox/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/rvero/MKVToolbox/total?style=classic)](https://github.com/rvero/MKVToolbox/releases)
[![Plataformas](https://img.shields.io/badge/plataformas-Windows%20%7C%20Linux-blue?style=classic)](#como-baixar)
[![Feito com Rust](https://img.shields.io/badge/feito%20com-Rust-orange?style=classic&logo=rust)](https://www.rust-lang.org/)
[![Idiomas](https://img.shields.io/badge/idiomas-PT%20%7C%20EN%20%7C%20ES-green?style=classic)](#idiomas)
[![License: MIT](https://img.shields.io/badge/license-MIT-yellow?style=classic)](LICENSE)

[English](README.md) · **Português (Brasil)** · [Español](README.es.md)

[Como baixar](#como-baixar) · [Funcionalidades](#funcionalidades) · [Início rápido](#início-rápido) · [Atualizações](#atualizações) · [Temas personalizados](#temas-personalizados) · [Tecnologias](#tecnologias-utilizadas) · [Desenvolvimento](#desenvolvimento) · [Licença](#licença)

</div>

---

> [!IMPORTANT]
> **O MKVToolbox está em fase inicial de desenvolvimento** e pode apresentar bugs e comportamentos inesperados. Algumas funcionalidades avançadas ainda estão incompletas e estão indicadas ao longo deste documento. Faça backup dos seus arquivos antes de editá-los e, se encontrar algum problema, [abra uma issue](https://github.com/rvero/MKVToolbox/issues).

## O que é o MKVToolbox?

O MKVToolbox é um aplicativo de desktop para trabalhar com arquivos Matroska, como vídeos MKV. Ele reúne ferramentas para visualizar, extrair e organizar faixas de vídeo, áudio e legendas, além de editar capítulos e criar novos arquivos por multiplexação.

Você pode abrir vários arquivos ao mesmo tempo em abas e visualizar o vídeo com o player integrado.

| Você quer...                              | Use                                   |
| ----------------------------------------- | ------------------------------------- |
| Tirar faixas, capítulos ou fontes do MKV  | **Extrair conteúdo**                  |
| Criar um novo MKV com partes escolhidas   | **Multiplexar**                       |
| Renomear faixas ou ajustar idioma e flags | **Editar faixas** / **Editar cabeçalho** |
| Reorganizar ou importar/exportar capítulos | **Editar capítulos**                 |
| Conferir o resultado antes de salvar      | **Prévia de vídeo integrada**         |

## Funcionalidades

### Faixas e conteúdo

| Funcionalidade                  | O que faz                                                                                                               |
| ------------------------------- | ----------------------------------------------------------------------------------------------------------------------- |
| **Extrair conteúdo**            | Extraia todas as faixas, capítulos e fontes de um arquivo ou escolha um item individualmente.                           |
| **Multiplexar**                 | Reúna as faixas e os capítulos selecionados em um novo arquivo Matroska, escolhendo o nome e o local de destino.        |
| **Editar faixas**               | Altere propriedades como nome, idioma e sinalizadores das faixas de vídeo, áudio e legendas.                            |
| **Adicionar e excluir faixas**  | Adicione arquivos ao projeto ou remova os itens que não deseja incluir no resultado. A remoção pode ser desfeita com `Ctrl+Z`. |
| **Visualizar fontes**           | Veja as fontes anexadas ao arquivo e uma prévia ao passar o mouse sobre seus nomes.                                     |

### Capítulos e cabeçalho

| Funcionalidade        | O que faz                                                                                                         |
| --------------------- | ----------------------------------------------------------------------------------------------------------------- |
| **Editar capítulos**  | Crie e organize capítulos, altere nomes, idiomas e tempos ou importe e exporte capítulos em XML.                  |
| **Editar cabeçalho**  | Altere informações do arquivo e das faixas em uma cópia do MKV. *As propriedades avançadas ainda estão em desenvolvimento.* |

### Prévia e área de trabalho

| Funcionalidade                  | O que faz                                                                                                   |
| ------------------------------- | ----------------------------------------------------------------------------------------------------------- |
| **Visualizar vídeos**           | Assista à prévia com o player integrado, navegue pela linha do tempo e alterne as faixas de áudio e legendas disponíveis. |
| **Trabalhar em abas**           | Abra vários arquivos ao mesmo tempo e alterne entre eles na área de trabalho.                               |
| **Temas e fontes**              | Escolha entre os temas disponíveis, altere a fonte dos textos nas preferências ou [crie seu próprio tema](#temas-personalizados). |
| **Vários idiomas**              | Português, inglês e espanhol. Veja [Idiomas](#idiomas).                                                     |

## Início rápido

1. **Baixe** o arquivo do seu sistema na [página de versões](https://github.com/rvero/MKVToolbox/releases/latest). Veja [Como baixar](#como-baixar).
2. **Instale ou execute:** o instalador no Windows ou o AppImage no Linux.
3. **Abra um ou mais arquivos MKV.** Cada arquivo abre em uma aba própria.
4. **Trabalhe neles:** edite faixas, capítulos ou o cabeçalho, visualize o vídeo e depois extraia ou multiplexe o resultado.

## Como baixar

Acesse a [página de versões do MKVToolbox](https://github.com/rvero/MKVToolbox/releases/latest) e baixe o arquivo correspondente ao seu sistema.

| Sistema | Arquivo                                 | Como instalar                                                    |
| ------- | --------------------------------------- | ---------------------------------------------------------------- |
| Windows | `MKVToolbox-Windows-x86_64-Setup.exe`   | Abra o instalador e siga as instruções na tela.                  |
| Linux   | `MKVToolbox-x86_64.AppImage`            | Dê permissão de execução e abra o arquivo (veja abaixo).         |

### Linux

> [!WARNING]
> **A versão para Linux está em fase de testes** e deve ter mais problemas do que a versão para Windows. Se encontrar algum, [abra uma issue](https://github.com/rvero/MKVToolbox/issues) contando o que aconteceu e qual distribuição você usa.

No terminal, entre na pasta onde o arquivo foi salvo e execute:

```bash
chmod +x MKVToolbox-x86_64.AppImage
./MKVToolbox-x86_64.AppImage
```

### Requisitos

- As versões disponibilizadas são para computadores com arquitetura **x86_64**.
- Dependendo do sistema, o AppImage pode precisar do **FUSE**.
- Para atualizar o AppImage, é necessário poder gravar na pasta onde ele está localizado.

## Atualizações

Ao iniciar, o MKVToolbox consulta a última versão estável e **pede confirmação antes de baixar** uma atualização. Também é possível verificar manualmente em **Ajuda → Verificar atualizações**.

| Plataforma | Como a atualização é aplicada                                                  |
| ---------- | ------------------------------------------------------------------------------ |
| Linux      | O AppImage é substituído e a nova versão entra em uso ao reiniciar.            |
| Windows    | O instalador é aberto após o download e o aplicativo é fechado.                |

**Bom saber**

- O arquivo baixado é conferido com o **tamanho e o SHA-256** informados pela Release.
- No Windows, conclua as edições pendentes antes de abrir o instalador.
- A verificação automática funciona no AppImage e no aplicativo instalado no Windows. Compilações de desenvolvimento não se atualizam dessa forma.
- Se não houver conexão, o aplicativo continua funcionando normalmente.
- O primeiro uso desse recurso exige instalar ou baixar uma versão que já o contenha.

## Idiomas

Escolha **português**, **inglês** ou **espanhol** nas preferências, ou use o idioma do sistema. Quando o idioma do sistema não for um desses, o aplicativo usa inglês.

## Temas personalizados

O MKVToolbox vem com dois temas, **Dark** e **White**, e você pode adicionar os seus. Um tema é apenas um pequeno arquivo de texto na pasta `themes`, então não é preciso programar nem recompilar nada.

### Como funciona um arquivo de tema

Cada linha tem o formato `chave=valor`. Linhas que começam com `#` são comentários. As cores são escritas em hexadecimal RGB, no formato `#RRGGBB`.

| Chave     | O que controla                                                              |
| --------- | --------------------------------------------------------------------------- |
| `nome`    | O nome do tema, exibido nas preferências.                                   |
| `color`   | A cor do quadradinho de amostra ao lado do nome nas preferências.           |
| `modo`    | O modo base: `escuro` ou `claro`.                                           |
| `fundo`   | O fundo da janela.                                                          |
| `painel`  | Painéis e seções agrupadas.                                                 |
| `texto`   | Textos e ícones.                                                            |
| `borda`   | Bordas e divisores.                                                         |
| `botao`   | Botões e controles em repouso.                                              |
| `hover`   | Botões e linhas quando o mouse está sobre eles.                             |
| `selecao` | O item selecionado, a aba ativa e os destaques.                             |
| `campo`   | Campos de texto e de números.                                               |
| `erro`    | Mensagens de erro.                                                          |

As chaves são escritas em português, exatamente como acima. Mantenha-as como estão e altere apenas os valores.

### Crie um tema em 5 passos

1. **Abra a pasta `themes`** e faça uma cópia de um arquivo de tema existente (`Grafite.txt` para uma base escura ou `Claro.txt` para uma clara). Dê um novo nome à cópia, como `Midnight.txt`.
2. **Abra a sua cópia** em qualquer editor de texto.
3. **Altere `nome`** para o nome que você quer ver nas preferências, **`color`** para uma cor que represente o tema e **`modo`** para `escuro` ou `claro`.
4. **Altere as cores.** Substitua cada valor `#RRGGBB` pelo seu. Comece por `fundo`, `painel` e `texto` e depois ajuste o resto.
5. **Salve o arquivo**, abra as preferências e escolha **Recarregar temas**. Seu tema aparece na lista e pode ser selecionado na hora.

Para ajustar o tema depois, edite o arquivo, salve e use **Recarregar temas** de novo.

### Exemplo

Este é um tema escuro completo, em tom azul-acinzentado. Salve como `Midnight.txt` para testar:

```text
# Cores em hexadecimal RGB: #RRGGBB.
nome=Midnight
color=#1B2330
modo=escuro
fundo=#0E131B
painel=#151C27
texto=#E6EAF0
borda=#2C3646
botao=#222C3B
hover=#2F3B4F
selecao=#3A78B5
campo=#0E131B
erro=#F08A8A
```

### Dicas para temas bonitos

- **Mantenha o texto legível.** `texto` sobre `fundo` e `painel` deve ter bom contraste. Uma razão de pelo menos 7:1 é uma meta confortável, e os temas incluídos ficam acima de 14:1.
- **Faça os erros se destacarem.** `erro` deve ser fácil de ler sobre `fundo` e `painel`. Use um vermelho mais claro em temas escuros e mais escuro em temas claros.
- **Avance em pequenos degraus.** Um bom padrão é `fundo` → `painel` → `botao` → `hover`, cada um um pouco diferente do anterior. Em temas escuros, `hover` é mais claro que `botao`; em temas claros, é mais escuro.
- **Mantenha uma `borda` visível.** Ela separa campos e painéis e importa mais quando `campo` e `fundo` têm a mesma cor, como no tema Dark.
- **Use `selecao` só para seleção.** Escolha uma cor que se destaque dos cinzas e mantenha o `texto` legível por cima dela.
- **Confira o resultado nos dois modos se for compartilhar.** Se criar um par de temas, faça um `escuro` e um `claro`.

## Tecnologias utilizadas

| Tecnologia | Função | Licença |
| ---------- | ------ | ------- |
| [Rust](https://www.rust-lang.org/) | Linguagem de programação do aplicativo. | MIT OR Apache-2.0 |
| [egui e eframe](https://github.com/emilk/egui) | Interface gráfica e janela do aplicativo. | MIT OR Apache-2.0 |
| [MKVToolNix](https://mkvtoolnix.download/) | Identificar, extrair, multiplexar e editar arquivos Matroska. | GPL-2.0 |
| [mpv / libmpv](https://mpv.io/) | Reprodução e prévia dos vídeos. | GPL-2.0 ou posterior, ou LGPL-2.1 ou posterior, conforme a compilação |
| [Lucide](https://lucide.dev/) | Ícones da interface. | ISC |
| [Inno Setup](https://jrsoftware.org/isinfo.php) e [linuxdeploy](https://github.com/linuxdeploy/linuxdeploy) | Instalador para Windows e AppImage para Linux. | Inno Setup License; MIT |
| [GitHub Actions](https://github.com/features/actions) | Compilação e publicação das versões. | n/a (serviço) |

As licenças são indicadas como publicadas por cada projeto. Veja [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md) para mais detalhes.

## Desenvolvimento

As instruções para compilar, testar e publicar o projeto estão em [DESENVOLVIMENTO.md](docs/DESENVOLVIMENTO.md).

## Agradecimentos

O MKVToolbox é um projeto independente e **não tem vínculo nem aprovação** do [MKVToolNix](https://mkvtoolnix.download/), apesar do nome parecido. Ele usa o MKVToolNix, criado por Moritz Bunkus, para identificar, extrair, multiplexar e editar arquivos Matroska.

Obrigado a Moritz Bunkus e aos colaboradores do MKVToolNix, e aos autores das demais ferramentas listadas em [Tecnologias utilizadas](#tecnologias-utilizadas).

## Star history

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=rvero/MKVToolbox&type=Date&theme=dark" />
  <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/svg?repos=rvero/MKVToolbox&type=Date" />
  <img alt="Star History Chart" src="https://api.star-history.com/svg?repos=rvero/MKVToolbox&type=Date" />
</picture>

## Licença

O MKVToolbox é distribuído sob a [Licença MIT](LICENSE).

Os programas de terceiros usados pelo projeto mantêm suas próprias licenças. Veja [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).
