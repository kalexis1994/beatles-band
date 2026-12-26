# The Beatles: Rock Band · PS3 a Windows x64

Estudio de viabilidad de un port nativo a partir de la edición de PS3. La rama
principal contiene herramientas de inspección y pruebas. El ejecutable optimizado de Windows muestra los logotipos y la introducción con imagen y audio. Se verificó la [navegación hasta el menú principal y Extras](docs/arranque.md#menú-principal-después-de-la-calibración) en BLES00532.

**[Viabilidad de la edición europea](docs/viabilidad.md)** · [Arquitectura](docs/arquitectura.md)

## Desarrollo en Rust

El [estándar de desarrollo](AGENTS.md) se aplica al código propio del port.
Cargo usa Rust estable con el destino Windows x64 MSVC en este repositorio.
Para compilar necesitas rustup y Visual Studio Build Tools con las herramientas
de C++ para x64 y el SDK de Windows.

- [ps3-executable](crates/ps3-executable/src/lib.rs) lee las cabeceras SELF y
  ELF64 a partir de bytes, sin depender de archivos, procesos o del SDK.
- [inspect-eboot](crates/inspect-eboot/src/main.rs) recibe un SELF por la
  entrada estándar y emite JSON. El inventario de disco invoca esta herramienta
  mediante Cargo. Python coordina 7-Zip, PARAM.SFO y la verificación del SDK.

Las siguientes comprobaciones funcionan sin ISO ni clones de referencia.

~~~powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
~~~

## Ejecutable de Windows

Abre `dist\BeatlesBand.exe` con doble clic para jugar sin el límite de tiempo
del supervisor. El ejecutable busca `local\EBOOT.ELF` y
`local\bles00532\disc\PS3_GAME` en la raíz del proyecto, junto a la carpeta
`dist`. Las partidas y los glifos siguen en `local\bles00532`. La caché de la
sesión se escribe en `local\bles00532\play`. Al abrirlo sin consola, el
diagnóstico de la última ejecución queda en `last-run.log` en esa carpeta.

Después de [configurar la compilación optimizada](docs/viabilidad.md),
puedes regenerar el único archivo de salida desde la raíz con el entorno de
compilación de Visual Studio, CMake, Ninja y Clang activo.

~~~powershell
cmake --build build/bles00532/optimized --target dist -j 6
~~~

## Arranque controlado

Con la copia local y el ejecutable ya preparados, ejecutar desde la raíz.

~~~powershell
cargo run --locked -p boot-check -- 75
~~~

El [lanzador Rust](crates/boot-check/src/main.rs) limita la ejecución a 75 segundos
en este ejemplo. El código 124 indica el corte por tiempo previsto. Los registros
quedan en local/bles00532/runs/. Véase [diagnóstico y montaje](docs/arranque.md).

## Controles de PC

En Windows, los indicadores del juego cambian con el dispositivo activo.
En las listas compatibles, pasa el ratón sobre una opción para resaltarla sin
animación y haz clic para seleccionarla. Enter acepta y Escape vuelve.
Consulta el [mapa de controles y
la exportación de los glifos](docs/controles.md).

## Inspeccionar una copia local

En PowerShell, desde la raíz del proyecto, con Rust, Python 3.11 o superior
y 7-Zip. La opción `--check-sdk` y las pruebas nativas requieren el clon de
PS3Recomp. Las pruebas nativas también usan Clang y Ninja.

~~~powershell
.\.venv\Scripts\python.exe tools/inspect_disc.py ..\beatles-rock-band-ps3.iso --check-sdk
.\tools\check_native.cmd full
~~~

Si 7-Zip está en otra ubicación, añade `--seven-zip "D:\ruta\7z.exe"`.
El lector consulta el directorio ISO 9660, lee PARAM.SFO y EBOOT.BIN en memoria
y calcula el SHA-256 de toda la imagen. Guarda el inventario en
`local/disc.json`. La huella sirve para comparar copias, no certifica su origen.

La imagen examinada contiene 22 archivos, entre ellos 10 partes ARK. Los campos
de PARAM.SFO indican BLES00532 (Europa), APP_VER 01.00 y VERSION 01.01.
Al detectar UDF automáticamente, 7-Zip 26.02 avisa de un error de cabecera y
datos al final. La prueba de lectura con `7z t -tIso` termina correctamente.
Queda sin verificar la vista UDF.

## Referencias locales

Clones independientes bajo `references/`, excluidos de Git. Revisiones usadas
para el análisis, con enlaces al código correspondiente.

- [TBRBRecomp](https://github.com/ElGuslml/TBRBRecomp/tree/53e7c03909c46fb897370009d30076ee714dae28) · 53e7c03. Incluye los tres submódulos directos.
- [thebeatlesrockband-pcport](https://github.com/mercurialw0rld/thebeatlesrockband-pcport/tree/2736d8b4c6282738417789e883fa76203988ec03) · 2736d8b. En este clon se usa `* text=auto !eol` en .git/info/attributes para respetar los finales de línea originales.
- [ps3recomp](https://github.com/sp00nznet/ps3recomp/tree/e85647a33ce5f9391788f0e3f52ab395a7fe6a89) · e85647a. Biblioteca compilada y validación sintética.
- [Rock Band 3](https://github.com/DarkRTA/rb3/tree/5e34ff1a592632fcf7f0f067c56f8e91b403ae92) · 5e34ff1. Clon parcial de las clases de ritmo, audio y archivos de Wii.

Mantener las copias de juego, informes y archivos generados en `local/` o
`build/`. No incluirlos en commits. El disco original puede permanecer fuera del árbol.
