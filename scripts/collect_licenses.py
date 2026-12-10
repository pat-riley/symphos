#!/usr/bin/env python3
"""Collect the exact resolved Cargo packages' license texts into an app bundle."""
import argparse
import json
import re
import shutil
import subprocess
from pathlib import Path


def collect(destination):
    host = next(line.split(': ', 1)[1] for line in subprocess.check_output(['rustc', '-vV'], text=True).splitlines() if line.startswith('host: '))
    metadata = json.loads(subprocess.check_output(['cargo', 'metadata', '--format-version=1', '--locked', '--filter-platform', host], text=True))
    destination = Path(destination)
    destination.mkdir(parents=True, exist_ok=True)
    manifest = []
    missing = []
    assets = Path(__file__).resolve().parents[1] / 'assets/licenses'
    upstream = json.loads((assets / 'upstream-sources.json').read_text())
    for package in metadata['packages']:
        if package['id'] in metadata['workspace_members']:
            continue  # Workspace and vendored projectM have their own notices.
        root = Path(package['manifest_path']).parent
        texts = sorted(p for p in root.iterdir() if p.is_file() and re.match(r'^(licen[cs]e|copying|notice)([.\-_]|$)', p.name, re.I))
        if package.get('license_file'):
            explicit = root / package['license_file']
            if explicit.is_file() and explicit not in texts:
                texts.append(explicit)
        name = f"{package['name']}-{package['version']}"
        sources = []
        fallback = not texts
        if fallback:
            expression = package.get('license') or ''
            # Respect the package's published license choice. Preserve original
            # upstream notices where crates omit repository-level license files.
            if expression in ('MIT', 'MIT OR Apache-2.0', 'Apache-2.0 OR MIT', 'Zlib OR Apache-2.0 OR MIT', '(MIT OR Apache-2.0) AND OFL-1.1 AND Ubuntu-font-1.0'):
                texts.append(assets / 'SPDX-MIT.txt')
            elif expression == 'Apache-2.0':
                texts.append(assets / 'spirv.txt')
            else:
                missing.append(name)
                continue
            repo = package.get('repository') or ''
            family = ('egui' if 'emilk/egui' in repo else 'accesskit' if 'AccessKit/accesskit' in repo else 'profiling' if 'aclysma/profiling' in repo else 'defmt' if 'knurling-rs/defmt' in repo else None)
            if family:
                revision = json.loads((root / '.cargo_vcs_info.json').read_text())['git']['sha1']
                if revision not in upstream[family]['url']:
                    raise ValueError(f'Refresh upstream license provenance for {name} at {revision}')
                texts.append(assets / upstream[family]['file']); sources.append(upstream[family])
            if 'madsmtm/objc2' in repo:
                vcs = json.loads((root / '.cargo_vcs_info.json').read_text())['git']['sha1'][:7]
                key = 'objc-' + vcs
                if key in upstream:
                    texts.append(assets / upstream[key]['file']); sources.append(upstream[key])
                # These are original upstream notices, retained in addition to
                # current license policy and package-level author metadata.
                texts.append(assets / 'objc-4fc083f.txt')
            for readme in root.glob('README*'):
                if readme.is_file(): texts.append(readme)
            texts.append(root / 'Cargo.toml')
        # Embedded fonts carry independent font licenses. Preserve all of them,
        # including nonstandard names, instead of relying on the crate's MIT choice.
        fonts = root / 'fonts'
        if fonts.is_dir():
            texts.extend(p for p in fonts.rglob('*.txt') if p.is_file())
        target = destination / name
        target.mkdir(exist_ok=True)
        for source in texts:
            shutil.copyfile(source, target / source.name)
        manifest.append({'name': package['name'], 'version': package['version'], 'license': package.get('license'), 'repository': package.get('repository'), 'files': [p.name for p in texts], 'authors': package['authors'], 'license_text_fallback': fallback, 'upstream_notices': sources})
    if missing:
        raise ValueError('License text missing for: ' + ', '.join(missing) + '. Add an attributed license override before distributing.')
    (destination / 'cargo-packages.json').write_text(json.dumps(manifest, indent=2) + '\n')
    return len(manifest)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('destination', type=Path)
    args = parser.parse_args()
    try:
        print(f'Bundled license texts for {collect(args.destination)} Cargo packages')
    except (ValueError, OSError, subprocess.CalledProcessError) as error:
        parser.exit(1, f'License collection failed: {error}\n')


if __name__ == '__main__':
    main()
