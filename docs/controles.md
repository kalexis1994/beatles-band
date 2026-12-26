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

La primera pulsación y los cambios de dispositivo muestran la guía durante
2,8 segundos. F1 alterna la guía fija. La detección usa pulsaciones y pasos
de la rueda para evitar que la deriva de un stick o un movimiento accidental
del puntero cambien las indicaciones. Al perder el foco se libera la entrada
de escritorio. El adaptador respeta los paquetes vacíos de cellPadGetData
y conserva los demás puertos.

La guía se dibuja en una capa auxiliar. Los glifos internos de DualShock,
guitarra y batería permanecen en el juego. XInput por sí solo no distingue
un DualShock traducido por otro programa de un mando Xbox. Definir
`BAND_ORIGINAL_PAD=1` oculta la guía de Xbox al pulsar el mando.
`BAND_NO_KEYBOARD=1` desactiva el teclado del adaptador durante pruebas.

## Exportar los recursos

Desde la raíz, con Rust instalado, ejecutar en PowerShell.

~~~powershell
cargo run --locked --release -p input-bridge --bin export-controls -- build/controles
~~~

Abrir controles.html para probar el puntero y comparar las guías. El directorio
incluye cursor.svg, cursor.png y cursor.cur con siete tamaños de 32 a 128 px.
La subcarpeta svg contiene los glifos individuales y las tres guías. Los
trazados de letras, números y símbolos no requieren fuentes instaladas.

La compilación de CMake incluye la biblioteca de Rust. La prueba nativa
completa crea una ventana privada y un paquete de mando sintético para
verificar la integración sin datos del juego.
