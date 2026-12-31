# For tools/test-session.sh: copying from the transcript in every way, and saving it.
paste() { GDK_BACKEND=wayland timeout 6 python3 "$tools/paste.py"; ask "" "" .Eval "global.get_window_actors().map(a => a.meta_window).find(w => w.title == 'Jimaku' && w.decorated).activate(global.get_current_time())" > /dev/null; sleep .4; }
# Two conversations.
"$b" start > "$HOME/app.log" 2>&1 & sleep 12; "$b" stop > /dev/null; sleep .5; "$b" start > /dev/null; sleep 9; "$b" stop > /dev/null
click 460 304; sleep .7
drag 890 280 1060 280; ctrl c; echo "marked, Ctrl+C"; paste
click 1259 287; echo "button of the sentence"; paste
drag 890 280 1000 280; right 950 280; sleep .3; grab copy-menu; click 990 300; sleep .4; echo "menu"; paste
click 660 305; sleep .5; grab copy-older
click 824 242; echo "copy all of the older one"; paste
click 938 242; sleep .4; click 938 242; sleep .4; click 1072 242; sleep .4; grab copy-saved
cd "$HOME"; find . -name 'Jimaku *' | sort; cat "$(find . -name 'Jimaku *.md' | head -1)"; head -5 "$(find . -name 'Jimaku *.srt' | head -1)"
click 1240 242; sleep .4; grab copy-sure; click 1240 242; sleep .5; grab copy-deleted
window() { ask "" "" .Eval "global.get_window_actors().map(a => a.meta_window).filter(w => w.title == 'Jimaku' && w.decorated).$1"; }
window "forEach(w => w.delete(global.get_current_time()))" > /dev/null; sleep 1; echo "closed while off, with a conversation: windows $(window length), $("$b" status)"; pgrep -fc "^$b start"
