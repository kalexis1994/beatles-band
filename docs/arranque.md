# Primer arranque de BLES00532

El proceso alcanza la introducción. Se oyó audio entrecortado y las capturas
del búfer de presentación salieron negras o casi negras. El menú queda pendiente.
Cada prueba terminó por el límite de tiempo del lanzador.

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

## Diagnóstico pendiente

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

La siguiente comparación útil es medir la misma escena con optimización de
C++ en lugar de /Od, comprobando cuánto tarda la decodificación. Para el vídeo,
comparar una superficie de Bink tras decodificar, la textura que consume RSX y
el búfer presentado en un mismo cuadro. Así se localizará la primera etapa en
la que desaparecen los píxeles. Medir aparte el reloj del puerto de audio.

## Portabilidad gráfica

La plantilla de esta revisión elige Direct3D 12 en Windows. En Linux admite
-DPS3RECOMP_RSX_VULKAN=ON y PS3RECOMP_VK_WINDOW=1 para la ventana SDL2.
Para probarlo se necesita compilar el SDK y el código generado en Linux y usar
el toolchain Rust del host (cargo +stable en lugar del perfil MSVC del repo).
Esta ruta aún no se ha probado. Evaluar [wgpu](https://docs.rs/wgpu/latest/wgpu/struct.Backends.html)
para interfaces o un renderizador propio en Rust. Sustituir el backend RSX
requiere implementar el contrato de dibujo y la traducción de shaders del SDK.
