"""Compare wait primitives on Windows. Does not send clicks."""
import sys
import threading
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from core.click_engine import high_precision_sleep

stop = threading.Event()
for ms, n in [(1, 1000), (10, 200), (100, 40)]:
    samples = []
    wall = time.perf_counter()
    before = time.process_time()
    for _ in range(n):
        target = time.perf_counter() + ms / 1000
        high_precision_sleep(ms / 1000, stop)
        samples.append((time.perf_counter() - target) * 1e6)
    pct = 100 * (time.process_time() - before) / (time.perf_counter() - wall)
    samples.sort()
    print(f"TIMING Python {ms}ms n={n} median={samples[n//2]:.1f}us "
          f"p95={samples[n*95//100-1]:.1f}us cpu={pct:.1f}%")
