# Norvex Files

Explorador de archivos de la familia Norvex. Es una versión modificada de
[rustyfiles](https://github.com/gelenmedya/rustyfiles), de Özer Güzel (gelenmedya), con licencia MIT. Parte de la versión 1.3.4.
El aviso de copyright original está en [LICENSE](LICENSE) y debe acompañar a cada copia que se distribuya, junto con
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

## Qué cambia

- **Nombre, logo e identificadores propios** (`norvexfiles.exe`, `%APPDATA%\norvexfiles`, registro, canales internos), para que pueda
  estar instalado a la vez que el original.
- **Sin barra, menú Inicio, escritorio ni modo sin Explorador**: de eso se encarga Norvex.
- **Actualizaciones propias**: el actualizador solo mira en `Fernando1106/Norvex-Files`, nunca en el del original, que instalaría
  rustyfiles encima. Está apagado en todo lo que se compila a mano (ver "Publicar una versión").
- **Reproductor de vídeo propio en DirectLook** (`look/viewers/video/controls.rs`): línea de tiempo con miniaturas, volumen, velocidad
  (`rf-player/src/stretch.rs`), repetir, pantalla completa y teclas. El doble clic lo abre si se activa "Abrir vídeos en DirectLook".
- **Varias imágenes como fondo de escritorio** (`rf-win/src/fileactions.rs`, `set_wallpapers`): se ponen como presentación; con la
  opción de Windows salía "No implementado".
- **Sin enlaces a la comunidad ni peticiones de apoyo del autor original**. "Acerca de" lo acredita y enlaza a su proyecto.

El diseño y las funciones de archivos son los del original. Las opciones están en `crates/rf-settings/src/norvex.rs`.
El catálogo de complementos y el de temas siguen siendo los del original.

## Compilar

Hace falta Rust 1.100 o posterior (la interfaz, `rf-gpui`, está fijada a 1.100.0) y las Build Tools de Visual Studio.

```powershell
cargo build --release -p rf-app -p rf-dialog -p rf-shellguard -p rf-launcher
```

Para probarlo sin tocar tus ajustes ni el registro:

```powershell
$env:RUSTYFILES_CONFIG_DIR = "$env:TEMP\norvexfiles-prueba"; $env:RUSTYFILES_MULTI_INSTANCE = "1"; .\target\release\norvexfiles.exe
```

`scripts\install.ps1` lo instala para tu usuario, `-Default` lo pone como explorador predeterminado y `-Uninstall` lo quita.

## Publicar una versión

Lo hace GitHub con `.github/workflows/norvex-release.yml`. El repositorio tiene que llamarse `Fernando1106/Norvex-Files` y ser
**público**: si es privado, las copias instaladas no pueden leer las versiones. Si cambia el nombre, hay que cambiarlo también en
`crates/rf-settings/src/norvex.rs` (`RELEASES`); si no coinciden, la publicación se detiene.

La primera vez, con el repositorio ya creado y vacío:

```powershell
git remote add origin https://github.com/Fernando1106/Norvex-Files.git
git push -u origin norvex
```

**No uses nunca `git push --tags`**: las etiquetas `v1.3.4` y similares son del original y publicarían *su* programa. Las nuestras
empiezan por `norvex-`.

1. **Ensayo, sin publicar nada:** en GitHub, *Actions > Norvex Files release > Run workflow*. Al terminar deja los instaladores
   como descarga de esa ejecución, para probarlos.
2. **Publicar:** subir una etiqueta con el número de versión.

```powershell
git tag norvex-1.3.6
git push origin norvex-1.3.6
```

El texto con los enlaces de descarga que sale en cada versión está en `.github/release-notes.md`.

Cada versión debe tener un número mayor que la anterior, o la publicación se detiene. Las copias instaladas la reciben solas: miran al
poco de abrirse y después cada dos horas, y se aplica al reiniciar el programa. Una etiqueta con guion (`norvex-1.3.5-beta.1`) sale
como beta y solo la reciben quienes las hayan pedido en Ajustes.

Lo publicado lleva el actualizador encendido porque la publicación compila con `NORVEX_FILES_UPDATES=1`. **No repartas un
programa compilado a mano: no se actualizaría nunca.**

Los instaladores no llevan firma digital y Windows avisa de "editor desconocido".

## Traer mejoras del original

El remoto `upstream` es el original y tiene la subida desactivada.

```powershell
git fetch upstream --tags
git merge v1.3.5        # la versión que se quiera
python tools/norvex/rename.py
```

Si el original ha cambiado su logo, `python tools/norvex/make_logo.py` vuelve a poner el nuestro (sale de `tools/norvex/logo.png`) y
`python tools/norvex/make_splash.py` la animación de instalar y actualizar.

`rename.py` pone el nombre de Norvex Files en lo que haya llegado nuevo. También quita los archivos de GitHub del
original (sus automatizaciones y enlaces); si Git avisa de un conflicto en alguno de ellos, basta con borrarlo. Después hay que
compilar y pasar las pruebas.
