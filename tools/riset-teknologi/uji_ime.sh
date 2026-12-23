#!/bin/bash
# $1=biner $2=nama window $3=awalan keluaran
export XMODIFIERS=@im=ibus GTK_IM_MODULE=ibus LC_ALL=C.UTF-8 WINIT_UNIX_BACKEND=x11
unset WAYLAND_DISPLAY; export SLINT_WGPU_CPU=1
ibus-daemon -x -r -d -t none 2>/dev/null; sleep 2
gsettings set org.freedesktop.ibus.engine.hangul initial-input-mode hangul 2>/dev/null
ibus engine hangul 2>&1; echo "engine aktif: $(ibus engine 2>&1)"
"$1" > "$3.log" 2>&1 & P=$!
sleep 9
W=$(xdotool search --name "$2" | head -1); echo "window=$W"
xdotool windowfocus $W; sleep 1
xdotool type --delay 250 "gksrmf"; sleep 1
import -window root "$3-preedit.png"
xdotool key space; sleep 0.5; xdotool type --delay 120 "abc"; sleep 1
import -window root "$3-akhir.png"
kill $P 2>/dev/null; wait $P 2>/dev/null; ibus exit
