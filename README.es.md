# Zas ⚡

[English](README.md) · **Español**

Un lanzador de teclado para quien programa en Windows con WSL. *¡Zas!*: algo que
ocurre en un instante.

## Estado

En desarrollo inicial. Hoy Zas abre aplicaciones. Lo siguiente son las funciones
de WSL, que son su razón de ser:

| Fase | Contenido | Estado |
|------|-----------|--------|
| 1 | Abrir aplicaciones | Hecha |
| 2 | Orden según el uso, calculadora, búsqueda de archivos | Prevista |
| 3 | Proyectos de WSL con su estado de git, puertos | La siguiente |
| 4 | Tus propios comandos, como scripts que devuelven JSON | Prevista |

El alcance completo está en [docs/SPEC.md](docs/SPEC.md) (en inglés).

## Uso

| Tecla | Acción |
|-------|--------|
| `Win+Espacio` | Abrir o cerrar |
| `↑` `↓` | Moverse |
| `Enter` | Abrir |
| `Esc` | Cerrar |

El icono junto al reloj abre el lanzador y el archivo de configuración, cambia el
idioma, activa «Iniciar con Windows» (desactivado de serie) y cierra la
aplicación.

Zas está en español e inglés y usa el idioma de Windows salvo que elijas otro.

La configuración está en `%APPDATA%\Zas\settings.toml`. Los cambios hechos en el
archivo se aplican al volver a arrancar:

```toml
hotkey = "Win+Space"
language = "system" # o "en", "es"
```

### Sobre `Win+Espacio`

Windows reserva ese atajo para cambiar de idioma de teclado, así que Zas lo
intercepta con un gancho de teclado de bajo nivel. El gancho solo mira la barra
espaciadora y las teclas modificadoras; no guarda ni envía nada
([código](src-tauri/src/infrastructure/keyboard_hook.rs)). Algunas herramientas de
seguridad desconfían de cualquier gancho de teclado.

Mientras Zas está abierto, `Win+Espacio` deja de cambiar el idioma del teclado, y
sobre una ventana ejecutada como administrador Windows se queda con el atajo. Si no
te conviene, elige otro en el archivo de configuración.

## Privacidad

Sin telemetría, y la aplicación no hace peticiones de red.

## Compilar

Todavía no hay binarios publicados. Necesitas [Bun](https://bun.sh) 1.4, Rust (la
versión de `rust-toolchain.toml`), las herramientas de compilación de C++ de Visual
Studio y el runtime de WebView2.

En Windows:

```powershell
bun install
bun run build
cargo build --release -p zas --features custom-protocol
```

El programa queda en `target\release\zas.exe`. Para compilar desde WSL, consulta
la [versión en inglés](README.md#build).

## Contribuir

Consulta [CONTRIBUTING.md](CONTRIBUTING.md). Para añadir o mejorar un idioma,
[TRANSLATING.md](TRANSLATING.md). Puedes abrir incidencias en español o en inglés.

## Licencia

[GPL-3.0](LICENSE).
