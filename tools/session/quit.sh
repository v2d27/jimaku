# For tools/test-session.sh: ends the program while it translates, many times. It must never crash.
for i in $(seq 1 24); do
  : > "$HOME/app.log"
  "$b" start > "$HOME/app.log" 2>&1 & p=$!
  # Right after a new text, the translator is at work.
  for _ in $(seq 200); do grep -q Original "$HOME/app.log" && break; sleep .02; done
  sleep "0.0$((i % 8 * 11))"; "$b" quit > /dev/null; wait $p; echo -n "$? "
done; echo
