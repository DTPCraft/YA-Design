# YA! Design

Ilustración, maquetación, fotografía, diagramas, gráficos, tablas, embalajes, bordados,
presentaciones, fórmulas, códigos y fuentes en **una sola aplicación**, con un mismo documento
para todo. Funciona en macOS, Windows, Linux, Android, iPhone y iPad, con la interfaz en español.
Está escrita en Rust (eframe/egui con wgpu para la ventana, tiny-skia para el dibujo).

La ventana sigue las pautas de diseño de Apple en todos los sistemas: la barra de herramientas en
una columna a la izquierda (cada botón agrupa sus herramientas, con su nombre y su atajo), a su
lado solo las opciones de la herramienta elegida, repartidas en tarjetas plegables, y las capas,
los Lienzos y los estilos a la derecha. Arriba, una barra fina con los modos, el zoom, Insertar,
imprimir y exportar. **Ocultar la interfaz** (⇥) deja solo el documento; Esc lo devuelve todo.
Las ayudas aparecen al dejar quieto el puntero sobre un control y se pueden apagar en Ajustes.

## Modos

Los modos comparten el documento: cualquier objeto de un modo se puede usar y editar en los demás.
Al abrir la app están activos Draw, Form y Pixel; los demás se activan desde la barra de modos
(⌃1…⌃9 para los nueve primeros).

| Modo | Para qué |
| --- | --- |
| **Draw** | Ilustración, logotipos e iconos: pluma, lápiz, pinceles, Formas y figuras, operaciones booleanas, degradados, mallas y edición de nodos. |
| **Form** | Publicaciones de varios Lienzos: marcos de texto enlazados, Lienzos maestros, estilos de párrafo y de carácter, columnas, notas, índices y tablas de contenido. |
| **Pixel** | Fotografía y pintura: capas de píxeles, pinceles, selecciones, clonar, ajustes y filtros. |
| **AI** | Un asistente junto al documento: ve el Lienzo y lo cambia por ti (formas, textos, colores, códigos y fórmulas); cada cambio se puede deshacer. La clave se guarda en el llavero (macOS) o en un archivo privado. |
| **Board** | Tablas con nombre, filas, columnas, cabecera y estilo: combina y divide celdas; cada celda guarda texto, fórmulas, imágenes o gráficos. |
| **Chart** | Gráficos de datos desde una tabla: columnas, barras, líneas, áreas, sectores, dispersión y más, con ejes, leyendas, etiquetas, tendencias y barras de error. |
| **Code** | Códigos de barras y bidimensionales (QR, Data Matrix, PDF417, Aztec, EAN, UPC, Code 128 y más) como objetos vectoriales editables. |
| **Deck** | Presentaciones con zoom: vistas sobre un Lienzo grande que la cámara recorre; se proyectan desde la app o se exportan a una página web. |
| **Graph** | Diagramas que se ordenan solos: mapas mentales, organigramas, flujos, árboles, redes, Gantt, Ishikawa, Venn, entidad-relación, UML y más. |
| **Font** | Fuentes tipográficas: un Lienzo por glifo, métricas, interletrado y vista previa; importa fuentes y las exporta en TTF, OTF o WOFF. |
| **Math** | Fórmulas y ecuaciones editables en el Lienzo (fracciones, raíces, sumatorios, integrales, matrices…) y sus gráficas. |
| **Pack** | Embalajes a medida: cajas, bandejas, sobres, bolsas y poliedros con corte, hendido, pegado y sangrado, la caja plegada en 3D y el troquel en PDF, DXF o SVG. |
| **Stitch** | Bordados con cualquier objeto del Lienzo: relleno, satén y corrido, vista de hilo, simulación puntada a puntada y archivos DST, PES, PEC, JEF y EXP. |
| **Trace** | Vectorizado de imágenes: fotos, dibujos y logotipos convertidos en curvas editables, con vista previa al momento. |

En todos los modos: rellenos uniformes, degradados, mallas, patrones y texturas; contornos con
puntas de flecha, esquinas, trazos de varias líneas y grosor variable; transparencia, sombra,
extrusión, envoltura y perspectiva; modos de color RGB, CMYK, LAB, gris y HDR con perfiles ICC y
prueba en pantalla; tintas planas.

## Archivos

YA! Design guarda en **PDF** (PDF/X-4 por omisión): cualquier visor muestra sus Lienzos y el
mismo archivo lleva dentro el documento editable, así que al abrirlo de nuevo se sigue trabajando
con capas, textos y estilos. Además:

- **Abre** PDF, SVG, AI, EPS, PS, CDR, CMX, DXF, EMF, WMF, ODG, imágenes (PNG, JPEG, TIFF, WebP,
  AVIF, JPEG XL, GIF, BMP…), textos con sus estilos (DOCX, ODT, RTF, TXT) y fuentes.
- **Exporta** a PDF, SVG, AI, EPS, PS, CDR, CMX, WMF, EMF, DXF, PLT, PNG, JPEG, HEIF, WebP, AVIF,
  JPEG XL, TIFF, GIF, ICO, ICNS y otros mapas de bits, y empaqueta proyectos.
- **Imprime** con preimpresión completa: separaciones CMYK, tramas, imposición, mosaico, sangrado,
  marcas de corte y registro, y una vista previa de impresión en la propia ventana.

## Con YA! Font

YA! Design forma parte de la misma familia que YA! Font, el gestor de fuentes: las fuentes que YA! Font activa aparecen al momento en la lista de fuentes; las que le
faltan a un documento se piden al sistema y YA! Font las ofrece; **Archivo ▸ Gestionar fuentes en
YA! Font** lo abre, y YA! Font puede leer los documentos de YA! Design para ver qué fuentes usan.

## Instaladores

Hay **un instalador por sistema, universal**: lleva dentro YA! Design compilado para los dos
procesadores de ese sistema y, al instalarse, usa el del equipo. No hay que elegir versión.

| Sistema | Instalador | Lleva | Cómo elige |
| --- | --- | --- | --- |
| macOS 10.15 o posterior | `YA-Design-<versión>-macOS.dmg` | Apple Silicon e Intel en una sola app | macOS abre la mitad de su procesador |
| Windows 10 y 11 (64 bits) | `YA-Design-<versión>-Windows-Setup.exe` | x64 y ARM64 | el instalador mira el procesador e instala solo ese |
| Linux (Debian, Ubuntu y derivados) | `yadesign_<versión>_all.deb` | amd64 y arm64 | al instalarse deja solo el del procesador del equipo |
| Android | `YA-Design-<versión>-Android.apk` | ARM64 y x64 | Android instala la parte de su procesador |
| iPhone y iPad (iOS y iPadOS 15 o posterior) | `YA-Design-<versión>-iOS.ipa` | ARM64 | el mismo paquete sirve para los dos |

GitHub los crea en cada envío y prueba cada uno instalándolo; las versiones etiquetadas `v…`
(por ejemplo `v0.3.0`) quedan publicadas en **Releases** con el título «YA! Design 0.3.0». Cómo
publicar el proyecto con GitHub Desktop, paso a paso: [SUBIR-A-GITHUB.md](SUBIR-A-GITHUB.md).

Para crearlos en un ordenador, con el código descargado, en la carpeta del proyecto (el resultado
queda en `target/dist`):

| Sistema | Qué hace falta | Orden |
| --- | --- | --- |
| macOS | Rust y las herramientas de Xcode (`xcode-select --install`) | `packaging/macos/build-dmg.sh` |
| Windows | Rust, Visual Studio Build Tools con «Desarrollo para el escritorio con C++» y el componente «Herramientas de compilación de MSVC para ARM64», e Inno Setup 6.3 o posterior (el script lo instala si falta) | `powershell -ExecutionPolicy Bypass -File packaging\windows\build-installer.ps1` |
| Linux | Rust, `sudo apt install gcc-aarch64-linux-gnu` (o `gcc-x86-64-linux-gnu` en un equipo ARM) | `packaging/linux/build-deb.sh` |
| Android | `cargo install cargo-apk --version 0.10.0`, el SDK y el NDK de Android y una clave de firma en `CARGO_APK_RELEASE_KEYSTORE` y `CARGO_APK_RELEASE_KEYSTORE_PASSWORD` | `cargo apk build -p yadesign-mobile --release` (deja `target/release/apk/YADesign.apk`) |
| iPhone y iPad | Rust y Xcode (con el SDK de iPhone y iPad), en un Mac | `packaging/ipados/build-ipa.sh` |

Cada script compila las dos versiones primero; con `--no-build` (`-NoBuild` en Windows) usa las ya
compiladas. Para comprobar un instalador: `packaging/macos/check-dmg.sh`,
`sudo packaging/linux/check-deb.sh`, `packaging\windows\check-installer.ps1` (lo instala, mira que
el programa sea el del procesador del equipo, que arranque, y lo desinstala) y
`packaging/ipados/check-ipa.sh` (abre el .ipa y revisa el programa, la versión, los iconos y la
firma).

**Al abrirlo por primera vez.** Los instaladores aún no van firmados con un certificado de Apple
o de Microsoft, así que el sistema avisa una vez:

- **macOS:** arrastra YA! Design a Aplicaciones y ábrelo. Si macOS dice que no puede comprobar
  el desarrollador, abre **Ajustes del Sistema ▸ Privacidad y seguridad** y pulsa **Abrir
  igualmente** junto al aviso de YA! Design. Con un certificado «Developer ID Application» en el
  llavero, `APPLE_SIGNING_IDENTITY="Developer ID Application: …" packaging/macos/build-dmg.sh` lo
  firma con él.
- **Windows:** si aparece «Windows protegió su PC», pulsa **Más información ▸ Ejecutar de todas
  formas**. El instalador deja elegir entre instalar para todos los usuarios o solo para ti.
- **Linux:** `sudo apt install ./yadesign_<versión>_all.deb` (también funciona con doble clic en
  las tiendas de aplicaciones que abren paquetes .deb). YA! Design aparece en el menú de
  aplicaciones y como la orden `yadesign`. Necesita glibc 2.35 o posterior (Ubuntu 22.04, Debian 12
  o más recientes).
- **iPhone y iPad:** el `.ipa` lleva una firma local (ad hoc): lo instalan AltStore, Sideloadly o
  TrollStore, y Xcode o Apple Configurator con una cuenta de Apple (la gratuita sirve para tus
  propios dispositivos; la App Store pide la cuenta de desarrollador). Los documentos aparecen en
  la app Archivos, en **En mi iPhone/iPad ▸ YA! Design**.

En Android e iOS la app abre y guarda en su carpeta de documentos.

### Si venías de PressCraft

YA! Design se llamaba antes PressCraft. Abre sus documentos (los PDF y los `.presscraft`, y los
que guarda los sigue marcando igual, así que YA! Font y las versiones anteriores los reconocen);
sigue usando la carpeta de ajustes que ya tenías (archivos recientes, fórmulas guardadas,
diccionarios personales…) y la clave de la IA guardada en el llavero. En Windows el instalador actualiza la
instalación anterior; en Linux el paquete `yadesign` sustituye al paquete `presscraft`. En macOS,
Android, iPhone y iPad es una app nueva (otro identificador): se puede borrar la anterior.

## Compilar y comprobar

Requiere Rust 1.85 o posterior.

```sh
cargo run --release                 # abre la app (macOS, Windows o Linux)
cargo run -- --selftest             # comprueba los motores sin abrir ventana
cargo test --lib                    # las pruebas de cada parte
cargo run -- --screenshot a.png     # abre, dibuja, guarda una captura y sale
cargo run -- --studio draw          # abre una muestra en ese modo (draw, form, pixel…)
cargo run -- --version              # dice la versión
# Cada herramienta, probada en el Lienzo con el ratón simulado (con la pantalla encendida):
YADESIGN_TEST=alltools cargo run --release -- --studio draw
# Que nada se salga de su paleta o su ventana, en cada modo:
YADESIGN_TEST=overflow cargo run --release
```

En macOS, el programa abierto suelto (`target/debug/YADesign`) se vuelve a abrir desde
`YA! Design.app` a su lado, para que el sistema y YA! Font lo reconozcan (`app.yadesign`);
`YADESIGN_NO_BUNDLE=1` lo evita.

## Estructura

- `src/lib.rs` — la app entera como biblioteca; `src/main.rs`, el programa de escritorio;
  `mobile/`, el paquete de Android; `src/brand.rs`, el nombre y las carpetas de la app.
- `src/model.rs`, `src/model_ext.rs` — el documento; `src/fileio.rs`, `src/export.rs`,
  `src/pdfwrite.rs`, `src/pdfread.rs` — guardar, abrir y exportar.
- `src/render.rs`, `paints.rs`, `strokes.rs`, `vfx.rs` — el dibujo (tiny-skia).
- `src/tools.rs`, `interact.rs`, `interact2.rs` — herramientas y Lienzo.
- `src/topbar.rs`, `sidebar.rs`, `palettes.rs`, `theme.rs` — la ventana y su aspecto.
- Un archivo por modo: `trace.rs`, `graph.rs`, `chart.rs`, `tablemode.rs` (Board), `pack.rs`,
  `stitch.rs`, `codes/`, `mathui.rs`, `aimode.rs`, `fontmode.rs`, `deck.rs`, con su interfaz.
- `src/selftest.rs` — las comprobaciones de `--selftest`.
- `packaging/` — los instaladores de cada sistema y sus comprobaciones;
  `.github/workflows/build.yml`, la compilación en GitHub.

## Créditos y licencia

Los iconos de la interfaz son de [Lucide](https://lucide.dev) (licencia ISC, texto completo en
`assets/icons/LICENSE-lucide.txt`), más iconos propios dibujados con el mismo trazo. La licencia
de YA! Design la elige su autor antes de publicar el repositorio.
