# For tools/test-session.sh: a picture of every page, and moving the subtitles with the mouse. LIVE=1: while somebody speaks.
"$b" start > "$HOME/app.log" 2>&1 &
[[ -n "${LIVE:-}" ]] && sleep 10 || sleep 24
click 460 232; sleep 1; grab appearance
drag 800 800 1000 200; sleep 1; grab dragged
echo "moved by 200 to the right and 600 up (from x = 800, y = 828):"; grep -E '^(place|x|y) ' "$HOME/.config/jimaku/config.toml"
click 460 268; sleep .7; grab translation
click 460 304; sleep .7; grab transcript
click 460 734; sleep .7; grab settings
grep -vE ' (Original|Vietnamese) ' "$HOME/app.log"
