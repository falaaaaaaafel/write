#!/bin/bash
# $1=biner $2=nama aplikasi (AT-SPI) $3=awalan
export LC_ALL=C.UTF-8 WINIT_UNIX_BACKEND=x11 SLINT_WGPU_CPU=1; unset WAYLAND_DISPLAY
/usr/libexec/at-spi-bus-launcher --launch-immediately >/dev/null 2>&1 & B=$!
sleep 2
gdbus call --session --dest org.a11y.Bus --object-path /org/a11y/bus --method org.freedesktop.DBus.Properties.Set org.a11y.Status IsEnabled "<true>" 
gdbus call --session --dest org.a11y.Bus --object-path /org/a11y/bus --method org.freedesktop.DBus.Properties.Set org.a11y.Status ScreenReaderEnabled "<true>" 
"$1" > "$3-a11y.log" 2>&1 & P=$!
sleep 14
timeout 25 /usr/bin/python3.12 pohon_a11y.py "$2"
import -window root "$3-a11y.png"
kill $P $B 2>/dev/null
