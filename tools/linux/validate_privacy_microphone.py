#!/usr/bin/python3
"""Test microphone gating with a remapped synthetic source, never a physical mic."""
import array
import json
import math
import os
from pathlib import Path
import signal
import subprocess
import sys
import threading
import time

adapter=Path(sys.argv[1]).resolve();root=Path(sys.argv[2]).resolve();root.mkdir(parents=True,exist_ok=True)
name='coxinha_privacy_mic_'+str(os.getpid());modules=[];children=[]
def load(*args):
    modules.append(subprocess.check_output(['/usr/bin/pactl','load-module',*args],text=True).strip())
try:
    load('module-null-sink','sink_name='+name)
    load('module-remap-source','master='+name+'.monitor','source_name='+name+'_input')
    playback=subprocess.Popen(['/usr/bin/pacat','--playback','--raw','--format=s16le','--rate=48000',
                               '--channels=1','--device='+name],stdin=subprocess.PIPE,stderr=subprocess.DEVNULL)
    children.append(playback)
    block=array.array('h',(int(4000*math.sin(2*math.pi*440*i/48000)) for i in range(48000))).tobytes()
    def feed():
        try:
            for _ in range(15):playback.stdin.write(block);playback.stdin.flush()
        except (BrokenPipeError,ValueError):pass
    feeder=threading.Thread(target=feed,daemon=True);feeder.start()
    with (root/'microphone.pcm').open('wb') as out, (root/'microphone.log').open('wb') as log:
        capture=subprocess.Popen([str(adapter/'parec'),'--raw','--format=s16le','--rate=48000',
                                  '--channels=1','--latency-msec=20','--device',name+'_input'],stdout=out,stderr=log)
        children.append(capture)
        time.sleep(2)
        discord=subprocess.Popen(['/usr/bin/parec','--raw','--device='+name+'_input',
                                  '--property=application.process.binary=Discord'],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
        children.append(discord)
        time.sleep(3)
        discord.terminate();discord.wait(timeout=2)
        time.sleep(3)
        capture.send_signal(signal.SIGTERM);capture.wait(timeout=4)
    samples=array.array('h',(root/'microphone.pcm').read_bytes())
    def rms(start,end):
        segment=samples[int(start*48000):int(end*48000)]
        return round(math.sqrt(sum(s*s for s in segment)/len(segment)),2)
    levels={'before':rms(1,1.8),'duringDiscordMic':rms(2.5,4.5),'after':rms(6.5,7.5)}
    assert levels['before']>2000 and levels['after']>2000 and levels['duringDiscordMic']==0,levels
    result={'passed':True,'rms':levels,'physicalMicrophoneUsed':False,'privateExitCode':capture.returncode}
    (root/'result.json').write_text(json.dumps(result,indent=2)+'\n');print(json.dumps(result,indent=2))
finally:
    for child in children:
        if child.poll() is None:child.terminate()
    for child in children:
        try:child.wait(timeout=2)
        except subprocess.TimeoutExpired:child.kill();child.wait()
    if 'feeder' in locals():feeder.join(timeout=1)
    if 'playback' in locals():
        try:playback.stdin.close()
        except BrokenPipeError:pass
    for module in reversed(modules):subprocess.run(['/usr/bin/pactl','unload-module',module],check=True)
