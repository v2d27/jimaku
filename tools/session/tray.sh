# For tools/test-session.sh: the icon at the top of the screen, conversations, and marking text.
"$b" > "$HOME/app.log" 2>&1 & p=$!
sleep 3
window() { ask "" "" .Eval "global.get_window_actors().map(a => a.meta_window).filter(w => w.title == 'Jimaku' && w.decorated).$1"; }
icon() { ask "" "" .Eval "let i = Object.values(Main.panel.statusArea).find(i => i._indicator?.id == 'jimaku'); $1"; }
menu() { icon "(i.menu.isOpen ? 'open: ' : 'closed: ') + i.menu._getMenuItems().map(m => m.label?.text ?? '-').join(' | ')"; }
read -r x y < <(icon "let [x, y] = i.get_transformed_position(); [x + i.width / 2, y + i.height / 2].map(Math.round).join(' ')" | grep -oP '\d+ \d+')
grab tray-off
top left "$x" "$y"; echo "left click: $("$b" status), menu $(menu)"
sleep 14
window "forEach(w => w.delete(global.get_current_time()))" > /dev/null; sleep 1.5; grab tray-closed
echo "closed while listening: windows $(window length), $("$b" status)"
top right "$x" "$y"; echo "right click: $("$b" status), menu $(menu)"; grab tray-menu
# Another language from the menu is a new conversation.
icon "i.menu._getMenuItems().find(m => m.label?.text == 'Language spoken').menu._getMenuItems().map(m => m.label.text).join(' | ')"
press() { read -r left up < <(icon "let m = i.menu._getMenuItems().find(m => m.label?.text == 'Language spoken'); $1.get_transformed_position().map(v => Math.round(v) + 14).join(' ')" | grep -oP '\d+ \d+'); top left "$left" "$up"; sleep .8; }
press m; grab tray-languages
press "m.menu._getMenuItems()[1]"; sleep 4
echo "after choosing the second: $(grep '^spoken' "$HOME/.config/jimaku/config.toml"), $("$b" status)"
top left "$x" "$y"; echo "left click: $("$b" status)"
top left "$x" "$y"; echo "left click: $("$b" status)"; sleep 15; "$b" stop
"$b" open; sleep 1
echo "opened again: windows $(window length)"
read -r x y < <(window "map(w => w.get_frame_rect()).map(r => r.x + ' ' + r.y)[0]" | grep -oP '\d+ \d+')
click $((x + 100)) $((y + 216)); sleep .7; grab transcript
drag $((x + 520)) $((y + 192)) $((x + 760)) $((y + 192)); sleep .4; grab marked
click $((x + 172)) $((y + 66)); sleep .8; grab folded
window "forEach(w => w.delete(global.get_current_time()))" > /dev/null; sleep 1
kill -0 $p 2> /dev/null && echo "still running" || echo "closing while off ends the program"
grep -vE ' (Original|Vietnamese) ' "$HOME/app.log"
