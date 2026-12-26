# Controles de PC en Windows

El lanzador usa el teclado y el ratón de la ventana del juego junto con el
primer mando XInput. El cursor reproduce la flecha central del escenario de
Sullivan, orientada hacia arriba a la izquierda. El dibujo parte de un SVG
de 64 unidades con punto activo en (4, 4). Windows crea una versión de 40 px
a 96 ppp y la ajusta a la escala del monitor. El cursor solo afecta a la
zona cliente del juego.

| Acción | Teclado | Ratón | Xbox |
|---|---|---|---|
| Aceptar | Enter o Z | Izquierdo | A |
| Volver | Escape, Retroceso o X | Derecho | B |
| Start | Espacio | Central | Menú |
| Navegar | Flechas | Rueda vertical | Cruceta |
| Select | Tab | — | Vista |
| Cuadrado y triángulo | A y S | — | X e Y |
| L1 y R1 | Q y W | — | LB y RB |
| L2 y R2 | 1 y 2 | — | LT y RT |

Los clics actúan sobre la selección actual. El juego aún no calcula qué
opción hay bajo el puntero. Alt+F4 o el botón de la ventana cierran el juego.

## Indicadores integrados

El juego decide cuándo aparece cada indicador y mantiene el texto, la posición,
el tamaño, el color y las transiciones. El último dispositivo que envió una
pulsación o un paso de rueda determina qué dibujo aparece. Mover el ratón o
un stick no cambia el perfil. Al perder el foco se libera la entrada de
escritorio. El adaptador respeta los paquetes vacíos de cellPadGetData y
conserva los demás puertos.

En Windows con RSX Live Draw y el modo de constantes `buffered` predeterminado,
el port reconoce por contenido la fuente de botones de BLES00532. Sus 17
casillas identifican las acciones. La GPU evalúa los contornos del SVG por
fragmento dentro del dibujo original. La imagen del disco sirve para
identificar la fuente. Las demás fuentes y el modo de diagnóstico `literal`
conservan el dibujo del juego. Se eliminó la guía flotante y su atajo F1.

XInput por sí solo no distingue un DualShock traducido por otro programa de
un mando Xbox. Usa `$env:BAND_ORIGINAL_PAD='1'` antes de iniciar el juego para
mostrar los símbolos vectoriales de PlayStation al usar mando. Los símbolos
de instrumentos tienen sus propios trazados compartidos por los perfiles.
`BAND_NO_KEYBOARD=1` desactiva el teclado del adaptador durante pruebas.

## Editar un glifo sin recompilar

El lanzador busca reemplazos en `local/bles00532/glyphs/`. Copia allí solo
los SVG que quieras cambiar, edítalos y vuelve a abrir el juego. Para restaurar
el dibujo incorporado, quita el archivo local. El catálogo se exporta con el
comando de la sección siguiente.

| Indicador | Teclado | Ratón | Xbox | PlayStation |
|---|---|---|---|---|
| Aceptar | key-RETURN | mouse-LEFT | xbox-A | pad-CROSS |
| Volver | key-ESC | mouse-RIGHT | xbox-B | pad-CIRCLE |
| Cuadrado | key-A | key-A | xbox-X | pad-SQUARE |
| Triángulo | key-S | key-S | xbox-Y | pad-TRIANGLE |
| R1 | key-W | key-W | xbox-RB | pad-R1 |
| Start | key-SPACEBAR | mouse-MIDDLE | xbox-MENU | pad-START |
| Select | key-TAB | key-TAB | xbox-VIEW | pad-SELECT |

Añade la extensión `.svg` a cada nombre. Para los instrumentos se usan
`fret-*` y `drum-*` con los sufijos green, red, blue y yellow, además de
`instrument-pedal.svg` e `instrument-mic.svg`.

Conviene usar un lienzo de 64 × 64 y pocos contornos de alto contraste.
Usa trazados con rellenos y trazos sólidos. Convierte las letras a curvas.
Evita imágenes, fuentes, degradados, máscaras, filtros y trazos discontinuos.
El adaptador acepta hasta 64 KiB por archivo y 32 capas por símbolo. Si un
archivo es inválido o supera el presupuesto de segmentos se usa el diseño
incorporado. Los registros `[glyphs]` indican qué variante se compiló.
Los valores 1, 2 y 3 identifican teclado, ratón y mando.

## Exportar los recursos

Desde la raíz, con Rust instalado, ejecutar en PowerShell.

~~~powershell
cargo run --locked --release -p input-bridge --bin export-controls -- build/controles
~~~

Abrir controles.html para probar el puntero y comparar las muestras de cada dispositivo. El directorio
incluye cursor.svg, cursor.png y cursor.cur con siete tamaños de 32 a 128 px.
La subcarpeta svg contiene los glifos individuales y las tres muestras del catálogo. Los
trazados de letras, números y símbolos no requieren fuentes instaladas.

La compilación de CMake incluye la biblioteca de Rust. La prueba nativa
completa crea una ventana privada y un paquete de mando sintético para
verificar la integración sin datos del juego.
