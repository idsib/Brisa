"""Measure macOS launch callback, idle RSS and sampled CPU of isolated builds."""
import os
import re
import statistics
import subprocess
import sys
import tempfile
import time

samples = {path: [] for path in sys.argv[1:]}
for trial in range(6):
    for path in list(samples)[::1 if trial % 2 == 0 else -1]:
        with tempfile.TemporaryDirectory() as home:
            with subprocess.Popen([path], env=dict(os.environ, HOME=home),
                                  stderr=subprocess.PIPE, text=True) as app:
                try:
                    time.sleep(2)
                    rss, cpu = subprocess.check_output(
                        ["ps", "-o", "rss=,%cpu=", "-p", str(app.pid)], text=True
                    ).split()
                finally:
                    app.terminate()
                    log = app.communicate(timeout=5)[1]
                match = re.search(r"presentación ([\d.]+)(ms|s)", log)
                if not match:
                    sys.exit(log)
                startup = float(match[1]) * (1000 if match[2] == "s" else 1)
                row = (startup, int(rss) / 1024, float(cpu))
                print(trial, path, row, flush=True)
                if trial:
                    samples[path].append(row)
for path, rows in samples.items():
    print(path, "median (ms, MiB, % CPU):", *map(statistics.median, zip(*rows)))
