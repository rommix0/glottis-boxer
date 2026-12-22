"""Build Glottis Boxer for the system this runs on, Windows or Linux, into dist/glottis-boxer-v<version>-<system>/ and
an archive of it: Glottis Boxer.vst3, Glottis Boxer.clap and the licences of what is inside.

Who made it is in the VST3's manifest, in the files' Windows details and at the top of the licences. All of that comes
from Cargo.toml.

usage: python tools/build.py

Stops if a crate it is built from is under a licence other than MIT, Apache-2.0 or ISC.
"""
import json
import os
import re
import shutil
import subprocess
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PACKAGE = tomllib.loads((ROOT / 'Cargo.toml').read_text('utf-8'))['package']
NAME, AUTHOR, VERSION = 'Glottis Boxer', PACKAGE['authors'][0], PACKAGE['version']
if sys.platform == 'win32':
    SYSTEM, TARGET, ARCHIVE = 'windows', 'x86_64-pc-windows-msvc', 'zip'
    LIBRARY, VST3_BINARY = 'glottis_boxer.dll', 'x86_64-win/%s.vst3' % NAME
else:
    SYSTEM, TARGET, ARCHIVE = 'linux', 'x86_64-unknown-linux-gnu', 'gztar'
    LIBRARY, VST3_BINARY = 'libglottis_boxer.so', 'x86_64-linux/%s.so' % NAME
OUT = ROOT / 'dist' / ('glottis-boxer-v%s-%s' % (VERSION, SYSTEM))
CONTENTS = OUT / (NAME + '.vst3') / 'Contents'
ALLOWED = {'MIT', 'Apache-2.0', 'ISC'}
NEWEST_GLIBC = 35  # 2.35: Ubuntu 22.04, Debian 12 and later

# what a DAW can read about the VST3 without loading it. tools/check_plugin.py holds it against the plugin's own answers
MANIFEST = {
    'Name': NAME,
    'Version': VERSION,
    'Factory Info': {
        'Vendor': AUTHOR,
        'URL': PACKAGE['repository'],
        'E-Mail': '',
        'Flags': {'Unicode': True, 'Classes Discardable': False, 'Component Non Discardable': False},
    },
    'Classes': [{
        'CID': b'GlottisBoxerV1__'.hex().upper(),
        'Category': 'Audio Module Class',
        'Name': NAME,
        'Vendor': AUTHOR,
        'Version': VERSION,
        'SDKVersion': 'VST 3.6.14',
        'Sub Categories': ['Instrument', 'Drum', 'Synth'],
        'Class Flags': 2,  # simple mode supported
        'Cardinality': 0x7FFFFFFF,  # many instances
        'Snapshots': [],
    }],
}

VERSION_INFO = """#pragma code_page(65001)
1 VERSIONINFO
FILEVERSION {numbers}
PRODUCTVERSION {numbers}
FILETYPE 2
{{
    BLOCK "StringFileInfo"
    {{
        BLOCK "040904B0"
        {{
            VALUE "CompanyName", "{author}"
            VALUE "FileDescription", "{name}: {description}"
            VALUE "FileVersion", "{version}"
            VALUE "InternalName", "{name}"
            VALUE "LegalCopyright", "{copyright}"
            VALUE "ProductName", "{name}"
            VALUE "ProductVersion", "{version}"
            VALUE "Comments", "Written by {author}. {repository}"
        }}
    }}
    BLOCK "VarFileInfo" {{ VALUE "Translation", 0x409, 1200 }}
}}
"""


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


def copyright_line():
    year = re.search(r'Copyright \(c\) (\d+)', (ROOT / 'LICENSE-MIT').read_text('utf-8'))[1]
    return 'Copyright (c) %s %s (%s)' % (year, AUTHOR, PACKAGE['license'])


def version_resource():
    """Compile the Windows details. Returns the file to link in."""
    kits = Path(os.environ['ProgramFiles(x86)'], 'Windows Kits/10/bin')
    compilers = sorted(kits.glob('10.*/x64/rc.exe'))
    if not compilers:
        sys.exit('no rc.exe: install the Windows SDK')
    script = ROOT / 'target' / 'version.rc'
    script.parent.mkdir(exist_ok=True)
    script.write_text(VERSION_INFO.format(
        name=NAME, author=AUTHOR, version=VERSION, numbers=VERSION.replace('.', ',') + ',0', copyright=copyright_line(),
        description=PACKAGE['description'], repository=PACKAGE['repository']), 'utf-8')
    subprocess.run([compilers[-1], '/nologo', script], check=True)
    return script.with_suffix('.res')


def build():
    # panics name source files: leave out whose
    flags = ['--remap-path-prefix=%s=~' % Path.home()]
    if SYSTEM == 'windows':
        # the C runtime goes into the plugin, so it needs nothing installed
        flags.append('-Ctarget-feature=+crt-static')
        last = 'link-arg=%s' % version_resource()
    else:
        # two functions of glibc 2.39 that std does without where they are missing. set to 0 it finds them missing, and
        # the build runs on older systems too
        flags.append('-Clink-arg=-Wl,--defsym=pidfd_spawnp=0,--defsym=pidfd_getpid=0')
        last = 'strip=symbols'
    subprocess.run(['cargo', 'rustc', '--lib', '--release', '--locked', '--target', TARGET,
                    '--config', 'target.%s.rustflags=%s' % (TARGET, json.dumps(flags)), '--', '-C', last],
                   cwd=ROOT, check=True)
    built = ROOT / 'target' / TARGET / 'release' / LIBRARY
    if SYSTEM == 'linux':
        # it would run here either way, so nothing else tells
        needed = max(int(minor) for minor in re.findall(rb'GLIBC_2\.(\d+)', built.read_bytes()))
        if needed > NEWEST_GLIBC:
            sys.exit('it needs glibc 2.%d, newer than 2.%d' % (needed, NEWEST_GLIBC))
    return built


def main():
    parts = crates()
    bad = [c for c in parts if not allowed(c['license'] or '')]
    for c in bad:
        print('not allowed:', c['name'], c['version'], c['license'])
    if bad:
        sys.exit(1)
    built = build()

    shutil.rmtree(OUT, ignore_errors=True)
    (CONTENTS / VST3_BINARY).parent.mkdir(parents=True)
    (CONTENTS / 'Resources').mkdir()
    shutil.copyfile(built, CONTENTS / VST3_BINARY)
    shutil.copyfile(built, OUT / (NAME + '.clap'))
    (CONTENTS / 'Resources' / 'moduleinfo.json').write_text(json.dumps(MANIFEST, indent=2), 'utf-8')
    top = '%s %s\nWritten by %s\n%s\n%s\n\nIt is built from the crates below.\n' % (
        NAME, VERSION, AUTHOR, PACKAGE['repository'], copyright_line())
    (OUT / (NAME + ' licences.txt')).write_text('\n'.join([top, *map(licence_text, parts)]), 'utf-8')
    # the names of whoever builds it stay out of the archive
    archive = shutil.make_archive(str(OUT), ARCHIVE, OUT.parent, OUT.name, owner='root', group='root')
    print('plugin ready:', OUT, 'and', archive)


if __name__ == '__main__':
    main()
