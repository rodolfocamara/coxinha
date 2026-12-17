#!/usr/bin/python3
"""Synthetic isolation acceptance. Uses only an inaudible temporary null sink."""
import argparse
import array
import json
import math
import os
from pathlib import Path
import signal
import subprocess
import threading
import time


def amplitude(data, frequency):
    # Ignore startup lookahead and the final stop window.
    samples = array.array('h', data[:len(data)//2*2])[48000: -24000]
    if not samples:
        raise AssertionError('not enough captured samples')
    re = sum(x * math.cos(2*math.pi*frequency*i/48000) for i,x in enumerate(samples))
    im = sum(x * math.sin(2*math.pi*frequency*i/48000) for i,x in enumerate(samples))
    return round(2 * math.hypot(re, im) / len(samples), 2)


def run(adapter, destination):
    destination.mkdir(parents=True, exist_ok=True)
    name = 'coxinha_privacy_probe_' + str(os.getpid())
    module = subprocess.check_output(['/usr/bin/pactl', 'load-module', 'module-null-sink',
                                      'sink_name=' + name], text=True).strip()
    children = []
    feeds = []
    def play(binary, frequency, title='Privacy synthetic tone'):
        child = subprocess.Popen(['/usr/bin/pacat', '--playback', '--raw', '--format=s16le',
                                 '--rate=48000', '--channels=1', '--device=' + name,
                                 '--property=application.process.binary=' + binary,
                                 '--property=application.name=' + binary,
                                 '--property=media.name=' + title,
                                 '--property=media.role=phone'], stdin=subprocess.PIPE,
                                 stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        children.append(child)
        block = array.array('h', (int(4000*math.sin(2*math.pi*frequency*i/48000))
                                 for i in range(48000))).tobytes()
        def feed():
            try:
                for _ in range(15):
                    child.stdin.write(block)
                    child.stdin.flush()
            except (BrokenPipeError, ValueError):
                pass
        thread = threading.Thread(target=feed, daemon=True); thread.start(); feeds.append(thread)
    captures = []
    handles = []
    try:
        play('teams-for-linux', 440)
        play('Discord', 880)
        play('chrome', 1320, 'Discord synthetic stream')
        play('firefox', 1760)
        time.sleep(0.4)
        # Prove the sink really contains all three signals before exclusion.
        for label, command in [('mixed', '/usr/bin/parec'), ('private', str(adapter/'parec'))]:
            handle = (destination/(label+'.pcm')).open('wb'); handles.append(handle)
            child = subprocess.Popen([command, '--raw', '--format=s16le', '--rate=48000',
                                     '--channels=1', '--latency-msec=20', '--device', name+'.monitor'],
                                     stdout=handle, stderr=(destination/(label+'.log')).open('wb'))
            captures.append(child)
        time.sleep(2)
        children[3].terminate(); children[3].wait(timeout=2)
        time.sleep(2)
        for child in captures:
            child.send_signal(signal.SIGTERM)
        codes = [child.wait(timeout=4) for child in captures]
        for handle in handles:handle.close()
        raw = {label:(destination/(label+'.pcm')).read_bytes() for label in ['mixed','private']}
        spectra = {label:{str(f):amplitude(data,f) for f in [440,880,1320]}
                   for label,data in raw.items()}
        # Exercise precisely the pactl path used by the installed detector.
        detection = json.loads(subprocess.check_output([str(adapter/'pactl'), '-f','json','list','sink-inputs']))
        names = [r.get('properties',{}).get('application.process.binary') for r in detection
                 if r.get('properties',{}).get('media.name','').startswith(('Privacy synthetic','Discord synthetic'))]
        assert 'Discord' not in names and 'chrome' not in names, names
        assert 'teams-for-linux' in names, names
        assert all(value > 2500 for value in spectra['mixed'].values()), spectra
        assert spectra['private']['440'] > 2500, spectra
        assert spectra['private']['880'] < 10 and spectra['private']['1320'] < 10, spectra
        assert codes[1] == 0, codes
        result = {'passed':True,'adapter':str(adapter),'amplitudes':spectra,
                  'detectorPreservedTeams':True,'detectorExcludedDiscordAndIdentifiedBrowser':True,
                  'privateExitCode':codes[1],'shortLivedAllowedStreamDidNotInterrupt':True,'audio':'synthetic sine waves in temporary null sink only'}
        (destination/'result.json').write_text(json.dumps(result,indent=2)+'\n')
        print(json.dumps(result,indent=2))
    finally:
        for child in captures+children:
            if child.poll() is None:child.terminate()
        for child in captures+children:
            try:child.wait(timeout=2)
            except subprocess.TimeoutExpired:child.kill();child.wait()
        for thread in feeds:thread.join(timeout=1)
        for child in children:
            try:child.stdin.close()
            except BrokenPipeError:pass
        for handle in handles:handle.close()
        subprocess.run(['/usr/bin/pactl','unload-module',module],check=True)


if __name__ == '__main__':
    parser=argparse.ArgumentParser();parser.add_argument('adapter',type=Path);parser.add_argument('destination',type=Path)
    args=parser.parse_args();run(args.adapter.resolve(),args.destination.resolve())
