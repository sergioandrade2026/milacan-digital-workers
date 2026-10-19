"""Preserve compiler arguments when crossing from Windows to Linux with Zig."""
import ctypes
import os
import shlex
import subprocess
import sys
import tempfile
from pathlib import Path

zig = Path(__file__).resolve().parent / 'linux-build-tools' / 'ziglang' / 'zig.exe'
arguments = []
for argument in sys.argv[1:]:
    if argument.startswith('@') and Path(argument[1:]).is_file():
        raw = Path(argument[1:]).read_bytes()
        text = raw.decode('utf-16' if raw.startswith((b'\xff\xfe', b'\xfe\xff')) else 'utf-8')
        arguments.extend(shlex.split(text, posix=True))
    else:
        arguments.append(argument)
arguments = [argument for argument in arguments if argument != '--target=x86_64-unknown-linux-gnu']
# Zig 0.13's ELF linker response handling needs paths without spaces on Windows.
profile = os.environ['USERPROFILE']
buffer = ctypes.create_unicode_buffer(32768)
if not ctypes.windll.kernel32.GetShortPathNameW(profile, buffer, len(buffer)):
    raise SystemExit('Nao foi possivel resolver o caminho curto do perfil Windows para o linker Linux.')
short_profile = buffer.value
arguments = [argument.replace(profile, short_profile).replace('\\', '/') for argument in arguments]
zig_path = str(zig).replace(profile, short_profile)
command = [zig_path, 'cc', '-target', 'x86_64-linux-gnu.2.31', *arguments]
response_path = None
try:
    if len(subprocess.list2cmdline(command)) > 26000:
        with tempfile.NamedTemporaryFile(mode='w', encoding='utf-8', suffix='.rsp', dir=Path(__file__).parent, delete=False) as response:
            response.write('\n'.join(shlex.quote(argument) for argument in arguments))
            response_path = Path(response.name)
        command = [zig_path, 'cc', '-target', 'x86_64-linux-gnu.2.31', '@' + str(response_path).replace(profile, short_profile).replace('\\', '/')]
    result = subprocess.call(command)
finally:
    if response_path is not None:
        response_path.unlink(missing_ok=True)
raise SystemExit(result)
