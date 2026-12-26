# Informe de viabilidad · BLES00532

**La arquitectura encaja con PS3Recomp. La copia examinada no se puede pasar
directamente al traductor.** El encabezado extendido de SELF marca como
cifrados los dos segmentos PT_LOAD con contenido. El programa de análisis
solo interpreta metadatos. No hemos obtenido funciones ni ejecutado el juego.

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
| Parámetros PRX | PT_PROC_PRX_PARAM presente | Falta identificar qué módulos importa |

La [descripción del formato SELF](https://www.psdevwiki.com/ps3/SELF#Segment_Extended_Header)
define el indicador de cifrado. La inspección usa la posición física de las
secciones que declara SELF y contrasta la entrada con los lectores de cabeceras
y la función [find_opd de PS3Recomp](https://github.com/sp00nznet/ps3recomp/blob/e85647a33ce5f9391788f0e3f52ab395a7fe6a89/tools/ppu_loader.py).
Si la sección completa estuviera formada por descriptores de ocho bytes,
cabrían 54 059 entradas. Es un límite de capacidad. Quedan por verificar su
contenido, los destinos válidos, los duplicados y las funciones sin descriptor.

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

## Condición para avanzar con el juego

Con un ELF legible y autorizado de esta edición, contrastar los segmentos y la
entrada, resolver el descriptor inicial y el TOC, contar importaciones y
funciones válidas y localizar las tareas SPU. Hasta entonces queda pendiente
la viabilidad del arranque de este título.
