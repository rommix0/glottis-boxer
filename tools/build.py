"""Build Glottis Boxer for Windows into dist/: Glottis Boxer.vst3, Glottis Boxer.clap and the licences of what is inside.

usage: python tools/build.py

Stops if a crate it is built from is under a licence other than MIT, Apache-2.0 or ISC.
"""
import json
import re
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TARGET = 'x86_64-pc-windows-msvc'
NAME = 'Glottis Boxer'
ALLOWED = {'MIT', 'Apache-2.0', 'ISC'}


def allowed(expression):
    """Whether the allowed licences alone meet an expression."""
    words = re.sub(r' WITH [\w.-]+', '', expression.replace('/', ' OR '))  # an exception only adds permissions
    words = re.sub(r'[\w.-]+', lambda m: {'OR': 'or', 'AND': 'and'}.get(m[0], str(m[0] in ALLOWED)), words)
    if not re.fullmatch(r'(True|False|and|or|[() ])+', words):
        return False
    return eval(words)  # nothing but True, False, and, or and brackets


def crates():
    """What goes into the plugin, without the plugin itself."""
    command = ['cargo', 'tree', '--locked', '--target', TARGET, '-e', 'normal,build', '--prefix', 'none', '-f', '{p}']
    tree = subprocess.run(command, cwd=ROOT, check=True, capture_output=True, text=True).stdout
    used = {tuple(line.split()[:2]) for line in tree.splitlines() if line}
    command = ['cargo', 'metadata', '--format-version', '1', '--locked', '--filter-platform', TARGET]
    packages = json.loads(subprocess.run(command, cwd=ROOT, check=True, capture_output=True).stdout)['packages']
    found = [p for p in packages if (p['name'], 'v' + p['version']) in used and p['name'] != 'glottis_boxer']
    return sorted(found, key=lambda p: p['name'])


def licence_text(crate):
    parts = ['=' * 80, '%s %s (%s)' % (crate['name'], crate['version'], crate['license'])]
    for path in sorted(Path(crate['manifest_path']).parent.iterdir()):
        if path.is_file() and re.match(r'licen[cs]e|copying|notice', path.name, re.I):
            parts.append(path.read_text('utf-8', errors='replace'))
    return '\n'.join(parts)


def main():
    parts = crates()
    bad = [c for c in parts if not allowed(c['license'] or '')]
    for c in bad:
        print('not allowed:', c['name'], c['version'], c['license'])
    if bad:
        sys.exit(1)
    # the C runtime goes into the plugin, so it needs nothing installed. panics name source files: leave out whose
    flags = ['-Ctarget-feature=+crt-static', '--remap-path-prefix=%s=~' % Path.home()]
    subprocess.run(['cargo', 'build', '--lib', '--release', '--locked', '--target', TARGET,
                    '--config', 'target.%s.rustflags=%s' % (TARGET, json.dumps(flags))], cwd=ROOT, check=True)
    built = ROOT / 'target' / TARGET / 'release' / 'glottis_boxer.dll'
    out = ROOT / 'dist'
    folder = out / (NAME + '.vst3') / 'Contents' / 'x86_64-win'
    folder.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(built, folder / (NAME + '.vst3'))
    shutil.copyfile(built, out / (NAME + '.clap'))
    (out / (NAME + ' licences.txt')).write_text('\n'.join(map(licence_text, parts)), 'utf-8')
    print('plugin ready:', out)


if __name__ == '__main__':
    main()
