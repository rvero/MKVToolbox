<div align="center">

# MKVToolbox

**Visualiza, extrae, edita y multiplexa archivos Matroska, con vista previa de vídeo integrada.**

[![Última versión](https://img.shields.io/github/v/release/rvero/MKVToolbox?style=classic)](https://github.com/rvero/MKVToolbox/releases/latest)
[![Descargas](https://img.shields.io/github/downloads/rvero/MKVToolbox/total?style=classic)](https://github.com/rvero/MKVToolbox/releases)
[![Plataformas](https://img.shields.io/badge/plataformas-Windows%20%7C%20Linux-blue?style=classic)](#descargar)
[![Hecho con Rust](https://img.shields.io/badge/hecho%20con-Rust-orange?style=classic&logo=rust)](https://www.rust-lang.org/)
[![Idiomas](https://img.shields.io/badge/idiomas-PT%20%7C%20EN%20%7C%20ES-green?style=classic)](#idiomas)
[![License: MIT](https://img.shields.io/badge/license-MIT-yellow?style=classic)](LICENSE)

[English](README.md) · [Português (Brasil)](README.pt-BR.md) · **Español**

[Descargar](#descargar) · [Funciones](#funciones) · [Inicio rápido](#inicio-rápido) · [Actualizaciones](#actualizaciones) · [Temas personalizados](#temas-personalizados) · [Tecnologías](#tecnologías-utilizadas) · [Desarrollo](#desarrollo) · [Licencia](#licencia)

</div>

---

> [!IMPORTANT]
> **MKVToolbox está en una fase temprana de desarrollo** y puede presentar errores y comportamientos inesperados. Algunas funciones avanzadas todavía están incompletas y se indican a lo largo de este documento. Haz una copia de seguridad de tus archivos antes de editarlos y, si encuentras algún problema, [abre un issue](https://github.com/rvero/MKVToolbox/issues).

## ¿Qué es MKVToolbox?

MKVToolbox es una aplicación de escritorio para trabajar con archivos Matroska, como los vídeos MKV. Reúne herramientas para visualizar, extraer y organizar pistas de vídeo, audio y subtítulos, además de editar capítulos y crear archivos nuevos mediante multiplexado.

Puedes abrir varios archivos a la vez en pestañas y ver el vídeo con el reproductor integrado.

| Quieres...                                  | Usa                                       |
| ------------------------------------------- | ----------------------------------------- |
| Sacar pistas, capítulos o fuentes del MKV   | **Extraer contenido**                     |
| Crear un MKV nuevo con partes elegidas      | **Multiplexar**                           |
| Renombrar pistas o ajustar idioma e indicadores | **Editar pistas** / **Editar encabezado** |
| Reorganizar o importar/exportar capítulos   | **Editar capítulos**                      |
| Revisar el resultado antes de guardar       | **Vista previa de vídeo integrada**       |

## Funciones

### Pistas y contenido

| Función                        | Qué hace                                                                                                                  |
| ------------------------------ | ------------------------------------------------------------------------------------------------------------------------- |
| **Extraer contenido**          | Extrae todas las pistas, capítulos y fuentes de un archivo, o elige un elemento individual.                               |
| **Multiplexar**                | Reúne las pistas y los capítulos seleccionados en un nuevo archivo Matroska, eligiendo el nombre y la ubicación de destino. |
| **Editar pistas**              | Cambia propiedades como el nombre, el idioma y los indicadores de las pistas de vídeo, audio y subtítulos.                |
| **Añadir y eliminar pistas**   | Añade archivos al proyecto o quita los elementos que no quieras incluir en el resultado. La eliminación se puede deshacer con `Ctrl+Z`. |
| **Ver fuentes**                | Consulta las fuentes (tipografías) adjuntas al archivo y una vista previa al pasar el ratón sobre sus nombres.            |

### Capítulos y encabezado

| Función                  | Qué hace                                                                                                          |
| ------------------------ | ----------------------------------------------------------------------------------------------------------------- |
| **Editar capítulos**     | Crea y organiza capítulos, cambia nombres, idiomas y tiempos, o importa y exporta capítulos en XML.               |
| **Editar encabezado**    | Cambia la información del archivo y de las pistas en una copia del MKV. *Las propiedades avanzadas todavía están en desarrollo.* |

### Vista previa y área de trabajo

| Función                        | Qué hace                                                                                                      |
| ------------------------------ | ------------------------------------------------------------------------------------------------------------- |
| **Ver vídeos**                 | Mira la vista previa con el reproductor integrado, navega por la línea de tiempo y cambia entre las pistas de audio y subtítulos disponibles. |
| **Trabajar en pestañas**       | Abre varios archivos a la vez y cambia entre ellos en el área de trabajo.                                     |
| **Temas y fuentes**            | Elige entre los temas disponibles, cambia la fuente de los textos en las preferencias o [crea tu propio tema](#temas-personalizados). |
| **Varios idiomas**             | Portugués, inglés y español. Consulta [Idiomas](#idiomas).                                                    |

## Inicio rápido

1. **Descarga** el archivo para tu sistema desde la [página de versiones](https://github.com/rvero/MKVToolbox/releases/latest). Consulta [Descargar](#descargar).
2. **Instala o ejecuta:** el instalador en Windows o el AppImage en Linux.
3. **Abre uno o más archivos MKV.** Cada archivo se abre en su propia pestaña.
4. **Trabaja con ellos:** edita pistas, capítulos o el encabezado, visualiza el vídeo y luego extrae o multiplexa el resultado.

## Descargar

Ve a la [página de versiones de MKVToolbox](https://github.com/rvero/MKVToolbox/releases/latest) y descarga el archivo que corresponda a tu sistema.

| Sistema | Archivo                                 | Cómo instalar                                                      |
| ------- | --------------------------------------- | ------------------------------------------------------------------ |
| Windows | `MKVToolbox-Windows-x86_64-Setup.exe`   | Abre el instalador y sigue las instrucciones en pantalla.          |
| Linux   | `MKVToolbox-x86_64.AppImage`            | Dale permiso de ejecución y ábrelo (consulta más abajo).           |

### Linux

> [!WARNING]
> **La versión para Linux está en fase de pruebas** y es probable que tenga más problemas que la versión para Windows. Si encuentras alguno, [abre un issue](https://github.com/rvero/MKVToolbox/issues) contando qué ocurrió y qué distribución usas.

En la terminal, entra en la carpeta donde se guardó el archivo y ejecuta:

```bash
chmod +x MKVToolbox-x86_64.AppImage
./MKVToolbox-x86_64.AppImage
```

### Requisitos

- Las versiones disponibles son para equipos con arquitectura **x86_64**.
- Según el sistema, el AppImage puede necesitar **FUSE**.
- Para actualizar el AppImage, necesitas permiso de escritura en la carpeta donde se encuentra.

## Actualizaciones

Al iniciar, MKVToolbox comprueba la última versión estable y **pide confirmación antes de descargar** una actualización. También puedes comprobarlo manualmente en **Ayuda → Buscar actualizaciones**.

| Plataforma | Cómo se aplica la actualización                                                   |
| ---------- | --------------------------------------------------------------------------------- |
| Linux      | Se reemplaza el AppImage y la nueva versión se usa al reiniciar.                  |
| Windows    | El instalador se abre tras la descarga y la aplicación se cierra.                 |

**Conviene saber**

- El archivo descargado se verifica con el **tamaño y el SHA-256** indicados por la Release.
- En Windows, termina las ediciones pendientes antes de abrir el instalador.
- La comprobación automática funciona en el AppImage y en la aplicación instalada en Windows. Las compilaciones de desarrollo no se actualizan de este modo.
- Si no hay conexión, la aplicación sigue funcionando con normalidad.
- La primera vez que uses esta función, necesitas instalar o descargar una versión que ya la incluya.

## Idiomas

Elige **portugués**, **inglés** o **español** en las preferencias, o usa el idioma del sistema. Cuando el idioma del sistema no sea uno de estos, la aplicación usa inglés.

## Temas personalizados

MKVToolbox incluye dos temas, **Dark** y **White**, y puedes añadir los tuyos. Un tema es solo un pequeño archivo de texto en la carpeta `themes`, así que no hace falta programar ni recompilar nada.

### Cómo funciona un archivo de tema

Cada línea tiene el formato `clave=valor`. Las líneas que empiezan por `#` son comentarios. Los colores se escriben en hexadecimal RGB, con el formato `#RRGGBB`.

| Clave     | Qué controla                                                                |
| --------- | --------------------------------------------------------------------------- |
| `nome`    | El nombre del tema, que se muestra en las preferencias.                     |
| `color`   | El color del cuadradito de muestra junto al nombre en las preferencias.     |
| `modo`    | El modo base: `escuro` (oscuro) o `claro`.                                  |
| `fundo`   | El fondo de la ventana.                                                     |
| `painel`  | Paneles y secciones agrupadas.                                              |
| `texto`   | Textos e iconos.                                                            |
| `borda`   | Bordes y divisores.                                                         |
| `botao`   | Botones y controles en reposo.                                              |
| `hover`   | Botones y filas cuando el ratón está encima.                                |
| `selecao` | El elemento seleccionado, la pestaña activa y los resaltados.               |
| `campo`   | Campos de texto y de números.                                               |
| `erro`    | Mensajes de error.                                                          |

Las claves están escritas en portugués, exactamente como se muestra arriba. Déjalas como están y cambia solo los valores.

### Crea un tema en 5 pasos

1. **Abre la carpeta `themes`** y haz una copia de un archivo de tema existente (`Grafite.txt` para una base oscura o `Claro.txt` para una clara). Ponle un nombre nuevo a la copia, como `Midnight.txt`.
2. **Abre tu copia** en cualquier editor de texto.
3. **Cambia `nome`** por el nombre que quieras ver en las preferencias, **`color`** por un color que represente el tema y **`modo`** por `escuro` o `claro`.
4. **Cambia los colores.** Sustituye cada valor `#RRGGBB` por el tuyo. Empieza por `fundo`, `painel` y `texto`, y luego ajusta el resto.
5. **Guarda el archivo**, abre las preferencias y elige **Recargar temas**. Tu tema aparece en la lista y puedes seleccionarlo al instante.

Para retocar el tema más adelante, edita el archivo, guárdalo y usa **Recargar temas** otra vez.

### Ejemplo

Este es un tema oscuro completo, de tono azul grisáceo. Guárdalo como `Midnight.txt` para probarlo:

```text
# Colores en hexadecimal RGB: #RRGGBB.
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

### Consejos para temas atractivos

- **Mantén el texto legible.** `texto` sobre `fundo` y `painel` debe tener un contraste alto. Una relación de al menos 7:1 es un objetivo cómodo, y los temas incluidos superan 14:1.
- **Haz que los errores destaquen.** `erro` debe leerse con facilidad sobre `fundo` y `painel`. Usa un rojo más claro en temas oscuros y uno más oscuro en temas claros.
- **Avanza en pequeños escalones.** Un buen patrón es `fundo` → `painel` → `botao` → `hover`, cada uno un poco distinto del anterior. En temas oscuros, `hover` es más claro que `botao`; en temas claros, es más oscuro.
- **Mantén `borda` visible.** Separa campos y paneles, y importa más cuando `campo` y `fundo` tienen el mismo color, como en el tema Dark.
- **Usa `selecao` solo para la selección.** Elige un color que destaque de los grises y que deje el `texto` legible encima.
- **Revisa el resultado en ambos modos si lo vas a compartir.** Si creas una pareja de temas, haz uno `escuro` y otro `claro`.

## Tecnologías utilizadas

| Tecnología | Función | Licencia |
| ---------- | ------- | -------- |
| [Rust](https://www.rust-lang.org/) | Lenguaje de programación de la aplicación. | MIT OR Apache-2.0 |
| [egui y eframe](https://github.com/emilk/egui) | Interfaz gráfica y ventana de la aplicación. | MIT OR Apache-2.0 |
| [MKVToolNix](https://mkvtoolnix.download/) | Identificar, extraer, multiplexar y editar archivos Matroska. | GPL-2.0 |
| [mpv / libmpv](https://mpv.io/) | Reproducción y vista previa de los vídeos. | GPL-2.0 o posterior, o LGPL-2.1 o posterior, según la compilación |
| [Lucide](https://lucide.dev/) | Iconos de la interfaz. | ISC |
| [Inno Setup](https://jrsoftware.org/isinfo.php) y [linuxdeploy](https://github.com/linuxdeploy/linuxdeploy) | Instalador para Windows y AppImage para Linux. | Inno Setup License; MIT |
| [GitHub Actions](https://github.com/features/actions) | Compilación y publicación de las versiones. | n/a (servicio) |

Las licencias se indican tal como las publica cada proyecto. Consulta [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md) para más detalles.

## Desarrollo

Las instrucciones para compilar, probar y publicar el proyecto están en [DESENVOLVIMENTO.md](docs/DESENVOLVIMENTO.md) (en portugués).

## Agradecimientos

MKVToolbox es un proyecto independiente y **no está afiliado ni cuenta con el respaldo** de [MKVToolNix](https://mkvtoolnix.download/), a pesar de que el nombre se parece. Usa MKVToolNix, creado por Moritz Bunkus, para identificar, extraer, multiplexar y editar archivos Matroska.

Gracias a Moritz Bunkus y a los colaboradores de MKVToolNix, y a los autores de las demás herramientas indicadas en [Tecnologías utilizadas](#tecnologías-utilizadas).

## Star history

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=rvero/MKVToolbox&type=Date&theme=dark" />
  <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/svg?repos=rvero/MKVToolbox&type=Date" />
  <img alt="Star History Chart" src="https://api.star-history.com/svg?repos=rvero/MKVToolbox&type=Date" />
</picture>

## Licencia

MKVToolbox se distribuye bajo la [Licencia MIT](LICENSE).

El software de terceros que usa el proyecto conserva sus propias licencias. Consulta [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).
