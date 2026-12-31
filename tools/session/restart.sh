# For tools/test-session.sh: conversations are still there after a restart, also when the program was killed, and a
# deleted one stays away. Also shows the page About.
folder="$HOME/.local/state/jimaku/transcripts"
window() { ask "" "" .Eval "global.get_window_actors().map(a => a.meta_window).filter(w => w.title == 'Jimaku' && w.decorated).$1"; }
"$b" start > "$HOME/app.log" 2>&1 & p=$!
sleep 24; kill -9 $p; sleep .5
echo "killed while listening, on the disk:"; ls -l "$folder" | cut -c1-10,40-; cat "$folder"/*
"$b" start >> "$HOME/app.log" 2>&1 & sleep 14; "$b" quit > /dev/null; sleep 1
echo "after a normal end: $(ls "$folder" | wc -l) conversations"
"$b" >> "$HOME/app.log" 2>&1 & p=$!
sleep 3; click 460 304; sleep .7; grab restart-newest
click 660 305; sleep .7; grab restart-older
click 1240 242; sleep .4; click 1240 242; sleep .6; grab restart-deleted
echo "after deleting one: $(ls "$folder" | wc -l) conversations"
click 460 765; sleep .7; grab restart-about
window "forEach(w => w.delete(global.get_current_time()))" > /dev/null; sleep 1
kill -0 $p 2> /dev/null && echo "still running" || echo "closing without having listened ends the program"
grep -vE ' (Original|Vietnamese) ' "$HOME/app.log"
