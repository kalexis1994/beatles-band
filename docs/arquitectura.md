# Decisión provisional · recompilación estática y sustitución selectiva

Objetivo de producto: un ejecutable de Windows x64 que use los datos locales
de PS3 y funcione sin abrir RPCS3. La lógica del juego se compilaría con
antelación. El programa seguiría necesitando servicios equivalentes a los de
PS3 para memoria, hilos, gráficos, audio y entrada.

## Alternativas

| Ruta | Qué se obtiene | Coste y criterio de elección |
|---|---|---|
| Decompilación completa | Código fuente legible y control detallado del motor | Requiere reconstruir tipos, clases y comportamiento, además de portar la plataforma. Conviene si el objetivo principal es mantener el motor completo. |
| Recompilación estática | Código máquina x64 generado a partir de instrucciones de consola | Permite probar pronto el arranque. Conserva convenciones de memoria de PS3 y exige resolver llamadas indirectas, tareas SPU y servicios del sistema. |
| Recompilación con sustituciones selectivas | Un ejecutable nativo y módulos de PC editables | Opción preferida. Reemplazar subsistemas solo cuando una prueba señale fallos de compatibilidad, latencia o mantenimiento. |
| RPCS3 | Una referencia de ejecución si esta edición funciona en el equipo | Útil para contrastar tiempos y capturas. Depender de él para jugar incumple el objetivo. |

La decompilación describe cómo recuperar código legible. La ejecución nativa
depende de cómo se compila y ejecuta ese código. Se puede lograr la segunda sin
terminar la primera. El [proyecto de Rock Band 3](https://rb3dx.milohax.org/decomp/)
explica la inversión de tiempo y eligió Wii por las optimizaciones de otras
ediciones. Falta determinar qué optimizaciones se aplicaron aquí.

## Evidencia de este disco

El contenedor SELF de EBOOT.BIN mide 12 261 632 bytes. La cabecera ELF64
big-endian indica PPC64, ocho cabeceras de programa y dos segmentos PT_LOAD
con datos. El valor de e_entry (0xb345b8) cae dentro del segmento de datos.
Hay que comprobar el descriptor de función y el TOC antes de tratarlo como
dirección de código. La lectura de cabeceras no demuestra acceso al código.

Los dos manifiestos de ReXGlue apuntan a default.xex de Xbox 360. De esos
ports interesa estudiar las pruebas de latencia, el mapeo de periféricos,
la calibración y el ritmo de presentación. No asumir que direcciones, parches,
shaders o binarios sean intercambiables. Las cifras de [audio de TBRBRecomp](https://github.com/ElGuslml/TBRBRecomp/blob/53e7c03909c46fb897370009d30076ee714dae28/docs/audio-latency.md)
corresponden a Rock Band 2.

## Prueba de viabilidad por etapas

1. **Entrada de código.** El [flujo PPU de ps3recomp](https://github.com/sp00nznet/ps3recomp/blob/e85647a33ce5f9391788f0e3f52ab395a7fe6a89/docs/PPU_RECOMP.md)
   requiere un ELF legible. Solo se ha identificado el SELF. Con un ELF disponible,
   verificar correspondencia con el disco, inventariar importaciones, funciones,
   llamadas indirectas e imágenes SPU. Registrar huecos de cobertura.
2. **Arranque mínimo.** Compilar con clang-cl y ejecutar en Windows hasta la
   primera lectura de main_ps3.hdr. Registrar la primera dependencia sin
   implementar. Priorizar tareas SPU que bloqueen ese recorrido. Medir qué
   funciones se ejecutan mediante traducción previa, intérprete o reemplazos.
3. **Menú.** Probar la traducción de RSX a D3D12 y una entrada de teclado.
   Confirmar que el menú responde y que se puede seleccionar una opción.
   Considerar otro backend solo si se identifica un problema reproducible.
4. **Una canción en guitarra.** Registrar con reloj monotónico el avance de
   muestras, entradas y presentación de cuadros. Medir desfase inicial,
   variación y deriva al final a 60 FPS y con otro límite de cuadros. Repetir
   tras pausar y reanudar. Un desfase fijo admite calibración, la deriva exige
   corregir los relojes. Verificar notas, puntuación y fin de canción.
5. **Integración de PC.** Probar instrumentos reales y latencia de salida
   WASAPI. Si el juego usa cellMic, implementar captura para las voces. El
   [código actual](https://github.com/sp00nznet/ps3recomp/blob/e85647a33ce5f9391788f0e3f52ab395a7fe6a89/libs/audio/cellMic.c)
   devuelve siempre que no hay micrófono. Confirmar las interfaces reales
   antes de escribir controladores.

Si los bloqueos se concentran en una biblioteca, reconstruir esa interfaz en
C++ y probarla contra el comportamiento observado. Si faltan funciones
indirectas o trabajos SPU esenciales por todo el motor, reevaluar el coste
antes de ampliar la decompilación. Mantener las sustituciones fuera del código
generado para poder repetir la traducción.

## Resultados locales con datos sintéticos

- Lector del disco: tres pruebas unitarias aprobadas.
- ps3recomp, test_ppu_lift.py con MSVC x64: 1 533 comprobaciones aprobadas,
  sin omisiones. test_lift_hooks.py: siete pruebas aprobadas.
- test_spu_program_pipeline.py con GCC 16.1 de MSYS2: la versión original dio
  tres fallos de enlace. Se incluyó tests/spu_ls_watch_fixture.h del propio
  proyecto en una copia temporal de la prueba. Las 15 pruebas pasaron.
  Para repetir desde la raíz en PowerShell, en una sesión con MSYS2 UCRT64:

~~~powershell
$env:Path = "C:\msys64\ucrt64\bin;$env:Path"
python tools/check_spu.py
~~~

El ajuste solo afecta a la prueba. No se ha compilado el juego ni se ha medido
su rendimiento. Hay MSVC, Ninja y CMake en el equipo. Falta localizar o instalar
clang-cl para el flujo de Windows [recomendado por ps3recomp](https://github.com/sp00nznet/ps3recomp/blob/e85647a33ce5f9391788f0e3f52ab395a7fe6a89/.github/workflows/windows.yml).
