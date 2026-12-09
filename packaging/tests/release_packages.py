#!/usr/bin/env python3
"""Local package contracts with synthetic binaries; no host installation or Rust build."""
import io
import json
import os
from pathlib import Path
import shutil
import shlex
import subprocess
import sys
import tarfile
import tempfile
import tomllib
import unittest
import xml.etree.ElementTree as ET

ROOT = Path(os.environ.get('PAGENOR_PACKAGE_TEST_ROOT', Path(__file__).resolve().parents[2]))
VERSION = tomllib.loads((ROOT / 'Cargo.toml').read_text())['workspace']['package']['version']
APP_ID = 'org.pagenor.app'


class ReleasePackages(unittest.TestCase):
    def test_completion_workflow_builds_only_immutable_mac_linux_source_without_publication(self):
        import yaml
        workflow = yaml.safe_load((ROOT / '.github/workflows/complete-desktop-release.yml').read_text())
        self.assertEqual(set(workflow['jobs']), {'version', 'macos', 'linux', 'flatpak'})
        self.assertEqual(workflow['permissions']['contents'], 'read')
        self.assertEqual(workflow['on']['push']['branches'], ['codex/release-0151-unix'])
        self.assertFalse(workflow['concurrency']['cancel-in-progress'])
        for name in ['macos', 'linux', 'flatpak']:
            job = workflow['jobs'][name]
            self.assertEqual(job['env']['PAGENOR_BUILD_SHA'], '${{ needs.version.outputs.source }}')
            checkouts = [step for step in job['steps'] if step.get('uses', '').startswith('actions/checkout@')
                         and not step.get('with', {}).get('repository')]
            self.assertEqual(len(checkouts), 1)
            self.assertEqual(checkouts[0]['with']['ref'], '${{ needs.version.outputs.source }}')
        mac_steps = workflow['jobs']['macos']['steps']
        self.assertTrue(any('verify-pagemaker.py' in step.get('run', '') and 'hdiutil attach -readonly' in step['run'] for step in mac_steps))
        self.assertEqual(set(workflow['jobs']['flatpak']['needs']), {'version', 'linux'})

    def test_completion_source_gate_rejects_unverified_or_mismatched_release_sources(self):
        import base64
        import yaml
        workflow = yaml.safe_load((ROOT / '.github/workflows/complete-desktop-release.yml').read_text())
        step = workflow['jobs']['version']['steps'][0]
        script = step['run'].split("python3 - <<'PYGATE'\n", 1)[1].split('\nPYGATE', 1)[0]
        names = ['Quality (macos-15)', 'Quality (windows-latest)', 'Quality (ubuntu-22.04)', 'Minimum Rust (1.95)']
        for variant in ['ok', 'draft', 'wrong-tag', 'moved-tag', 'changed-source', 'failed-job', 'missing-job', 'running', 'wrong-workflow', 'wrong-version']:
            release = dict(draft=False, tag_name='v' + VERSION, target_commitish='a' * 40)
            tag = {'object': {'type': 'commit', 'sha': 'a' * 40}}
            quality = dict(workflowName='CI', headSha='a' * 40, status='completed', conclusion='success',
                           jobs=[dict(name=name, conclusion='success') for name in names])
            version = VERSION
            if variant == 'draft': release['draft'] = True
            if variant == 'wrong-tag': release['tag_name'] = 'v99.0.0'
            if variant == 'moved-tag': tag['object']['sha'] = 'b' * 40
            if variant == 'changed-source': quality['headSha'] = 'b' * 40
            if variant == 'failed-job': quality['jobs'][0]['conclusion'] = 'failure'
            if variant == 'missing-job': quality['jobs'].pop()
            if variant == 'running': quality['status'] = 'in_progress'
            if variant == 'wrong-workflow': quality['workflowName'] = 'Unrelated'
            if variant == 'wrong-version': version = '99.0.0'
            manifest = {'content': base64.b64encode(('[workspace.package]\nversion = "' + version + '"\n').encode()).decode()}
            for name, value in [('release', release), ('tag', tag), ('quality', quality), ('manifest', manifest)]:
                (self.path / (name + '.json')).write_text(json.dumps(value))
            output = self.path / ('source-gate-' + variant)
            env = dict(self.env, RUNNER_TEMP=str(self.path), GITHUB_OUTPUT=str(output), SOURCE_TAG='v' + VERSION)
            result = subprocess.run([sys.executable, '-c', script], env=env, capture_output=True, text=True)
            self.assertEqual(result.returncode == 0, variant == 'ok', variant + ': ' + result.stdout + result.stderr)
            if variant == 'ok':
                self.assertIn('source=' + 'a' * 40, output.read_text())
            else:
                self.assertFalse(output.exists(), 'a rejected source must never reach build outputs')

    def test_desktop_release_preserves_existing_version_and_runs_source_quality(self):
        import yaml
        jobs = yaml.safe_load((ROOT / '.github/workflows/desktop-release.yml').read_text())['jobs']
        self.tool('gh', '#!/bin/sh\nexit "${PAGENOR_TEST_RELEASE_LOOKUP_EXIT:-1}"\n')
        step = next(s for s in jobs['version']['steps'] if s.get('id') == 'v')
        for exists in [True, False]:
            output = self.path / f'version-{exists}.txt'
            env = dict(self.env, INPUT_VERSION='', GITHUB_SHA='a' * 40,
                       GITHUB_OUTPUT=str(output), GITHUB_STEP_SUMMARY=str(self.path / 'summary'),
                       PAGENOR_TEST_RELEASE_LOOKUP_EXIT='0' if exists else '1')
            result = subprocess.run(['bash', '-c', step['run']], cwd=ROOT, env=env,
                                    capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn(f'build={str(not exists).lower()}', output.read_text())
        for name in ['macos', 'windows', 'linux', 'flatpak', 'install', 'publish']:
            self.assertEqual(jobs[name]['if'], "needs.version.outputs.build == 'true'")
        self.assertNotIn('if', jobs['quality'])
        self.assertTrue({'quality', 'macos', 'windows', 'linux', 'flatpak', 'install'} <= set(jobs['publish']['needs']))

    def test_installer_artifacts_survive_source_checkout(self):
        import yaml
        for workflow, job in [('desktop-release.yml', 'install'), ('windows-maintenance.yml', 'verify')]:
            steps = yaml.safe_load((ROOT / '.github/workflows' / workflow).read_text())['jobs'][job]['steps']
            checkout = next(i for i, s in enumerate(steps) if s.get('uses', '').startswith('actions/checkout@'))
            download = next(i for i, s in enumerate(steps) if s.get('uses', '').startswith('actions/download-artifact@'))
            self.assertLess(checkout, download, f'{workflow}: checkout deletes previously downloaded packages')

    def test_reused_publication_requires_original_build_gates_and_unchanged_source(self):
        import yaml
        job = yaml.safe_load((ROOT / '.github/workflows/windows-maintenance.yml').read_text())['jobs']['publish']
        self.assertEqual(job['needs'], 'verify')
        self.assertIn("needs.verify.result == 'success'", job['if'])
        step = next(s for s in job['steps'] if s.get('id') == 'gate')
        names = ['version', 'macOS universal', 'Windows x64', 'Windows x86', 'Windows arm64',
                 'Linux x86_64', 'Linux aarch64', 'Flatpak x86_64', 'Flatpak aarch64',
                 'Quality (macos-15)', 'Quality (windows-latest)', 'Quality (ubuntu-22.04)']
        self.tool('gh', '#!/bin/sh\ncat "$PAGENOR_TEST_RUN_METADATA"\n')
        self.tool('git', '#!/bin/sh\ncase "$1" in merge-base) exit 0;; diff) printf "%s" "$PAGENOR_TEST_CHANGED";; *) exit 2;; esac\n')
        metadata = self.path / 'build.json'
        env = dict(self.env, PACKAGE_RUN='123', ARTIFACT_PREFIX='release-windows',
                   GITHUB_REPOSITORY='appajid/pagenor', RUNNER_TEMP=str(self.path),
                   GITHUB_OUTPUT=str(self.path / 'gate-output'), PAGENOR_TEST_RUN_METADATA=str(metadata),
                   PAGENOR_TEST_CHANGED='')
        for variant in ['ok', 'failed-quality', 'missing-mac', 'running', 'wrong-workflow', 'changed-source']:
            data = dict(workflowName='Desktop release', status='completed', headSha='a' * 40,
                        jobs=[dict(name=n, conclusion='success') for n in names])
            if variant == 'failed-quality': data['jobs'][-1]['conclusion'] = 'failure'
            if variant == 'missing-mac': data['jobs'] = [j for j in data['jobs'] if j['name'] != 'macOS universal']
            if variant == 'running': data['status'] = 'in_progress'
            if variant == 'wrong-workflow': data['workflowName'] = 'Unrelated workflow'
            metadata.write_text(json.dumps(data))
            run_env = dict(env, PAGENOR_TEST_CHANGED='Cargo.toml\n' if variant == 'changed-source' else '')
            result = subprocess.run(['bash', '-c', step['run']], cwd=ROOT, env=run_env, capture_output=True, text=True)
            self.assertEqual(result.returncode == 0, variant == 'ok', variant + ': ' + result.stdout + result.stderr)

    def test_reused_publication_requires_exact_twenty_payloads(self):
        import yaml
        job = yaml.safe_load((ROOT / '.github/workflows/windows-maintenance.yml').read_text())['jobs']['publish']
        step = next(s for s in job['steps'] if s.get('name') == 'Publish exact verified desktop artifacts')
        root = self.path / 'reused-release'
        assets = root / 'dist/release'
        assets.mkdir(parents=True)
        names = {f'pagenor-{VERSION}-macos-universal.dmg', f'pagenor-cli-{VERSION}-macos-universal.zip'}
        names |= {f'pagenor-{VERSION}-windows-{a}{s}' for a in ['x64', 'x86', 'arm64'] for s in ['.msi', '-portable.zip']}
        names |= {f'pagenor-{VERSION}-linux-{a}{s}' for a in ['x86_64', 'aarch64'] for s in ['.AppImage', '.AppImage.zsync', '.deb', '.rpm', '.tar.gz', '.flatpak']}
        for name in names: (assets / name).write_bytes(b'original synthetic payload')
        notes = root / f'docs/releases/{VERSION}.md'
        notes.parent.mkdir(parents=True)
        notes.write_text('Release verification test\n')
        capture = self.path / 'reused-gh-args'
        self.tool('gh', '#!/bin/sh\ncase "$1 $2" in "release view") exit 1;; "release create") printf "%s\\n" "$@" > "$PAGENOR_TEST_CAPTURE";; *) exit 2;; esac\n')
        self.tool('sha256sum', '#!/usr/bin/env python3\nimport hashlib,sys\nfor f in sys.argv[1:]: print(hashlib.sha256(open(f,"rb").read()).hexdigest()+"  "+f)\n')
        env = dict(self.env, VERSION=VERSION, SOURCE_SHA='a' * 40, PACKAGE_RUN='123',
                   GITHUB_RUN_ID='456', RUNNER_TEMP=str(self.path), PAGENOR_TEST_CAPTURE=str(capture))
        result = subprocess.run(['bash', '-c', step['run']], cwd=root, env=env, capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        args = capture.read_text().splitlines()
        self.assertEqual(args[args.index('--target') + 1], 'a' * 40)
        self.assertEqual(len(list(assets.iterdir())), 21)
        capture.unlink()
        (assets / 'SHA256SUMS.txt').unlink()
        (assets / next(iter(names))).unlink()
        result = subprocess.run(['bash', '-c', step['run']], cwd=root, env=env, capture_output=True, text=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse(capture.exists(), 'missing payload must stop publication')

    def test_publish_requires_notes_for_the_matching_version(self):
        import yaml
        jobs = yaml.safe_load((ROOT / '.github/workflows/desktop-release.yml').read_text())['jobs']
        step = next(s for s in jobs['publish']['steps'] if s.get('name') == 'Checksums and release')
        root = self.path / 'publish'
        assets = root / 'dist/release'
        assets.mkdir(parents=True)
        (assets / 'example.zip').write_bytes(b'synthetic release asset')
        notes = root / f'docs/releases/{VERSION}.md'
        notes.parent.mkdir(parents=True)
        notes.write_text(f'Pagenor {VERSION} release notes\n')
        capture = self.path / 'gh-create-args'
        self.tool('gh', '#!/bin/sh\ncase "$1 $2" in\n  "release view") exit 1;;\n  "release create") printf "%s\\n" "$@" > "$PAGENOR_TEST_CAPTURE";;\n  *) exit 2;;\nesac\n')
        self.tool('sha256sum', '#!/usr/bin/env python3\nimport hashlib,sys\nfor f in sys.argv[1:]:\n print(hashlib.sha256(open(f,"rb").read()).hexdigest()+"  "+f)\n')
        env = dict(self.env, VERSION=VERSION, GITHUB_SHA='a' * 40, PAGENOR_TEST_CAPTURE=str(capture))
        result = subprocess.run(['bash', '-c', step['run']], cwd=root, env=env, capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        args = capture.read_text().splitlines()
        self.assertEqual(args[args.index('--notes-file') + 1], f'docs/releases/{VERSION}.md')
        self.assertIn(f'v{VERSION}', args)
        capture.unlink()
        notes.unlink()
        result = subprocess.run(['bash', '-c', step['run']], cwd=root, env=env, capture_output=True, text=True)
        self.assertNotEqual(result.returncode, 0, 'a missing matching release note must stop publication')
        self.assertFalse(capture.exists(), 'missing notes must fail before gh release create')

    def test_pagemaker_fixture_carries_original_english_and_high_byte_text(self):
        output=self.path/'synthetic.p65'
        subprocess.run([sys.executable,str(ROOT/'packaging/tests/pagemaker_fixture.py'),str(output)],check=True)
        expected=json.loads(output.with_suffix('.expected.json').read_text())
        self.assertEqual(expected,{'pages':3,'text':'Pagenor PageMaker fixture: English 123 and caf\u00e9.'})
        data=output.read_bytes()
        self.assertEqual(data[:8],bytes.fromhex('d0cf11e0a1b11ae1'))
        self.assertIn(expected['text'].encode('cp1252'),data)
        verifier=(ROOT/'packaging/windows/verify-pagemaker.ps1').read_text()
        self.assertIn("ChangeExtension($Fixture, 'expected.json')",verifier)
        self.assertIn('preview -cne ($expected.text',verifier)

    def test_macos_pagemaker_verifier_rejects_marker_text_empty_stories_and_changed_bytes(self):
        import importlib.util
        from unittest.mock import patch
        spec=importlib.util.spec_from_file_location('verify_pagemaker',ROOT/'packaging/macos/verify-pagemaker.py')
        module=importlib.util.module_from_spec(spec);spec.loader.exec_module(module)
        legal=self.path/'legal';legal.mkdir()
        for name in ['libpagemaker-0.0.4.tar.xz','librevenge-0.0.6.tar.xz','pmd2raw-byte-v2.patch',
                     'LICENSE-MPL-2.0.txt','LICENSE-Boost.txt','LICENSE-zlib.txt','build.py','CMakeLists.txt']:
            (legal/name).write_text('synthetic notice')
        fixture=self.path/'test.p65';fixture.write_bytes(b'synthetic')
        text='Pagenor PageMaker fixture: English 123 and caf\u00e9.'
        fixture.with_suffix('.expected.json').write_text(json.dumps({'pages':3,'text':text}))
        argv=['verify','--directory',str(self.path),'--legal',str(legal),'--fixture',str(fixture),'--arch','universal']
        for preview in [text+'\n','@PAGENOR-BYTES-V2@'+text.encode('cp1252').hex(),'',text.replace('caf\u00e9','cafe')+'\n']:
            report={'pageCount':3,'stories':[{'preview':preview}]}
            def output(args,**kwargs):
                if args[-1]=='--version':return 'pmd2raw 0.0.4-pagenor-byte-v2'
                if args[0]=='/usr/bin/otool':return 'helper:\n\t/usr/lib/libSystem.B.dylib (compatibility version 1.0.0)\n'
                return json.dumps(report).encode()
            with patch.object(sys,'argv',argv),patch.object(module.subprocess,'run'),patch.object(module.subprocess,'check_output',side_effect=output):
                if preview==text+'\n':module.main()
                else:
                    with self.assertRaisesRegex(RuntimeError,'text transport'):module.main()

    def test_windows_extensions_share_a_single_open_verb_and_document_icon(self):
        ns = {'w': 'http://wixtoolset.org/schemas/v4/wxs'}
        wix = ET.parse(ROOT / 'packaging/windows/pagenor.wxs')
        progid = wix.find('.//w:ProgId', ns)
        self.assertEqual(progid.attrib['Id'], 'Pagenor.Document')
        self.assertEqual(progid.attrib['Icon'], 'PagenorDocumentIcon')
        extensions = progid.findall('w:Extension', ns)
        self.assertEqual([e.attrib['Id'] for e in extensions], ['pgnr'])
        self.assertEqual(len(progid.findall('.//w:Verb', ns)), 1)
        aliases = wix.findall('.//w:RegistryValue', ns)
        legacy = [r.attrib for r in aliases if r.attrib['Key'] == r'Software\Classes\.pagenor']
        self.assertTrue(any(r.get('Name') is None and r['Value'] == 'Pagenor.Document' for r in legacy))
        self.assertTrue(any(r.get('Name') == 'Content Type' and r['Value'] == extensions[0].attrib['ContentType'] for r in legacy))
        payload = wix.find('.//w:Files', ns)
        self.assertEqual(payload.attrib['Directory'], 'LICENSEFOLDER')
        self.assertEqual(payload.attrib['Include'], r'$(var.BinDir)\licenses\**')

    def test_windows_interactive_setup_includes_success_and_required_converter(self):
        ns = {'w': 'http://wixtoolset.org/schemas/v4/wxs', 'ui': 'http://wixtoolset.org/schemas/v4/wxs/ui'}
        wix = ET.parse(ROOT / 'packaging/windows/pagenor.wxs')
        ui = wix.find('.//ui:WixUI', ns)
        self.assertEqual(ui.attrib, {'Id': 'WixUI_InstallDir', 'InstallDirectory': 'INSTALLFOLDER'})
        text = wix.find('.//w:Property[@Id="WIXUI_EXITDIALOGOPTIONALTEXT"]', ns)
        self.assertIn('installed successfully', text.attrib['Value'])
        helper = wix.find('.//w:File[@Id="PageMakerHelperExe"]', ns)
        self.assertEqual(helper.attrib['Source'], r'$(var.BinDir)\helpers\pmd2raw-byte-v2.exe')
        package = (ROOT / 'packaging/windows/package.ps1').read_text()
        self.assertIn('WixToolset.UI.wixext/5.0.2', package)
        self.assertIn("packaging/pagemaker/build.py", package)
        self.assertIn("Copy-Item (Join-Path $Stage 'helpers') $Portable -Recurse", package)
        self.assertIn('PageMaker helper architecture mismatch', package)
        desktop = wix.find('.//w:Shortcut[@Id="DesktopShortcut"]', ns)
        self.assertEqual(desktop.attrib['Directory'], 'DesktopFolder')
        self.assertEqual(desktop.attrib['WorkingDirectory'], 'INSTALLFOLDER')
        self.assertEqual(desktop.attrib['Icon'], 'PagenorIcon.ico')
        self.assertIsNotNone(wix.find('.//w:MajorUpgrade', ns))

    def test_helper_download_rejects_changed_source_before_extracting(self):
        import importlib.util
        spec = importlib.util.spec_from_file_location('pagemaker_build', ROOT / 'packaging/pagemaker/build.py')
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        (self.path / 'libpagemaker-0.0.4.tar.xz').write_bytes(b'corrupt source archive')
        with self.assertRaisesRegex(RuntimeError, 'checksum mismatch'):
            module.fetch('libpagemaker-0.0.4', self.path)

    def test_helper_patch_is_applied_inside_a_parent_checkout(self):
        import importlib.util
        spec = importlib.util.spec_from_file_location('pagemaker_build', ROOT / 'packaging/pagemaker/build.py')
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        outer = self.path / 'checkout'
        source = outer / 'target/upstream'
        source.mkdir(parents=True)
        subprocess.run(['git', 'init', '--quiet', str(outer)], check=True)
        (outer / 'sample.txt').write_text('parent must stay unchanged\n')
        (source / 'sample.txt').write_bytes(b'before\n')
        patch = self.path / 'helper.patch'
        patch.write_bytes(b'--- a/sample.txt\r\n+++ b/sample.txt\r\n@@ -1 +1 @@\r\n-before\r\n+after\r\n')
        from unittest.mock import patch as mock_patch
        with mock_patch.dict(os.environ, {'GIT_CONFIG_COUNT': '1', 'GIT_CONFIG_KEY_0': 'core.autocrlf', 'GIT_CONFIG_VALUE_0': 'true'}):
            module.apply_patch(source, patch)
        self.assertEqual((source / 'sample.txt').read_text(), 'after\n')
        self.assertEqual((outer / 'sample.txt').read_text(), 'parent must stay unchanged\n')

    def test_helper_selects_a_cmake_generator_matching_installed_visual_studio(self):
        import importlib.util
        spec = importlib.util.spec_from_file_location('pagemaker_build', ROOT / 'packaging/pagemaker/build.py')
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        generators = [{'name': 'Visual Studio 17 2022'}, {'name': 'Visual Studio 18 2026'}]
        modern = {'installationVersion': '18.0.1', 'installationPath': 'C:/VS2026'}
        older = {'installationVersion': '17.14.0', 'installationPath': 'C:/VS2022'}
        self.assertEqual(module.select_visual_studio([modern], generators), ('Visual Studio 18 2026', 'C:/VS2026'))
        self.assertEqual(module.select_visual_studio([older], generators), ('Visual Studio 17 2022', 'C:/VS2022'))
        self.assertEqual(module.select_visual_studio([older, modern], generators), ('Visual Studio 18 2026', 'C:/VS2026'))
        with self.assertRaisesRegex(RuntimeError, 'No installed Visual Studio'):
            module.select_visual_studio([modern], generators[:1])

    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix='pagenor-packaging-')
        self.addCleanup(self.temp.cleanup)
        self.path = Path(self.temp.name)
        self.shims = self.path / 'tools'
        self.shims.mkdir()
        self.tool('uname', '#!/bin/sh\ncase "$1" in -s) echo "${PAGENOR_TEST_OS:-Linux}";; *) echo "${PAGENOR_TEST_ARCH:-x86_64}";; esac\n')
        self.tool('strip', '#!/bin/sh\nexit 0\n')
        self.tool('install', '''#!/usr/bin/env python3
import os, shutil, sys
from pathlib import Path
args=sys.argv[1:]; mode=0o644
while args and args[0].startswith('-'):
    a=args.pop(0)
    if a=='-m': mode=int(args.pop(0),8)
    elif a.startswith('-Dm'): mode=int(a[3:],8)
    else: raise SystemExit('unsupported test install option')
dest=Path(args[-1])
for source in args[:-1]:
    target=dest/Path(source).name if dest.is_dir() or len(args)>2 else dest
    target.parent.mkdir(parents=True,exist_ok=True)
    shutil.copyfile(source,target); os.chmod(target,mode)
''')
        self.env = dict(os.environ, PATH=str(self.shims) + os.pathsep + os.environ['PATH'],
                        CARGO_TARGET_DIR=str(self.path / 'target'), DIST=str(self.path / 'dist'),
                        PAGENOR_VERSION=VERSION, PAGENOR_BUILD_DATE='2026-10-10')
        self.env.pop('GITHUB_REPOSITORY', None)
        self.env.pop('CRAFT_FONTS_DIR', None)
        for name in ['CROSS_ARCH', 'CROSS_TARGET', 'CROSS_COMPILE', 'EMULATOR']:
            self.env.pop(name, None)

    def tool(self, name, contents):
        p = self.shims / name
        p.write_text(contents)
        p.chmod(0o755)
        return p

    def run_script(self, script, *args, success=True, env=None):
        result = subprocess.run(['bash', str(ROOT / script), *map(str, args)],
                                cwd=self.path, env=env or self.env, capture_output=True, text=True)
        if success:
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        else:
            self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
        return result

    def release_tar(self, arch='x86_64', machine=None, extras=()):
        base = f'pagenor-{VERSION}-linux-{arch}'
        machine = machine or {'x86_64': b'\x3e\x00', 'aarch64': b'\xb7\x00'}[arch]
        header = b'\x7fELF\x02\x01' + b'\x00' * 12 + machine + b'synthetic fixture'
        resources = {
            'bin/pagenor': header, 'bin/pagenor-cli': header,
            f'share/applications/{APP_ID}.desktop': (ROOT / f'packaging/linux/{APP_ID}.desktop').read_bytes(),
            f'share/mime/packages/{APP_ID}.xml': (ROOT / f'packaging/linux/{APP_ID}.mime.xml').read_bytes(),
            f'share/metainfo/{APP_ID}.metainfo.xml': (ROOT / f'packaging/linux/{APP_ID}.metainfo.xml.in').read_bytes(),
            f'share/icons/hicolor/256x256/apps/{APP_ID}.png': b'synthetic icon',
            f'share/icons/hicolor/scalable/apps/{APP_ID}.svg': b'<svg/>',
            f'share/icons/hicolor/256x256/mimetypes/{APP_ID}.document.png': b'synthetic document icon',
            f'share/icons/hicolor/scalable/mimetypes/{APP_ID}.document.svg': b'<svg/>',
            'share/doc/pagenor/LICENSE-MIT': (ROOT / 'LICENSE-MIT').read_bytes(),
            'share/doc/pagenor/LICENSE-APACHE': (ROOT / 'LICENSE-APACHE').read_bytes(),
        }
        out = self.path / 'release.tar.gz'
        with tarfile.open(out, 'w:gz') as tar:
            for name, payload in resources.items():
                info = tarfile.TarInfo(base + '/' + name)
                info.mode = 0o755 if name.startswith('bin/') else 0o644
                info.size = len(payload)
                tar.addfile(info, io.BytesIO(payload))
            for info, payload in extras:
                tar.addfile(info, io.BytesIO(payload) if payload is not None else None)
        return out

    def cross_env(self):
        env = dict(self.env, CROSS_ARCH='riscv64', CROSS_TARGET='riscv64gc-unknown-linux-gnu',
                   CROSS_COMPILE='riscv64-linux-gnu-')
        binary = Path(env['CARGO_TARGET_DIR']) / env['CROSS_TARGET'] / 'release'
        binary.mkdir(parents=True)
        for name in ['pagenor', 'pagenor-cli']:
            source = binary / name
            source.write_text('#!/bin/sh\nexit 99 # foreign binary must never execute directly\n')
            source.chmod(0o755)
        self.tool('riscv64-linux-gnu-strip', '#!/bin/sh\necho "$*" > "$CARGO_TARGET_DIR/strip-args"\n')
        return env

    def test_linux_cross_tar_uses_target_binaries_and_never_runs_them_on_the_host(self):
        env = self.cross_env()
        result = self.run_script('packaging/linux/package.sh', '--skip-build', '--formats', 'tar', env=env)
        self.assertIn('CLI execution skipped', result.stdout)
        out = Path(env['DIST']) / f'pagenor-{VERSION}-linux-riscv64.tar.gz'
        with tarfile.open(out) as tar:
            base = f'pagenor-{VERSION}-linux-riscv64'
            self.assertIn(b'foreign binary', tar.extractfile(base + '/bin/pagenor-cli').read())
            self.assertIn(base + '/share/doc/pagenor/LICENSE-Pagenor-brand.txt', tar.getnames())
            self.assertIn(base + f'/share/icons/hicolor/scalable/mimetypes/{APP_ID}.document.svg', tar.getnames())
        self.assertIn('/usr/bin/pagenor-cli', (Path(env['CARGO_TARGET_DIR']) / 'strip-args').read_text())

    def test_linux_cross_build_routes_cargo_and_emulator_and_propagates_smoke_failure(self):
        env = self.cross_env()
        self.tool('cargo', '#!/bin/sh\necho "$*" > "$CARGO_TARGET_DIR/cargo-args"\n')
        self.tool('qemu-riscv64', '#!/bin/sh\necho "$*" > "$CARGO_TARGET_DIR/qemu-args"\nexit "${PAGENOR_TEST_QEMU_EXIT:-0}"\n')
        env['EMULATOR'] = 'qemu-riscv64'
        self.run_script('packaging/linux/package.sh', '--formats', 'tar', env=env)
        target = Path(env['CARGO_TARGET_DIR'])
        self.assertIn('--target riscv64gc-unknown-linux-gnu', (target / 'cargo-args').read_text())
        self.assertIn('/usr/bin/pagenor-cli --version', (target / 'qemu-args').read_text())
        env['PAGENOR_TEST_QEMU_EXIT'] = '7'
        result = self.run_script('packaging/linux/package.sh', '--skip-build', '--formats', 'tar', env=env, success=False)
        self.assertEqual(result.returncode, 7)

    def test_linux_rejects_mislabeled_targets_and_unsupported_formats_before_staging(self):
        env = self.cross_env()
        for args, changes in [
            (['--formats', 'tar'], {'CROSS_TARGET': ''}),
            (['--formats', 'tar'], {'CROSS_TARGET': '../release'}),
            (['--formats', 'tar'], {'CROSS_ARCH': 'aarch64'}),
            (['--formats', 'tar appimage'], {}),
            (['--formats', 'deb'], {}),
            (['--formats', 'unknown'], {}),
            (['--formats', ''], {}),
            (['--formats'], {}),
        ]:
            self.run_script('packaging/linux/package.sh', '--skip-build', *args, env=dict(env, **changes), success=False)
            self.assertFalse((Path(env['CARGO_TARGET_DIR']) / 'linux-package').exists())

    def test_freebsd_dry_run_contains_owner_icons_licences_and_version(self):
        env = dict(self.env, PAGENOR_TEST_ARCH='amd64', PAGENOR_TEST_OS='FreeBSD')
        self.run_script('packaging/freebsd/package.sh', '--dry-run', env=env)
        out = Path(env['CARGO_TARGET_DIR']) / 'freebsd-package' / f'pagenor-{VERSION}-freebsd-x86_64.tar.gz'
        with tarfile.open(out) as tar:
            names = set(tar.getnames())
            base = f'pagenor-{VERSION}-freebsd-x86_64/'
            for name in ['bin/pagenor', 'bin/pagenor-cli', 'share/doc/pagenor/LICENSE-MIT',
                         'share/doc/pagenor/LICENSE-APACHE', 'share/doc/pagenor/NOTICE',
                         'share/doc/pagenor/LICENSE-Pagenor-brand.txt', 'share/doc/pagenor/LICENSE-Pagenor-app-icon.txt',
                         'share/doc/pagenor/OFL-Inter.txt', 'share/doc/pagenor/OFL-SourceSerif4.txt',
                         f'share/applications/{APP_ID}.desktop', f'share/icons/hicolor/256x256/apps/{APP_ID}.png',
                         f'share/icons/hicolor/256x256/mimetypes/{APP_ID}.document.png',
                         f'share/icons/hicolor/scalable/mimetypes/{APP_ID}.document.svg']:
                self.assertIn(base + name, names)
            meta = tar.extractfile(base + f'share/metainfo/{APP_ID}.metainfo.xml').read().decode()
            self.assertIn(VERSION, meta)
        self.assertFalse(list(Path(env['DIST']).glob('*.tar.gz')), 'dry-run stubs must not enter release artifacts')

    def test_flatpak_stage_accepts_both_architectures_without_host_installation(self):
        for arch in ['x86_64', 'aarch64']:
            env = dict(self.env, PAGENOR_TEST_ARCH=arch)
            self.run_script('packaging/linux/flatpak-bundle.sh', '--stage-only', self.release_tar(arch), env=env)
            staged = Path(env['CARGO_TARGET_DIR']) / 'flatpak-bundle/stage'
            self.assertTrue((staged / 'bin/pagenor-cli').stat().st_mode & 0o111)
            self.assertIn('*.pgnr', (staged / f'share/mime/packages/{APP_ID}.xml').read_text())

    def test_flatpak_rejects_wrong_architecture_before_extracting(self):
        self.run_script('packaging/linux/flatpak-bundle.sh', '--stage-only', self.release_tar(machine=b'\xb7\x00'), success=False)
        self.assertFalse((Path(self.env['CARGO_TARGET_DIR']) / 'flatpak-bundle/stage/bin/pagenor').exists())

    def test_flatpak_rejects_wrong_release_root(self):
        self.run_script('packaging/linux/flatpak-bundle.sh', '--stage-only', self.release_tar('aarch64'), success=False)
        self.assertFalse((Path(self.env['CARGO_TARGET_DIR']) / 'flatpak-bundle/stage/bin/pagenor').exists())

    def test_flatpak_rejects_traversal_and_links_before_writing_payloads(self):
        base = f'pagenor-{VERSION}-linux-x86_64'
        traversal = tarfile.TarInfo(base + '/../outside')
        traversal.size = 4
        link = tarfile.TarInfo(base + '/share/redirect')
        link.type = tarfile.SYMTYPE
        link.linkname = '/tmp'
        for info, payload in [(traversal, b'bad!'), (link, None)]:
            self.run_script('packaging/linux/flatpak-bundle.sh', '--stage-only', self.release_tar(extras=[(info, payload)]), success=False)
            self.assertFalse((Path(self.env['CARGO_TARGET_DIR']) / 'flatpak-bundle/stage/bin/pagenor').exists())
            self.assertFalse((self.path / 'outside').exists())

    def test_flatpak_manifest_permissions_and_cli_match_the_host(self):
        import yaml
        manifests = [yaml.safe_load((ROOT / f'packaging/linux/flatpak/{APP_ID}{suffix}.yml').read_text()) for suffix in ['', '.bundle']]
        for key in ['id', 'command', 'runtime', 'runtime-version', 'sdk', 'finish-args']:
            self.assertEqual(manifests[0][key], manifests[1][key], key)
        self.assertIn('--socket=x11', manifests[0]['finish-args'])
        self.assertNotIn('--socket=fallback-x11', manifests[0]['finish-args'])
        self.assertIn('--filesystem=xdg-documents', manifests[0]['finish-args'])
        self.assertNotIn('--share=network', manifests[0]['finish-args'])
        for manifest in manifests:
            self.assertTrue(any('/app/bin/pagenor-cli' in command for command in manifest['modules'][0]['build-commands']))

    def test_release_workflow_routes_architectures_and_gates_publication(self):
        import yaml
        jobs = yaml.safe_load((ROOT / '.github/workflows/release.yml').read_text())['jobs']
        self.assertEqual(set(jobs['flatpak']['needs']), {'version', 'linux'})
        self.assertEqual(jobs['flatpak']['strategy']['matrix']['include'], [
            {'arch': 'x86_64', 'runner': 'ubuntu-24.04'},
            {'arch': 'aarch64', 'runner': 'ubuntu-24.04-arm'},
        ])
        download = next(step for step in jobs['flatpak']['steps'] if step.get('uses', '').startswith('actions/download-artifact@'))
        self.assertEqual(download['with']['name'], 'release-linux-${{ matrix.arch }}')
        for name in ['version', 'linux', 'linux-riscv64', 'flatpak', 'freebsd', 'web']:
            self.assertNotIn('environment', jobs[name], name)
        for name in ['macos', 'windows', 'release']:
            self.assertEqual(jobs[name]['environment'], 'release', name)
        self.assertTrue({'flatpak', 'freebsd', 'linux-riscv64'} <= set(jobs['release']['needs']))
        riscv = jobs['linux-riscv64']
        self.assertEqual(riscv['runs-on'], 'ubuntu-24.04')
        build = next(step for step in riscv['steps'] if step.get('name') == 'Build and package (tar.gz)')
        self.assertEqual(build['run'], 'packaging/linux/package.sh --formats tar')
        self.assertEqual(build['env']['CROSS_TARGET'], 'riscv64gc-unknown-linux-gnu')
        self.assertEqual(build['env']['EMULATOR'], 'qemu-riscv64')
        self.assertEqual(build['env']['CC_riscv64gc_unknown_linux_gnu'], 'riscv64-linux-gnu-gcc')
        self.assertEqual(build['env']['AR_riscv64gc_unknown_linux_gnu'], 'riscv64-linux-gnu-ar')
        self.assertEqual(build['env']['PKG_CONFIG_LIBDIR'], '/usr/lib/riscv64-linux-gnu/pkgconfig:/usr/share/pkgconfig')
        vm = next(step for step in jobs['freebsd']['steps'] if step.get('uses', '').startswith('vmactions/freebsd-vm@'))['with']
        self.assertEqual((vm['cpu'], vm['mem']), (2, 4096))
        self.assertIn(r'org\.pagenor\.app\.desktop', vm['run'])
        self.assertNotIn('storyteller', vm['run'])

    def test_macos_architecture_helper_contracts(self):
        result = subprocess.run([sys.executable, str(ROOT / 'packaging/tests/macos_binaries.py')],
                                env=self.env, capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_macos_installer_keeps_owner_icons_and_stages_finder_layout(self):
        # Exercise the real staging script on any host; only platform tools are shims.
        self.tool('lipo', """#!/usr/bin/env python3
import shutil, sys
from pathlib import Path
if sys.argv[1]=='-create':
    shutil.copy2(sys.argv[-1], sys.argv[sys.argv.index('-output')+1])
elif '-verify_arch' in sys.argv:
    assert sys.argv[2]=='-verify_arch', 'lipo input must precede the architecture list'
    assert Path(sys.argv[1]).is_file()
    assert len(sys.argv)==4 and sys.argv[3] in ['arm64','x86_64'], 'verify one slice per invocation'
elif sys.argv[1]=='-archs':
    print('arm64')
elif sys.argv[1]!='-info':
    raise SystemExit('unsupported lipo operation')
""")
        for name in ['codesign', 'plutil', 'xattr']:
            self.tool(name, '#!/bin/sh\nexit 0\n')
        self.tool('ditto', """#!/usr/bin/env python3
from pathlib import Path
import shutil, sys
if '-c' in sys.argv: Path(sys.argv[-1]).write_bytes(b'synthetic CLI ZIP')
else: shutil.copytree(sys.argv[-2],sys.argv[-1])
""")
        self.tool('hdiutil', """#!/usr/bin/env python3
from pathlib import Path
import json, os, shutil, sys
args=sys.argv[1:]
if args[0]=='create':
    Path(os.environ['PAGENOR_TEST_DMG_ARGS']).write_text(json.dumps(args))
    Path(args[-1]).write_bytes(b'synthetic DMG fixture')
elif args[0]=='attach':
    stage=Path(os.environ['CARGO_TARGET_DIR'])/'macos-package/dmg/Pagenor.app'
    mount=Path(args[args.index('-mountpoint')+1])/'Pagenor.app'
    shutil.copytree(stage,mount)
elif args[0]!='detach':
    raise SystemExit('unsupported synthetic hdiutil operation')
""")
        self.tool('python3', """#!/usr/bin/env python3
from pathlib import Path
import sys
args=sys.argv[1:]
assert Path(args[0]).name=='build.py'
assert args[args.index('--macos-arch')+1]=='aarch64'
out=Path(args[args.index('--output')+1])
helper=out/'helpers/pmd2raw-byte-v2'
helper.parent.mkdir(parents=True,exist_ok=True)
helper.write_bytes(b'synthetic packaged helper')
helper.chmod(0o755)
legal=out/'licenses/pagemaker'
legal.mkdir(parents=True,exist_ok=True)
for name in ['libpagemaker-0.0.4.tar.xz','librevenge-0.0.6.tar.xz','pmd2raw-byte-v2.patch','LICENSE-MPL-2.0.txt','LICENSE-Boost.txt','LICENSE-zlib.txt','build.py','CMakeLists.txt']:
    (legal/name).write_text('synthetic corresponding source/notice')
""")
        # The Python builder substitute must not recursively invoke itself via env.
        # Shell launchers also support interpreter paths containing spaces.
        for tool in list(self.shims.iterdir()):
            contents=tool.read_text()
            if contents.startswith('#!/usr/bin/env python3'):
                script = tool.with_name(tool.name + '.py')
                script.write_text(contents)
                tool.write_text('#!/bin/sh\nexec ' + shlex.quote(sys.executable) + ' '
                                + shlex.quote(str(script)) + ' "$@"\n')
        inputs = Path(self.env['CARGO_TARGET_DIR']) / 'aarch64-apple-darwin/release'
        inputs.mkdir(parents=True)
        for name in ['pagenor', 'pagenor-cli']:
            binary=inputs/name
            binary.write_text(f'#!/bin/sh\necho "{name} {VERSION} (test stub)"\n')
            binary.chmod(0o755)
        args_path=self.path/'dmg-args.json'
        env=dict(self.env, PAGENOR_TEST_DMG_ARGS=str(args_path), MACOS_SIGN_IDENTITY='-')
        self.run_script('packaging/macos/package.sh','--skip-build','--arch','aarch64',env=env)
        args=json.loads(args_path.read_text())
        self.assertEqual(args[args.index('-volname')+1], 'Pagenor')
        self.assertEqual(args[args.index('-fs')+1], 'HFS+')
        stage=Path(self.env['CARGO_TARGET_DIR'])/'macos-package/dmg'
        self.assertEqual(os.readlink(stage/'Applications'), '/Applications')
        for src,dest in [('background.tiff','.background/background.tiff'),
                         ('dmg-layout.DS_Store','.DS_Store'), ('LICENSE.txt','.background/LICENSE.txt')]:
            self.assertEqual((stage/dest).read_bytes(), (ROOT/'packaging/macos/dmg'/src).read_bytes())
        app=stage/'Pagenor.app/Contents'
        for source,dest in [('pagenor.icns','Pagenor.icns'),('pagenor-document.icns','PagenorDocument.icns')]:
            self.assertEqual((app/'Resources'/dest).read_bytes(),(ROOT/'assets/app-icon'/source).read_bytes())
        import plistlib
        info=plistlib.loads((app/'Info.plist').read_bytes())
        self.assertEqual(info['CFBundleShortVersionString'],VERSION)
        self.assertEqual(info['CFBundleIconFile'],'Pagenor.icns')
        self.assertTrue(all(t['CFBundleTypeIconFile']=='PagenorDocument.icns' for t in info['CFBundleDocumentTypes']))
        self.assertEqual((app/'MacOS/helpers/pmd2raw-byte-v2').read_bytes(),b'synthetic packaged helper')
        self.assertTrue((app/'Resources/Legal/licenses/pagemaker/LICENSE-MPL-2.0.txt').is_file())
        cli=Path(self.env['CARGO_TARGET_DIR'])/f'macos-package/pagenor-cli-{VERSION}-macos-aarch64'
        self.assertEqual((cli/'helpers/pmd2raw-byte-v2').read_bytes(),b'synthetic packaged helper')
        self.assertTrue((cli/'licenses/pagemaker/libpagemaker-0.0.4.tar.xz').is_file())
        self.assertTrue((stage/'.background/LICENSE-Pagenor-brand.txt').is_file())
        self.assertTrue((stage/'.background/OFL-Inter.txt').is_file())
        for name in ['LICENSE-MIT','LICENSE-APACHE','NOTICE','PAGENOR_UPSTREAM.md','LICENSE-Pagenor-brand.txt','LICENSE-Pagenor-app-icon.txt']:
            self.assertTrue((app/'Resources/Legal'/name).is_file(), name)

    def test_appimage_update_metadata_uses_owner_repo_and_removes_stale_zsync(self):
        bin_dir = Path(self.env['CARGO_TARGET_DIR']) / 'release'
        bin_dir.mkdir(parents=True)
        for name in ['pagenor', 'pagenor-cli']:
            p = bin_dir / name
            p.write_text(f'#!/bin/sh\necho "{name} {VERSION} (test stub)"\n')
            p.chmod(0o755)
        tool = self.path / 'image-tool'
        tool.write_text('''#!/usr/bin/env python3
import json, os, sys
from pathlib import Path
Path(os.environ['PAGENOR_TEST_ARGS']).write_text(json.dumps(sys.argv[1:]))
Path(sys.argv[-1]).write_bytes(b'synthetic AppImage fixture')
if os.environ.get('PAGENOR_TEST_ZSYNC')=='1': Path(sys.argv[-1]+'.zsync').write_bytes(b'synthetic zsync fixture')
''')
        tool.chmod(0o755)
        args_file = self.path / 'args.json'
        env = dict(self.env, APPIMAGETOOL='./image-tool', PAGENOR_TEST_ARGS=str(args_file), PAGENOR_TEST_ZSYNC='1')
        for repo in ['appajid/pagenor', 'example/fork']:
            env['GITHUB_REPOSITORY'] = repo
            self.run_script('packaging/linux/package.sh', '--skip-build', '--formats', 'appimage', env=env)
            args = json.loads(args_file.read_text())
            self.assertEqual(args[args.index('-u') + 1], f'gh-releases-zsync|{repo.replace("/", "|")}|latest|pagenor-*-linux-x86_64.AppImage.zsync')
            self.assertTrue(Path(args[-1]).is_absolute())
            self.assertTrue(Path(args[-1] + '.zsync').exists())
            appdir = Path(args[-2])
            for notice in ['NOTICE', 'LICENSE-MIT', 'LICENSE-APACHE', 'OFL-Inter.txt',
                           'LICENSE-Pagenor-brand.txt', 'LICENSE-Pagenor-app-icon.txt']:
                self.assertTrue((appdir / 'usr/share/doc/pagenor' / notice).is_file(), notice)
            self.assertTrue((appdir / f'usr/share/icons/hicolor/256x256/mimetypes/{APP_ID}.document.png').is_file())
            self.assertTrue((appdir / f'usr/share/icons/hicolor/scalable/mimetypes/{APP_ID}.document.svg').is_file())
        env['PAGENOR_TEST_ZSYNC'] = '0'
        for actions in ['', 'true']:
            env['GITHUB_ACTIONS'] = actions
            result = self.run_script('packaging/linux/package.sh', '--skip-build', '--formats', 'appimage', env=env)
            diagnostics = result.stdout if actions else result.stderr
            self.assertIn('zsyncmake not found', diagnostics)
            if actions:
                self.assertIn('::warning::', diagnostics)
            self.assertFalse(Path(args[-1] + '.zsync').exists(), 'an old update file must never describe a new AppImage')


if __name__ == '__main__':
    unittest.main(verbosity=2)
