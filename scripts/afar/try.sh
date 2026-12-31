# The guard with a faked machine, on kora: name, heat, disk, games. bash scripts/afar/try.sh [guard.sh]; about two minutes
G=$(realpath "${1:-$(dirname "$0")/guard.sh}"); R=$(mktemp -d /home/kora/mindtide-work/.tmp/guard-XXXX); mkdir -p $R/bin $R/home; cd $R
cat > bin/whoami <<<$'#!/bin/bash\necho mindtide'
cat > bin/nvidia-smi <<<$'#!/bin/bash\n[ -e '$R$'/hang ] && sleep 60\ncat '$R$'/heat 2>/dev/null'
cat > bin/df <<<$'#!/bin/bash\necho; echo " $(cat '$R$'/disk)G"'
cat > bin/ps <<<$'#!/bin/bash\nif [[ "$*" == *user:32* ]]; then [ -e '$R$'/game ] && echo "zion 1 mindtide ./mindtide"; exit 0; fi; exec /usr/bin/ps "$@"'
mkdir -p hw/hwmon0; echo k10temp > hw/hwmon0/name; export SENSORS=$R/hw; cpu(){ echo $(($1 * 1000)) > hw/hwmon0/temp1_input; }
chmod +x bin/*; ok=0; bad=0
t(){ if eval "$2"; then ok=$((ok+1)); else bad=$((bad+1)); echo "WRONG: $1"; cat out | tail -4; fi; }
mem(){ echo "MemAvailable: $(($1 * 1048576)) kB" > mem; }; export MEMINFO=$R/mem
fresh(){ rm -f hang game ticks out home/.hold home/.memory-ran-low; mem 20; cpu 50; echo 50.2 > heat; echo 50 > disk; touch home/.free; :> ticks; }
go(){ (while [ ! -e $R/deaf ]; do touch $R/home/.free 2>/dev/null; sleep 5; done) & T=$!; HOME=$R/home PATH=$R/bin:$PATH "${E[@]}" bash $G ${HOT:-85} 8 - bash -c "${JOB:-for i in \$(seq 600); do echo x >> $R/ticks; sleep .2; done}" > out 2>&1 & P=$!; }
stands(){ local a=$(wc -l < ticks); sleep 1.6; [ "$(wc -l < ticks)" = "$a" ]; }
runs(){ ! stands; }
end(){ kill $P 2>/dev/null; wait $P 2>/dev/null; code=$?; kill $T 2>/dev/null; rm -f deaf; sleep .3; }
E=(env)
fresh; go; sleep 2; t "runs when free" runs; touch game; sleep 2.5; t "a game stops it" stands; rm game; sleep 2.5; t "goes on" runs
echo "the owner has set BUSY" > home/.hold; sleep 2.5; t "BUSY stops it" stands; rm home/.hold; sleep 2.5; t "goes on after BUSY" runs
echo 86 > heat; sleep 2.5; t "86 C stops it" stands; echo 80 > heat; sleep 2.5; t "80 C still too warm" stands; :> heat; sleep 2.5; t "no reading while hot" stands; echo 70 > heat; sleep 2.5; t "70 C goes on" runs
:> heat; sleep 2.5; t "no reading stops it" stands; echo 60 > heat; sleep 2.5; t "a reading again" runs
cpu 90; sleep 2.5; t "a hot processor stops it, the card is cool" stands; cpu 76; sleep 2.5; t "76 C still too warm" stands; cpu 74; sleep 2.5; t "74 C goes on" runs
rm hw/hwmon0/temp1_input; sleep 2.5; t "a silent processor stops it" stands; cpu 50; sleep 2.5; t "it says again" runs
touch hang; sleep 6; touch game; sleep 6; t "a hanging card cannot hide a game" stands; t "says so" "grep -q 'waiting a game runs' out"; rm game hang; sleep 5; t "goes on after hanging" runs
touch deaf; sleep 6; touch -d '-50 seconds' home/.free; sleep 2.5; t "no word from kora stops it" stands; touch home/.free; sleep 2.5; t "kora is back" runs
touch -d '-310 seconds' home/.free; sleep 5; t "gone for five minutes ends it" "! kill -0 $P 2>/dev/null"; end; t "nothing left" "! pgrep -f 'room/ticks'"
fresh; go; sleep 2; echo 5 > disk; sleep 5; end; t "low disk ends it" "[ $code = 78 ]"; t "nothing left 2" "! pgrep -f 'room/ticks'"
fresh; touch game; go; sleep 1.5; end; t "never starts beside a game" "[ $code = 75 ] && [ ! -s ticks ]"
fresh; echo 5 > disk; go; sleep 1.5; end; t "never starts without room" "[ $code = 78 ] && [ ! -s ticks ]"
fresh; mem 4; go; sleep 1.5; end; t "never starts without memory" "[ $code = 78 ] && [ ! -s ticks ]"
fresh; go; sleep 2; mem 4; sleep 2.5; t "4 GB are enough to go on" runs; mem 2; sleep 5; end; t "low memory ends it" "[ $code = 78 ]"; t "nothing left 3" "! pgrep -f 'room/ticks'"
fresh; E=(env LOW=5); go; sleep 2; mem 4; sleep 5; end; t "a build gives up its memory sooner" "[ $code = 78 ]"
fresh; E=(env KIND=build NEED=12); mem 11; go; sleep 1.5; end; t "a whole build needs 12 GB to begin" "[ $code = 78 ] && [ ! -s ticks ]"; mem 12; go; sleep 2; t "with 12 it does" runs; end
fresh; E=(env KIND=build LOW=5); go; sleep 2; mem 4; sleep 5; end; mem 20; :> ticks; go; sleep 1.5; end; t "no new build after the memory ran low" "[ $code = 78 ] && [ ! -s ticks ] && grep -q 'ran the memory low' out"
E=(env KIND=game); go; sleep 2; t "a game may" runs; end; touch -d '-31 minutes' home/.memory-ran-low; E=(env KIND=build); go; sleep 2; t "after half an hour a build again" runs; end
fresh; E=(env KIND=game); go; sleep 2; mem 2; sleep 5; end; mem 20; E=(env KIND=build); go; sleep 2; t "what a game used up holds no build back" runs; end; E=(env)
fresh; E=(env HEARD=.free-7); touch -d '-50 seconds' home/.free-7; go; sleep 2.5; t "its own word from kora counts, not another's" stands; touch home/.free-7; sleep 2.5; t "heard itself" runs; end; E=(env)
fresh; E=(env LIMIT=5); go; sleep 2; touch game; sleep 8; t "the limit stands still too" "kill -0 $P"; rm game; sleep 9; t "limit ends it" "! kill -0 $P 2>/dev/null"; end; t "code of the limit" "[ $code = 124 ]"; E=(env)
fresh; JOB="sleep 77.7 & echo done"; go; sleep 3; end; t "nothing lives on after a normal end" "[ $code = 0 ] && ! pgrep -f 'sleep 77.7'"
fresh; E=(env CORES=2-3); JOB="taskset -cp \$\$; sleep 2"; go; sleep 1.5; t "only the threads it was given" "grep -q ': 2,3$\|: 2-3$' out"; end; unset JOB; E=(env)
fresh; JOB="exit 7"; go; sleep 2.5; end; t "its own code" "[ $code = 7 ]"; unset JOB
fresh; JOB="while :; do bash -c 'echo x >> $R/ticks; sleep .1'; done"; go; sleep 2; touch game; sleep 3.5; t "newly born ones too" stands; end; t "ended while it stood" "! pgrep -f 'room/ticks'"; unset JOB
fresh; E=(env PATIENCE=4); go; sleep 2; touch game; sleep 10; t "ten minutes of a game end it" "! kill -0 $P 2>/dev/null"; end; t "code 75" "[ $code = 75 ]"; E=(env)
fresh; E=(env PATIENCE=4 KIND=build); go; sleep 2; cpu 90; sleep 10; t "a build does not wait for the heat for ever" "! kill -0 $P 2>/dev/null"; end; t "code 75 for it" "[ $code = 75 ]"
fresh; E=(env PATIENCE=4 KIND=game); go; sleep 2; cpu 90; sleep 10; t "a game does" "kill -0 $P"; end; E=(env)
fresh; touch m; E=(env KIND=build MEASURES=$R/m); go; sleep 1.5; end; t "no build beside a measuring" "[ $code = 75 ]"; echo build-ok > m; go; sleep 2; t "with build-ok there is" runs; :> m; sleep 2.5; t "and without again it stands" stands; end
echo build-ok > m; mem 10; go; sleep 1.5; end; t "beside it 12 GB are needed" "[ $code = 78 ]"; mem 20; E=(env KIND=game MEASURES=$R/m); go; sleep 1.5; end; t "build-ok is for no game" "[ $code = 75 ]"; rm -f m; E=(env)
HOT=0; fresh; mkdir -p hw/hwmon0; cpu 100; echo 96 > heat; go; sleep 2.5; t "no limit: 100 C runs on" runs; rm hw/hwmon0/temp1_input; :> heat; sleep 2.5; t "no limit: silence stops nothing" runs
touch game; sleep 2.5; t "no limit: a game stops it all the same" stands; rm game; echo "the owner has set BUSY" > home/.hold; sleep 2.5; t "no limit: BUSY too" stands; end; HOT=""
echo "$ok right, $bad wrong"; rm -rf "$R"; [ $bad = 0 ]
