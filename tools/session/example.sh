# Example for tools/test-session.sh: listens for 40 seconds, takes pictures, and measures.
"$b" start > "$HOME/app.log" 2>&1 &
p=$!
sleep 4
before=$(cpu $p)
sleep 16
grab listening
sleep 14
echo "processor: $((($(cpu $p) - before) / 300))% of one core, memory: $(memory $p) MB"
"$b" stop
sleep 2
echo "memory when stopped: $(memory $p) MB"
before=$(cpu $p)
sleep 5
echo "processor when stopped: $(($(cpu $p) - before)) ms in 5 seconds"
cat "$HOME/app.log"
