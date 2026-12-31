#!/usr/bin/env bash
# Tries a real Jimaku on macOS or Windows (Git Bash), on a computer that nobody uses, like the ones of GitHub: it moves
# the mouse, and makes and plays sound. Pictures and logs go into OUT.
#   tools/try/run.sh PROGRAM          subtitles from a sound file
#   tools/try/run.sh PROGRAM real     subtitles from what the computer plays
# Needs the models: XDG_DATA_HOME names the folder that has them in jimaku/.
set -uo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
b="$1"; real="${2:-}"
OUT="${OUT:?names the folder for pictures}"
mkdir -p "$OUT"
bad=0
fail() { echo "FAILED: $*"; bad=1; }
if [[ "$(uname -s)" == Darwin ]]; then
  native() { echo "$1"; }
  grab() { screencapture -x "$OUT/$1.png"; }
  click() { cliclick "c:$1,$2"; }
  drag() { cliclick -w 40 "m:$1,$2" "dd:$1,$2" "dm:$(($1 + ($3 - $1) / 3)),$(($2 + ($4 - $2) / 3))" "dm:$(($1 + ($3 - $1) * 2 / 3)),$(($2 + ($4 - $2) * 2 / 3))" "dm:$3,$4" "du:$3,$4"; }
  windows() { osascript -e 'tell application "System Events" to tell process "jimaku" to get {name, position, size} of windows' 2>&1; }
  # Without the bar with the title, 28 high.
  corner() { osascript -e 'tell application "System Events" to tell process "jimaku" to get position of window "Jimaku"' | tr -d , | awk '{ print $1, $2 + 28 }'; }
  play() { afplay "$1"; }
  speech() {
    case "$1" in
    japanese) say -v Kyoko -o "$2" --data-format=LEI16@16000 "皆さん、こんにちは。[[slnc 900]]明日の会議は午後三時に変わりました。[[slnc 900]]駅までの行き方を教えてください。" ;;
    english) say -v Samantha -o "$2" --data-format=LEI16@16000 "Good morning, everyone. [[slnc 900]] The meeting tomorrow has been moved to three in the afternoon. [[slnc 900]] Could you tell me how to get to the station?" ;;
    korean) say -v Yuna -o "$2" --data-format=LEI16@16000 "여러분 안녕하세요. [[slnc 900]] 내일 회의는 오후 세 시로 변경되었습니다. [[slnc 900]] 역까지 어떻게 가는지 알려 주세요." ;;
    chinese) say -v Tingting -o "$2" --data-format=LEI16@16000 "大家好。[[slnc 900]]明天的会议改到下午三点了。[[slnc 900]]请告诉我怎么去车站。" ;;
    esac
  }
  languages="english japanese korean chinese"
else
  ps() { powershell -NoProfile -ExecutionPolicy Bypass -File "$(cygpath -w "$here/windows.ps1")" "$@"; }
  native() { cygpath -w "$1"; }
  grab() { ps grab "$(cygpath -w "$OUT/$1.png")"; }
  click() { ps click "$@"; }
  drag() { ps drag "$@"; }
  windows() { ps windows; }
  # Without the bar with the title and the border, 31 and 8.
  corner() { ps windows | awk -F'|' '$1 == "Jimaku" { print $2 + 8, $3 + 31 }'; }
  play() { ps play "$(cygpath -w "$1")"; }
  speech() { ps speech "$(cygpath -w "$2")" "Good morning, everyone. The meeting tomorrow has been moved to three in the afternoon. Could you tell me how to get to the station?"; }
  languages="english"
fi
XDG_CONFIG_HOME="$(native "$OUT/config")"; export XDG_CONFIG_HOME
mkdir -p "$OUT/config/jimaku"
export JIMAKU_LOG=1
settings() { printf 'spoken = "%s"\nlanguage = "%s"\n' "$1" "${2:-en}" > "$OUT/config/jimaku/config.toml"; }
begin() { "$b" start > "$OUT/$1.log" 2>&1 & }
finish() { "$b" quit; sleep 2; [[ "$("$b" status)" == off ]] || fail "still running"; }
heard() { grep -E 'Failed|done: true|Original' "$OUT/$1.log" | tail -60 | cut -c1-220; grep -q 'done: true' "$OUT/$1.log" || fail "$1: no subtitles"; }

if [[ -n "$real" ]]; then
  settings english
  speech english "$OUT/english.wav"
  begin real; sleep 8
  # macOS asks whether this computer may record its sound: Allow.
  if [[ "$(uname -s)" == Darwin ]] && ! grep -q Listening "$OUT/real.log"; then grab question; click 570 285; sleep 5; fi
  play "$OUT/english.wav"; sleep 3; grab real; sleep 4
  # Again after some silence.
  play "$OUT/english.wav"; sleep 6
  heard real
  finish
  exit $bad
fi

for l in $languages; do
  settings "$l"
  speech "$l" "$OUT/$l.wav" || { echo "no voice for $l"; continue; }
  JIMAKU_WAV="$(native "$OUT/$l.wav")" begin "$l"
  sleep 14; grab "$l"
  echo "== $l: $("$b" status)"; windows
  sleep 4; heard "$l"
  [[ $l == english ]] || { finish; continue; }
  read -r x y < <(corner)
  echo "window at $x $y"
  if [[ -n "${y:-}" ]]; then
    click $((x + 80)) $((y + 110)); sleep 2; grab appearance; windows
    # The example has three lines at the lower edge of the screen.
    read -r w h < <(if [[ "$(uname -s)" == Darwin ]]; then osascript -e 'tell application "Finder" to get bounds of window of desktop' | awk -F', ' '{print $3, $4}'; else powershell -NoProfile -Command 'Add-Type -AssemblyName System.Windows.Forms; $s = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; "$($s.Width) $($s.Height)"' | tr -d '\r'; fi)
    echo "screen $w $h"
    drag $((w / 2)) $((h * 92 / 100 - 30)) $((w / 2 + 50)) $((h * 92 / 100 - 230)); sleep 1.5; grab dragged
    grep -E '^(place|x|y) ' "$OUT/config/jimaku/config.toml"
    grep -q '^place = "free"' "$OUT/config/jimaku/config.toml" || fail "the subtitles cannot be dragged"
    click $((x + 80)) $((y + 182)); sleep 1.5; grab transcript
  fi
  [[ "$("$b" toggle)" == off ]] || fail "toggle"
  sleep 1; grab off
  finish
done
exit $bad
