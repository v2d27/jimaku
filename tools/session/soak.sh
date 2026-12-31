# For tools/test-session.sh with JIMAKU_LOOP=1 JIMAKU_SPEED=10: does memory grow over many hours? PAGE=1 opens the transcript.
# Every line: hours of sound, sentences, memory, open files, threads.
"$b" start 2> "$HOME/app.log" > /dev/null & p=$!
sleep 5
if [[ -n "${PAGE:-}" ]]; then click 460 304; else ask "" "" .Eval "global.get_window_actors().map(a => a.meta_window).find(w => w.title == 'Jimaku' && w.decorated).delete(global.get_current_time())" > /dev/null; fi
begin=$SECONDS
for ((i = 0; i <= ${MINUTES:-36}; i++)); do
  echo "$(((SECONDS - begin) * ${JIMAKU_SPEED:-10} / 36)) $(grep -c 'done: true' "$HOME/app.log") $(memory $p) $(ls "/proc/$p/fd" | wc -l) $(ls "/proc/$p/task" | wc -l) $(cpu $p)" | awk '{ printf "%5.2f h  %5d sentences  %4d MB  %3d files  %2d threads  %6.0f s of processor time\n", $1 / 100, $2, $3, $4, $5, $6 / 1000 }'
  sleep 60
done
grab soak
grep -vE ' (Original|Vietnamese) ' "$HOME/app.log"
