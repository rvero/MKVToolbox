# Planejamento do MKVToolbox

## Objetivo e decisões

Criar um aplicativo desktop em Rust para trabalhar com arquivos MKV, usando o MKVToolNix para identificação, extração e multiplexação e o mpv para a prévia. Cada arquivo aberto tem sua própria aba, com lista de faixas, player e painel contextual de edição.

Os arquivos originais devem ser preservados. As alterações são aplicadas ao gerar um novo MKV; o projeto não usa mais arquivos `.mkvtb` nem os comandos Salvar e Salvar como. Em cada extração ou multiplexação, o usuário escolhe o nome e o destino do resultado.

## Estado atual

O aplicativo já possui abertura em abas, identificação de conteúdo, prévia com seleção de faixas, extração, multiplexação e editores de faixas e capítulos. Essas funcionalidades continuam precisando de testes e complementos; a presença de uma interface não garante equivalência completa com o MKVToolNix.

O editor de capítulos permite trabalhar com várias edições, nomes e idiomas, criar capítulos por intervalo, importar e exportar capítulos, alterar tempos em grupo e desfazer e refazer alterações. O suporte a CUE está limitado a arquivos com uma única fonte de áudio. A escolha da edição na prévia tenta sincronizar o mpv quando encontra a edição original sem alterações; caso contrário, afeta apenas os marcadores. A prévia não representa edições ordenadas ou capítulos vinculados a outros segmentos.

A janela ampliada de seleção de idioma e a escolha dos marcadores foram conferidas visualmente no Windows. A integração de troca da edição com o mpv também foi verificada pela interface com uma amostra de duas edições; a validação de erros e outros casos ainda está pendente.

## Roadmap

### 1. Testar e consolidar o editor de capítulos

- [ ] Testar criação, edição, remoção, importação, exportação e geração por intervalo.
- [ ] Testar desfazer e refazer, alterações em grupo e avisos de validação.
- [ ] Testar pela interface um MKV com várias edições: abrir, editar, multiplexar e confirmar no MKVToolNix que todas foram preservadas. Testes automatizados confirmaram duas edições após multiplexação e após “Criar MKV com capítulos”, preservando o original; no segundo caso, as faixas também foram comparadas.
- [x] Validar pela interface a seleção de capítulos para deslocar tempos, aplicar idioma e remover tempos finais. O deslocamento e o desfazer, a aplicação seletiva de idioma e a remoção seletiva de tempos finais foram conferidos; o XML exportado preservou o tempo do capítulo não selecionado.
- [ ] Corrigir problemas encontrados nos testes, mantendo o arquivo original intacto.

### 2. Seleção de edição de capítulos na prévia

- [x] Validar pela interface o controle para escolher a edição dos marcadores, com seleção por aba.
- [x] Validar pela interface os marcadores após alterações de tempo pendentes. Em uma amostra de um segundo, atrasar os capítulos em meio segundo moveu os marcadores para 0,50 s e 0,75 s nas respectivas edições; o capítulo ativo mudou conforme a posição. Um teste automatizado também confirmou a atualização dos tempos e do capítulo ativo.
- [x] Conferir pela interface a correção da duração zerada após buscar perto do fim da amostra curta. Depois de atrasar os capítulos, selecionar a segunda edição, buscar em 0,89 s e desfazer, a duração permaneceu em 1,00 s e os tempos originais voltaram ao editor. A opção de manter o arquivo aberto também foi testada com libmpv.
- [x] Confirmar pela interface a sincronização após desfazer alterações: após atrasar os capítulos, escolher a segunda edição e buscar em 0,89 s, desfazer restaurou os tempos e o aviso “Só marcadores” desapareceu depois da confirmação do mpv. Um teste automatizado também cobre essa transição sem comandos repetidos.
- [ ] Completar a validação da integração com o mpv, incluindo erros. O aplicativo consulta a edição ativa do mpv e só indica sincronização quando recebe confirmação. Na interface, uma amostra de duas edições confirmou a troca para a segunda com a pausa mantida e a confirmação reapareceu após alternar entre abas. Ao alterar um nome na edição selecionada apareceu “Só marcadores”; ao desfazer, a indicação desapareceu. Um teste direto com libmpv confirmou a troca de edição. Outro teste automatizado reiniciou uma instância real da biblioteca no mesmo canal: o monitor invalidou o estado e voltou a informar edição e pausa após reconectar. Esse teste depende da biblioteca e da amostra locais e é executado explicitamente; falta verificar a interrupção com a interface completa. Edições modificadas ou sem correspondência segura continuam limitadas aos marcadores.
- [ ] Testar edições sem capítulos visíveis, a edição padrão, troca de abas e alterações durante a prévia.
- [ ] Avaliar separadamente a reprodução de edições ordenadas e capítulos vinculados a outros segmentos; não apresentar uma prévia incorreta como se fosse fiel. Os marcadores e o nome do capítulo são omitidos com aviso quando a edição selecionada não pode ser representada. Testes automatizados cobrem edição ordenada, vínculo em subcapítulo e alternância com uma edição normal. Na interface, amostras sintéticas com edição ordenada, vínculo ausente e vínculo presente mostraram o aviso sem marcadores estimados. Um teste reproduzível com o executável mpv confirmou os tons de ambos os segmentos e a duração de 0,75 s; ainda falta conferir a saída integrada da libmpv e casos mais complexos. O aviso foi encurtado e conferido em uma janela estreita.

### 3. Completar o multiplexer e o editor de faixas

- [ ] Comparar as opções atuais com a aba Multiplexer do MKVToolNix e registrar as que faltam.
- [ ] Implementar e testar as opções priorizadas, incluindo sua representação correta nos argumentos do `mkvmerge`.
- [ ] Conferir adição e remoção de fontes, ordem de faixas, propriedades e geração do MKV.
- [ ] Identificar limitações de prévia para faixas externas e alterações ainda não multiplexadas.

### 4. Completar o menu Informações

- [ ] Comparar a janela Informações atual com a ferramenta Info do MKVToolNix e identificar os recursos que faltam.
- [ ] Implementar a inspeção da estrutura e dos elementos do arquivo, com os detalhes disponíveis nas ferramentas do MKVToolNix.
- [ ] Avaliar e implementar navegação, pesquisa, níveis de detalhe e exportação dos resultados conforme os recursos disponíveis na ferramenta de referência.
- [ ] Testar arquivos com múltiplas faixas, capítulos e anexos, além de arquivos inválidos e grandes.

### 5. Editor de cabeçalho e fluxo completo

- [ ] Comparar o editor de cabeçalho com o Header Editor do MKVToolNix e implementar as opções definidas como necessárias.
- [ ] Testar o fluxo completo: abrir o MKV, editar faixas e capítulos, multiplexar e inspecionar e reproduzir o resultado.
- [ ] Conferir a confirmação de descarte ao fechar abas e o aplicativo, incluindo múltiplas abas com alterações.
- [ ] Testar extração individual e total, nomes, destinos, conflitos e mensagens de erro.

### 6. Refinamento e distribuição futura

- [ ] Revisar interface, acessibilidade, redimensionamento e temas em diferentes tamanhos de janela.
- [ ] Avaliar recursos avançados restantes, incluindo CUE com várias fontes e tratamento de edições ordenadas e segmentos vinculados.
- [ ] Verificar licenças e distribuição das dependências antes de publicar.
- [ ] Planejar futuramente instalador e distribuição no Winget; não atualizar nem recriar o instalador durante o desenvolvimento atual.

### 7. Versão Linux e distribuição

- [ ] Adaptar e testar o aplicativo no Linux, incluindo interface, prévia com mpv, ferramentas do MKVToolNix, fontes, caminhos e preferências. O código e os testes passaram por `cargo check` cruzado para Linux x86_64; a execução nativa ainda não foi testada.
- [ ] Testar a extração e a multiplexação, permissões de acesso a arquivos e integração com o ambiente gráfico.
- [ ] Validar novamente no Arch Linux o AppImage gerado após as mudanças de organização e de idioma. Uma versão anterior foi testada; o script `packaging/linux/build-appimage.sh` prepara o pacote e suas dependências.
- [ ] Futuramente, se solicitado, preparar o pacote Flatpak e submetê-lo ao Flathub após verificar licenças e dependências.
- [ ] Futuramente, se solicitado, preparar e testar um pacote para o AUR.
- [ ] Documentar instalação, limitações e manutenção das versões Linux.

## Critérios de verificação

- Usar amostras com múltiplas faixas, legendas, fontes, capítulos e edições, inclusive caminhos com espaços e Unicode.
- Conferir os MKVs gerados com as ferramentas do MKVToolNix e com a reprodução.
- Testar erros de ferramentas, destinos sem permissão e conflitos de nomes sem sobrescrever arquivos inadvertidamente.
- Informar limitações ao usuário e preservar os arquivos originais.

## Referências

- [MKVToolNix](https://codeberg.org/mbunkus/mkvtoolnix)
- [Documentação do mkvmerge](https://mkvtoolnix.download/doc/mkvmerge.html)
- [Documentação do mkvextract](https://mkvtoolnix.download/doc/mkvextract.html)
- [Capítulos no Matroska](https://www.matroska.org/technical/chapters.html)
- [Documentação de integração do libmpv](https://github.com/mpv-player/mpv/blob/master/DOCS/man/libmpv.rst)
