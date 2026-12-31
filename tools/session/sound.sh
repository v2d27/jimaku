# For tools/test-session.sh: records like on a real computer. The sound server is a private one without any real device,
# so nothing is heard: speech is played into a loudspeaker that does not exist.
cp -r /usr/share/wireplumber "$HOME/wireplumber"
sed -i 's/^[a-z0-9]*_monitor.enable()//' "$HOME"/wireplumber/*.lua.d/90-enable-all.lua
pipewire > "$HOME/pipewire.log" 2>&1 & sound1=$!
sleep 1
WIREPLUMBER_CONFIG_DIR="$HOME/wireplumber" WIREPLUMBER_DATA_DIR="$HOME/wireplumber" wireplumber > "$HOME/wireplumber.log" 2>&1 & sound2=$!
sleep 1
pw-cli create-node adapter '{ factory.name=support.null-audio-sink node.name=speaker media.class=Audio/Sink object.linger=true audio.position=[FL FR] }' > /dev/null
sleep 1
echo "devices: $(pw-cli ls Device | grep -c alsa), loudspeakers: $(pw-cli ls Node | grep -c 'Audio/Sink')"
wav="$JIMAKU_WAV"
unset JIMAKU_WAV
"$b" start > "$HOME/app.log" 2>&1 & p=$!
sleep 4
pw-play "$wav" & player=$!
sleep 28
kill $player
grab sound
before=$(cpu $p); sleep 6
echo "nothing is playing: $(($(cpu $p) - before)) ms of processor time in 6 seconds"
"$b" stop; sleep .5
echo "recorders left after stop: $(pgrep -u "$USER" -fc 'pw-record.*jimaku')"
cat "$HOME/app.log"
kill $sound2 $sound1
