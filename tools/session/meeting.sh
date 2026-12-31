# For tools/test-session.sh: a meeting goes on while Jimaku starts and stops. Another program records the microphone all the
# time; its sound must not have a single gap, and no volume, device or connection of the meeting may change.
# The sound server is a private one without real devices.
cp -r /usr/share/wireplumber "$HOME/wireplumber"
sed -i 's/^[a-z0-9]*_monitor.enable()//' "$HOME"/wireplumber/*.lua.d/90-enable-all.lua
pipewire > /dev/null 2>&1 & jobs="$!"
sleep 1
WIREPLUMBER_CONFIG_DIR="$HOME/wireplumber" WIREPLUMBER_DATA_DIR="$HOME/wireplumber" wireplumber > /dev/null 2>&1 & jobs+=" $!"
pipewire-pulse > /dev/null 2>&1 & jobs+=" $!"
sleep 1
pw-cli create-node adapter '{ factory.name=support.null-audio-sink node.name=speaker media.class=Audio/Sink object.linger=true audio.position=[FL FR] }' > /dev/null
pw-loopback --capture-props='media.class=Audio/Sink node.name=voice audio.position=[MONO] priority.session=1' --playback-props='media.class=Audio/Source node.name=mic audio.position=[MONO]' & jobs+=" $!"
sleep 1
number() { pw-dump | python3 -c "import json,sys; print(next(o['id'] for o in json.load(sys.stdin) if o.get('info',{}).get('props',{}).get('node.name')=='$1'))"; }
wpctl set-default "$(number speaker)"; wpctl set-default "$(number mic)"
python3 "$tools/tone.py" make "$HOME/voice.wav"
wav="$JIMAKU_WAV"
unset JIMAKU_WAV
pw-play --target voice "$HOME/voice.wav" & jobs+=" $!"
pw-play --target speaker "$wav" & jobs+=" $!"
sleep 1
pw-record --target mic --rate 48000 --channels 1 --format s16 -P '{ node.name = meeting }' "$HOME/meeting.wav" & meeting=$!
sleep 2
# Without the line of Jimaku itself, which listens at the way out to the speaker.
state() { for d in speaker mic; do echo "$d $(wpctl get-volume "$(number $d)")"; done; wpctl status | grep -E '^ .*\*' | tr -s ' '; pw-link -l | grep -v 'jimaku\|speaker:monitor'; }
state > "$HOME/before"
"$b" start > "$HOME/app.log" 2>&1 &
sleep 12
state > "$HOME/during"
echo "Jimaku is connected to:"; pw-link -l | grep -A1 '^jimaku'
echo "sign of a used microphone in the bar: $(ask "" "" .Eval "Main.panel.statusArea.quickSettings._volumeInput?._indicator?.visible")"
"$b" stop; sleep 2; "$b" start; sleep 5; "$b" stop; sleep 1
state > "$HOME/after"
kill -INT $meeting; sleep .5
diff "$HOME/before" "$HOME/during" && diff "$HOME/before" "$HOME/after" && cat "$HOME/before" && echo "volumes, devices and connections: the same before, during and after"
"$b" start > /dev/null; sleep 4
echo "sign of a used microphone, only Jimaku: $(ask "" "" .Eval "Main.panel.statusArea.quickSettings._volumeInput?._indicator?.visible")"
python3 "$tools/tone.py" check "$HOME/meeting.wav"
grep -m2 Original "$HOME/app.log"
kill $jobs
