#!/usr/bin/python3
"""Install a Coxinha-only Pulse adapter without replacing the application binary."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import tempfile


def install(launcher):
    launcher=launcher.resolve()
    script=(launcher/'launch-demo').read_text()
    if 'export PATH="$DEMO_DIR/host-bin:$PATH"' not in script:
        raise ValueError('launcher does not put its private host-bin first')
    source=Path(__file__).with_name('discord_privacy.py').read_bytes()
    directory=launcher/'host-bin';directory.mkdir(exist_ok=True)
    target=directory/'discord-privacy.py'
    for name in ['pactl','parec']:
        path=directory/name
        if os.path.lexists(path) and not (path.is_symlink() and os.readlink(path)=='discord-privacy.py'):
            raise FileExistsError('refusing to replace an existing audio command: '+str(path))
    if target.exists() and target.read_bytes()!=source:
        raise FileExistsError('different privacy adapter exists; review before updating')
    if not target.exists():
        descriptor,temporary=tempfile.mkstemp(prefix='.discord-privacy-',dir=directory)
        with os.fdopen(descriptor,'wb') as output:output.write(source)
        os.chmod(temporary,0o755);os.replace(temporary,target)
    for name in ['pactl','parec']:
        path=directory/name
        if not path.is_symlink():path.symlink_to('discord-privacy.py')
    return {'installed':str(target),'sha256':hashlib.sha256(source).hexdigest(),
            'commands':[str(directory/name) for name in ['pactl','parec']],
            'launcherModified':False,'binaryReplaced':False}


if __name__=='__main__':
    parser=argparse.ArgumentParser();parser.add_argument('launcher',type=Path)
    args=parser.parse_args();print(json.dumps(install(args.launcher),indent=2))
