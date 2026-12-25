#!/bin/sh
# Arma el archivo AppImage. Uso: empaque/appimage.sh PROGRAMA RUNTIME SALIDA
# RUNTIME es runtime-x86_64, de https://github.com/AppImage/type2-runtime/releases
set -eu
program=$1 runtime=$2 out=$3
here=$(dirname "$0")
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
mkdir -p "$dir/usr/bin" "$dir/usr/share/doc/fluify"
cp "$program" "$dir/usr/bin/fluify"
chmod 755 "$dir" "$dir/usr/bin/fluify"
cp "$here/fluify.png" "$dir/fluify.png"
# Copia y no enlace: así lo leen todos los que muestran el ícono del archivo.
cp "$here/fluify.png" "$dir/.DirIcon"
ln -s usr/bin/fluify "$dir/AppRun"
cp "$here/fluify.desktop" "$dir/"
cp "$here/../LICENSE" "$here/../LICENCIAS-DE-TERCEROS.txt" "$here/../fuentes/OFL.txt" "$dir/usr/share/doc/fluify/"
rm -f "$out" "$out.squashfs"
# gzip y no zstd: es el que entienden todos los programas que miran adentro del archivo.
mksquashfs "$dir" "$out.squashfs" -root-owned -noappend -comp gzip -all-time 0 -mkfs-time 0 -quiet -no-progress
cat "$runtime" "$out.squashfs" > "$out"
rm "$out.squashfs"
chmod 755 "$out"
