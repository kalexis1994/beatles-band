# Guía de desarrollo de Beatles Band

Estas reglas se aplican al código propio de todo el repositorio. Antes de tocar
un módulo, revisa sus pruebas y el contrato que ofrece al resto del proyecto.

## Arquitectura

- Escribe la lógica del port y las herramientas nuevas en Rust estable, edición 2024.
  Conserva Python para integrar herramientas externas y C/C++ para el código
  generado por PS3Recomp o adaptadores que requieran su ABI.
  Si una operación puede implementarse en Rust, hazla en Rust. Limita los
  adaptadores C/C++ al intercambio de datos con la API nativa y conserva
  en Rust la interpretación de la memoria del juego y la lógica de la UI.
- Organiza el workspace por responsabilidades. Crea un crate cuando exista un
  contrato útil entre componentes. Dentro de un crate usa módulos pequeños y
  coherentes. Evita crear capas vacías para posibles necesidades futuras.
- La interfaz de consola interpreta argumentos, coordina operaciones y presenta
  resultados. El dominio recibe datos y devuelve valores o errores. Mantén
  archivos, procesos, reloj del sistema y dispositivos fuera de la lógica pura.
- Mantén main.rs y lib.rs breves. Si un archivo cambia por razones independientes,
  separa esas responsabilidades. Si una función mezcla lectura, validación y
  presentación, extrae operaciones con nombres que aclaren cada paso.
- Define el propietario y el ciclo de vida de cada estado. Pasa dependencias
  explícitas y evita estado global mutable, referencias circulares y callbacks
  encadenados que oculten el flujo de ejecución.
- Mantén los detalles de PS3Recomp tras una interfaz estrecha. Si se necesita
  FFI, aísla el código unsafe en un adaptador con justificación de seguridad,
  tipos compatibles con la ABI y pruebas de límites y propiedad de memoria.
  El resto del proyecto debe compilar con unsafe_code prohibido.

## Nombres que explican la intención

- Usa inglés en los identificadores. Tipos, estructuras, enumeraciones y traits
  en UpperCamelCase. Funciones, variables, módulos y archivos en snake_case.
  Constantes en SCREAMING_SNAKE_CASE. Usa la terminología del formato cuando
  corresponda, por ejemplo ELF, PPU, SPU y TLS.
- El nombre del tipo identifica el concepto. El de la función describe la
  operación. Los booleanos expresan una condición. Los nombres de los archivos
  indican qué contienen. Por ejemplo, ExecutableHeader, read_program_headers,
  has_prx_parameters y section_table.rs.
- Expresa unidades y sistemas de referencia en nombres o tipos. Distingue
  file_offset_bytes de virtual_address y audio_time_ms de rendered_frame_count.
  Usa tipos distintos si mezclar magnitudes causaría errores silenciosos.
- Evita nombres genéricos como utils, common, manager, process, tmp o data
  cuando exista una descripción precisa. Evita abreviaturas locales y nombres
  que repitan el contexto sin añadir información.

## Flujo, errores y pruebas

- Prioriza funciones cortas con una tarea, retornos tempranos y patrones match
  exhaustivos. Prefiere la composición y las estructuras de Rust a jerarquías
  de clases. Introduce traits cuando delimiten un comportamiento compartido.
- Devuelve Result para fallos recuperables. Incluye contexto en los errores.
  Valida rangos y desbordamientos antes de leer entradas binarias. Evita
  unwrap, expect y panic en rutas que dependan de entradas externas.
- Documenta contratos públicos, decisiones sorprendentes e invariantes. Los
  comentarios explican por qué existe una restricción. Actualiza la guía de
  uso cuando cambie la interfaz.
- Prueba el comportamiento observable con ejemplos sintéticos deterministas.
  Incluye casos válidos, límites y errores. Añade una prueba de regresión al
  corregir un fallo. Las pruebas de Rust deben funcionar sin una copia del juego.
- Antes de entregar cambios ejecuta desde la raíz.

~~~powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
~~~

Si cambias la integración con PS3Recomp ejecuta también
`.\tools\check_native.cmd full`. Si algo no puede probarse, indica el motivo.
No edites código generado ni los clones de references/ como parte del port.
Mantén imágenes, ejecutables del juego y resultados locales fuera de Git.
