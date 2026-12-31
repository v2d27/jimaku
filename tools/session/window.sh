# For tools/test-session.sh: clicks go through the subtitles, which stay above a fullscreen window.
"$b" start > "$HOME/app.log" 2>&1 & p=$!
sleep 20
grab before-click
click 460 734; sleep .5; grab clicked-through
ask "" "" .Eval "global.get_window_actors().map(a => a.meta_window).find(w => w.title == 'Jimaku' && w.decorated).make_fullscreen()"
sleep 1.5; grab fullscreen
echo "status: $("$b" status)"; "$b" toggle; echo "status after toggle: $("$b" status)"
"$b" quit; sleep 1; kill -0 $p 2> /dev/null && echo "still running" || echo "quit"
grep -vE ' (Original|Vietnamese) ' "$HOME/app.log"
