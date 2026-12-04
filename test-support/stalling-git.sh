#!/bin/sh
# The fake git of the S091 tests (S092): it runs the real git, named by MEND_TEST_REAL_GIT,
# except for the walk's `git log -z`. Each walk appends its pid to `walks` in the control
# folder named by MEND_TEST_STALL_DIR; with the file `delay` there it first sleeps that many
# seconds, and with the file `stall` it writes the first commits (as many as the file says,
# 501 when it is empty) and then keeps its output open without a word.
d="$MEND_TEST_STALL_DIR"
real="$MEND_TEST_REAL_GIT"
case " $* " in
  *" log "*" -z "*)
    echo "$$" >> "$d/walks"
    if [ -e "$d/delay" ]; then /bin/sleep "$(/bin/cat "$d/delay")"; fi
    if [ -e "$d/stall" ]; then
      n="$(/bin/cat "$d/stall")"; [ -n "$n" ] || n=501
      count=$#; i=0; done=
      while [ $i -lt $count ]; do
        a="$1"; shift
        set -- "$@" "$a"
        if [ "$a" = log ] && [ -z "$done" ]; then set -- "$@" -n "$n"; done=1; fi
        i=$((i + 1))
      done
      "$real" "$@"
      exec /bin/sleep 30
    fi
    ;;
esac
exec "$real" "$@"
