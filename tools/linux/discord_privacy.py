#!/usr/bin/python3
"""Local Coxinha Pulse adapter: exclude Discord before mixing, never record a sink mix.

Installed as host-bin/{pactl,parec}. Only the Coxinha launcher uses this PATH.
No audio or stream titles are logged. Unknown applications and stale metadata are silent.
"""
import array
from collections import deque
import json
import os
from pathlib import Path
import signal
import subprocess
import sys
import threading
import time

PACTL = '/usr/bin/pactl'
PAREC = '/usr/bin/parec'
BLOCK = 1920  # 20 ms, 48 kHz mono s16le
OWN_ID = 'br.dev.coxinha.privacy'
LOOKAHEAD = 0.6  # Exceeds the 0.5 s metadata freshness limit, including microphone onset.
IDENTITY_KEYS = ('application.process.binary', 'application.id', 'application.name',
                 'media.name', 'media.title', 'media.url', 'node.name')


def discord(row):
    props = row.get('properties', {})
    return any('discord' in str(props.get(key, '')).lower() for key in IDENTITY_KEYS)


def pid(row):
    return str(row.get('properties', {}).get('application.process.id', ''))


def enrich(rows, clients):
    properties = {row['index']: row.get('properties', {}) for row in clients}
    return [dict(row, properties={**properties.get(row.get('client'), {}),
                                  **row.get('properties', {})}) for row in rows]


def blocked_pids(rows):
    return {pid(row) for row in rows if discord(row) and pid(row)}


def excluded(row, blocked):
    return discord(row) or bool(pid(row) and pid(row) in blocked)


def allowed(row, blocked):
    props = row.get('properties', {})
    return (not excluded(row, blocked)
            and bool(props.get('application.process.binary'))
            and props.get('application.id') != OWN_ID)


def metadata(kind=None):
    args = [PACTL, '-f', 'json', 'list'] + ([kind] if kind else [])
    result = subprocess.run(args,
                            capture_output=True, check=True, timeout=0.4)
    return json.loads(result.stdout)


def filter_detection(args):
    result = subprocess.run([PACTL, *args], capture_output=True)
    if result.returncode:
        sys.stderr.buffer.write(result.stderr)
        return result.returncode
    if args in (['-f', 'json', 'list', 'source-outputs'],
                ['-f', 'json', 'list', 'sink-inputs']):
        try:
            rows = json.loads(result.stdout)
            snapshot = metadata()
            clients = snapshot['clients']
            rows = enrich(snapshot[args[-1].replace('-', '_')], clients)
            peers = enrich(snapshot['source_outputs'] + snapshot['sink_inputs'], clients)
            blocked = blocked_pids(peers + clients)
            sys.stdout.write(json.dumps([row for row in rows if not excluded(row, blocked)]))
        except (ValueError, subprocess.SubprocessError):
            return 1  # An unavailable privacy policy is not an empty successful poll.
    else:
        sys.stdout.buffer.write(result.stdout)
    return 0


class Snapshot:
    def __init__(self):
        self.value = (0, [], [], set())
        self.stop = threading.Event()
        self.thread = threading.Thread(target=self.poll, daemon=True)
        self.thread.start()

    def poll(self):
        while not self.stop.is_set():
            started = time.monotonic()
            try:
                snapshot = metadata()
                inputs, outputs, clients = (snapshot[key] for key in
                                           ('source_outputs', 'sink_inputs', 'clients'))
                inputs, outputs = enrich(inputs, clients), enrich(outputs, clients)
                self.value = (started, inputs, outputs, blocked_pids(inputs + outputs + clients))
            except (ValueError, subprocess.SubprocessError):
                self.value = (0, [], [], set())
            self.stop.wait(0.1)


class Reader:
    def __init__(self, args):
        self.blocks = deque(maxlen=40)
        self.lock = threading.Lock()
        self.child = subprocess.Popen([PAREC, '--raw', '--format=s16le', '--rate=48000',
                                       '--channels=1', '--latency-msec=20',
                                       '--property=application.id=' + OWN_ID, *args],
                                      stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
        self.thread = threading.Thread(target=self.read, daemon=True)
        self.thread.start()

    def read(self):
        while True:
            block = self.child.stdout.read(BLOCK)
            if len(block) != BLOCK:
                break
            with self.lock:
                self.blocks.append((time.monotonic(), block))

    def take(self):
        cutoff = time.monotonic() - LOOKAHEAD
        with self.lock:
            if self.blocks and self.blocks[0][0] <= cutoff:
                return self.blocks.popleft()[1]
        return bytes(BLOCK)

    def close(self):
        if self.child.poll() is None:
            self.child.terminate()
        try:
            self.child.wait(timeout=0.5)
        except subprocess.TimeoutExpired:
            self.child.kill()
            self.child.wait()
        self.thread.join(timeout=0.5)
        self.child.stdout.close()


def mix(blocks):
    total = [0] * (BLOCK // 2)
    for block in blocks:
        samples = array.array('h', block)
        if sys.byteorder != 'little':
            samples.byteswap()
        total = [a + b for a, b in zip(total, samples)]
    result = array.array('h', (max(-32768, min(32767, value)) for value in total))
    if sys.byteorder != 'little':
        result.byteswap()
    return result.tobytes()


def capture(args):
    # This adapter only accepts the exact native Coxinha capture format.
    expected = ['--raw', '--format=s16le', '--rate=48000', '--channels=1',
                '--latency-msec=20', '--device']
    if args[:-1] != expected:
        raise ValueError('unsupported private capture format; no unfiltered fallback')
    source = args[-1]
    sources, sinks = metadata('sources'), metadata('sinks')
    selected = next(row for row in sources if row['name'] == source)
    sink = next((row for row in sinks if row.get('monitor_source') in (source, selected['index'])
                 or row.get('monitor_source_name') == source), None)
    # Never mistake an unrecognised monitor for a microphone.
    monitor = (sink is not None
               or selected.get('monitor_of_sink', 2**32-1) != 2**32-1
               or selected.get('properties', {}).get('device.class') == 'monitor'
               or bool(selected.get('monitor_source')))
    if monitor and sink is None:
        raise ValueError('unresolved monitor; refusing mixed capture')
    snapshot = Snapshot()
    readers = {}
    ended = {}
    stopped = threading.Event()
    for sig in (signal.SIGTERM, signal.SIGINT):
        signal.signal(sig, lambda *_: stopped.set())
    tick = time.monotonic()
    try:
        while not stopped.is_set():
            stamp, inputs, outputs, blocked = snapshot.value
            fresh = time.monotonic() - stamp < 0.5
            if monitor:
                wanted = {str(row['index']): ['--device', source,
                          '--monitor-stream=' + str(row['index'])]
                          for row in outputs if fresh and row.get('sink') == sink['index']
                          and not row.get('corked', True) and allowed(row, blocked)}
            else:
                # A shared microphone cannot attribute local speech to an app.
                # Suppress it while Discord owns a live recording stream.
                private_mic = any(not row.get('corked', True) and excluded(row, blocked)
                                  for row in inputs)
                wanted = {'mic': ['--device', source]} if fresh and not private_mic else {}
            for key in set(readers) - wanted.keys():
                readers.pop(key).close()
            for key in list(readers):
                if readers[key].child.poll() is not None:
                    readers.pop(key).close()
                    ended[key] = stamp
            for key in wanted.keys() - readers.keys():
                # A short-lived playback stream can disappear between metadata polls.
                if stamp != ended.get(key):
                    readers[key] = Reader(wanted[key])
            ended = {key: value for key, value in ended.items() if key in wanted}
            sys.stdout.buffer.write(mix(reader.take() for reader in readers.values()))
            sys.stdout.buffer.flush()
            tick += 0.02
            stopped.wait(max(0, tick - time.monotonic()))
            if time.monotonic() - tick > 0.1:
                tick = time.monotonic()
    finally:
        snapshot.stop.set()
        for reader in readers.values():
            reader.close()
        snapshot.thread.join(timeout=1.5)
    return 0


if __name__ == '__main__':
    try:
        sys.exit(filter_detection(sys.argv[1:]) if Path(sys.argv[0]).name == 'pactl'
                 else capture(sys.argv[1:]))
    except BrokenPipeError:
        pass
    except Exception as error:
        print('Coxinha privacy adapter refused capture: ' + type(error).__name__, file=sys.stderr)
        sys.exit(1)
