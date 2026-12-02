#!/usr/bin/env python3
"""Check and optionally install distribution system dependencies for Akari."""

import argparse
from dataclasses import dataclass
import os
from pathlib import Path
import platform
import shlex
import shutil
import subprocess
import sys


@dataclass(frozen=True)
class Dependency:
    name: str
    scope: str
    packages: dict[str, str]


DEPENDENCIES = [
    Dependency('git', 'build', {'arch': 'git', 'debian': 'git', 'fedora': 'git'}),
    Dependency('python3', 'build', {'arch': 'python', 'debian': 'python3', 'fedora': 'python3'}),
    Dependency('dbus-daemon', 'build', {'arch': 'dbus', 'debian': 'dbus', 'fedora': 'dbus-daemon'}),
    Dependency('busctl', 'build', {'arch': 'systemd', 'debian': 'systemd', 'fedora': 'systemd'}),
    Dependency('setpriv', 'build', {'arch': 'util-linux', 'debian': 'util-linux', 'fedora': 'util-linux'}),
    Dependency('setsid', 'build', {'arch': 'util-linux', 'debian': 'util-linux', 'fedora': 'util-linux'}),
    Dependency('clang', 'build', {'arch': 'clang', 'debian': 'clang', 'fedora': 'clang'}),
    Dependency('cmake', 'build', {'arch': 'cmake', 'debian': 'cmake', 'fedora': 'cmake'}),
    Dependency('ninja', 'build', {'arch': 'ninja', 'debian': 'ninja-build', 'fedora': 'ninja-build'}),
    Dependency('pkg-config', 'build', {'arch': 'pkgconf', 'debian': 'pkg-config', 'fedora': 'pkgconf-pkg-config'}),
    Dependency('pkg:libseat', 'build', {'arch': 'seatd', 'debian': 'libseat-dev', 'fedora': 'libseat-devel'}),
    Dependency('pkg:libdrm', 'build', {'arch': 'libdrm', 'debian': 'libdrm-dev', 'fedora': 'libdrm-devel'}),
    Dependency('pkg:gtk+-3.0', 'build', {'arch': 'gtk3', 'debian': 'libgtk-3-dev', 'fedora': 'gtk3-devel'}),
    Dependency('pkg:epoxy', 'build', {'arch': 'libepoxy', 'debian': 'libepoxy-dev', 'fedora': 'libepoxy-devel'}),
    Dependency('pkg:liblzma', 'build', {'arch': 'xz', 'debian': 'liblzma-dev', 'fedora': 'xz-devel'}),
    Dependency('cargo', 'build', {'arch': 'rust', 'debian': 'cargo', 'fedora': 'cargo'}),
    Dependency('greetd', 'runtime', {'arch': 'greetd', 'debian': 'greetd', 'fedora': 'greetd'}),
    Dependency('sway', 'runtime', {'arch': 'sway', 'debian': 'sway', 'fedora': 'sway'}),
    Dependency('swaymsg', 'runtime', {'arch': 'sway', 'debian': 'sway', 'fedora': 'sway'}),
    Dependency('swaybg', 'runtime', {'arch': 'swaybg', 'debian': 'swaybg', 'fedora': 'swaybg'}),
    Dependency('accountsservice', 'runtime', {
        'arch': 'accountsservice',
        'debian': 'accountsservice',
        'fedora': 'accountsservice',
    }),
]


def get_distro_family():
    try:
        release = platform.freedesktop_os_release()
    except OSError:
        return None
    families = [release.get('ID', ''), *release.get('ID_LIKE', '').split()]
    for family in families:
        if family == 'arch':
            return 'arch'
        if family in {'debian', 'ubuntu'}:
            return 'debian'
        if family == 'fedora':
            return 'fedora'
    return None


def has_executable(command, fallbacks=()):
    if shutil.which(command) is not None:
        return True
    return any(os.access(path, os.X_OK) for path in fallbacks)


def has_pkg_config_module(module):
    return subprocess.run(
        ['pkg-config', '--exists', module],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    ).returncode == 0


def has_accounts_service():
    if Path('/usr/share/dbus-1/system-services/org.freedesktop.Accounts.service').is_file():
        return True
    return subprocess.run(
        [
            'busctl',
            '--system',
            'call',
            'org.freedesktop.Accounts',
            '/org/freedesktop/Accounts',
            'org.freedesktop.Accounts',
            'ListCachedUsers',
        ],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    ).returncode == 0


def is_dependency_present(dependency, *, pkg_config_available):
    name = dependency.name
    if name.startswith('pkg:'):
        return pkg_config_available and has_pkg_config_module(name.removeprefix('pkg:'))
    if name == 'greetd':
        return (
            has_executable('greetd', ('/usr/bin/greetd', '/usr/sbin/greetd'))
            and Path('/etc/pam.d/greetd').is_file()
        )
    if name == 'sway':
        return has_executable('sway', ('/usr/bin/sway',))
    if name == 'accountsservice':
        return has_accounts_service()
    return has_executable(name)


def find_missing_dependencies(scope):
    scopes = {'build', 'runtime'} if scope == 'all' else {scope}
    pkg_config_available = shutil.which('pkg-config') is not None
    return [
        dependency
        for dependency in DEPENDENCIES
        if dependency.scope in scopes
        and not is_dependency_present(dependency, pkg_config_available=pkg_config_available)
    ]


def get_install_packages(family, missing):
    return list(dict.fromkeys(dependency.packages[family] for dependency in missing))


def get_install_commands(family, packages, *, yes=False):
    prefix = ['sudo'] if os.geteuid() != 0 else []
    if family == 'arch':
        return [[*prefix, 'pacman', '-S', '--needed', *(['--noconfirm'] if yes else []), *packages]]
    if family == 'debian':
        return [
            [*prefix, 'apt-get', 'update'],
            [*prefix, 'apt-get', 'install', *(['-y'] if yes else []), *packages],
        ]
    if family == 'fedora':
        return [[*prefix, 'dnf', 'install', *(['-y'] if yes else []), *packages]]
    return None


def format_commands(commands):
    return ' && '.join(shlex.join(command) for command in commands)


def parse_arguments():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--scope', choices=['build', 'runtime', 'all'], default='build')
    parser.add_argument('--dry-run', action='store_true')
    parser.add_argument('--print-command', action='store_true')
    parser.add_argument('-y', '--yes', action='store_true')
    return parser.parse_args()


def main():
    arguments = parse_arguments()
    missing = find_missing_dependencies(arguments.scope)
    if not missing:
        if not arguments.print_command:
            print(f'All {arguments.scope} system dependencies are already installed.')
        return 0

    family = get_distro_family()
    packages = get_install_packages(family, missing) if family is not None else []
    commands = get_install_commands(family, packages, yes=arguments.yes) if family is not None else None
    missing_names = ', '.join(dependency.name for dependency in missing)
    missing_cargo = any(dependency.name == 'cargo' for dependency in missing)

    if arguments.print_command:
        if commands is not None:
            print(f'Install missing {arguments.scope} dependencies:\n  {format_commands(commands)}')
        else:
            print(f'Missing {arguments.scope} dependencies: {missing_names}')
            print('Automatic package installation supports Arch, Debian/Ubuntu, and Fedora; install them manually.')
        if missing_cargo:
            print('For Rust/Cargo, you can also install via rustup: https://rustup.rs')
        return 0

    print(f'Missing {arguments.scope} dependencies: {missing_names}')
    if commands is None:
        print(
            'Automatic package installation supports Arch, Debian/Ubuntu, and Fedora; install them manually.',
            file=sys.stderr,
        )
        if missing_cargo:
            print('For Rust/Cargo, you can also install via rustup: https://rustup.rs', file=sys.stderr)
        return 1

    print(f'Install command:\n  {format_commands(commands)}')
    if missing_cargo:
        print('For Rust/Cargo, you can also install via rustup: https://rustup.rs')
    if arguments.dry_run:
        return 0

    if not arguments.yes:
        if not sys.stdin.isatty():
            print('Run interactively or pass --yes to install automatically.', file=sys.stderr)
            return 1
        choice = input('Install missing system packages now? [y/N] ').strip().lower()
        if choice not in {'y', 'yes'}:
            print('Skipped system package installation.', file=sys.stderr)
            return 1

    for command in commands:
        subprocess.run(command, check=True)
    remaining = find_missing_dependencies(arguments.scope)
    if remaining:
        remaining_names = ', '.join(dependency.name for dependency in remaining)
        print(
            f'Package installation completed, but dependencies are still missing: {remaining_names}',
            file=sys.stderr,
        )
        return 1
    print(f'Installed missing {arguments.scope} system dependencies.')
    return 0


if __name__ == '__main__':
    try:
        sys.exit(main())
    except subprocess.CalledProcessError as error:
        print(f'Akari dependencies: command failed with exit status {error.returncode}.', file=sys.stderr)
        sys.exit(error.returncode or 1)
    except OSError as error:
        print(f'Akari dependencies: {error}', file=sys.stderr)
        sys.exit(1)
