# For tools/test-session.sh: processor time and memory while somebody speaks, with the settings in CONFIG.
"$b" start > "$HOME/app.log" 2>&1 & p=$!
sleep 6
before=$(cpu $p); most=0
for _ in $(seq 38); do
  sleep 1; now=$(memory $p); ((now > most)) && most=$now
done
echo "$(grep -E 'quality|updates' "$HOME/.config/jimaku/config.toml" | tr '\n' ' ') processor $((($(cpu $p) - before) / 380))% of one core, memory $most MB"
grep -E 'done: true|Failed' "$HOME/app.log" | cut -c1-230
