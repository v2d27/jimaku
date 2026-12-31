# For tools/test-session.sh: films the subtitles with 60 pictures a second, to see that nothing flickers or jumps.
# Then: tools/session/flicker.py target/session/film.webm
cp -r /usr/share/wireplumber "$HOME/wireplumber"
sed -i 's/^[a-z0-9]*_monitor.enable()//' "$HOME"/wireplumber/*.lua.d/90-enable-all.lua
pipewire > "$HOME/pipewire.log" 2>&1 & sound1=$!
sleep 1
WIREPLUMBER_CONFIG_DIR="$HOME/wireplumber" WIREPLUMBER_DATA_DIR="$HOME/wireplumber" wireplumber > "$HOME/wireplumber.log" 2>&1 & sound2=$!
sleep 1
"$b" start > "$HOME/app.log" 2>&1 &
for _ in $(seq 60); do grep -q Listening "$HOME/app.log" && break; sleep .25; done
ask "" "" .Eval "global.get_window_actors().map(a => a.meta_window).find(w => w.title == 'Jimaku' && w.decorated).minimize()" > /dev/null
python3 "$tools/film.py" "$out/film.webm" "${FILM:-30}"
grep -E 'Original|done: true' "$HOME/app.log" | cut -c1-90
mv "$out"/film.undefined "$out/film.webm" 2> /dev/null
kill $sound2 $sound1
