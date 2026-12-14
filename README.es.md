# Zas ⚡

[English](README.md) · **Español**

Un lanzador de teclado para quien programa en Windows con WSL. *¡Zas!*: algo que
ocurre en un instante.

![Zas: aplicaciones, una suma, proyectos de WSL, puertos y archivos desde un solo cuadro](docs/demo.gif)

La demo está generada con la interfaz real y datos inventados.

**Ayuda:** la [wiki](https://github.com/Darkvus/zas/wiki) tiene una página por función, en
español y en inglés. En el lanzador escribe `?`, `help` o `ayuda` (o pulsa `F1`) para ver la
lista de páginas; `Enter` abre una en el navegador. `F1` con un resultado seleccionado abre
la página de ese tipo de resultado. El menú de la bandeja también tiene *Ayuda*.

## Instalar

Descarga `zas-v0.6.1-windows-x64.exe` de la
[última versión](https://github.com/Darkvus/zas/releases/latest), compáralo con
`SHA256SUMS.txt` y ejecútalo. No hay instalador: Zas vive en la bandeja del sistema.
El archivo todavía no está firmado, así que SmartScreen puede pedirte confirmación.

Con [Scoop](https://scoop.sh): `scoop install https://raw.githubusercontent.com/Darkvus/zas/main/packaging/scoop/zas.json`

## Estado

En desarrollo inicial, pero todas las fases de abajo funcionan. Zas empezó como un
lanzador de aplicaciones; las funciones de WSL son su razón de ser:

| Fase | Contenido | Estado |
|------|-----------|--------|
| 1 | Abrir aplicaciones | Hecha |
| 2 | Orden según el uso, calculadora, búsqueda de archivos | Hecha (la búsqueda de archivos necesita Everything) |
| 3 | Proyectos de WSL con su estado de git, puertos | Hecha, por comprobar a mano en más equipos |
| 4 | Tus propios comandos, como scripts de cualquier tipo que devuelven JSON | Hecha, consulta [docs/COMMANDS.md](docs/COMMANDS.md) |
| 5 | Captura de pantalla: seleccionar, anotar, copiar o guardar (sin subir nada) | Hecha |

El alcance completo está en [docs/SPEC.md](docs/SPEC.md) (en inglés).

## Proyectos de WSL y puertos

Escribe parte del nombre de un proyecto: Zas lista los repositorios git de tus
distribuciones de WSL con su rama y un `●` si hay cambios sin confirmar.

| Tecla | Abre |
|-------|------|
| `Enter` | VS Code, conectado a la distribución (Remote WSL) |
| `Ctrl+Enter` | Una pestaña de Windows Terminal en la carpeta |
| `Mayús+Enter` | Claude Code en una pestaña de Windows Terminal |
| `Alt+Enter` | VS Code de Windows, en ventana nueva, sobre la carpeta vía `\\wsl.localhost` |

Escribe `code zas` (o `vscode zas`) para ver dos resultados por proyecto, `zas (WSL)`
y `zas (Windows)`, y elegir qué VS Code se abre. El de Windows necesita `code` en el
`PATH` (el instalador de VS Code lo añade) y rechaza carpetas con caracteres que
`cmd` lee como sintaxis (`& | ^ % " < > ! ( )`).

Escribe `port 8000` (o `puerto 8000`) para ver qué escucha en ese puerto, en Windows
o en WSL. `Enter` abre `http://localhost:8000`; un segundo resultado detiene el
proceso (no se ofrece cuando no se sabe de quién es). Los proyectos se buscan en
`~/proyectos` y `~/projects` dentro de cada distribución; cambia `project_roots` en el
archivo de configuración.

También se listan los repositorios git de carpetas de Windows, buscados en
`%USERPROFILE%\proyectos`, `%USERPROFILE%\projects` y `%USERPROFILE%\source\repos`
(a dos niveles); cambia `windows_project_roots` en el archivo de configuración. Se
abren con VS Code de Windows, Windows Terminal y Claude Code, y necesitan `git` en el
`PATH` para mostrar la rama.

## Búsqueda de archivos

Escribe `file informe` (o `archivo informe`) para buscar archivos con
[Everything](https://www.voidtools.com/) (también tiene que estar instalado su cliente
de línea de comandos, `es.exe`). `Enter` abre el archivo y la acción alternativa copia
su ruta. Sin Everything, Zas muestra un único resultado que abre la página de
descarga. Las palabras que empiezan por `-` o `/` se ignoran, para que no actúen como
opciones del cliente.

## Búsquedas web

`g rust traits` abre una búsqueda en Google, `gh zas` una en GitHub y `yt lofi` en
YouTube; también hay `so`, `maps` y `wiki`. `Enter` abre la dirección en el navegador y
la acción alternativa la copia. Añade o cambia palabras clave en `settings.toml`
(reinicia Zas para aplicarlas):

```toml
[[quick_links]]
keyword = "d"
name = "docs.rs"
url = "https://docs.rs/{}"
```

`{}` se sustituye por lo que escribas, codificado para una URL. Solo se aceptan
direcciones `http` y `https` con un único `{}`. La palabra clave sola (`g`) sigue
buscando aplicaciones.
## Historial del portapapeles

Escribe `clip` (o `portapapeles`) para ver lo que copiaste hace poco, y `clip token` para
filtrarlo. `Enter` vuelve a copiar el texto elegido; `clip borrar` lo olvida todo. El
historial vive solo en memoria: no se escribe nada en disco y desaparece al cerrar
Zas. Guarda los últimos 50 textos (de hasta 20 000 caracteres) y se salta lo que los
gestores de contraseñas marcan como privado. Pon `clipboard_history = false` en el
archivo de configuración para desactivarlo.

## Snippets

Los textos que escribes a menudo viven en `%APPDATA%\Zas\snippets.toml`, junto a los
ajustes. Escribe `snip` para listarlos, `snip firma` para filtrar, o solo la palabra
clave de uno (`sig`). `Enter` copia el texto y muestra "Copiado"; `Ctrl+Enter` lo copia
y lo pega en la ventana que usabas. Busca *Archivo de snippets* (escribe `snippets`) para
abrir el archivo; Zas lo crea con un ejemplo comentado la primera vez. Se vuelve a leer
cada vez que se abre el lanzador.

```toml
[[snippets]]
keyword = "sig"
name = "Firma de correo"
text = """
Un saludo,
Ana
"""

[[snippets]]
keyword = "hoy"
name = "Fecha de hoy"
text = "{date} {time}"
```

En `text`, `{date}` pasa a `2026-03-07`, `{time}` a `09:05` y `{clipboard}` a lo que haya en
el portapapeles. Otras llaves se quedan como están. El panel de vista previa muestra el
texto tal como se insertará. La palabra clave es una sola palabra y no se repite (gana
la primera); un snippet no válido, o un archivo que no es TOML válido, muestra un
resultado "Revisa tu archivo de snippets" que abre el archivo. `Ctrl+Enter` envía `Ctrl+V`
a la ventana que recupera el foco, así que no funciona en programas que se ejecutan como
administrador; el texto sigue entonces en el portapapeles. Mira
[`examples/snippets.toml`](examples/snippets.toml).

## Emoji y símbolos

Escribe `emoji corazón` o `:corazón` para buscar emoji y símbolos (flechas, matemáticas,
monedas, `—`, `…`, `™`, `©`, `⌘`, `⌥`, `⇧`) por su nombre, en español o en inglés (`:heart`,
`:arrow`). `Enter` copia el símbolo; `Ctrl+Enter` lo copia y lo pega en la ventana que
usabas. Los que eliges a menudo suben. Los nombres (unos 2.000 símbolos) vienen incluidos
en la app, de las anotaciones CLDR de Unicode, así que no se descarga nada.

## Vista previa

Cuando el resultado seleccionado es un proyecto, un archivo o una entrada del
portapapeles, un panel junto a la lista muestra qué es: de un proyecto, su ruta, la
rama, si tiene cambios sin confirmar, los últimos 5 commits y el principio del README;
de un archivo, su tamaño, la fecha y las primeras 40 líneas si es texto (los binarios
no muestran contenido); de una entrada del portapapeles, su texto completo. `Ctrl+I`
apaga y enciende el panel, y el pie de la ventana muestra el atajo. La ventana es más
ancha mientras la lista tenga algo que previsualizar. Git se ejecuta con argumentos
fijos y sin shell (a través de `wsl.exe` en los proyectos de WSL), y los archivos solo
se leen, nunca más de sus primeros 16 KB. Para apagar el panel del todo, pon
`preview = false` en el archivo de ajustes.

## Comandos del sistema

Escribe `lock`/`bloquear`, `sleep`/`suspender`, `reiniciar`, `apagar`, `cerrar sesión` o
`vaciar papelera`. Bloquear y suspender ocurren con `Enter`. Los demás solo escriben
`confirm reiniciar` (o similar) en el cuadro: hay que pulsar `Enter` otra vez, así que
una tecla suelta no reinicia el PC. `ip` muestra la dirección que usa tu PC en la red y
`Enter` la copia (no se envía nada).

## Cambiar de ventana

`win` (o `ventana`) lista las ventanas abiertas y `win chrome` las filtra por título.
`Enter` trae la elegida al frente y la restaura si estaba minimizada. Las ventanas de
otros escritorios virtuales no aparecen.

## Calculadora y orden por uso

Escribe una operación como `2*(3+4)` o `sqrt(16)+2` y `Enter` copia el resultado. Zas
lee el texto por sí mismo; ningún intérprete de comandos evalúa nada. Operadores:
`+ - * / % ^`, paréntesis, `pi`, `e` y `sqrt abs round floor ceil sin cos tan ln log`.

Lo que eliges a menudo y hace poco sube en la lista. Los contadores quedan en
`%APPDATA%\Zas\usage.json`.

## Conversiones

Escribe una conversión y `Enter` copia el resultado con su unidad. Todo funciona sin
conexión, salvo las monedas (más abajo).

| Escribe | Resultado |
|---------|-----------|
| `10 km to mi`, `5 kg in lb`, `100 f to c`, `1,5 gb en mb` | unidades de longitud, masa, volumen, temperatura, datos (`KB` son 1000 bytes, `KiB` son 1024), tiempo y velocidad |
| `hoy + 30 días`, `now - 2 weeks`, `ahora + 3 horas` | una fecha o la hora, desplazada en días, semanas, meses o años (horas y minutos solo tras `ahora`/`now`) |
| `días hasta 2027-01-01`, `días desde 2026-01-01` | los días hasta o desde una fecha (`AAAA-MM-DD`) |
| `unix 1700000000`, `1700000000 to date` | una marca de tiempo Unix como fecha UTC (también en milisegundos) |
| `20 usd to eur` | monedas, una vez que las actives |

`in`, `en` y `a` valen como `to`, las palabras en inglés y en español funcionan
(`today + 30 days`, `2 libras en onzas`) y `1,5` se lee como `1.5`.

### Monedas (desactivadas por defecto)

Los tipos de cambio necesitan la red, así que están desactivados hasta que pongas
`currency_rates = true` en `settings.toml` o marques *Tipos de cambio* en los ajustes.
Mientras tanto, `20 usd to eur` muestra un resultado que lo explica y abre los ajustes.
Al activarlo, Zas descarga los tipos de referencia diarios del Banco Central Europeo
(`https://www.ecb.europa.eu/stats/eurofxref/eurofxref-daily.xml`, con `curl.exe`) y los
guarda en `%LOCALAPPDATA%\Zas\ecb-rates.xml`; vuelve a pedirlos solo si el archivo tiene
más de 24 horas, y si la descarga falla sigue usando el archivo antiguo. Son los tipos de
referencia del BCE del día que muestra el resultado, no un precio de mercado en vivo. Zas
conoce las 30 monedas que publica el BCE, más el euro.

## Uso

| Tecla | Acción |
|-------|--------|
| `Win+Espacio` | Abrir o cerrar |
| `↑` `↓` | Moverse |
| `Enter` | Abrir |
| `Esc` | Cerrar |
| `F1` | Ayuda del resultado seleccionado, o la lista de páginas de ayuda |

Las aplicaciones muestran su propio icono. La ventana de ajustes (escribe `ajustes`
en el lanzador, o usa el icono de la bandeja) cambia los dos atajos grabando las
teclas que pulses, el idioma y «Iniciar con Windows» (desactivado de serie).

Zas está en español e inglés y usa el idioma de Windows salvo que elijas otro.

La configuración está en `%APPDATA%\Zas\settings.toml`, que escribe la ventana de
ajustes por ti. Los cambios hechos a mano se aplican al volver a arrancar:

```toml
hotkey = "Win+Space"
language = "system" # o "en", "es"
theme = "system"    # o "light", "dark"
accent = "#5b4cdb"  # opcional, #RRGGBB; uno ilegible se ignora y se avisa
backdrop = "solid"  # o "mica", "acrylic" (Windows 11 dibuja Mica; Acrylic pide Windows 10 o posterior)
preview = true     # Ctrl+I apaga y enciende la vista previa
```

`theme` sigue el modo claro u oscuro de Windows salvo que elijas uno. `accent` colorea
la selección y los botones, y Zas elige el color de texto que mejor se lee encima.
`mica` y `acrylic` dejan ver el escritorio a través del lanzador; si Windows no puede
dibujar el efecto, el panel se queda sólido. La ventana de ajustes tiene los tres.

### Sobre `Win+Espacio`

Windows reserva ese atajo para cambiar de idioma de teclado, así que Zas lo
intercepta con un gancho de teclado de bajo nivel. El gancho solo mira la barra
espaciadora y las teclas modificadoras; no guarda ni envía nada
([código](src-tauri/src/infrastructure/keyboard_hook.rs)). Algunas herramientas de
seguridad desconfían de cualquier gancho de teclado.

Mientras Zas está abierto, `Win+Espacio` deja de cambiar el idioma del teclado, y
sobre una ventana ejecutada como administrador Windows se queda con el atajo. Si no
te conviene, elige otro en el archivo de configuración.

## Captura de pantalla

Pulsa `PrintScreen` (o *Hacer una captura* en el menú de la bandeja), arrastra sobre
la zona que quieras, anótala si quieres (lápiz, línea, flecha, rectángulo,
resaltador, pixelar para ocultar un token o un correo, pasos numerados, texto; tres
grosores; arrastra una para moverla) y `Enter` la copia, o `Ctrl+S` guarda
un PNG en `Imágenes\Zas`. `Esc` cancela. No se sube nada.

Haz clic en una ventana en vez de arrastrar para seleccionar justo esa ventana, y pulsa
`R` para repetir la última zona. Escribe `temporizador` en el lanzador (o usa el menú de
la bandeja) para capturar a los 5 segundos, lo que permite fotografiar menús y
tooltips, y `todas las pantallas` para copiar al portapapeles una imagen de todas.

Más formas de guardar: `Ctrl+Mayús+S` además muestra el archivo en el Explorador,
`Ctrl+P` copia su ruta y `Ctrl+L` copia la ruta tal como la ve WSL
(`/mnt/c/Users/...`), lista para pegar en una terminal de Linux o en Claude Code. La
ventana de ajustes tiene un botón que abre la configuración de teclado de Windows,
donde se le puede quitar `PrintScreen` al Recortes.

Windows 11 da `PrintScreen` al Recortes de forma predeterminada. Desactívalo en
*Configuración, Accesibilidad, Teclado*, o elige otro atajo en `settings.toml`:

```toml
capture_hotkey = "Ctrl+Shift+S"   # vacío desactiva la captura
```

## Privacidad

Sin telemetría. Zas no hace ninguna petición de red salvo que actives uno de dos
ajustes, ambos desactivados por defecto:

- *Buscar actualizaciones*: una vez al día pregunta a la API pública de GitHub cuál es la
  última versión y te avisa si hay una más nueva. No envía nada sobre ti y nunca instala
  nada; GitHub ve tu dirección IP, como en cualquier descarga.
- *Tipos de cambio* (`currency_rates`): una vez al día descarga el archivo de tipos de
  cambio diarios del Banco Central Europeo, para que `20 usd to eur` funcione. No se envía
  nada de lo que escribes; el BCE ve tu dirección IP. Las unidades y las fechas nunca usan
  la red.

Esas dos son las únicas peticiones de red que hace Zas, ambas con `curl.exe`. Los paquetes de `Scoop` y `winget` se actualizan con sus propios
comandos.

## Compilar

Para compilarlo tú (el binario publicado está en [Instalar](#instalar)) necesitas
[Bun](https://bun.sh) 1.4, Rust (la versión de `rust-toolchain.toml`), las
herramientas de compilación de C++ de Visual Studio y el runtime de WebView2.

En Windows:

```powershell
bun install
bun run build
cargo build --release -p zas --features custom-protocol
```

El programa queda en `target\release\zas.exe`.

Desde WSL, con las fuentes en el lado de Linux:

```sh
bun install
cargo test                          # núcleo
scripts/windows.sh                  # compilación release con la cadena de Windows
scripts/windows.sh test -p zas      # pruebas que necesitan Windows
```

Esa compilación queda en `%USERPROFILE%\zas-build\target\release\zas.exe`. Cierra
Zas antes de recompilar: Windows bloquea un ejecutable en uso.

## Contribuir

Consulta [CONTRIBUTING.md](CONTRIBUTING.md). Para añadir o mejorar un idioma,
[TRANSLATING.md](TRANSLATING.md). Puedes abrir incidencias en español o en inglés.

## Licencia

[GPL-3.0](LICENSE).
