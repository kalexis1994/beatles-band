# Primer arranque de BLES00532

El ejecutable optimizado muestra los logotipos y la introducción en color.
Tras elegir «Saltar calibración» se puede navegar por el menú principal y entrar en Extras.
Falta comprobar la calibración completa y la jugabilidad.

## Disco y almacenamiento

Se verificó la huella SHA-256 de la ISO contra local/disc.json. Se extrajeron
PS3_GAME y PS3_DISC.SFB usando la vista ISO 9660, sin el actualizador de sistema.
Se contrastaron los tamaños de los 21 archivos (4 538 881 892 bytes en total)
y la huella de EBOOT.BIN. El ELF independiente se pasó como argumento al proceso.

Para preparar un árbol nuevo en PowerShell desde la raíz del repositorio.

~~~powershell
& 'C:\Program Files\7-Zip\7z.exe' x -tIso -aos '-olocal\bles00532\disc' '..\beatles-rock-band-ps3.iso' PS3_GAME PS3_DISC.SFB
~~~

Tras la [compilación con la extensión de arranque](viabilidad.md), ejecutar
desde la raíz con el lanzador Rust. El límite por defecto es de 75 segundos.
Acepta de 1 a 300 segundos. La prueba comprobó que el proceso abre main_ps3.hdr
y las diez partes ARK del disco.

~~~powershell
cargo run --locked -p boot-check -- 90
~~~

| Variable del proceso | Destino bajo local/bles00532 |
|---|---|
| PS3_VFS_ROOT | disc, raíz que contiene PS3_GAME |
| PS3_HDD0_ROOT | hdd0, datos y partidas |
| PS3_HDD1_ROOT | hdd1, caché |
| PS3_DEV_FLASH | flash, vacío en estas pruebas |

Cada ejecución trabaja en una carpeta propia dentro de runs y conserva
stdout.log, stderr.log y status.txt. El supervisor revisa cada 100 ms el tiempo
y el tamaño de los registros. Si alguno supera 32 MiB, detiene el proceso.
Las capturas opcionales no cuentan para ese límite. El código 124 indica
que expiró el plazo. Estas rutas separan los datos del juego del repositorio
y de otras instalaciones. El proceso sigue siendo un ejecutable nativo con
los permisos del usuario.

## Bloqueos reproducidos y cambios

1. La plantilla usaba el identificador BLES00000. El adaptador de arranque
   llama a cellGame_init_from_paramsfo. El juego recibe BLES00532 y categoría DG.
2. La plantilla enlazaba las imágenes SPU sin registrar sus funciones. La
   llamada a spu_register_all resolvió el primer fallo de despacho, con huella
   9CF0F63B3A397CD2. Se usa PORT_EXTENSIONS sin modificar el SDK.
3. La tarea de mezcla saltó a 0x36610 en la memoria local de SPU. Las ocho
   primeras palabras coinciden con las del tercer ELF SPU, desplazamiento 0x90.
   SPU_INTERP_UNLIFTED=1 habilita la interpretación de esos saltos sin destino
   traducido. La espera de la señal 0x00D2D180 pasó de BLOCKED a WAKE.
   Es un recurso provisional que puede tener coste de rendimiento.
4. Dos tareas de la introducción solicitaron la misma imagen de 124 429 bytes,
   huella 45043DC041571FC5. Se encontró en main_ps3_2.ark, posición 0x1C511BE.
   Se añadió el archivo a la generación SPU. Se registraron 13 imágenes y 26
   entradas contando las variantes de huella. Las dos tareas se despacharon.

## Referencia inicial con /Od

En la prueba de 90 s, boot-1798245788608, comenzaron Bink Audio Thread y Bink IO
Thread. Tras el inicio de Bink, el contador de cambios de búfer pasó de 5090 a
5260 entre 30 735 y 87 688 ms de su propio reloj. Son aproximadamente tres
cambios por segundo. Es una medida de envíos, no de fotogramas visibles.
El puerto 1 registró 51 arranques y 50 paradas. Hubo ocho transferencias MFC
rechazadas con tamaño cero y ocho importaciones sin resolver (USB, HTTP y
configuración audiovisual). Se detectó la ausencia de flashMP3.pic. El intento
de abrir patch_ps3.hdr también falló y el juego continuó con los datos del disco.

La prueba adicional de 60 s, boot-1798245886089, activó RSX_LIVE_DRAW=1.
Se observaron 100 cambios en 31 469 ms durante Bink y 26 paradas del puerto 1.
Las capturas tampoco mostraron imagen útil. Ninguna de las dos pruebas volvió a
registrar fallos de despacho SPU. No se ha aislado una causa única del problema.

## Recorrido de un fotograma

1. Las dos tareas SPU de Bink producen una textura de luminancia de 1280×720
   y dos de crominancia de 640×360. La traza de enlaces muestra el formato
   0xA1 y las unidades 0, 2 y 3 en memoria principal.
2. El flujo de comandos RSX incluye los vértices en el método INLINE_ARRAY
   (0x1818). La ruta original enlazaba las texturas pero su contador de
   llamadas de dibujo se quedaba en 12. Desactivar SCREEN_AS_TEX y compilar
   con /O2 dejó la pantalla negra.
3. En Windows el adaptador de la plantilla inicializa RSX Live Draw sobre la
   ventana del SDK y desactiva la presentación GDI. El motor recibe el flujo
   RSX, resuelve los planos por la tabla de E/S y las superficies locales por
   la dirección de VRAM. El paso de presentación entrega a Direct3D 12 el
   búfer actual de cellGcmGetCurrentDisplayBufferId.
4. En las capturas de salida se distinguen logotipos e imágenes sucesivas de
   la introducción. Para repetirlas, definir LD_FRAME_DUMP=. y
   LD_FRAME_DUMP_EVERY=200 en el entorno del lanzador. Cada captura PPM
   ocupa unos 2,8 MB dentro de la carpeta de la ejecución.

## Cadencia y audio

El hilo principal esperaba la respuesta de la SPU en un bucle de sondeo
con retorno en 0x009B7F94. SPU_INTERP_STATS=2 reveló millones de instrucciones
interpretadas del decodificador. Las tablas están en 0x873C, 0xCB14, 0x10954,
0x12054 y 0x12924. Las tres últimas usan saltos por r7 que el traductor
clasificaba como retornos. La receta de compilación está en
[viabilidad](viabilidad.md).

El mezclador Multistream reutiliza dos posiciones de memoria local para
cargar complementos. Para las imágenes CE4A y A9C7 se recompila la entrada
de proceso con direcciones relativas. El adaptador comprueba el llamador,
la posición y la firma de la imagen en cada llamada. Al volver restaura la
base del mezclador. Las demás llamadas siguen la ruta del SDK, por lo que
se mantiene `SPU_INTERP_UNLIFTED=1`.

Cada bloque de 256 muestras a 48 kHz da al productor 5,33 ms. La impresión
síncrona de cada señal de SPURS puede agotar ese plazo cuando la salida
estándar va a una tubería. El adaptador entrega la señal directamente a
`spu_taskset_signal_task` y deja los diagnósticos periódicos fuera de esa ruta.
Para comprobarlo, saltar la intro con Espacio, entrar al menú, navegar y
repetir la prueba con la salida redirigida. Revisar las ventanas de cinco
segundos de `[audio-rate]` durante la reproducción continua y distinguirlas
de los silencios de las transiciones.

En BLES00532 el productor de Multistream escribe en un anillo de ocho
bloques. El hilo de Windows puede consumir los dos bloques que el productor
original mantiene por adelantado mientras este espera a que lo reanuden.
En una traza en segundo plano, WASAPI aún tenía 800 muestras disponibles
cuando el mezclador encontró el siguiente bloque vacío. El productor terminó
de escribirlo un ciclo después de que se leyera.

En Windows se preparan hasta cuatro bloques. La regla de traducción de
`native/multistream_queue.json` permite escribir mientras la distancia
`(escritura - lectura) mod 8` sea menor que cuatro. Se conservan los
cursores, la frecuencia de muestreo y el puerto independiente de Bink.
La reserva adicional de dos bloques equivale a 10,67 ms a 48 kHz y se
mantiene constante al cambiar de ventana. Conviene tenerla en cuenta al
calibrar. Las pruebas nativas traducen una función sintética y comprueban
las 64 combinaciones de lectura y escritura con cada límite.

En Windows, WASAPI puede liberar espacio para varios bloques a la vez. El
adaptador de `native/windows_audio_clock.h` usa el planificador
`audio_pace.h` de PS3Recomp para separar los avances del cursor. Mide el
tiempo con el contador de rendimiento de Windows y vuelve a consultar el
dispositivo después de esperar. El hilo de mezcla posee el temporizador y
lo libera al salir. Si el sistema no admite el temporizador de alta
resolución, espera con `Sleep`. La ruta sin dispositivo sigue a cargo del SDK.

La versión actual del SDK no expone un callback para ese punto del bucle
de Windows. CMake genera una unidad de compilación privada en el directorio
de build e inserta la llamada al planificador antes de consumir cada bloque.
Al actualizar el SDK hay que revisar `native/windows_audio_clock.cmake` si
cambia el bucle. La compilación verifica ese punto de integración y las
pruebas de `tools/check_native.cmd full` simulan lecturas por pares y una
pausa larga del sistema.

El lanzador activa GCM_FLIPCOUNT y AUDIO_RATE, y limita las trazas por espera.
El contador de cambios de búfer puede incluir repeticiones de una misma imagen.
Para evaluar los cortes hay que revisar los bloques vacíos después de un bloque
con sonido (holes), el silencio y las paradas de puerto durante la reproducción.
Las pruebas automáticas usaron PS3_MUTE=1, que silencia la salida al dispositivo
después de la mezcla. El lanzador deja el audio habilitado por defecto.

En boot-1798247231138 (64 s, PAD_NO_KEYBOARD=1 para evitar saltar la intro),
el contador pasó de 5 840 a 7 510 entre 19 359 y 63 750 ms. Son 37,6 cambios
por segundo durante 44,4 s de Bink. La última muestra de Live Draw registró
3 374 grupos recibidos y 3 374 ejecutados. El puerto 1 arrancó una vez y
permaneció activo. Tras el intervalo de arranque, ocho mediciones consecutivas
registraron 0 % de silencio, cero huecos y cero pérdidas. Las capturas de
la introducción cambian entre muestras. Falta verificar la sincronía de
oído y medir la cadencia de imágenes únicas durante la secuencia completa.

## Resolución de las pruebas en Windows

La salida de referencia es 1920×1080. Antes de arrancar el juego,
`native/live_display.cpp` configura el modo 1080p de `cellVideoOut` y
crea la ventana y la superficie de presentación al mismo tamaño. Para
verificarlo, comprueba que las dos llamadas a `SetDisplayBuffer` indican
1920×1080 y que la cabecera de las capturas de `LD_FRAME_DUMP` coincide.
La resolución original de las texturas de Bink es independiente de la
resolución de salida. Las mediciones históricas anteriores a este cambio
se hicieron a 720p.

## Menú principal después de la calibración

La transición reveló dos fallos independientes en BLES00532.

- La carga de `/dev_flash/sys/external/flashMP3.pic` falla con la carpeta de
  firmware vacía. El mezclador SPU 491935361 saltaba a una entrada vacía
  en 0x19F00 y se detenía. La PPU quedaba esperando el evento 0x00D2D180.
  El adaptador reconoce las llamadas con retorno en 0x6E44 o 0x6EC4 y
  comprueba la disposición de la memoria local. Si la entrada está vacía,
  `spu-services` decodifica una trama MP3 con Symphonia, conserva el estado
  por destino DMA y devuelve PCM de 16 bits en planos big-endian. El aviso
  original de carga puede seguir apareciendo antes de la línea `[mixer]`.
- Con el mezclador activo, la PPU repetía el bucle de 0x0053C228 y recibía
  0x8041090A al consultar el evento 0x0002. La implementación predeterminada
  de `cellSpursQueuePushBody` devolvía éxito sin publicar el mensaje. La
  opción experimental `SPURS_QUEUE_PUSH` permitió aislar el problema, pero
  al llenarse la cola inversa, el productor seguía dormido tras la lectura.
  Se implementaron las operaciones no bloqueantes para las dos colas de
  100 mensajes de 4224 bytes con una tarea SPU. Se copia el mensaje y se
  actualiza la cabecera bajo el bloqueo de GETLLAR/PUTLLC. Al liberar el
  bloqueo se avisa a la tarea que esperaba datos o espacio. Una consulta
  sin consumo conserva tanto el índice como la espera.

La extensión `native/boot.cmake` integra ambos adaptadores. No hace falta
activar `SPURS_QUEUE_PUSH`. Las pruebas sintéticas de Rust y
`tools\check_native.cmd full` cubren las colas, el códec y su ABI.

En `boot-1798250887159` se probó la compilación optimizada normal, con
`PS3_MUTE=1` y entradas de mando programadas. Tras omitir la calibración
se vio «Juego rápido» en el fotograma 6110. Cuatro pulsaciones hacia abajo
llevaron a «Extras». Se abrió el submenú (8970) y se volvió al principal
(9880). La prueba finalizó al cumplirse el límite de 101 segundos.

### Repetición de audio en el menú

La salida podía mantener 187,5 bloques por segundo y reproducir fragmentos
repetidos. Para distinguir ambos fallos se compararon ventanas de 32 bytes
del PCM que lee el mezclador. El desfase dominante era de 2048 bytes por
canal, equivalente a 1024 muestras de 16 bits o 23,2 ms a 44,1 kHz.

El flujo de BLES00532 comprueba `CELL_SPURS_TASK_ERROR_AGAIN` (0x80410901)
tras intentar publicar un mensaje (0x0053CDE4) o consultar la respuesta
(0x0053CE38 y 0x0053CEE8). Si la cola está vacía y se devuelve `BUSY`,
la PPU vuelve a procesar el destino anterior. La consulta del evento en
0x0053CFC8 sí espera `BUSY` y conserva su comportamiento.

Además, entre consultar y retirar una respuesta la SPU puede reservar
la siguiente escritura por DMA. El índice en complemento a uno conserva
la posición previa para calcular la ocupación. La reserva solo impide
avanzar ese extremo. Así se puede retirar la respuesta ya publicada sin
leer datos pendientes ni modificar la reserva de la SPU. El caso inverso
permite escribir sin sobrescribir un mensaje que la SPU todavía lee.

En las primeras 1500 lecturas analizadas hubo 523 con ventanas repetidas
antes del cambio, 217 al corregir el resultado de lectura y ninguna al
corregir también las reservas y el resultado de escritura. Las pruebas
de `spu-services` reproducen la reserva entre consulta y retirada, el
cambio de vuelta del anillo y el límite de capacidad con una lectura activa.

## Portabilidad gráfica

La plantilla de esta revisión elige Direct3D 12 en Windows. En Linux admite
-DPS3RECOMP_RSX_VULKAN=ON y PS3RECOMP_VK_WINDOW=1 para la ventana SDL2.
Para probarlo se necesita compilar el SDK y el código generado en Linux y usar
el toolchain Rust del host (cargo +stable en lugar del perfil MSVC del repo).
Esta ruta aún no se ha probado. Evaluar [wgpu](https://docs.rs/wgpu/latest/wgpu/struct.Backends.html)
para interfaces o un renderizador propio en Rust. Sustituir el backend RSX
requiere implementar el contrato de dibujo y la traducción de shaders del SDK.
