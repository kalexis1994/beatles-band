# The Beatles: Rock Band · PS3 a Windows x64

Estudio de viabilidad de un port nativo a partir de la edición de PS3. La rama
principal contiene herramientas de inspección y pruebas. Aún no arranca el juego.

**[Viabilidad de la edición europea](docs/viabilidad.md)** · [Arquitectura](docs/arquitectura.md)

## Inspeccionar una copia local

En PowerShell, desde la raíz del proyecto, con Python 3.11 o superior y 7-Zip.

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
