# Informe de viabilidad · BLES00532

**El ELF aportado se tradujo, compiló y enlazó para Windows x64** con
PS3Recomp e85647a. La versión optimizada reproduce la introducción con imagen. El contenedor SELF de
la ISO sigue siendo la referencia de metadatos. El ELF es una entrada separada.

## Qué se ha medido

| Dato del disco | Lectura | Interpretación |
|---|---|---|
| Identificador | BLES00532, APP_VER 01.00 | Edición europea de PS3 |
| Formato | SELF con ELF64, PowerPC big-endian | Arquitectura esperada por la herramienta PPU |
| Estructura | 8 cabeceras de programa y 36 secciones | 7 secciones marcadas como ejecutables |
| Cargas con datos | 11 140 064 y 1 105 536 bytes | Ambas marcadas con request_encryption = 1 |
| Entrada | 0xB345B8 | A 16 bytes del comienzo de la sección 27 |
| Sección 27 | 0xB345A8, 432 472 bytes | Candidata a tabla de descriptores de función (OPD) |
| Símbolos | 0 tablas SYMTAB o DYNSYM | Los nombres de funciones no están disponibles por esa vía |
| Datos por hilo (TLS) | 8 bytes iniciales, 348 en memoria | Comprobar inicialización al arrancar |
| Parámetros PRX | PT_PROC_PRX_PARAM presente | 250 importaciones de 21 bibliotecas |

La [descripción del formato SELF](https://www.psdevwiki.com/ps3/SELF#Segment_Extended_Header)
define el indicador de cifrado. La inspección usa la posición física de las
secciones que declara SELF y contrasta la entrada con los lectores de cabeceras
y la función [find_opd de PS3Recomp](https://github.com/sp00nznet/ps3recomp/blob/e85647a33ce5f9391788f0e3f52ab395a7fe6a89/tools/ppu_loader.py).
Las ocho cabeceras de programa y las 36 cabeceras de sección del ELF aportado
coinciden byte a byte con las del SELF. Esto confirma la estructura, sin
certificar que todo el contenido sea idéntico.

## Análisis del ELF y compilación de prueba

El cargador resolvió el descriptor 0xB345B8 al código 0x10230, con TOC
0xBA5F00. Leyó 54 059 descriptores OPD con 36 348 destinos distintos.
El traductor separó 12 554 funciones adicionales mediante heurísticas,
incorporó 250 puentes a servicios de PS3 y añadió dos puntos de entrada
internos. El total de 49 154 funciones generadas incluye estos auxiliares.

Se generaron 65 archivos C++ para la PPU y se registraron las 12 imágenes
SPU encontradas dentro del ELF. Estas son imágenes estáticas. Aún se desconoce
si el juego solicita otras tareas durante la ejecución.

La comparación estática de identificadores de importación con la tabla HLE
generada y los registros de ppu_fs.cpp y ppu_sysprx.cpp encontró 198 de 250.
Las 52 restantes requieren revisión. Un registro puede ser provisional.

| Biblioteca | Registros detectados | Importaciones |
|---|---:|---:|
| cellAudio | 6 | 6 |
| cellSpurs | 22 | 22 |
| sys_fs | 18 | 18 |
| cellGcmSys | 17 | 18 |
| cellMic | 8 | 12 |
| cellUsbd | 4 | 10 |

El código generado contiene 3 198 marcas TODO de tipo .word en 168 funciones.
Pueden incluir datos entre instrucciones. Hay que contrastarlas con las rutas
ejecutadas antes de considerarlas errores de traducción.

### Repetir la compilación local

Desde una consola de desarrollo x64 de Visual Studio con Clang, Ninja, CMake
y el entorno Python del proyecto disponibles, ejecutar en PowerShell desde la
raíz. El límite exclusivo de código 0xA142F0 es el final de la última sección
ejecutable de esta edición. Revisarlo si cambia la imagen.

~~~powershell
$env:Path = "$PWD\local\llvm-22\bin;$PWD\.venv\Scripts;$env:Path"
$sdk = "$PWD/references/ps3recomp"
$work = "$PWD/build/bles00532"
$elf = "$PWD/local/EBOOT.ELF"
$analysis = "$PWD/local/analysis"
python "$sdk/tools/ppu_loader.py" $elf -o $analysis
python -X utf8 "$sdk/tools/ppu_lifter.py" $elf --functions "$analysis/EBOOT.functions.json" --hle-stubs "$analysis/EBOOT.imports.json" --insn-patches "$PWD/native/multistream_queue.json" --code-end 0xa142f0 --jobs 4 --chunks 64 -o "$work/ppu"
$archive = "$PWD/local/bles00532/disc/PS3_GAME/USRDIR/gen/main_ps3_2.ark"
python "$sdk/tools/build_spu_workloads.py" --input $elf --input $archive --lifted "$work/spu-fast" --out "$work/spu-fast/spu_workloads.c" --lifter "$PWD/tools/lift_spu.py"
cmake -S "$sdk/templates/project" -B "$work/optimized" -G Ninja "-DRECOMP_DIR:PATH=$work/ppu" "-DSPU_DIR:PATH=$work/spu-fast" "-DPORT_EXTENSIONS=$PWD/native/boot.cmake" -DCMAKE_C_COMPILER=clang-cl -DCMAKE_CXX_COMPILER=clang-cl -DCMAKE_BUILD_TYPE=Release "-DCMAKE_CXX_FLAGS_RELEASE=/O2 /DNDEBUG /bigobj"
cmake --build "$work/optimized" -j 6
~~~

La primera compilación de la plantilla del SDK produjo build/bles00532/native/MyGameRecomp.exe
(164 545 024 bytes, AMD64). Se desactivó la optimización de C++ para esta
prueba. Clang emitió advertencias, incluidas operaciones de punteros y
accesos a búferes en código generado y del SDK. El lanzador Rust ejecuta la plantilla como un proceso separado.

El lanzador usa ahora build/bles00532/optimized/MyGameRecomp.exe. El perfil
Release de Cargo solo afecta al supervisor en Rust. La opción /O2 de CMake
optimiza el código de la PPU generado por el SDK.

Si la PPU se generó antes de incorporar `native/multistream_queue.json`,
repetir la orden de `ppu_lifter.py` y volver a configurar CMake. El traductor
comprueba la instrucción original en el ELF de BLES00532 y genera ambas
variantes de la comparación. El port selecciona la cola de cuatro bloques
en Windows. CMake comprueba que se haya generado el selector.

La integración tools/lift_spu.py identifica por huella las imágenes del
mezclador, sus dos efectos de audio y Bink. Los efectos usan `--reloc`
para ejecutarse dentro del espacio local del mezclador. Si una compilación
anterior produjo efectos con direcciones fijas, repetir la orden de
`build_spu_workloads.py` y volver a configurar CMake. El traductor
pide puntos de reentrada después de llamadas y registra
los destinos de cinco tablas de saltos del decodificador. Repite la traducción
hasta resolver las ramas que cruzan los nuevos límites de función. La
validación de cobertura del SDK sigue activa. Verificar que inventory.json
dentro de spu-fast indica complete=true y 13 programas registrados.

## Validación en Windows

Se compiló la biblioteca ps3recomp_runtime.lib v0.20.0 en Release con
clang-cl 22.1.8, Visual Studio Build Tools 2022, Ninja y CMake. Los binarios de
LLVM están en local/llvm-22 y los paquetes de Python 3.12 en .venv. Se verificó
el instalador de LLVM con el SHA-256 fijado en la
[configuración de integración de PS3Recomp](https://github.com/sp00nznet/ps3recomp/blob/e85647a33ce5f9391788f0e3f52ab395a7fe6a89/.github/workflows/windows.yml).
El comando modifica PATH únicamente dentro de la sesión de prueba.

~~~powershell
.\tools\check_native.cmd full
.\.venv\Scripts\python.exe tools\inspect_disc.py ..\beatles-rock-band-ps3.iso --check-sdk
~~~

- El primer comando genera un ELF PPC64 sintético de dos instrucciones,
  resuelve su descriptor y su TOC, genera código con ppu_lifter y lo compila
  como C++20, necesario por los enlaces extern "C" del archivo generado.
  El ejecutable de prueba verificó cuatro entradas, incluido desbordamiento
  sin signo. La biblioteca se construye aparte. La prueba invoca directamente
  la función traducida y no arranca los servicios de PS3.
- El modo full también comprobó la compilación de seis unidades de arranque
  PPU sin errores, las 15 pruebas SPU originales sin adaptar y cuatro pruebas
  del lector. Hubo advertencias de compilación en código de terceros, incluidas
  dos por resultados ignorados en funciones auxiliares de multiplicación.
- El segundo comando actualiza local/disc.json. El SHA-256 de la ISO coincide
  con el de la inspección inicial. Esta ejecución no valida audio, vídeo ni
  rendimiento del juego.

## Otros proyectos y decisiones que podemos probar

| Referencia | Hallazgo | Aplicación |
|---|---|---|
| [Rock Band 3, Wii](https://rb3dx.milohax.org/decomp/) | La decompilación recupera clases de Harmonix. La [recompilación band3](https://github.com/ihatecompvir/band3_recomp) usa ReXGlue. | Buscar responsabilidades equivalentes, sin trasladar direcciones o estructuras binarias. |
| [inFAMOUS, PS3](https://github.com/bucketcomps/infamous) | Comprueba las funciones reconstruidas individualmente, por coincidencia binaria o comportamiento. | Exigir a cada sustitución un caso de prueba que falle con una función vacía. |
| [Tornado Outbreak, PS3](https://github.com/sp00nznet/tornado/blob/2cc6c0fb660b62aab235e06ac8e0fa64106ec265/docs/progress.md) | El equipo documentó una espera indefinida al dejar tareas SPURS de audio sin ejecutar. | Registrar envío, finalización y espera de tareas antes de atribuir un bloqueo al dispositivo de sonido. |
| [Tokyo Jungle, PS3](https://github.com/sp00nznet/tokyojungle/blob/5b7cc00ca1169edae75888611ce0752b538bfbe2/docs/TECHNICAL.md) | Separa importaciones de arranque, gráficos, audio, entrada y SPU. | Clasificar cada dependencia por el primer hito que impide alcanzar. |

### Referencia de ritmo

En el código de Wii, [MasterAudio::GetTime](https://github.com/DarkRTA/rb3/blob/5e34ff1a592632fcf7f0f067c56f8e91b403ae92/src/system/beatmatch/MasterAudio.cpp)
suma un desplazamiento al tiempo del flujo. [BeatMaster::Poll](https://github.com/DarkRTA/rb3/blob/5e34ff1a592632fcf7f0f067c56f8e91b403ae92/src/system/beatmatch/BeatMaster.cpp)
calcula la posición de la canción para un tiempo recibido y avisa a los
consumidores. TrackWatcher separa la entrada del instrumento. Son hipótesis de
trabajo para esta edición. La primera comparación útil es medir por separado el
reloj de muestras, la posición musical y la marca temporal de entrada tras una
pausa, un salto y un cambio de frecuencia de cuadros.

## Arranque real

Consultar el [registro de diagnóstico](arranque.md) para la preparación del disco,
los cambios posteriores a la primera compilación y las limitaciones observadas.
