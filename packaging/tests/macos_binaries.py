#!/usr/bin/env python3
"""Exercise real packaging helpers with synthetic binaries; no signing or installation."""
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]

class MacBinaryContracts(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix='pagenor-macos-arch-')
        self.addCleanup(self.temp.cleanup)
        self.path = Path(self.temp.name)
        self.shims = self.path/'tools'; self.shims.mkdir()
        self.log = self.path/'calls'
        self.env = dict(os.environ, PATH=str(self.shims)+os.pathsep+os.environ['PATH'],
                        ARCH_LOG=str(self.log), VERSION_LOG=str(self.path/'versions'), HOST='arm64')
        self.tool('lipo', '''import os,shutil,sys
with open(os.environ['ARCH_LOG'],'a')as log:log.write('lipo '+repr(sys.argv[1:])+'\\n')
if sys.argv[1]=='-create':shutil.copy2(sys.argv[-1],sys.argv[sys.argv.index('-output')+1])
elif sys.argv[1]=='-archs':print(os.environ['HAVE'])
elif sys.argv[1]!='-info':raise SystemExit(2)
''')
        self.tool('uname', "import os;print(os.environ['HOST'])\n")
        self.tool('arch', '''import os,subprocess,sys
with open(os.environ['ARCH_LOG'],'a')as log:log.write('arch '+repr(sys.argv[1:])+'\\n')
if sys.argv[2]=='/usr/bin/true':raise SystemExit(0 if os.environ.get('ROSETTA')=='1' else 1)
raise SystemExit(subprocess.run(sys.argv[2:]).returncode)
''')
        self.binary = self.path/'synthetic-cli'
        self.binary.write_text('#!/bin/sh\nprintf "%s\\n" "$*" >> "$VERSION_LOG"\nexit "${VERSION_EXIT:-0}"\n')
        self.binary.chmod(0o755)

    def tool(self, name, body):
        p=self.shims/name;p.write_text('#!/usr/bin/env python3\n'+body);p.chmod(0o755)

    def run_helper(self, args, **env):
        script='set -euo pipefail\nwarn() { echo "warning: $*" >&2; }\n. "$1"\nshift\n"$@"\n'
        return subprocess.run(['bash','-c',script,'test',str(ROOT/'packaging/macos/binaries.sh'),*map(str,args)],
                              env=dict(self.env,**env),capture_output=True,text=True)

    def test_exact_architecture_sets_and_single_slice_copy(self):
        for requested,have in [('aarch64','arm64'),('x86_64','x86_64'),('universal','x86_64 arm64')]:
            with self.subTest(requested=requested):
                self.log.unlink(missing_ok=True);dest=self.path/'output'
                inputs=[self.binary] * (2 if requested=='universal' else 1)
                result=self.run_helper(['assemble_binary',requested,dest,*inputs],HAVE=have)
                self.assertEqual(result.returncode,0,result.stderr)
                self.assertEqual(dest.read_bytes(),self.binary.read_bytes())
                calls=self.log.read_text();self.assertEqual("'-create'"in calls,requested=='universal')
                self.assertTrue(dest.stat().st_mode & 0o111)
        for requested,have in [('universal','arm64'),('aarch64','arm64 x86_64'),('x86_64','arm64'),('aarch64','')]:
            result=self.run_helper(['assemble_binary',requested,self.path/'bad',self.binary],HAVE=have)
            self.assertNotEqual(result.returncode,0)
            self.assertIn('architectures mismatch',result.stderr)
        self.assertNotEqual(self.run_helper(['assemble_binary','other',self.path/'bad',self.binary]).returncode,0)
        self.assertNotEqual(self.run_helper(['assemble_binary','aarch64',self.path/'bad']).returncode,0)

    def test_native_universal_rosetta_and_unexecutable_version_smokes(self):
        cases=[('aarch64','arm64','0',True,False),('x86_64','x86_64','0',True,False),
               ('universal','arm64','0',True,False),('universal','x86_64','0',True,False),
               ('x86_64','arm64','1',True,True),('x86_64','arm64','0',False,True),
               ('aarch64','x86_64','0',False,False)]
        for requested,host,rosetta,executes,probes in cases:
            with self.subTest(arch=requested,host=host,rosetta=rosetta):
                self.log.unlink(missing_ok=True);versions=Path(self.env['VERSION_LOG']);versions.unlink(missing_ok=True)
                result=self.run_helper(['smoke_version',requested,self.binary],HOST=host,ROSETTA=rosetta)
                self.assertEqual(result.returncode,0,result.stderr)
                self.assertEqual(versions.exists(),executes)
                if executes:self.assertEqual(versions.read_text(),'--version\n')
                else:self.assertIn('skipped',result.stderr)
                log=self.log.read_text()if self.log.exists()else''
                self.assertEqual('/usr/bin/true'in log,probes)

    def test_an_executable_version_failure_is_never_treated_as_a_skip(self):
        for requested,host,rosetta in [('aarch64','arm64','0'),('x86_64','arm64','1')]:
            result=self.run_helper(['smoke_version',requested,self.binary],HOST=host,ROSETTA=rosetta,VERSION_EXIT='7')
            self.assertEqual(result.returncode,7)
            self.assertNotIn('skipped',result.stderr)

if __name__=='__main__':unittest.main()
