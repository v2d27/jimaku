# For tools/make-screenshots.sh: the subtitles on an empty desktop, then every page of the window.
"$b" start > "$HOME/app.log" 2>&1 &
for _ in $(seq 60); do grep -q Listening "$HOME/app.log" && break; sleep .25; done
window() { ask "" "" .Eval "global.get_window_actors().map(a => a.meta_window).find(w => w.title == 'Jimaku' && w.decorated).$1" > /dev/null; }
sleep 1; window "minimize()"
for _ in $(seq 160); do (($(grep -c 'done: true' "$HOME/app.log") > 1)) && break; sleep .25; done
sleep .7; grab desktop
window "activate(0)"; sleep 1; click 460 232; sleep 1; grab appearance
# The other pages without subtitles in front of them: wait until they are gone.
click 460 196
for _ in $(seq 60); do n=$(wc -l < "$HOME/app.log"); sleep 7; (($(wc -l < "$HOME/app.log") == n)) && break; done
grab subtitles
click 460 268; sleep .6; grab translation
click 460 304; sleep .6; grab transcript
click 460 734; sleep .6; grab settings
click 460 765; sleep .6; grab about
