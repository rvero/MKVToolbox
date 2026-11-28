# Revisão de interface — MKVToolbox

## Paleta e temas

A paleta inicial “Grafite” usa fundo `#101010`, painéis `#171717`, texto `#ECECEC`, bordas `#383838`, botões `#2B2B2B`, hover `#3A3A3A`, seleção `#3684B8` e erro `#E77373`. Existe também um tema claro. Os arquivos editáveis estão em `Code/themes`; cada um contém o nome exibido, a cor da amostra e as demais cores da interface. Após editar um arquivo, use **Preferências → Aparência → Recarregar temas**.

## Ajustes realizados

- Nomes de abas longos são reduzidos visualmente, com nome completo no hover. Quando não cabem, há uma lista dos projetos abertos.
- A fila de saída fecha primeiro abas sem alterações, apresenta o projeto pendente selecionado e permite cancelar a saída mantendo os projetos ainda pendentes.
- A pausa ignora amostras atrasadas do player. Salvar e extrair mostram uma animação indeterminada enquanto trabalham, sem simular porcentagem.
- A seleção de idioma tem aparência distinta da ação de aplicar. O idioma da interface aparece em Geral, desabilitado por enquanto.
- Os controles usam a paleta carregada nos temas nos estados principais, incluindo hover e seleção. Algumas indicações temporárias da área de edição foram removidas.
- Foram adicionadas variantes regionais de espanhol e português.

## Verificação

Testes automatizados exercitam a disposição de abas e a renderização da interface em 720×500 e 1920×1080, a fila, o estado de pausa e os resultados de salvamento. A tela inicial também foi observada em janelas aproximadamente 800×632 e 1366×720. Esses testes não substituem uma revisão visual de todas as telas e estados nem validam todas as combinações de escala do Windows.

## Pontos ainda abertos

- Multiplexar ainda não está implementado; portanto não existe barra de progresso dessa operação.
- Os dados CLDR disponíveis não incluem traduções portuguesas confiáveis para todos os milhares de idiomas raros. Esses itens continuam com o nome original.
- O truncamento foi aplicado às abas e a textos identificados como longos, mas ainda falta conferir e ajustar todas as superfícies da interface, sem truncar dados editáveis.
- É necessária uma revisão visual completa dos menus, diálogos, capítulos, fontes e controles do player, incluindo escalas de DPI, teclado, leitores de tela e contraste dos temas personalizados.
- A extração ainda mostra progresso indeterminado: o aplicativo não informa porcentagem nem tempo restante.
